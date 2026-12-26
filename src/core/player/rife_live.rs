//! RIFE en vivo dentro de `mpv` mediante VapourSynth portable (`<exe>\vs\`), sin escribir fotogramas ni vídeos en disco.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::core::platform::handles::SafeLibrary;
use crate::core::platform::safe_fs::{canonical_dos_path, path_is_strictly_under};

pub const RIFE_LIVE_VF_LABEL: &str = "@rife";

const RIFE_LIVE_VPY_BODY: &str = include_str!("rife_live.vpy");
const WATCHDOG_WARMUP: Duration = Duration::from_secs(4);
const WATCHDOG_SLOW_LIMIT: Duration = Duration::from_secs(5);
const WATCHDOG_FPS_RATIO: f64 = 0.88;
const WATCHDOG_DROP_FPS_RATIO: f64 = 0.95;
const WATCHDOG_DROP_BURST: i64 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RifeLiveEnv {
    pub vs_dir: PathBuf,
    pub vsscript_dll: PathBuf,
    pub misc_dll: PathBuf,
    pub rife_dll: PathBuf,
    pub model_dir: PathBuf,
    pub vpy_path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogVerdict {
    Healthy,
    FilterFailed,
    TooSlow,
}

/// Supervisa el rendimiento y la salud del filtro `@rife` durante la reproducción en vivo (`UI-33`).
#[derive(Debug, Clone)]
pub struct RifeLiveWatchdog {
    started_at: Instant,
    target_fps: f64,
    slow_since: Option<Instant>,
    last_drops: Option<i64>,
    last_drop_check: Instant,
}

impl RifeLiveWatchdog {
    pub fn new(source_fps: f64, now: Instant) -> Self {
        let base_fps = if source_fps.is_finite() && source_fps > 1.0 {
            source_fps
        } else {
            24.0
        };
        Self {
            started_at: now,
            target_fps: base_fps * 2.0,
            slow_since: None,
            last_drops: None,
            last_drop_check: now,
        }
    }

    pub fn reset_warmup(&mut self, now: Instant) {
        self.started_at = now;
        self.slow_since = None;
        self.last_drops = None;
        self.last_drop_check = now;
    }

    pub fn evaluate(
        &mut self,
        now: Instant,
        paused: bool,
        vf_prop: Option<&str>,
        estimated_vf_fps: Option<f64>,
        frame_drop_count: Option<i64>,
    ) -> WatchdogVerdict {
        if paused || now.duration_since(self.started_at) < WATCHDOG_WARMUP {
            self.slow_since = None;
            if let Some(drops) = frame_drop_count {
                self.last_drops = Some(drops);
                self.last_drop_check = now;
            }
            return WatchdogVerdict::Healthy;
        }

        if let Some(vf) = vf_prop
            && !vf.to_ascii_lowercase().contains("vapoursynth")
        {
            return WatchdogVerdict::FilterFailed;
        }

        let fps_too_low = estimated_vf_fps.is_some_and(|fps| {
            fps.is_finite() && fps > 0.1 && fps < self.target_fps * WATCHDOG_FPS_RATIO
        });

        let mut drop_burst = false;
        if let Some(drops) = frame_drop_count
            && now.duration_since(self.last_drop_check) >= Duration::from_millis(800)
        {
            if let Some(prev) = self.last_drops
                && drops.saturating_sub(prev) >= WATCHDOG_DROP_BURST
                && estimated_vf_fps.is_none_or(|fps| {
                    !fps.is_finite() || fps < self.target_fps * WATCHDOG_DROP_FPS_RATIO
                })
            {
                drop_burst = true;
            }
            self.last_drops = Some(drops);
            self.last_drop_check = now;
        }

        if fps_too_low || drop_burst {
            let since = *self.slow_since.get_or_insert(now);
            if now.duration_since(since) >= WATCHDOG_SLOW_LIMIT {
                return WatchdogVerdict::TooSlow;
            }
        } else {
            self.slow_since = None;
        }

        WatchdogVerdict::Healthy
    }
}

#[derive(Serialize)]
struct RifeLiveUserData<'a> {
    model_path: &'a str,
    misc_dll: &'a str,
    rife_dll: &'a str,
    cap_720p: bool,
    matrix: &'a str,
    gpu_thread: u8,
}

/// Localiza el entorno portable de VapourSynth + RIFE exclusivamente bajo `<exe>\vs\`.
#[must_use]
pub fn detect_rife_live_environment() -> Option<RifeLiveEnv> {
    let exe = std::env::current_exe().ok()?;
    let app_dir = exe.parent()?;
    detect_rife_live_in(&app_dir.join("vs"))
}

/// Módulos cargados de Python + VapourSynth desde `<exe>\vs\`.
/// El orden de campos asegura liberar primero `vsscript.dll`, luego `python3.dll` y al final `python312.dll`.
pub struct LoadedVsRuntime {
    _vsscript: SafeLibrary,
    _python3: SafeLibrary,
    _python312: SafeLibrary,
}

/// Carga `python312.dll`, `python3.dll` y `vsscript.dll` exclusivamente desde `<exe>\vs\` mediante
/// `LoadLibraryExW` con ruta completa. No depende de `std::env::set_var` para que `mpv` encuentre el
/// módulo: al quedar cargado en el proceso, `LoadLibrary("VSScript.dll")` de `mpv` reutiliza esta
/// instancia verificada y sus dependencias de Python ya residentes en memoria.
pub fn load_verified_vsscript(live: &RifeLiveEnv) -> Result<LoadedVsRuntime, String> {
    let vs_canon = canonical_dos_path(&live.vs_dir)
        .map_err(|e| format!("No se pudo verificar la carpeta vs\\: {e}"))?;

    let load_under_vs = |path: &Path, label: &str| -> Result<SafeLibrary, String> {
        let dll_canon =
            canonical_dos_path(path).map_err(|e| format!("No se pudo verificar {label}: {e}"))?;
        if !path_is_strictly_under(&dll_canon, &vs_canon) {
            return Err(format!("{label} queda fuera de la carpeta portable vs\\"));
        }
        SafeLibrary::load_from_verified_path(&dll_canon)
            .map_err(|e| format!("Error cargando {label} desde vs\\: {e}"))
    };

    let python312 = load_under_vs(&live.vs_dir.join("python312.dll"), "python312.dll")?;
    let python3 = load_under_vs(&live.vs_dir.join("python3.dll"), "python3.dll")?;
    let vsscript = load_under_vs(&live.vsscript_dll, "vsscript.dll")?;

    Ok(LoadedVsRuntime {
        _vsscript: vsscript,
        _python3: python3,
        _python312: python312,
    })
}

/// Construye el argumento para `vf add @rife:vapoursynth=...` con escape por longitud `%len%` de `mpv`.
pub fn build_vf_add_spec(
    live: &RifeLiveEnv,
    cap_720p: bool,
    colormatrix: Option<&str>,
) -> Result<String, String> {
    let model_str = live.model_dir.to_string_lossy();
    let misc_str = live.misc_dll.to_string_lossy();
    let rife_str = live.rife_dll.to_string_lossy();
    let vpy_str = live.vpy_path.to_string_lossy();

    let payload = RifeLiveUserData {
        model_path: model_str.as_ref(),
        misc_dll: misc_str.as_ref(),
        rife_dll: rife_str.as_ref(),
        cap_720p,
        matrix: colormatrix.unwrap_or(""),
        gpu_thread: 2,
    };
    let ud_json = serde_json::to_string(&payload)
        .map_err(|e| format!("Error serializando user-data: {e}"))?;

    Ok(format!(
        "{RIFE_LIVE_VF_LABEL}:vapoursynth=file={}:buffered-frames=4:concurrent-frames=4:user-data={}",
        mpv_len_quote(vpy_str.as_ref()),
        mpv_len_quote(&ud_json),
    ))
}

/// Determina si el vídeo actual es HDR (`PQ`, `HLG`, `Dolby Vision` o `sig-peak > 1.05`).
#[must_use]
pub fn is_hdr_video(
    gamma: Option<&str>,
    primaries: Option<&str>,
    colormatrix: Option<&str>,
    sig_peak: Option<f64>,
) -> bool {
    if sig_peak.is_some_and(|p| p.is_finite() && p > 1.05) {
        return true;
    }
    if let Some(g) = gamma {
        let lower = g.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "pq" | "hlg" | "st2084" | "arib-std-b67") {
            return true;
        }
    }
    if let Some(cm) = colormatrix
        && cm.trim().eq_ignore_ascii_case("dolbyvision")
    {
        return true;
    }
    if let Some(pr) = primaries
        && pr.trim().eq_ignore_ascii_case("bt.2020")
    {
        let explicit_sdr = gamma.is_some_and(|g| {
            matches!(
                g.trim().to_ascii_lowercase().as_str(),
                "bt.1886" | "srgb" | "gamma2.2" | "gamma2.4" | "gamma2.6"
            )
        });
        if !explicit_sdr {
            return true;
        }
    }
    false
}

fn detect_rife_live_in(vs_dir: &Path) -> Option<RifeLiveEnv> {
    if !vs_dir.join("python3.dll").is_file() || !vs_dir.join("python312.dll").is_file() {
        return None;
    }
    let vs_pkg = vs_dir.join("Lib").join("site-packages").join("vapoursynth");
    let vsscript_dll = vs_pkg.join("vsscript.dll");
    let plugins_dir = vs_pkg.join("plugins");
    let misc_dll = plugins_dir.join("MiscFilters.dll");
    let rife_dll = plugins_dir.join("librife_windows_x86-64.dll");
    let model_dir = vs_dir.join("models").join("rife-v4.6_ensembleFalse");

    if !vsscript_dll.is_file()
        || !misc_dll.is_file()
        || !rife_dll.is_file()
        || !model_dir.join("flownet.param").is_file()
        || !model_dir.join("flownet.bin").is_file()
    {
        return None;
    }

    let bundled_vpy = vs_dir.join("rife_live.vpy");
    let vpy_path = if bundled_vpy.is_file() {
        bundled_vpy
    } else {
        ensure_fallback_vpy()?
    };

    Some(RifeLiveEnv {
        vs_dir: vs_dir.to_path_buf(),
        vsscript_dll,
        misc_dll,
        rife_dll,
        model_dir,
        vpy_path,
    })
}

fn ensure_fallback_vpy() -> Option<PathBuf> {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("OtterSwiss")
        .join("vs");
    fs::create_dir_all(&dir).ok()?;
    let target = dir.join("rife_live.vpy");
    let unchanged = fs::read_to_string(&target).is_ok_and(|cur| cur == RIFE_LIVE_VPY_BODY);
    if !unchanged {
        fs::write(&target, RIFE_LIVE_VPY_BODY).ok()?;
    }
    Some(target)
}

fn mpv_len_quote(val: &str) -> String {
    format!("%{}%{val}", val.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construye_spec_vf_con_escape_por_longitud_y_user_data() {
        let live = RifeLiveEnv {
            vs_dir: PathBuf::from(r"C:\Program Files\OtterSwiss\vs"),
            vsscript_dll: PathBuf::from(
                r"C:\Program Files\OtterSwiss\vs\Lib\site-packages\vapoursynth\vsscript.dll",
            ),
            misc_dll: PathBuf::from(
                r"C:\Program Files\OtterSwiss\vs\Lib\site-packages\vapoursynth\plugins\MiscFilters.dll",
            ),
            rife_dll: PathBuf::from(
                r"C:\Program Files\OtterSwiss\vs\Lib\site-packages\vapoursynth\plugins\librife_windows_x86-64.dll",
            ),
            model_dir: PathBuf::from(
                r"C:\Program Files\OtterSwiss\vs\models\rife-v4.6_ensembleFalse",
            ),
            vpy_path: PathBuf::from(r"C:\Program Files\OtterSwiss\vs\rife_live.vpy"),
        };

        let spec = build_vf_add_spec(&live, true, Some("bt.709")).expect("spec válida");
        assert!(spec.starts_with("@rife:vapoursynth=file=%"));
        assert!(spec.contains(r"C:\Program Files\OtterSwiss\vs\rife_live.vpy"));
        assert!(spec.contains(":buffered-frames=4:concurrent-frames=4:user-data=%"));
        assert!(spec.contains("\"cap_720p\":true"));
        assert!(spec.contains("\"matrix\":\"bt.709\""));
        assert!(spec.contains("rife-v4.6_ensembleFalse"));
    }

    #[test]
    fn detecta_hdr_y_permite_sdr() {
        assert!(!is_hdr_video(
            Some("bt.1886"),
            Some("bt.709"),
            Some("bt.709"),
            Some(1.0)
        ));
        assert!(!is_hdr_video(None, None, Some("bt.601"), None));
        assert!(is_hdr_video(
            Some("pq"),
            Some("bt.2020"),
            Some("bt.2020-ncl"),
            Some(4.9)
        ));
        assert!(is_hdr_video(
            Some("hlg"),
            Some("bt.2020"),
            Some("bt.2020-ncl"),
            Some(1.0)
        ));
        assert!(is_hdr_video(
            Some("bt.1886"),
            Some("bt.709"),
            Some("bt.709"),
            Some(2.5)
        ));
        assert!(is_hdr_video(None, None, Some("dolbyvision"), None));
    }

    #[test]
    fn watchdog_respeta_calentamiento_y_dispara_por_lentitud_o_fallo() {
        let t0 = Instant::now();
        let mut wd = RifeLiveWatchdog::new(24.0, t0);

        // Durante el calentamiento no dispara aunque el FPS aún sea bajo.
        assert_eq!(
            wd.evaluate(
                t0 + Duration::from_secs(2),
                false,
                Some("@rife:vapoursynth"),
                Some(12.0),
                Some(0)
            ),
            WatchdogVerdict::Healthy
        );

        // Si el filtro desaparece tras el calentamiento, falla de inmediato.
        assert_eq!(
            wd.evaluate(
                t0 + Duration::from_secs(5),
                false,
                Some(""),
                Some(48.0),
                Some(0)
            ),
            WatchdogVerdict::FilterFailed
        );

        // Ritmo insuficiente sostenido durante 5 s dispara TooSlow.
        let mut wd2 = RifeLiveWatchdog::new(24.0, t0);
        assert_eq!(
            wd2.evaluate(
                t0 + Duration::from_secs(5),
                false,
                Some("@rife:vapoursynth"),
                Some(32.0),
                Some(0)
            ),
            WatchdogVerdict::Healthy
        );
        assert_eq!(
            wd2.evaluate(
                t0 + Duration::from_secs(9),
                false,
                Some("@rife:vapoursynth"),
                Some(31.0),
                Some(2)
            ),
            WatchdogVerdict::Healthy
        );
        assert_eq!(
            wd2.evaluate(
                t0 + Duration::from_secs(10),
                false,
                Some("@rife:vapoursynth"),
                Some(30.0),
                Some(4)
            ),
            WatchdogVerdict::TooSlow
        );

        // En pausa no cuenta como lento.
        let mut wd3 = RifeLiveWatchdog::new(24.0, t0);
        assert_eq!(
            wd3.evaluate(
                t0 + Duration::from_secs(5),
                true,
                Some("@rife:vapoursynth"),
                Some(0.0),
                Some(0)
            ),
            WatchdogVerdict::Healthy
        );
    }

    #[test]
    fn detecta_entorno_portable_vs_completo() {
        let base =
            std::env::temp_dir().join(format!("otterswiss_test_vs_detect_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        assert!(detect_rife_live_in(&base).is_none());

        let vs_pkg = base.join("Lib").join("site-packages").join("vapoursynth");
        let plugins = vs_pkg.join("plugins");
        let model = base.join("models").join("rife-v4.6_ensembleFalse");
        fs::create_dir_all(&plugins).expect("plugins");
        fs::create_dir_all(&model).expect("model");
        fs::write(base.join("python3.dll"), b"stub").expect("py3");
        fs::write(base.join("python312.dll"), b"stub").expect("py312");
        fs::write(vs_pkg.join("vsscript.dll"), b"stub").expect("vsscript");
        fs::write(plugins.join("MiscFilters.dll"), b"stub").expect("misc");
        fs::write(plugins.join("librife_windows_x86-64.dll"), b"stub").expect("rife");
        fs::write(model.join("flownet.param"), b"stub").expect("param");
        fs::write(model.join("flownet.bin"), b"stub").expect("bin");
        fs::write(base.join("rife_live.vpy"), b"stub").expect("vpy");

        let found = detect_rife_live_in(&base).expect("entorno detectado");
        assert_eq!(found.vpy_path, base.join("rife_live.vpy"));
        let _ = fs::remove_dir_all(&base);
    }
}
