//! Integración local de `rife-ncnn-vulkan` (interpolación neuronal 2x por GPU Vulkan, 100% offline).

use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::core::security::http::{self, Timeouts};

const RIFE_URL: &str = "https://github.com/nihui/rife-ncnn-vulkan/releases/download/20221029/rife-ncnn-vulkan-20221029-windows.zip";
const RIFE_SHA256: &str = "d8e4d772d26cd8006ef0ad0bc82eb191b53c68677d1ae2f42506d74cbbbea606";

const FFMPEG_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-23-12-40/ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-8.1.zip";
const FFMPEG_SHA256: &str = "9669430b586a37f44e5f112645f287a01ce668e64b8c20daeb0b64fcbcad1bcb";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
const RIFE_PROCESS_FLAGS: u32 = CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS;

struct RifeThreading {
    ffmpeg_threads: String,
    rife_jobs: String,
}

fn compute_rife_threading(parallelism: usize) -> RifeThreading {
    // Limita hilos de FFmpeg a la mitad del CPU (2..=6) para evitar saturar al 96 % en equipos de 8+ hilos,
    // y fija RIFE en 2:1:2 para mantener el consumo estable dentro de 6 GB de VRAM.
    let ffmpeg = (parallelism / 2).clamp(2, 6);
    RifeThreading {
        ffmpeg_threads: ffmpeg.to_string(),
        rife_jobs: "2:1:2".to_string(),
    }
}

enum HwVideoEncoder {
    Nvenc,
    Amf,
    Qsv,
    Libx264,
}

impl HwVideoEncoder {
    fn codec_name(&self) -> &'static str {
        match self {
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::Qsv => "h264_qsv",
            Self::Libx264 => "libx264",
        }
    }

    fn quality_args(&self) -> &'static [&'static str] {
        match self {
            Self::Nvenc => &["-c:v", "h264_nvenc", "-preset", "p4", "-cq", "18"],
            Self::Amf => &[
                "-c:v", "h264_amf", "-quality", "balanced", "-rc", "cqp", "-qp_i", "18", "-qp_p",
                "18",
            ],
            Self::Qsv => &["-c:v", "h264_qsv", "-global_quality", "18"],
            Self::Libx264 => &["-c:v", "libx264", "-preset", "fast", "-crf", "18"],
        }
    }
}

fn detect_video_encoder(ffmpeg: &Path) -> HwVideoEncoder {
    for candidate in [
        HwVideoEncoder::Nvenc,
        HwVideoEncoder::Amf,
        HwVideoEncoder::Qsv,
    ] {
        let ok = Command::new(ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=256x256:d=0.1",
                "-frames:v",
                "1",
                "-c:v",
                candidate.codec_name(),
                "-f",
                "null",
                "-",
            ])
            .creation_flags(RIFE_PROCESS_FLAGS)
            .output()
            .is_ok_and(|o| o.status.success());
        if ok {
            return candidate;
        }
    }
    HwVideoEncoder::Libx264
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RifeModel {
    #[default]
    General,
    Anime,
}

impl RifeModel {
    pub const fn dir_name(self) -> &'static str {
        match self {
            Self::General => "rife-v4.6",
            Self::Anime => "rife-anime",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RifeEnvironment {
    pub rife_exe: PathBuf,
    pub model_dir: PathBuf,
    pub ffmpeg_exe: Option<PathBuf>,
}

/// Resuelve la carpeta del modelo elegido (`rife-v4.6` o `rife-anime`), o usa la detectada por defecto.
#[must_use]
pub fn resolve_model_dir(env: &RifeEnvironment, model: RifeModel) -> PathBuf {
    if let Some(rife_parent) = env.rife_exe.parent() {
        let candidate = rife_parent.join(model.dir_name());
        if candidate.is_dir() {
            return candidate;
        }
    }
    env.model_dir.clone()
}

/// Busca `rife-ncnn-vulkan.exe`, una carpeta de modelo `rife*` y `ffmpeg.exe` junto al ejecutable.
#[must_use]
pub fn detect_rife_environment() -> Option<RifeEnvironment> {
    let exe = std::env::current_exe().ok()?;
    let app_dir = exe.parent()?;
    let rife_dir = app_dir.join("rife");

    let rife_exe = [
        rife_dir.join("rife-ncnn-vulkan.exe"),
        app_dir.join("rife-ncnn-vulkan.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())?;

    let model_dir = find_model_dir(&rife_dir).or_else(|| find_model_dir(app_dir))?;
    let ffmpeg_exe = [rife_dir.join("ffmpeg.exe"), app_dir.join("ffmpeg.exe")]
        .into_iter()
        .find(|p| p.is_file())
        .or_else(|| find_in_path("ffmpeg.exe"));

    Some(RifeEnvironment {
        rife_exe,
        model_dir,
        ffmpeg_exe,
    })
}

/// Ruta de salida `<nombre> (RIFE 2x).mp4` sin sobrescribir archivos previos.
pub fn unique_rife_output_path(source_video: &Path) -> Result<PathBuf, String> {
    let parent = source_video.parent().unwrap_or_else(|| Path::new("."));
    let stem = source_video
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");

    let base = parent.join(format!("{stem} (RIFE 2x).mp4"));
    if !base.exists() {
        return Ok(base);
    }
    for idx in 2..1000 {
        let candidate = parent.join(format!("{stem} (RIFE 2x #{idx}).mp4"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err("No se encontró un nombre disponible para el vídeo interpolado".into())
}

/// Interpola `input` al doble de FPS usando `rife-ncnn-vulkan.exe` + `ffmpeg.exe` en GPU Vulkan local.
pub fn interpolate_video_with_rife(
    env: &RifeEnvironment,
    input: &Path,
    output: &Path,
    source_fps: f64,
    model: RifeModel,
    progress: Option<&AtomicU8>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let ffmpeg = env
        .ffmpeg_exe
        .as_ref()
        .ok_or_else(|| "Falta ffmpeg.exe junto al ejecutable o en el PATH.".to_string())?;

    set_progress(progress, 2);
    let work_dir = std::env::temp_dir().join(format!("otterswiss_rife_{}", std::process::id()));
    let in_frames = work_dir.join("in");
    let out_frames = work_dir.join("out");
    let _ = fs::remove_dir_all(&work_dir);
    fs::create_dir_all(&in_frames)
        .map_err(|e| format!("No se pudo crear carpeta temporal: {e}"))?;
    fs::create_dir_all(&out_frames)
        .map_err(|e| format!("No se pudo crear carpeta de salida temporal: {e}"))?;

    let model_dir = resolve_model_dir(env, model);
    let res = run_rife_pipeline(
        env,
        &model_dir,
        ffmpeg,
        input,
        output,
        &in_frames,
        &out_frames,
        source_fps,
        progress,
        cancel,
    );
    let _ = fs::remove_dir_all(&work_dir);
    if res.is_err() {
        let _ = fs::remove_file(output);
    } else {
        set_progress(progress, 100);
    }
    res
}

fn set_progress(progress: Option<&AtomicU8>, pct: u8) {
    if let Some(p) = progress {
        p.store(pct.min(100), Ordering::Relaxed);
    }
}

fn count_jpg_frames(dir: &Path) -> usize {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg"))
                })
                .count()
        })
        .unwrap_or(0)
}

#[allow(
    clippy::too_many_arguments,
    reason = "pasa rutas temporales ya creadas para limpieza garantizada en el llamador"
)]
fn run_rife_pipeline(
    env: &RifeEnvironment,
    model_dir: &Path,
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    in_frames: &Path,
    out_frames: &Path,
    source_fps: f64,
    progress: Option<&AtomicU8>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let parallelism = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4);
    let threading = compute_rife_threading(parallelism);

    set_progress(progress, 5);
    let in_pattern = in_frames.join("%08d.jpg");
    let extract = Command::new(ffmpeg)
        .args([
            "-y",
            "-hwaccel",
            "auto",
            "-threads",
            &threading.ffmpeg_threads,
            "-i",
            &input.to_string_lossy(),
            "-qscale:v",
            "2",
            &in_pattern.to_string_lossy(),
        ])
        .creation_flags(RIFE_PROCESS_FLAGS)
        .output()
        .map_err(|e| format!("Error ejecutando ffmpeg (extracción): {e}"))?;
    if !extract.status.success() {
        return Err("ffmpeg falló al extraer los fotogramas del vídeo.".into());
    }
    if cancel.load(Ordering::Acquire) {
        return Err("Interpolación RIFE cancelada.".into());
    }

    let expected_out = (count_jpg_frames(in_frames).saturating_mul(2)).max(1);
    set_progress(progress, 12);

    let uhd =
        probe_video_dimensions(ffmpeg, input).is_some_and(|(w, h)| should_enable_rife_uhd(w, h));
    let rife_args = build_rife_args(in_frames, out_frames, model_dir, &threading.rife_jobs, uhd);
    let mut rife_child = Command::new(&env.rife_exe)
        .args(&rife_args)
        .creation_flags(RIFE_PROCESS_FLAGS)
        .spawn()
        .map_err(|e| format!("Error ejecutando rife-ncnn-vulkan: {e}"))?;

    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = rife_child.kill();
            let _ = rife_child.wait();
            return Err("Interpolación RIFE cancelada.".into());
        }
        match rife_child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(status)) => {
                return Err(format!(
                    "rife-ncnn-vulkan falló (código {}).",
                    status.code().unwrap_or(-1)
                ));
            }
            Ok(None) => {
                let done = count_jpg_frames(out_frames);
                let pct = 12 + ((done.saturating_mul(75)) / expected_out).min(75) as u8;
                set_progress(progress, pct);
                std::thread::sleep(Duration::from_millis(350));
            }
            Err(e) => return Err(format!("Error esperando rife-ncnn-vulkan: {e}")),
        }
    }

    set_progress(progress, 90);
    let target_fps = (source_fps.clamp(12.0, 120.0) * 2.0).round();
    let fps_str = format!("{target_fps:.0}");
    let out_pattern = out_frames.join("%08d.jpg");
    let encoder = detect_video_encoder(ffmpeg);
    let mut encode_args = vec![
        "-y".to_string(),
        "-threads".to_string(),
        threading.ffmpeg_threads,
        "-framerate".to_string(),
        fps_str,
        "-i".to_string(),
        out_pattern.to_string_lossy().into_owned(),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-map".to_string(),
        "0:v:0".to_string(),
        "-map".to_string(),
        "1:a?".to_string(),
    ];
    encode_args.extend(encoder.quality_args().iter().map(|s| (*s).to_string()));
    encode_args.extend([
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        "-c:a".to_string(),
        "copy".to_string(),
        output.to_string_lossy().into_owned(),
    ]);
    let encode = Command::new(ffmpeg)
        .args(&encode_args)
        .creation_flags(RIFE_PROCESS_FLAGS)
        .output()
        .map_err(|e| format!("Error ejecutando ffmpeg (ensamblado): {e}"))?;
    if !encode.status.success() {
        return Err("ffmpeg falló al reensamblar el vídeo interpolado.".into());
    }
    Ok(())
}

/// Descarga e instala bajo demanda `rife-ncnn-vulkan` y `ffmpeg.exe` en `<exe_dir>\rife\`.
pub fn install_rife_runtime(
    progress: Option<&AtomicU8>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("Ruta del ejecutable no disponible: {e}"))?;
    let app_dir = exe
        .parent()
        .ok_or_else(|| "Carpeta del ejecutable no disponible".to_string())?;
    let rife_dir = app_dir.join("rife");
    fs::create_dir_all(&rife_dir).map_err(|e| format!("No se pudo crear carpeta rife: {e}"))?;

    set_progress(progress, 5);
    let need_rife = !rife_dir.join("rife-ncnn-vulkan.exe").is_file()
        && !app_dir.join("rife-ncnn-vulkan.exe").is_file();
    if need_rife {
        let zip_path = std::env::temp_dir().join("otterswiss_rife_dl.zip");
        if let Err(e) =
            download_verified_to_file(RIFE_URL, RIFE_SHA256, &zip_path, progress, 10, 45, cancel)
        {
            let _ = fs::remove_file(&zip_path);
            return Err(e);
        }
        let ext_res = extract_rife_zip(&zip_path, &rife_dir);
        let _ = fs::remove_file(&zip_path);
        ext_res?;
    }

    if cancel.load(Ordering::Acquire) {
        return Err("Descarga cancelada.".into());
    }

    let has_ffmpeg = rife_dir.join("ffmpeg.exe").is_file()
        || app_dir.join("ffmpeg.exe").is_file()
        || find_in_path("ffmpeg.exe").is_some();
    if !has_ffmpeg {
        let zip_path = std::env::temp_dir().join("otterswiss_ffmpeg_dl.zip");
        if let Err(e) = download_verified_to_file(
            FFMPEG_URL,
            FFMPEG_SHA256,
            &zip_path,
            progress,
            50,
            92,
            cancel,
        ) {
            let _ = fs::remove_file(&zip_path);
            return Err(e);
        }
        let ext_res = extract_ffmpeg_exe(&zip_path, &rife_dir.join("ffmpeg.exe"));
        let _ = fs::remove_file(&zip_path);
        ext_res?;
    }

    set_progress(progress, 100);
    Ok(())
}

fn download_verified_to_file(
    url: &str,
    expected_sha256: &str,
    dest: &Path,
    progress: Option<&AtomicU8>,
    pct_start: u8,
    pct_end: u8,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let resp = http::get_with_agent(
        url,
        "OtterSwiss-RifeSetup",
        Timeouts {
            connect_ms: 15_000,
            io_ms: 60_000,
        },
    )
    .map_err(|e| format!("Error descargando runtime: {e}"))?;
    resp.require_ok()
        .map_err(|e| format!("Descarga fallida: {e}"))?;
    let total = resp.content_length().unwrap_or(0);
    let mut file = fs::File::create(dest).map_err(|e| format!("No se pudo crear temporal: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded = 0u64;
    loop {
        if cancel.load(Ordering::Acquire) {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err("Descarga cancelada.".into());
        }
        let n = resp
            .read_chunk(&mut buf)
            .map_err(|e| format!("Error de lectura en descarga: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Error escribiendo archivo temporal: {e}"))?;
        hasher.update(&buf[..n]);
        downloaded = downloaded.saturating_add(n as u64);
        let span = u64::from(pct_end.saturating_sub(pct_start));
        if let Some(ratio) = downloaded.saturating_mul(span).checked_div(total) {
            let pct = pct_start + ratio.min(span) as u8;
            set_progress(progress, pct);
        }
    }
    file.flush()
        .map_err(|e| format!("Error finalizando archivo temporal: {e}"))?;
    drop(file);

    let actual: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        let _ = fs::remove_file(dest);
        return Err(format!(
            "Verificación SHA-256 fallida: esperado {expected_sha256}, obtenido {actual}"
        ));
    }
    Ok(())
}

/// Filtra las entradas del ZIP de RIFE para extraer solo ejecutable, DLLs, LICENSE y modelos usados.
fn should_extract_rife_entry(trimmed: &Path) -> bool {
    let mut comps = trimmed.components();
    let Some(first) = comps.next() else {
        return false;
    };
    let first_str = first.as_os_str().to_string_lossy();
    let is_top_level = comps.next().is_none();
    if is_top_level {
        let lower = first_str.to_ascii_lowercase();
        return lower == "rife-ncnn-vulkan.exe" || lower == "license" || lower.ends_with(".dll");
    }
    first_str.eq_ignore_ascii_case("rife-v4.6") || first_str.eq_ignore_ascii_case("rife-anime")
}

fn extract_rife_zip(zip_path: &Path, rife_dir: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| format!("No se pudo abrir ZIP: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Archivo ZIP corrupto: {e}"))?;
    for i in 0..archive.len() {
        let mut item = archive
            .by_index(i)
            .map_err(|e| format!("Error leyendo entrada ZIP: {e}"))?;
        if item.is_dir() {
            continue;
        }
        let Some(rel) = item.enclosed_name() else {
            continue;
        };
        let comps: Vec<_> = rel.components().collect();
        let trimmed = if comps.len() > 1 {
            comps[1..].iter().collect::<PathBuf>()
        } else {
            rel.to_path_buf()
        };
        if !should_extract_rife_entry(&trimmed) {
            continue;
        }
        let out_path = rife_dir.join(&trimmed);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("No se pudo crear carpeta destino: {e}"))?;
        }
        let mut out_file = fs::File::create(&out_path)
            .map_err(|e| format!("No se pudo extraer {}: {e}", trimmed.display()))?;
        std::io::copy(&mut item, &mut out_file)
            .map_err(|e| format!("Error copiando {}: {e}", trimmed.display()))?;
    }
    Ok(())
}

fn extract_ffmpeg_exe(zip_path: &Path, dest_exe: &Path) -> Result<(), String> {
    let file =
        fs::File::open(zip_path).map_err(|e| format!("No se pudo abrir ZIP de FFmpeg: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("ZIP de FFmpeg corrupto: {e}"))?;
    for i in 0..archive.len() {
        let mut item = archive
            .by_index(i)
            .map_err(|e| format!("Error leyendo entrada FFmpeg: {e}"))?;
        if item.is_dir() {
            continue;
        }
        let Some(rel) = item.enclosed_name() else {
            continue;
        };
        if rel
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("ffmpeg.exe"))
        {
            let mut out = fs::File::create(dest_exe)
                .map_err(|e| format!("No se pudo crear ffmpeg.exe: {e}"))?;
            std::io::copy(&mut item, &mut out)
                .map_err(|e| format!("Error extrayendo ffmpeg.exe: {e}"))?;
            return Ok(());
        }
    }
    Err("No se encontró ffmpeg.exe dentro del archivo descargado".into())
}

fn find_model_dir(base: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(base).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir()
            && let Some(name) = p.file_name().and_then(|n| n.to_str())
            && name.to_ascii_lowercase().starts_with("rife")
        {
            return Some(p);
        }
    }
    None
}

fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salida_rife_conserva_carpeta_y_nombre() {
        let p = unique_rife_output_path(Path::new(r"C:\Videos\anime.mp4")).expect("ruta válida");
        assert!(p.to_string_lossy().contains("(RIFE 2x).mp4"));
    }

    #[test]
    fn balanceo_hilos_rife_escala_con_nucleos() {
        let min_spec = compute_rife_threading(8);
        assert_eq!(min_spec.ffmpeg_threads, "4");
        assert_eq!(min_spec.rife_jobs, "2:1:2");

        let twenty = compute_rife_threading(20);
        assert_eq!(twenty.ffmpeg_threads, "6");
        assert_eq!(twenty.rife_jobs, "2:1:2");
    }

    #[test]
    fn filtro_extraccion_rife_conserva_solo_archivos_necesarios() {
        assert!(should_extract_rife_entry(Path::new("rife-ncnn-vulkan.exe")));
        assert!(should_extract_rife_entry(Path::new("vcomp140.dll")));
        assert!(should_extract_rife_entry(Path::new("LICENSE")));
        assert!(should_extract_rife_entry(Path::new(
            "rife-v4.6/flownet.param"
        )));
        assert!(should_extract_rife_entry(Path::new(
            "rife-anime/flownet.bin"
        )));
        assert!(!should_extract_rife_entry(Path::new(
            "rife-v2.3/flownet.bin"
        )));
        assert!(!should_extract_rife_entry(Path::new("rife-HD/flownet.bin")));
        assert!(!should_extract_rife_entry(Path::new("README.md")));
    }

    #[test]
    fn detecta_modo_uhd_y_dimensiones_de_video() {
        let sample = "Stream #0:0(und): Video: h264 (High), yuv420p, 3840x2160 [SAR 1:1 DAR 16:9], 23.98 fps";
        assert_eq!(parse_video_dimensions(sample), Some((3840, 2160)));
        assert!(should_enable_rife_uhd(3840, 2160));
        assert!(should_enable_rife_uhd(2560, 1440));
        assert!(!should_enable_rife_uhd(1920, 1080));

        let args_hd = build_rife_args(
            Path::new("in"),
            Path::new("out"),
            Path::new("rife-v4.6"),
            "2:1:2",
            false,
        );
        assert!(!args_hd.iter().any(|a| a == "-u"));

        let args_uhd = build_rife_args(
            Path::new("in"),
            Path::new("out"),
            Path::new("rife-v4.6"),
            "2:1:2",
            true,
        );
        assert!(args_uhd.iter().any(|a| a == "-u"));
    }
}

fn should_enable_rife_uhd(width: u32, height: u32) -> bool {
    width >= 2560 || height >= 1440
}

fn parse_video_dimensions(stderr: &str) -> Option<(u32, u32)> {
    for line in stderr.lines() {
        if !line.contains("Video:") {
            continue;
        }
        for token in line.split(|c: char| c.is_whitespace() || c == ',') {
            let Some((w_str, h_str)) = token.split_once('x') else {
                continue;
            };
            if w_str.len() < 3 || h_str.len() < 3 {
                continue;
            }
            if let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>())
                && w >= 128
                && h >= 128
            {
                return Some((w, h));
            }
        }
    }
    None
}

fn probe_video_dimensions(ffmpeg: &Path, input: &Path) -> Option<(u32, u32)> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-i", &input.to_string_lossy()])
        .creation_flags(RIFE_PROCESS_FLAGS)
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    parse_video_dimensions(&stderr)
}

fn build_rife_args(
    in_frames: &Path,
    out_frames: &Path,
    model_dir: &Path,
    rife_jobs: &str,
    uhd: bool,
) -> Vec<String> {
    let mut args = vec![
        "-i".to_string(),
        in_frames.to_string_lossy().into_owned(),
        "-o".to_string(),
        out_frames.to_string_lossy().into_owned(),
        "-m".to_string(),
        model_dir.to_string_lossy().into_owned(),
        "-f".to_string(),
        "%08d.jpg".to_string(),
        "-j".to_string(),
        rife_jobs.to_string(),
    ];
    if uhd {
        args.push("-u".to_string());
    }
    args
}
