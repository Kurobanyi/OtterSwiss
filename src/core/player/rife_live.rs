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
const WATCHDOG_SAMPLE_WINDOW: Duration = Duration::from_secs(1);
const WATCHDOG_SLOW_LIMIT: Duration = Duration::from_secs(5);
const WATCHDOG_MIN_PROGRESS_RATIO: f64 = 0.85;
const WATCHDOG_EOF_MARGIN_SECS: f64 = 0.5;
const WATCHDOG_BACKWARD_SEEK_SECS: f64 = -0.25;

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

/// Muestra instantánea leída de `mpv` para supervisar el filtro `@rife` sin usar `estimated-vf-fps` (`ERR-32`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WatchdogSample<'a> {
    pub paused: bool,
    pub seeking: bool,
    pub buffering: bool,
    pub eof_reached: bool,
    pub vf_prop: Option<&'a str>,
    pub time_pos: Option<f64>,
    pub duration: Option<f64>,
    pub speed: Option<f64>,
    pub frame_drop_count: Option<i64>,
}

/// Supervisa el rendimiento real y la salud del filtro `@rife` durante la reproducción en vivo (`UI-33`, `ERR-32`).
#[derive(Debug, Clone)]
pub struct RifeLiveWatchdog {
    started_at: Instant,
    slow_since: Option<Instant>,
    last_check: Option<Instant>,
    last_time_pos: Option<f64>,
    last_drops: Option<i64>,
}

impl RifeLiveWatchdog {
    pub fn new(now: Instant) -> Self {
        Self {
            started_at: now,
            slow_since: None,
            last_check: None,
            last_time_pos: None,
            last_drops: None,
        }
    }

    pub fn reset_warmup(&mut self, now: Instant) {
        self.started_at = now;
        self.slow_since = None;
        self.last_check = None;
        self.last_time_pos = None;
        self.last_drops = None;
    }

    pub fn evaluate(&mut self, now: Instant, sample: WatchdogSample<'_>) -> WatchdogVerdict {
        let near_eof = sample.eof_reached
            || sample
                .time_pos
                .zip(sample.duration)
                .is_some_and(|(pos, dur)| {
                    pos.is_finite()
                        && dur.is_finite()
                        && dur > WATCHDOG_EOF_MARGIN_SECS
                        && pos >= dur - WATCHDOG_EOF_MARGIN_SECS
                });

        if sample.paused
            || sample.seeking
            || sample.buffering
            || near_eof
            || now.duration_since(self.started_at) < WATCHDOG_WARMUP
        {
            self.slow_since = None;
            self.last_check = None;
            self.last_time_pos = None;
            self.last_drops = None;
            return WatchdogVerdict::Healthy;
        }

        if let Some(vf) = sample.vf_prop
            && !vf.to_ascii_lowercase().contains("vapoursynth")
        {
            return WatchdogVerdict::FilterFailed;
        }

        let cur_pos = sample.time_pos.filter(|v| v.is_finite());
        let Some(prev_check) = self.last_check else {
            self.last_check = Some(now);
            self.last_time_pos = cur_pos;
            self.last_drops = sample.frame_drop_count;
            return WatchdogVerdict::Healthy;
        };

        let dt = now.duration_since(prev_check);
        if dt < WATCHDOG_SAMPLE_WINDOW {
            return WatchdogVerdict::Healthy;
        }

        let speed = sample
            .speed
            .filter(|s| s.is_finite() && *s > 0.05)
            .unwrap_or(1.0);
        let expected_advance = dt.as_secs_f64() * speed;

        let mut progress_too_slow = false;
        if let (Some(prev_pos), Some(pos)) = (self.last_time_pos, cur_pos) {
            let delta_pos = pos - prev_pos;
            // Salto discontinuo (seek sin bandera `seeking` observada en este tick): reanclar sin penalizar.
            if delta_pos < WATCHDOG_BACKWARD_SEEK_SECS || delta_pos > expected_advance * 2.5 + 1.0 {
                self.slow_since = None;
                self.last_check = Some(now);
                self.last_time_pos = Some(pos);
                self.last_drops = sample.frame_drop_count;
                return WatchdogVerdict::Healthy;
            }
            progress_too_slow = delta_pos < expected_advance * WATCHDOG_MIN_PROGRESS_RATIO;
        }

        let min_drops = dt.as_secs().max(1) as i64;
        let drops_growing = self
            .last_drops
            .zip(sample.frame_drop_count)
            .is_some_and(|(prev, cur)| cur.saturating_sub(prev) >= min_drops);

        self.last_check = Some(now);
        self.last_time_pos = cur_pos;
        self.last_drops = sample.frame_drop_count;

        if progress_too_slow || drops_growing {
            let since = *self.slow_since.get_or_insert(prev_check);
            if now.duration_since(since) >= WATCHDOG_SLOW_LIMIT {
                return WatchdogVerdict::TooSlow;
            }
        } else {
            self.slow_since = None;
        }

        WatchdogVerdict::Healthy
    }
}

const AUTO_TEST_STAGE_DURATION: Duration = Duration::from_secs(9);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RifeRecommendation {
    FullRes1080p,
    Cap720p,
    OversampleOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoTestAction {
    Continue,
    SwitchTo720p,
    Finished(RifeRecommendation),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoTestStage {
    Native1080p,
    Cap720p,
}

/// Auto-prueba guiada de «RIFE en vivo»: prueba primero la salida original adaptativa y, si la GPU no
/// sostiene el ritmo según `RifeLiveWatchdog` (sin `estimated-vf-fps`), baja a 720p antes de
/// recomendar `GPU Oversample`.
#[derive(Debug, Clone)]
pub struct RifeAutoTest {
    stage: AutoTestStage,
    stage_started_at: Instant,
}

impl RifeAutoTest {
    #[must_use]
    pub fn start(now: Instant) -> Self {
        Self {
            stage: AutoTestStage::Native1080p,
            stage_started_at: now,
        }
    }

    pub fn step(&mut self, now: Instant, verdict: WatchdogVerdict) -> AutoTestAction {
        match (self.stage, verdict) {
            (
                AutoTestStage::Native1080p,
                WatchdogVerdict::TooSlow | WatchdogVerdict::FilterFailed,
            ) => {
                self.stage = AutoTestStage::Cap720p;
                self.stage_started_at = now;
                AutoTestAction::SwitchTo720p
            }
            (AutoTestStage::Native1080p, WatchdogVerdict::Healthy) => {
                if now.duration_since(self.stage_started_at) >= AUTO_TEST_STAGE_DURATION {
                    AutoTestAction::Finished(RifeRecommendation::FullRes1080p)
                } else {
                    AutoTestAction::Continue
                }
            }
            (AutoTestStage::Cap720p, WatchdogVerdict::TooSlow | WatchdogVerdict::FilterFailed) => {
                AutoTestAction::Finished(RifeRecommendation::OversampleOnly)
            }
            (AutoTestStage::Cap720p, WatchdogVerdict::Healthy) => {
                if now.duration_since(self.stage_started_at) >= AUTO_TEST_STAGE_DURATION {
                    AutoTestAction::Finished(RifeRecommendation::Cap720p)
                } else {
                    AutoTestAction::Continue
                }
            }
        }
    }
}

#[derive(Serialize)]
struct RifeLiveUserData<'a> {
    model_path: &'a str,
    misc_dll: &'a str,
    rife_dll: &'a str,
    cap_720p: bool,
    inference_height: Option<u16>,
    fsr: &'a str,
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

/// Solo reduce el trabajo de los cuadros intermedios. El modo manual mantiene su propio límite.
#[must_use]
pub fn next_inference_height(source: u32, current: Option<u16>, manual_720: bool) -> Option<u16> {
    if manual_720 {
        return None;
    }
    let limit = source.min(current.map_or(source, u32::from));
    [810u16, 768, 720]
        .into_iter()
        .find(|&h| u32::from(h) < limit)
}

/// Construye el argumento para `vf add @rife:vapoursynth=...` con escape por longitud `%len%` de `mpv`.
pub fn build_vf_add_spec(
    live: &RifeLiveEnv,
    cap_720p: bool,
    inference_height: Option<u16>,
    colormatrix: Option<&str>,
    fsr: bool,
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
        inference_height,
        fsr: if fsr { "required" } else { "off" },
        matrix: colormatrix.unwrap_or(""),
        gpu_thread: 3,
    };
    let ud_json = serde_json::to_string(&payload)
        .map_err(|e| format!("Error serializando user-data: {e}"))?;

    Ok(format!(
        "{RIFE_LIVE_VF_LABEL}:vapoursynth=file={}:buffered-frames=8:concurrent-frames=8:user-data={}",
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
    let model_dir = vs_dir.join("models").join("rife-v4.17_lite_ensembleFalse");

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
                r"C:\Program Files\OtterSwiss\vs\models\rife-v4.17_lite_ensembleFalse",
            ),
            vpy_path: PathBuf::from(r"C:\Program Files\OtterSwiss\vs\rife_live.vpy"),
        };

        let spec =
            build_vf_add_spec(&live, true, None, Some("bt.709"), false).expect("spec válida");
        assert!(spec.starts_with("@rife:vapoursynth=file=%"));
        assert!(spec.contains(r"C:\Program Files\OtterSwiss\vs\rife_live.vpy"));
        assert!(spec.contains(":buffered-frames=8:concurrent-frames=8:user-data=%"));
        assert!(spec.contains("\"cap_720p\":true"));
        assert!(spec.contains("\"matrix\":\"bt.709\""));
        assert!(spec.contains("rife-v4.17_lite_ensembleFalse"));
        assert!(spec.contains(r#""fsr":"off""#));
        let adaptive = build_vf_add_spec(&live, false, Some(810), None, true).expect("spec");
        assert!(adaptive.contains(r#""fsr":"required""#));
        assert!(adaptive.contains(r#""inference_height":810"#));
        assert!(adaptive.contains(r#""cap_720p":false"#));
    }

    #[test]
    fn reduce_solo_inferencia_sin_repetir_ni_ampliar() {
        assert_eq!(next_inference_height(1080, None, false), Some(810));
        assert_eq!(next_inference_height(1080, Some(810), false), Some(768));
        assert_eq!(next_inference_height(1080, Some(768), false), Some(720));
        assert_eq!(next_inference_height(1080, Some(720), false), None);
        assert_eq!(next_inference_height(900, None, false), Some(810));
        assert_eq!(next_inference_height(720, None, false), None);
        assert_eq!(next_inference_height(1080, None, true), None);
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

    fn sample_ok(pos: f64, drops: i64) -> WatchdogSample<'static> {
        WatchdogSample {
            vf_prop: Some("@rife:vapoursynth"),
            time_pos: Some(pos),
            duration: Some(600.0),
            speed: Some(1.0),
            frame_drop_count: Some(drops),
            ..WatchdogSample::default()
        }
    }

    #[test]
    fn watchdog_respeta_calentamiento_y_detecta_fallo_de_filtro() {
        let t0 = Instant::now();
        let mut wd = RifeLiveWatchdog::new(t0);

        // Durante el calentamiento no dispara aunque time-pos esté quieto.
        assert_eq!(
            wd.evaluate(t0 + Duration::from_secs(2), sample_ok(0.0, 0)),
            WatchdogVerdict::Healthy
        );

        // Si el filtro desaparece tras el calentamiento, falla de inmediato.
        assert_eq!(
            wd.evaluate(
                t0 + Duration::from_secs(5),
                WatchdogSample {
                    vf_prop: Some(""),
                    ..sample_ok(5.0, 0)
                }
            ),
            WatchdogVerdict::FilterFailed
        );
    }

    #[test]
    fn watchdog_dispara_si_time_pos_avanza_menos_del_85_por_ciento_con_speed() {
        let t0 = Instant::now();

        // Velocidad 1.0x: avanza 0.70 s/s (< 0.85) durante 5 s consecutivos -> TooSlow.
        let mut wd = RifeLiveWatchdog::new(t0);
        assert_eq!(
            wd.evaluate(t0 + Duration::from_secs(4), sample_ok(4.0, 0)),
            WatchdogVerdict::Healthy
        );
        for step in 1..=4 {
            assert_eq!(
                wd.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    sample_ok(4.0 + (step as f64) * 0.70, 0)
                ),
                WatchdogVerdict::Healthy
            );
        }
        assert_eq!(
            wd.evaluate(t0 + Duration::from_secs(9), sample_ok(4.0 + 5.0 * 0.70, 0)),
            WatchdogVerdict::TooSlow
        );

        // Velocidad 1.5x: objetivo 1.275 s/s (85% de 1.5). Si solo avanza 1.10 s/s durante 5 s -> TooSlow.
        let mut wd_fast = RifeLiveWatchdog::new(t0);
        let at_speed = |pos: f64| WatchdogSample {
            speed: Some(1.5),
            ..sample_ok(pos, 0)
        };
        assert_eq!(
            wd_fast.evaluate(t0 + Duration::from_secs(4), at_speed(6.0)),
            WatchdogVerdict::Healthy
        );
        for step in 1..=4 {
            assert_eq!(
                wd_fast.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    at_speed(6.0 + (step as f64) * 1.10)
                ),
                WatchdogVerdict::Healthy
            );
        }
        assert_eq!(
            wd_fast.evaluate(t0 + Duration::from_secs(9), at_speed(6.0 + 5.0 * 1.10)),
            WatchdogVerdict::TooSlow
        );

        // Avance >= 85% (0.92 s/s a 1.0x) nunca dispara aunque dure más de 5 s.
        let mut wd_healthy = RifeLiveWatchdog::new(t0);
        for step in 0..=8 {
            assert_eq!(
                wd_healthy.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    sample_ok(4.0 + (step as f64) * 0.92, 0)
                ),
                WatchdogVerdict::Healthy
            );
        }
    }

    #[test]
    fn watchdog_dispara_por_drops_sostenidos_sin_condicion_de_fps() {
        let t0 = Instant::now();
        let mut wd = RifeLiveWatchdog::new(t0);

        // Aunque time-pos avance al 100%, si frame-drop-count crece cada segundo durante 5 s -> TooSlow.
        assert_eq!(
            wd.evaluate(t0 + Duration::from_secs(4), sample_ok(4.0, 0)),
            WatchdogVerdict::Healthy
        );
        for step in 1..=4 {
            assert_eq!(
                wd.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    sample_ok(4.0 + step as f64, step as i64)
                ),
                WatchdogVerdict::Healthy
            );
        }
        assert_eq!(
            wd.evaluate(t0 + Duration::from_secs(9), sample_ok(9.0, 5)),
            WatchdogVerdict::TooSlow
        );

        // Un drop aislado que no se sostiene se recupera sin disparar.
        let mut wd_isolated = RifeLiveWatchdog::new(t0);
        assert_eq!(
            wd_isolated.evaluate(t0 + Duration::from_secs(4), sample_ok(4.0, 0)),
            WatchdogVerdict::Healthy
        );
        assert_eq!(
            wd_isolated.evaluate(t0 + Duration::from_secs(5), sample_ok(5.0, 2)),
            WatchdogVerdict::Healthy
        );
        for step in 2..=7 {
            assert_eq!(
                wd_isolated.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    sample_ok(4.0 + step as f64, 2)
                ),
                WatchdogVerdict::Healthy
            );
        }
    }

    #[test]
    fn watchdog_ignora_pausa_saltos_buffering_y_fin_de_archivo() {
        let t0 = Instant::now();

        // Pausa prolongada (time-pos quieto 10 s): nunca dispara.
        let mut wd_pause = RifeLiveWatchdog::new(t0);
        assert_eq!(
            wd_pause.evaluate(t0 + Duration::from_secs(4), sample_ok(4.0, 0)),
            WatchdogVerdict::Healthy
        );
        for step in 1..=8 {
            assert_eq!(
                wd_pause.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    WatchdogSample {
                        paused: true,
                        ..sample_ok(4.0, step as i64)
                    }
                ),
                WatchdogVerdict::Healthy
            );
        }

        // Saltos (bandera seeking y salto discontinuo en time-pos): reinician referencia y no disparan.
        let mut wd_seek = RifeLiveWatchdog::new(t0);
        assert_eq!(
            wd_seek.evaluate(t0 + Duration::from_secs(4), sample_ok(10.0, 0)),
            WatchdogVerdict::Healthy
        );
        for step in 1..=4 {
            assert_eq!(
                wd_seek.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    sample_ok(10.0 + (step as f64) * 0.5, 0)
                ),
                WatchdogVerdict::Healthy
            );
        }
        // Un seek con bandera `seeking` corta la racha lenta antes de los 5 s.
        assert_eq!(
            wd_seek.evaluate(
                t0 + Duration::from_secs(9),
                WatchdogSample {
                    seeking: true,
                    ..sample_ok(12.0, 0)
                }
            ),
            WatchdogVerdict::Healthy
        );
        // Un salto hacia atrás sin bandera también reancla sin disparar.
        assert_eq!(
            wd_seek.evaluate(t0 + Duration::from_secs(10), sample_ok(40.0, 0)),
            WatchdogVerdict::Healthy
        );
        assert_eq!(
            wd_seek.evaluate(t0 + Duration::from_secs(11), sample_ok(15.0, 0)),
            WatchdogVerdict::Healthy
        );

        // Buffering (`paused-for-cache` / `core-idle`) durante más de 5 s: no cuenta.
        let mut wd_buf = RifeLiveWatchdog::new(t0);
        for step in 0..=8 {
            assert_eq!(
                wd_buf.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    WatchdogSample {
                        buffering: true,
                        ..sample_ok(20.0, step as i64)
                    }
                ),
                WatchdogVerdict::Healthy
            );
        }

        // Fin de archivo (`eof_reached` y proximidad a `duration`): no cuenta.
        let mut wd_eof = RifeLiveWatchdog::new(t0);
        for step in 0..=8 {
            assert_eq!(
                wd_eof.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    WatchdogSample {
                        eof_reached: true,
                        ..sample_ok(600.0, step as i64)
                    }
                ),
                WatchdogVerdict::Healthy
            );
        }
        let mut wd_near_eof = RifeLiveWatchdog::new(t0);
        for step in 0..=8 {
            assert_eq!(
                wd_near_eof.evaluate(
                    t0 + Duration::from_secs(4 + step),
                    WatchdogSample {
                        time_pos: Some(599.7),
                        duration: Some(600.0),
                        ..sample_ok(599.7, step as i64)
                    }
                ),
                WatchdogVerdict::Healthy
            );
        }
    }

    #[test]
    fn detecta_entorno_portable_vs_completo() {
        let base =
            std::env::temp_dir().join(format!("otterswiss_test_vs_detect_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        assert!(detect_rife_live_in(&base).is_none());

        let vs_pkg = base.join("Lib").join("site-packages").join("vapoursynth");
        let plugins = vs_pkg.join("plugins");
        let model = base.join("models").join("rife-v4.17_lite_ensembleFalse");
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

    #[test]
    fn autotest_rife_recomienda_1080p_720p_u_oversample() {
        let t0 = Instant::now();

        // Caso 1: sostiene 1080p durante toda la ventana.
        let mut t1080 = RifeAutoTest::start(t0);
        assert_eq!(
            t1080.step(t0 + Duration::from_secs(5), WatchdogVerdict::Healthy),
            AutoTestAction::Continue
        );
        assert_eq!(
            t1080.step(t0 + Duration::from_secs(9), WatchdogVerdict::Healthy),
            AutoTestAction::Finished(RifeRecommendation::FullRes1080p)
        );

        // Caso 2: 1080p lento -> baja a 720p -> sostiene 720p.
        let mut t720 = RifeAutoTest::start(t0);
        assert_eq!(
            t720.step(t0 + Duration::from_secs(6), WatchdogVerdict::TooSlow),
            AutoTestAction::SwitchTo720p
        );
        assert_eq!(
            t720.step(t0 + Duration::from_secs(12), WatchdogVerdict::Healthy),
            AutoTestAction::Continue
        );
        assert_eq!(
            t720.step(t0 + Duration::from_secs(15), WatchdogVerdict::Healthy),
            AutoTestAction::Finished(RifeRecommendation::Cap720p)
        );

        // Caso 3: lento en 1080p y lento en 720p -> recomienda GPU Oversample.
        let mut tover = RifeAutoTest::start(t0);
        assert_eq!(
            tover.step(t0 + Duration::from_secs(6), WatchdogVerdict::TooSlow),
            AutoTestAction::SwitchTo720p
        );
        assert_eq!(
            tover.step(t0 + Duration::from_secs(12), WatchdogVerdict::TooSlow),
            AutoTestAction::Finished(RifeRecommendation::OversampleOnly)
        );
    }
}
