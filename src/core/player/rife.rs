//! Integración local de `rife-ncnn-vulkan` (interpolación neuronal 2x por GPU Vulkan, 100% offline).

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RifeEnvironment {
    pub rife_exe: PathBuf,
    pub model_dir: PathBuf,
    pub ffmpeg_exe: Option<PathBuf>,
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
    cancel: &AtomicBool,
) -> Result<(), String> {
    let ffmpeg = env
        .ffmpeg_exe
        .as_ref()
        .ok_or_else(|| "Falta ffmpeg.exe junto al ejecutable o en el PATH.".to_string())?;

    let work_dir = std::env::temp_dir().join(format!("otterswiss_rife_{}", std::process::id()));
    let in_frames = work_dir.join("in");
    let out_frames = work_dir.join("out");
    let _ = fs::remove_dir_all(&work_dir);
    fs::create_dir_all(&in_frames)
        .map_err(|e| format!("No se pudo crear carpeta temporal: {e}"))?;
    fs::create_dir_all(&out_frames)
        .map_err(|e| format!("No se pudo crear carpeta de salida temporal: {e}"))?;

    let res = run_rife_pipeline(
        env,
        ffmpeg,
        input,
        output,
        &in_frames,
        &out_frames,
        source_fps,
        cancel,
    );
    let _ = fs::remove_dir_all(&work_dir);
    if res.is_err() {
        let _ = fs::remove_file(output);
    }
    res
}

#[allow(
    clippy::too_many_arguments,
    reason = "pasa rutas temporales ya creadas para limpieza garantizada en el llamador"
)]
fn run_rife_pipeline(
    env: &RifeEnvironment,
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    in_frames: &Path,
    out_frames: &Path,
    source_fps: f64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let parallelism = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4);
    let threading = compute_rife_threading(parallelism);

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

    let rife = Command::new(&env.rife_exe)
        .args([
            "-i",
            &in_frames.to_string_lossy(),
            "-o",
            &out_frames.to_string_lossy(),
            "-m",
            &env.model_dir.to_string_lossy(),
            "-f",
            "%08d.jpg",
            "-j",
            &threading.rife_jobs,
        ])
        .creation_flags(RIFE_PROCESS_FLAGS)
        .output()
        .map_err(|e| format!("Error ejecutando rife-ncnn-vulkan: {e}"))?;
    if !rife.status.success() {
        let err = String::from_utf8_lossy(&rife.stderr);
        return Err(format!("rife-ncnn-vulkan falló: {}", err.trim()));
    }
    if cancel.load(Ordering::Acquire) {
        return Err("Interpolación RIFE cancelada.".into());
    }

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
}
