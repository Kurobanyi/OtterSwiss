//! Integración local de `rife-ncnn-vulkan` (interpolación neuronal 2x por GPU Vulkan, 100% offline).

use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::core::platform::process::{ChildJob, is_process_alive};
use crate::core::platform::safe_fs::available_disk_space;
use crate::core::security::http::{self, Timeouts};

const RIFE_URL: &str = "https://github.com/nihui/rife-ncnn-vulkan/releases/download/20221029/rife-ncnn-vulkan-20221029-windows.zip";
const RIFE_SHA256: &str = "d8e4d772d26cd8006ef0ad0bc82eb191b53c68677d1ae2f42506d74cbbbea606";

const FFMPEG_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-23-12-40/ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-8.1.zip";
const FFMPEG_SHA256: &str = "9669430b586a37f44e5f112645f287a01ce668e64b8c20daeb0b64fcbcad1bcb";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
const RIFE_PROCESS_FLAGS: u32 = CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS;
const RIFE_TEMP_PREFIX: &str = "otterswiss_rife_";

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

/// Ruta de salida `<nombre> (RIFE 2x).mkv` sin sobrescribir archivos previos (ERR-30).
pub fn unique_rife_output_path(source_video: &Path) -> Result<PathBuf, String> {
    let parent = source_video.parent().unwrap_or_else(|| Path::new("."));
    let stem = source_video
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");

    let base = parent.join(format!("{stem} (RIFE 2x).mkv"));
    if !base.exists() {
        return Ok(base);
    }
    for idx in 2..1000 {
        let candidate = parent.join(format!("{stem} (RIFE 2x #{idx}).mkv"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err("No se encontró un nombre disponible para el vídeo interpolado".into())
}

/// Limpia carpetas temporales `otterswiss_rife_*` dejadas por procesos que ya no existen (`ERR-31`).
pub fn cleanup_stale_rife_dirs() {
    cleanup_stale_rife_dirs_in(&std::env::temp_dir(), std::process::id(), is_process_alive);
}

/// Limpia de forma best-effort la carpeta temporal del proceso actual y un `.mkv` incompleto al cancelar o cerrar (`ERR-31`).
pub fn cleanup_incomplete_rife_artifacts(incomplete_output: Option<&Path>) {
    let work_dir = current_rife_work_dir();
    let sample_dir = current_rife_sample_dir();
    for attempt in 0..3 {
        let _ = fs::remove_dir_all(&sample_dir);
        let _ = fs::remove_dir_all(&work_dir);
        let output_gone = match incomplete_output {
            Some(path) if path.exists() => fs::remove_file(path).is_ok(),
            _ => true,
        };
        if output_gone && !work_dir.exists() && !sample_dir.exists() {
            break;
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

/// Interpola `input` al doble de FPS usando `rife-ncnn-vulkan.exe` + `ffmpeg.exe` en GPU Vulkan local.
#[allow(
    clippy::too_many_arguments,
    reason = "coordina entrada, salida, tasa, modelo, progreso, cancelación y Job Object"
)]
pub fn interpolate_video_with_rife(
    env: &RifeEnvironment,
    input: &Path,
    output: &Path,
    source_fps: f64,
    model: RifeModel,
    progress: Option<&AtomicU8>,
    cancel: &AtomicBool,
    job: Option<&ChildJob>,
) -> Result<(), String> {
    let ffmpeg = env
        .ffmpeg_exe
        .as_ref()
        .ok_or_else(|| "Falta ffmpeg.exe junto al ejecutable o en el PATH.".to_string())?;

    set_progress(progress, 2);
    let temp_root = std::env::temp_dir();
    cleanup_stale_rife_dirs_in(&temp_root, std::process::id(), is_process_alive);

    if cancel.load(Ordering::Acquire) {
        return Err("Interpolación RIFE cancelada.".into());
    }

    let owned_job = if job.is_none() {
        ChildJob::new_kill_on_close().ok()
    } else {
        None
    };
    let active_job = job.or(owned_job.as_ref());

    let src_fps = RationalFps::from_source_fps(source_fps);
    let probe = probe_video_info(ffmpeg, input);
    let input_size = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    // ERR-31: mide el tamaño real de una muestra corta de fotogramas antes de extraer todo el vídeo.
    let sample_bytes = probe_sample_frame_bytes(ffmpeg, input, cancel, active_job)?;
    let estimate = estimate_rife_space_bytes(&probe, src_fps, input_size, sample_bytes);
    let output_dir = output.parent().unwrap_or_else(|| Path::new("."));
    check_rife_disk_space(&temp_root, output_dir, estimate)?;

    let work_dir = current_rife_work_dir();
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
        src_fps,
        &probe,
        progress,
        cancel,
        active_job,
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
    reason = "pasa rutas temporales ya creadas, metadatos y Job Object para limpieza garantizada en el llamador"
)]
fn run_rife_pipeline(
    env: &RifeEnvironment,
    model_dir: &Path,
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    in_frames: &Path,
    out_frames: &Path,
    src_fps: RationalFps,
    probe: &VideoProbe,
    progress: Option<&AtomicU8>,
    cancel: &AtomicBool,
    job: Option<&ChildJob>,
) -> Result<(), String> {
    let parallelism = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4);
    let threading = compute_rife_threading(parallelism);

    set_progress(progress, 5);
    let in_pattern = in_frames.join("%08d.jpg");
    let extract_args = build_extract_args(&threading.ffmpeg_threads, input, src_fps, &in_pattern);
    let expected_in = probe
        .duration_secs
        .filter(|&d| d.is_finite() && d > 0.0)
        .map(|d| (d * src_fps.as_f64()).ceil().max(1.0) as usize);

    run_cancellable_child(
        ffmpeg,
        &extract_args,
        job,
        cancel,
        "ffmpeg (extracción)",
        || {
            if let Some(total_in) = expected_in {
                let extracted = count_jpg_frames(in_frames);
                let pct = 5 + ((extracted.saturating_mul(7)) / total_in).min(7) as u8;
                set_progress(progress, pct);
            }
        },
    )?;

    let expected_out = (count_jpg_frames(in_frames).saturating_mul(2)).max(1);
    set_progress(progress, 12);

    let uhd = probe
        .dimensions
        .is_some_and(|(w, h)| should_enable_rife_uhd(w, h));
    let rife_args = build_rife_args(in_frames, out_frames, model_dir, &threading.rife_jobs, uhd);
    run_cancellable_child(
        &env.rife_exe,
        &rife_args,
        job,
        cancel,
        "rife-ncnn-vulkan",
        || {
            let done = count_jpg_frames(out_frames);
            let pct = 12 + ((done.saturating_mul(75)) / expected_out).min(75) as u8;
            set_progress(progress, pct);
        },
    )?;

    if cancel.load(Ordering::Acquire) {
        return Err("Interpolación RIFE cancelada.".into());
    }

    set_progress(progress, 90);
    let target_fps = src_fps.doubled();
    let out_pattern = out_frames.join("%08d.jpg");
    let encoder = detect_video_encoder(ffmpeg);
    let encode_args = build_encode_args(
        &threading.ffmpeg_threads,
        target_fps,
        &out_pattern,
        input,
        output,
        &encoder,
        &probe.subtitle_codecs,
    );
    run_cancellable_child(
        ffmpeg,
        &encode_args,
        job,
        cancel,
        "ffmpeg (ensamblado)",
        || {},
    )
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RationalFps {
    num: u64,
    den: u64,
}

impl RationalFps {
    fn reduced(num: u64, den: u64) -> Self {
        let safe_den = den.max(1);
        let safe_num = num.max(1);
        let g = gcd(safe_num, safe_den);
        Self {
            num: safe_num / g,
            den: safe_den / g,
        }
    }

    /// Convierte `source_fps` a fracción racional exacta sin `clamp` que altere la duración (ERR-28).
    fn from_source_fps(fps: f64) -> Self {
        if !fps.is_finite() || fps <= 0.0 {
            return Self { num: 24, den: 1 };
        }
        let rounded = fps.round();
        if rounded >= 1.0 && (fps - rounded).abs() < 1e-3 {
            return Self {
                num: rounded as u64,
                den: 1,
            };
        }
        let ntsc_base = (fps * 1001.0 / 1000.0).round();
        if ntsc_base >= 1.0 {
            let approx = ntsc_base * 1000.0 / 1001.0;
            if ((approx - fps).abs() / fps) <= 2e-4 {
                return Self::reduced((ntsc_base as u64).saturating_mul(1000), 1001);
            }
        }
        let scaled = (fps * 1000.0).round().max(1.0) as u64;
        Self::reduced(scaled, 1000)
    }

    fn doubled(self) -> Self {
        Self::reduced(self.num.saturating_mul(2), self.den)
    }

    fn as_ffmpeg_arg(self) -> String {
        if self.den == 1 {
            self.num.to_string()
        } else {
            format!("{}/{}", self.num, self.den)
        }
    }

    fn as_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a.max(1)
}

#[derive(Debug, Default, Clone, PartialEq)]
struct VideoProbe {
    dimensions: Option<(u32, u32)>,
    duration_secs: Option<f64>,
    subtitle_codecs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RifeSpaceEstimate {
    temp_bytes: u64,
    output_bytes: u64,
}

fn current_rife_work_dir() -> PathBuf {
    std::env::temp_dir().join(format!("{RIFE_TEMP_PREFIX}{}", std::process::id()))
}

fn current_rife_sample_dir() -> PathBuf {
    std::env::temp_dir().join(format!("{RIFE_TEMP_PREFIX}{}_sample", std::process::id()))
}

fn cleanup_stale_rife_dirs_in(temp_root: &Path, current_pid: u32, is_alive: impl Fn(u32) -> bool) {
    let Ok(items) = fs::read_dir(temp_root) else {
        return;
    };
    for item in items.flatten() {
        let Ok(ft) = item.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = item.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let Some(rest) = name_str.strip_prefix(RIFE_TEMP_PREFIX) else {
            continue;
        };
        let pid_str = rest.strip_suffix("_sample").unwrap_or(rest);
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == current_pid || is_alive(pid) {
            continue;
        }
        let _ = fs::remove_dir_all(item.path());
    }
}

fn measure_sample_avg_frame_bytes(sample_dir: &Path) -> Option<u64> {
    let items = fs::read_dir(sample_dir).ok()?;
    let mut total_bytes = 0u64;
    let mut count = 0u64;
    for item in items.flatten() {
        let path = item.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg"))
            && let Ok(meta) = item.metadata()
            && meta.is_file()
        {
            total_bytes = total_bytes.saturating_add(meta.len());
            count = count.saturating_add(1);
        }
    }
    (count > 0).then(|| total_bytes / count)
}

fn probe_sample_frame_bytes(
    ffmpeg: &Path,
    input: &Path,
    cancel: &AtomicBool,
    job: Option<&ChildJob>,
) -> Result<Option<u64>, String> {
    let sample_dir = current_rife_sample_dir();
    let _ = fs::remove_dir_all(&sample_dir);
    if fs::create_dir_all(&sample_dir).is_err() {
        return Ok(None);
    }
    let pattern = sample_dir.join("%04d.jpg");
    let args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-frames:v".to_string(),
        "8".to_string(),
        "-qscale:v".to_string(),
        "2".to_string(),
        pattern.to_string_lossy().into_owned(),
    ];
    let run_res = run_cancellable_child(ffmpeg, &args, job, cancel, "ffmpeg (muestra)", || {});
    let avg = if run_res.is_ok() {
        measure_sample_avg_frame_bytes(&sample_dir)
    } else {
        None
    };
    let _ = fs::remove_dir_all(&sample_dir);
    if cancel.load(Ordering::Acquire) {
        return Err("Interpolación RIFE cancelada.".into());
    }
    Ok(avg)
}

fn estimate_rife_space_bytes(
    probe: &VideoProbe,
    src_fps: RationalFps,
    input_file_bytes: u64,
    sample_frame_bytes: Option<u64>,
) -> RifeSpaceEstimate {
    let (w, h) = probe.dimensions.unwrap_or((1920, 1080));
    let pixels = u64::from(w).saturating_mul(u64::from(h));
    // ERR-31: prioriza el promedio real de la muestra de fotogramas y usa respaldo por píxeles si falta.
    let bytes_per_frame = sample_frame_bytes
        .filter(|&b| b > 0)
        .map(|b| b.max(4_096))
        .unwrap_or_else(|| (pixels / 5).clamp(40_000, 4_000_000));
    let temp_bytes = if let Some(dur) = probe.duration_secs.filter(|&d| d.is_finite() && d > 0.0) {
        let src_frames = (dur * src_fps.as_f64()).ceil().max(1.0) as u64;
        // 1x fotogramas de entrada + 2x interpolados = 3x en %TEMP%, más 10% de holgura.
        let raw = src_frames.saturating_mul(3).saturating_mul(bytes_per_frame);
        raw.saturating_add(raw / 10).max(128 * 1024 * 1024)
    } else {
        input_file_bytes.saturating_mul(12).max(256 * 1024 * 1024)
    };
    let output_bytes = input_file_bytes.saturating_mul(2).max(128 * 1024 * 1024);
    RifeSpaceEstimate {
        temp_bytes,
        output_bytes,
    }
}

fn volume_prefix_key(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    let trimmed = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(format!("{}:", (bytes[0] as char).to_ascii_lowercase()));
    }
    match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            Some(prefix.as_os_str().to_string_lossy().to_ascii_lowercase())
        }
        _ => None,
    }
}

fn same_volume(a: &Path, b: &Path) -> bool {
    match (volume_prefix_key(a), volume_prefix_key(b)) {
        (Some(pa), Some(pb)) => pa == pb,
        (None, None) => true,
        _ => false,
    }
}

fn format_gib(bytes: u64) -> String {
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{gib:.1} GB")
}

fn verify_disk_space(
    temp_dir: &Path,
    output_dir: &Path,
    estimate: RifeSpaceEstimate,
    temp_free: Option<u64>,
    output_free: Option<u64>,
) -> Result<(), String> {
    if same_volume(temp_dir, output_dir) {
        let required = estimate.temp_bytes.saturating_add(estimate.output_bytes);
        if let Some(free) = temp_free
            && free < required
        {
            return Err(format!(
                "Espacio insuficiente en disco para RIFE: se estiman {} necesarios y solo hay {} disponibles.",
                format_gib(required),
                format_gib(free),
            ));
        }
        return Ok(());
    }
    if let Some(free) = temp_free
        && free < estimate.temp_bytes
    {
        return Err(format!(
            "Espacio insuficiente en la carpeta temporal para RIFE: se estiman {} y solo hay {} disponibles.",
            format_gib(estimate.temp_bytes),
            format_gib(free),
        ));
    }
    if let Some(free) = output_free
        && free < estimate.output_bytes
    {
        return Err(format!(
            "Espacio insuficiente en la carpeta destino para RIFE: se estiman {} y solo hay {} disponibles.",
            format_gib(estimate.output_bytes),
            format_gib(free),
        ));
    }
    Ok(())
}

fn check_rife_disk_space(
    temp_dir: &Path,
    output_dir: &Path,
    estimate: RifeSpaceEstimate,
) -> Result<(), String> {
    let temp_free = available_disk_space(temp_dir).ok();
    let output_free = if same_volume(temp_dir, output_dir) {
        temp_free
    } else {
        available_disk_space(output_dir).ok()
    };
    verify_disk_space(temp_dir, output_dir, estimate, temp_free, output_free)
}

fn run_cancellable_child(
    program: &Path,
    args: &[String],
    job: Option<&ChildJob>,
    cancel: &AtomicBool,
    stage_label: &str,
    mut on_tick: impl FnMut(),
) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) {
        return Err("Interpolación RIFE cancelada.".into());
    }
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(RIFE_PROCESS_FLAGS)
        .spawn()
        .map_err(|e| format!("Error ejecutando {stage_label}: {e}"))?;
    if let Some(j) = job {
        let _ = j.assign_child(&child);
    }

    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            if let Some(j) = job {
                j.terminate_all(1);
            }
            let _ = child.wait();
            return Err("Interpolación RIFE cancelada.".into());
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(format!(
                    "{stage_label} falló (código {}).",
                    status.code().unwrap_or(-1)
                ));
            }
            Ok(None) => {
                on_tick();
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => return Err(format!("Error esperando {stage_label}: {e}")),
        }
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

fn parse_duration_secs(stderr: &str) -> Option<f64> {
    for line in stderr.lines() {
        let Some((_, rest)) = line.split_once("Duration:") else {
            continue;
        };
        let raw = rest.split(',').next()?.trim();
        if raw.eq_ignore_ascii_case("N/A") {
            return None;
        }
        let mut parts = raw.split(':');
        let hours: f64 = parts.next()?.trim().parse().ok()?;
        let mins: f64 = parts.next()?.trim().parse().ok()?;
        let secs: f64 = parts.next()?.trim().parse().ok()?;
        let total = hours * 3600.0 + mins * 60.0 + secs;
        if total.is_finite() && total > 0.0 {
            return Some(total);
        }
    }
    None
}

fn parse_subtitle_codecs(stderr: &str) -> Vec<String> {
    let mut codecs = Vec::new();
    for line in stderr.lines() {
        if !line.contains("Stream #") {
            continue;
        }
        let Some((_, rest)) = line.split_once("Subtitle:") else {
            continue;
        };
        let codec = rest
            .trim_start()
            .split(|c: char| c.is_whitespace() || c == ',' || c == '(')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !codec.is_empty() {
            codecs.push(codec);
        }
    }
    codecs
}

fn parse_video_info(stderr: &str) -> VideoProbe {
    VideoProbe {
        dimensions: parse_video_dimensions(stderr),
        duration_secs: parse_duration_secs(stderr),
        subtitle_codecs: parse_subtitle_codecs(stderr),
    }
}

fn probe_video_info(ffmpeg: &Path, input: &Path) -> VideoProbe {
    let Ok(out) = Command::new(ffmpeg)
        .args(["-hide_banner", "-i", &input.to_string_lossy()])
        .creation_flags(RIFE_PROCESS_FLAGS)
        .output()
    else {
        return VideoProbe::default();
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    parse_video_info(&stderr)
}

fn build_extract_args(
    ffmpeg_threads: &str,
    input: &Path,
    src_fps: RationalFps,
    in_pattern: &Path,
) -> Vec<String> {
    vec![
        "-y".to_string(),
        "-hwaccel".to_string(),
        "auto".to_string(),
        "-threads".to_string(),
        ffmpeg_threads.to_string(),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-fps_mode".to_string(),
        "cfr".to_string(),
        "-r".to_string(),
        src_fps.as_ffmpeg_arg(),
        "-qscale:v".to_string(),
        "2".to_string(),
        in_pattern.to_string_lossy().into_owned(),
    ]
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

fn build_encode_args(
    ffmpeg_threads: &str,
    target_fps: RationalFps,
    out_pattern: &Path,
    input: &Path,
    output: &Path,
    encoder: &HwVideoEncoder,
    subtitle_codecs: &[String],
) -> Vec<String> {
    let mut args = vec![
        "-y".to_string(),
        "-threads".to_string(),
        ffmpeg_threads.to_string(),
        "-framerate".to_string(),
        target_fps.as_ffmpeg_arg(),
        "-i".to_string(),
        out_pattern.to_string_lossy().into_owned(),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-map".to_string(),
        "0:v:0".to_string(),
        "-map".to_string(),
        "1:a?".to_string(),
        "-map".to_string(),
        "1:s?".to_string(),
        "-map".to_string(),
        "1:t?".to_string(),
    ];
    args.extend(encoder.quality_args().iter().map(|s| (*s).to_string()));
    args.extend([
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        "-c:a".to_string(),
        "copy".to_string(),
        "-c:s".to_string(),
        "copy".to_string(),
    ]);
    for (idx, codec) in subtitle_codecs.iter().enumerate() {
        if codec.eq_ignore_ascii_case("mov_text") {
            args.push(format!("-c:s:{idx}"));
            args.push("srt".to_string());
        }
    }
    args.push(output.to_string_lossy().into_owned());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salida_rife_conserva_carpeta_y_nombre() {
        let p = unique_rife_output_path(Path::new(r"C:\Videos\anime.mp4")).expect("ruta válida");
        assert!(p.to_string_lossy().contains("(RIFE 2x).mkv"));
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

    /// Regresión (`ERR-28`): preserva fracciones exactas NTSC/arbitrarias sin redondeo ni clamp
    /// y extrae en modo CFR con la tasa de origen para evitar desfase A/V en vídeos VFR.
    #[test]
    fn fps_racional_exacto_y_extraccion_cfr() {
        let film = RationalFps::from_source_fps(24000.0 / 1001.0);
        assert_eq!(film.as_ffmpeg_arg(), "24000/1001");
        assert_eq!(film.doubled().as_ffmpeg_arg(), "48000/1001");

        let film_approx = RationalFps::from_source_fps(23.976);
        assert_eq!(film_approx.as_ffmpeg_arg(), "24000/1001");
        assert_eq!(film_approx.doubled().as_ffmpeg_arg(), "48000/1001");

        let ntsc30 = RationalFps::from_source_fps(30000.0 / 1001.0);
        assert_eq!(ntsc30.as_ffmpeg_arg(), "30000/1001");
        assert_eq!(ntsc30.doubled().as_ffmpeg_arg(), "60000/1001");

        let ntsc60 = RationalFps::from_source_fps(59.94);
        assert_eq!(ntsc60.as_ffmpeg_arg(), "60000/1001");
        assert_eq!(ntsc60.doubled().as_ffmpeg_arg(), "120000/1001");

        // Sin clamp que acorte/alargue vídeos fuera de 12..=120 fps.
        let low = RationalFps::from_source_fps(10.0);
        assert_eq!(low.as_ffmpeg_arg(), "10");
        assert_eq!(low.doubled().as_ffmpeg_arg(), "20");

        let high = RationalFps::from_source_fps(144.0);
        assert_eq!(high.as_ffmpeg_arg(), "144");
        assert_eq!(high.doubled().as_ffmpeg_arg(), "288");

        let half = RationalFps::from_source_fps(23.5);
        assert_eq!(half.as_ffmpeg_arg(), "47/2");
        assert_eq!(half.doubled().as_ffmpeg_arg(), "47");

        let extract = build_extract_args("4", Path::new("in.mp4"), film, Path::new("%08d.jpg"));
        let pos_mode = extract
            .iter()
            .position(|a| a == "-fps_mode")
            .expect("-fps_mode presente");
        assert_eq!(extract[pos_mode + 1], "cfr");
        let pos_r = extract.iter().position(|a| a == "-r").expect("-r presente");
        assert_eq!(extract[pos_r + 1], "24000/1001");
    }

    /// Regresión (`ERR-30`): salida MKV con copia de audio, subtítulos y adjuntos, convirtiendo `mov_text` a `srt`.
    #[test]
    fn ensamblado_mkv_copia_subtitulos_adjuntos_y_convierte_mov_text() {
        let stderr = "\
  Duration: 00:24:10.50, start: 0.000000, bitrate: 3500 kb/s
  Stream #0:0(jpn): Video: h264, yuv420p, 1920x1080, 23.98 fps
  Stream #0:1(jpn): Audio: aac, 48000 Hz, stereo
  Stream #0:2(spa): Subtitle: ass (default)
  Stream #0:3(eng): Subtitle: mov_text (tx3g / 0x67337874)
  Stream #0:4: Attachment: ttf";
        let probe = parse_video_info(stderr);
        assert_eq!(probe.dimensions, Some((1920, 1080)));
        assert!((probe.duration_secs.expect("duración") - 1450.5).abs() < 0.01);
        assert_eq!(probe.subtitle_codecs, vec!["ass", "mov_text"]);

        let target_fps = RationalFps::from_source_fps(24000.0 / 1001.0).doubled();
        let args = build_encode_args(
            "4",
            target_fps,
            Path::new("out/%08d.jpg"),
            Path::new("anime.mp4"),
            Path::new("anime (RIFE 2x).mkv"),
            &HwVideoEncoder::Libx264,
            &probe.subtitle_codecs,
        );
        assert!(args.windows(2).any(|w| w == ["-framerate", "48000/1001"]));
        assert!(args.windows(2).any(|w| w == ["-map", "0:v:0"]));
        assert!(args.windows(2).any(|w| w == ["-map", "1:a?"]));
        assert!(args.windows(2).any(|w| w == ["-map", "1:s?"]));
        assert!(args.windows(2).any(|w| w == ["-map", "1:t?"]));
        assert!(args.windows(2).any(|w| w == ["-c:a", "copy"]));
        assert!(args.windows(2).any(|w| w == ["-c:s", "copy"]));
        assert!(args.windows(2).any(|w| w == ["-c:s:1", "srt"]));
        assert!(!args.iter().any(|a| a == "-c:s:0"));
        assert_eq!(args.last().map(String::as_str), Some("anime (RIFE 2x).mkv"));
    }

    /// Regresión (`ERR-29`, `ERR-31`): limpia carpetas `otterswiss_rife_*` (incluidas `_sample`) de procesos
    /// muertos y estima espacio usando el tamaño real medido de una muestra de fotogramas.
    #[test]
    fn limpia_temporales_huerfanos_y_valida_espacio_disco() {
        let base = std::env::temp_dir().join(format!(
            "otterswiss_test_rife_cleanup_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let dead_dir = base.join("otterswiss_rife_99991");
        let dead_sample = base.join("otterswiss_rife_99991_sample");
        let alive_dir = base.join("otterswiss_rife_99992");
        let self_dir = base.join("otterswiss_rife_99993");
        let other_dir = base.join("otra_carpeta");
        fs::create_dir_all(&dead_dir).expect("crear dead_dir");
        fs::create_dir_all(&dead_sample).expect("crear dead_sample");
        fs::create_dir_all(&alive_dir).expect("crear alive_dir");
        fs::create_dir_all(&self_dir).expect("crear self_dir");
        fs::create_dir_all(&other_dir).expect("crear other_dir");

        cleanup_stale_rife_dirs_in(&base, 99993, |pid| pid == 99992);

        assert!(!dead_dir.exists());
        assert!(!dead_sample.exists());
        assert!(alive_dir.exists());
        assert!(self_dir.exists());
        assert!(other_dir.exists());

        // Mide promedio real de fotogramas de muestra.
        let sample_dir = base.join("muestra_jpg");
        fs::create_dir_all(&sample_dir).expect("crear sample_dir");
        fs::write(sample_dir.join("0001.jpg"), vec![0u8; 100_000]).expect("jpg 1");
        fs::write(sample_dir.join("0002.jpg"), vec![0u8; 200_000]).expect("jpg 2");
        let avg = measure_sample_avg_frame_bytes(&sample_dir).expect("promedio muestra");
        assert_eq!(avg, 150_000);
        let _ = fs::remove_dir_all(&base);

        let probe = VideoProbe {
            dimensions: Some((1920, 1080)),
            duration_secs: Some(60.0),
            subtitle_codecs: Vec::new(),
        };
        let est_small = estimate_rife_space_bytes(
            &probe,
            RationalFps { num: 24, den: 1 },
            50_000_000,
            Some(avg),
        );
        let est_large = estimate_rife_space_bytes(
            &probe,
            RationalFps { num: 24, den: 1 },
            50_000_000,
            Some(600_000),
        );
        assert!(est_large.temp_bytes > est_small.temp_bytes * 3);
        let est =
            estimate_rife_space_bytes(&probe, RationalFps { num: 24, den: 1 }, 50_000_000, None);
        assert!(est.temp_bytes > 1_000_000_000);
        assert!(
            verify_disk_space(
                Path::new(r"C:\Temp"),
                Path::new(r"C:\Videos"),
                est,
                Some(500_000_000),
                Some(500_000_000),
            )
            .is_err()
        );
        assert!(
            verify_disk_space(
                Path::new(r"C:\Temp"),
                Path::new(r"D:\Videos"),
                est,
                Some(est.temp_bytes + 1),
                Some(est.output_bytes + 1),
            )
            .is_ok()
        );
    }
}
