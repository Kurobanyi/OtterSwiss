//! Ventana satélite frameless de Dioxus 0.7 para el reproductor OtterSwiss (con `mpv` incrustado por GPU).

use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use dioxus::desktop::tao::event::{Event, WindowEvent};
use dioxus::desktop::tao::platform::windows::WindowExtWindows;
use dioxus::desktop::{use_window, use_wry_event_handler};
use dioxus::prelude::*;

use crate::core::cli::{DURATION_MS_ARG, EQ_PANEL, EXTRACT_PANEL, PIPE_ARG, VIDEO_ARG};
use crate::core::platform::process::ChildJob;
use crate::core::player::extractor::{extract_audio_range, unique_flac_path};
use crate::core::player::host::{VideoChildWindow, cursor_inside_window};
use crate::core::player::ipc::{
    PipeCommand, PipeServer, PlayerPrefs, load_eq_profile, load_player_prefs, save_player_prefs,
};
use crate::core::player::mpv_ffi::{MpvEvent, MpvHandle, MpvLibrary};
use crate::core::player::rife::{
    RifeModel, cleanup_incomplete_rife_artifacts, cleanup_stale_rife_dirs, detect_rife_environment,
    install_rife_runtime, interpolate_video_with_rife, unique_rife_output_path,
};
use crate::core::player::rife_live::{
    AutoTestAction, LoadedVsRuntime, RIFE_LIVE_VF_LABEL, RifeAutoTest, RifeLiveWatchdog,
    RifeRecommendation, WatchdogSample, WatchdogVerdict, build_vf_add_spec,
    detect_rife_live_environment, is_hdr_video, load_verified_vsscript, next_inference_height,
};
use crate::core::player::session::{
    MediaTrack, is_supported_subtitle_path, lookup_saved_position, parse_mpv_tracks,
    save_video_position,
};
use crate::core::player::shaders::{ShaderPreset, resolve_shader_paths};
use crate::ui::components::{ConfirmDialog, StatusBanner, Tone};
use crate::ui::document::sync_document_attrs;
use crate::ui::i18n::{Lang, strings};
use crate::ui::theme::Theme;

const TOP_BAR_CSS: f64 = 48.0;
const DOCK_BAR_CSS: f64 = 94.0;
const EQ_FREQS: [u32; 10] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

#[derive(Debug, Clone)]
pub struct PlayerLaunchContext {
    pub video_path: PathBuf,
}

const MPV_VIDEO_SYNC_OFF: &str = "audio";
const MPV_VIDEO_SYNC_GPU_TSCALE: &str = "display-vdrop";
const MPV_DEFAULT_INTERPOLATION: &str = "yes";
const MPV_DEFAULT_TSCALE: &str = "oversample";
const MPV_HWDEC_DEFAULT: &str = "auto-safe";
const MPV_HWDEC_RIFE_LIVE: &str = "auto-copy-safe";
const MPV_AUTOSYNC: &str = "30";
const MPV_INTERPOLATION_THRESHOLD: &str = "0.01";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothMode {
    Off,
    GpuOversample,
    GpuMitchell,
    RifeLive,
    RifeNcnn,
}

impl SmoothMode {
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::GpuOversample,
        Self::GpuMitchell,
        Self::RifeLive,
        Self::RifeNcnn,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::GpuOversample => "gpu_oversample",
            Self::GpuMitchell => "gpu_mitchell",
            Self::RifeLive => "rife_live",
            Self::RifeNcnn => "rife_ncnn",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "off" => Self::Off,
            "gpu_oversample" => Self::GpuOversample,
            "gpu_mitchell" | "gpu_fluid" => Self::GpuMitchell,
            "rife_live" => Self::RifeLive,
            "rife_ncnn" => Self::RifeNcnn,
            _ => Self::GpuOversample,
        }
    }

    /// Ciclo de la tecla `I` (`UI-32`): `Off → Oversample → Mitchell → Off`. RIFE solo se elige en el selector.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::GpuOversample,
            Self::GpuOversample => Self::GpuMitchell,
            Self::GpuMitchell | Self::RifeLive | Self::RifeNcnn => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Smooth: Off",
            Self::GpuOversample => "GPU Oversample",
            Self::GpuMitchell => "GPU Mitchell",
            Self::RifeLive => "RIFE en vivo",
            Self::RifeNcnn => "RIFE NCNN (AI 2x)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpscaleMode {
    Off,
    Balanced,
    Fidelity,
    Sharp,
}

impl UpscaleMode {
    pub const ALL: [Self; 4] = [Self::Off, Self::Balanced, Self::Fidelity, Self::Sharp];

    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Balanced => "balanced",
            Self::Fidelity => "fidelity",
            Self::Sharp => "sharp",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "off" => Self::Off,
            "fidelity" => Self::Fidelity,
            "sharp" => Self::Sharp,
            _ => Self::Balanced,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Balanced,
            Self::Balanced => Self::Fidelity,
            Self::Fidelity => Self::Sharp,
            Self::Sharp => Self::Off,
        }
    }

    pub fn filter_name(self) -> &'static str {
        match self {
            Self::Off => "bilinear",
            Self::Balanced => "ewa_lanczossharp",
            Self::Fidelity => "spline36",
            Self::Sharp => "catmull_rom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Scale: Off",
            Self::Balanced => "Scale: Lanczos",
            Self::Fidelity => "Scale: Spline36",
            Self::Sharp => "Scale: Catmull",
        }
    }
}

#[derive(Debug, Clone)]
struct PlayerSnapshot {
    paused: bool,
    position_secs: f64,
    duration_secs: f64,
    volume: f64,
    muted: bool,
    smooth: SmoothMode,
    rife_live_720p: bool,
    rife_fsr_requested: bool,
    auto_test_active: bool,
    upscale: UpscaleMode,
    shader: ShaderPreset,
    audio_tracks: Vec<MediaTrack>,
    sub_tracks: Vec<MediaTrack>,
    current_aid: String,
    current_sid: String,
    resume_offer_secs: Option<f64>,
    toast: String,
    is_fullscreen: bool,
    wake_seq: u64,
    rife_prompt_seq: u64,
    rife_active: bool,
    rife_progress: u8,
    should_close: bool,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            paused: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 100.0,
            muted: false,
            smooth: SmoothMode::GpuOversample,
            rife_live_720p: false,
            rife_fsr_requested: false,
            auto_test_active: false,
            upscale: UpscaleMode::Balanced,
            shader: ShaderPreset::None,
            audio_tracks: Vec::new(),
            sub_tracks: Vec::new(),
            current_aid: "auto".to_string(),
            current_sid: "no".to_string(),
            resume_offer_secs: None,
            toast: String::new(),
            is_fullscreen: false,
            wake_seq: 0,
            rife_prompt_seq: 0,
            rife_active: false,
            rife_progress: 0,
            should_close: false,
        }
    }
}

enum PlayerAction {
    TogglePause,
    SeekAbsolute(f64),
    SeekRelative(f64),
    SetVolume(f64),
    ToggleMute,
    SetSmooth(SmoothMode),
    ToggleRifeLive720p,
    ToggleRifeFsr,
    StartRifeAutoTest,
    ConfirmRifeNcnn(RifeModel),
    CancelRife,
    CycleSmooth,
    SetUpscale(UpscaleMode),
    CycleUpscale,
    SetShader(ShaderPreset),
    CycleShader,
    SetAudioTrack(String),
    SetSubTrack(String),
    LoadExternalSub(PathBuf),
    ResumeSavedPos,
    DismissResumeOffer,
    OpenEq,
    OpenExtract,
    ToggleFullscreen,
    HandleEscape,
    Shutdown,
}

struct PlayerEngineHandle {
    video_stage: VideoChildWindow,
    action_tx: Sender<PlayerAction>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for PlayerEngineHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.action_tx.send(PlayerAction::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

struct EngineRuntime {
    mpv: MpvHandle,
    video_path: PathBuf,
    snap: Arc<Mutex<PlayerSnapshot>>,
    action_rx: Receiver<PlayerAction>,
    pipe_server: PipeServer,
    pipe_rx: Receiver<PipeCommand>,
    extract_cancel: Arc<AtomicBool>,
    extract_busy: Arc<AtomicBool>,
    extract_done_tx: Sender<Result<PathBuf, String>>,
    extract_done_rx: Receiver<Result<PathBuf, String>>,
    rife_cancel: Arc<AtomicBool>,
    rife_busy: Arc<AtomicBool>,
    rife_progress: Arc<AtomicU8>,
    rife_job: Arc<Mutex<Option<Arc<ChildJob>>>>,
    rife_output_path: Arc<Mutex<Option<PathBuf>>>,
    rife_done_tx: Sender<Result<PathBuf, String>>,
    rife_done_rx: Receiver<Result<PathBuf, String>>,
    vsscript_lib: Option<LoadedVsRuntime>,
    inference_height: Option<u16>,
    rife_fsr: bool,
    rife_live_watchdog: Option<RifeLiveWatchdog>,
    rife_auto_test: Option<RifeAutoTest>,
    eq_child: Option<Child>,
    extract_child: Option<Child>,
    is_en: bool,
    state: PlayerSnapshot,
    prefs_dirty: bool,
    last_prefs_save: Instant,
}

impl Drop for EngineRuntime {
    fn drop(&mut self) {
        save_player_prefs(&PlayerPrefs {
            volume: self.state.volume,
            muted: self.state.muted,
        });
        save_video_position(
            &self.video_path,
            self.state.position_secs,
            self.state.duration_secs,
        );
        let _ = self.mpv.command(&["vf", "remove", RIFE_LIVE_VF_LABEL]);
        self.extract_cancel.store(true, Ordering::Release);
        self.rife_cancel.store(true, Ordering::Release);
        // ERR-29, ERR-31: termina procesos RIFE/FFmpeg y borra el MKV incompleto y temporales al cerrar.
        if let Ok(mut slot) = self.rife_job.lock()
            && let Some(job) = slot.take()
        {
            job.terminate_all(1);
        }
        let incomplete = self
            .rife_output_path
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        if incomplete.is_some() || self.rife_busy.load(Ordering::Acquire) {
            cleanup_incomplete_rife_artifacts(incomplete.as_deref());
        }
        kill_child(&mut self.eq_child);
        kill_child(&mut self.extract_child);
    }
}

impl EngineRuntime {
    fn start(
        wid: isize,
        video_path: PathBuf,
        snap: Arc<Mutex<PlayerSnapshot>>,
        action_rx: Receiver<PlayerAction>,
        is_en: bool,
    ) -> Result<Self, String> {
        // ERR-31: limpia carpetas temporales `otterswiss_rife_*` de procesos muertos al abrir el reproductor.
        cleanup_stale_rife_dirs();

        let lib = MpvLibrary::load_from_app_dir()?;
        let prefs = load_player_prefs();
        let saved_resume = lookup_saved_position(&video_path);
        let wid_str = (wid as u32).to_string();
        let vol_str = format!("{:.0}", prefs.volume);
        let mute_str = if prefs.muted { "yes" } else { "no" };
        let parallelism = std::thread::available_parallelism()
            .map(std::num::NonZeroUsize::get)
            .unwrap_or(8);
        // Decodificación por hardware (hwdec) para mantener el CPU bajo, con tope de hilos si cae a software.
        let lavc_threads = (parallelism / 2).clamp(2, 6).to_string();

        // UI-28, UI-29, UI-31: GPU Oversample por defecto con display-vdrop (nunca display-resample).
        let mpv = lib.create_with_options(&[
            ("wid", &wid_str),
            ("ytdl", "no"),
            ("load-scripts", "no"),
            ("osc", "no"),
            ("osd-level", "1"),
            ("input-default-bindings", "yes"),
            ("input-vo-keyboard", "yes"),
            ("vo", "gpu-next,gpu"),
            ("gpu-api", "d3d11"),
            ("hwdec", MPV_HWDEC_DEFAULT),
            ("vd-lavc-threads", &lavc_threads),
            ("demuxer-max-bytes", "64MiB"),
            ("demuxer-max-back-bytes", "32MiB"),
            ("framedrop", "vo"),
            ("autosync", MPV_AUTOSYNC),
            ("video-sync", MPV_VIDEO_SYNC_GPU_TSCALE),
            ("interpolation", MPV_DEFAULT_INTERPOLATION),
            ("interpolation-threshold", MPV_INTERPOLATION_THRESHOLD),
            ("interpolation-preserve", "no"),
            ("tscale", MPV_DEFAULT_TSCALE),
            ("tscale-blur", "0.0"),
            ("tscale-clamp", "0.0"),
            ("scale", UpscaleMode::Balanced.filter_name()),
            ("cscale", UpscaleMode::Balanced.filter_name()),
            ("volume", &vol_str),
            ("mute", mute_str),
        ])?;

        register_keybindings(&mpv)?;

        let path_str = video_path.to_string_lossy().into_owned();
        mpv.command(&["loadfile", &path_str])?;

        let saved_eq = load_eq_profile();
        apply_eq_filter(&mpv, &saved_eq);

        let (pipe_tx, pipe_rx) = mpsc::channel();
        let pipe_server = PipeServer::start(pipe_tx)?;
        let (extract_done_tx, extract_done_rx) = mpsc::channel();
        let (rife_done_tx, rife_done_rx) = mpsc::channel();

        let state = PlayerSnapshot {
            volume: prefs.volume,
            muted: prefs.muted,
            smooth: SmoothMode::GpuOversample,
            shader: ShaderPreset::None,
            resume_offer_secs: saved_resume,
            ..PlayerSnapshot::default()
        };

        Ok(Self {
            mpv,
            video_path,
            snap,
            action_rx,
            pipe_server,
            pipe_rx,
            extract_cancel: Arc::new(AtomicBool::new(false)),
            extract_busy: Arc::new(AtomicBool::new(false)),
            extract_done_tx,
            extract_done_rx,
            rife_cancel: Arc::new(AtomicBool::new(false)),
            rife_busy: Arc::new(AtomicBool::new(false)),
            rife_progress: Arc::new(AtomicU8::new(0)),
            rife_job: Arc::new(Mutex::new(None)),
            rife_output_path: Arc::new(Mutex::new(None)),
            rife_done_tx,
            rife_done_rx,
            vsscript_lib: None,
            inference_height: None,
            rife_fsr: false,
            rife_live_watchdog: None,
            rife_auto_test: None,
            eq_child: None,
            extract_child: None,
            is_en,
            state,
            prefs_dirty: false,
            last_prefs_save: Instant::now(),
        })
    }

    fn run_loop(&mut self, stop_flag: &AtomicBool) {
        while !stop_flag.load(Ordering::Acquire) {
            if self.drain_actions() {
                break;
            }
            self.drain_pipe_commands();
            self.drain_extract_results();
            self.drain_rife_results();
            self.flush_prefs_if_due();

            match self.mpv.wait_event(0.06) {
                MpvEvent::Shutdown | MpvEvent::Idle => {
                    self.state.should_close = true;
                    self.publish_snapshot();
                    break;
                }
                MpvEvent::ClientMessage(args) => self.handle_client_message(&args),
                MpvEvent::FileLoaded => {
                    if let Some(wd) = self.rife_live_watchdog.as_mut() {
                        wd.reset_warmup(Instant::now());
                    }
                    self.refresh_tracks();
                    self.refresh_mpv_metrics();
                }
                _ => self.refresh_mpv_metrics(),
            }
        }
    }

    fn drain_actions(&mut self) -> bool {
        while let Ok(act) = self.action_rx.try_recv() {
            match act {
                PlayerAction::TogglePause => {
                    let _ = self.mpv.command(&["cycle", "pause"]);
                    save_video_position(
                        &self.video_path,
                        self.state.position_secs,
                        self.state.duration_secs,
                    );
                }
                PlayerAction::SeekAbsolute(secs) => {
                    let s = format!("{secs:.2}");
                    let _ = self.mpv.command(&["seek", &s, "absolute"]);
                    self.state.resume_offer_secs = None;
                    if let Some(wd) = self.rife_live_watchdog.as_mut() {
                        wd.reset_warmup(Instant::now());
                    }
                }
                PlayerAction::SeekRelative(delta) => {
                    let s = format!("{delta:.1}");
                    let _ = self.mpv.command(&["seek", &s, "relative"]);
                    if let Some(wd) = self.rife_live_watchdog.as_mut() {
                        wd.reset_warmup(Instant::now());
                    }
                }
                PlayerAction::SetVolume(vol) => self.apply_volume(vol),
                PlayerAction::ToggleMute => self.toggle_mute(),
                PlayerAction::SetSmooth(mode) => {
                    self.rife_auto_test = None;
                    self.state.auto_test_active = false;
                    self.request_smooth(mode);
                }
                PlayerAction::ToggleRifeLive720p => {
                    self.rife_auto_test = None;
                    self.state.auto_test_active = false;
                    self.state.rife_live_720p = !self.state.rife_live_720p;
                    if self.state.smooth == SmoothMode::RifeLive {
                        self.activate_rife_live();
                    } else {
                        self.publish_snapshot();
                    }
                }
                PlayerAction::ToggleRifeFsr => {
                    self.rife_auto_test = None;
                    self.state.auto_test_active = false;
                    self.state.rife_fsr_requested = !self.state.rife_fsr_requested;
                    if self.state.smooth == SmoothMode::RifeLive {
                        self.activate_rife_live();
                    } else {
                        self.publish_snapshot();
                    }
                }
                PlayerAction::StartRifeAutoTest => self.start_rife_auto_test(),
                PlayerAction::ConfirmRifeNcnn(model) => self.activate_rife_ncnn(model),
                PlayerAction::CancelRife => {
                    self.rife_cancel.store(true, Ordering::Release);
                    if let Ok(slot) = self.rife_job.lock()
                        && let Some(job) = slot.as_ref()
                    {
                        job.terminate_all(1);
                    }
                    let incomplete = self
                        .rife_output_path
                        .lock()
                        .ok()
                        .and_then(|mut slot| slot.take());
                    cleanup_incomplete_rife_artifacts(incomplete.as_deref());
                }
                PlayerAction::CycleSmooth => {
                    self.rife_auto_test = None;
                    self.state.auto_test_active = false;
                    self.request_smooth(self.state.smooth.next());
                }
                PlayerAction::SetUpscale(mode) => self.set_upscale(mode),
                PlayerAction::CycleUpscale => self.set_upscale(self.state.upscale.next()),
                PlayerAction::SetShader(preset) => self.set_shader(preset),
                PlayerAction::CycleShader => self.set_shader(self.state.shader.next()),
                PlayerAction::SetAudioTrack(aid) => {
                    let _ = self.mpv.set_property_string("aid", &aid);
                    self.state.current_aid = aid;
                    self.refresh_tracks();
                    self.publish_snapshot();
                }
                PlayerAction::SetSubTrack(sid) => {
                    let _ = self.mpv.set_property_string("sid", &sid);
                    self.state.current_sid = sid;
                    self.refresh_tracks();
                    self.publish_snapshot();
                }
                PlayerAction::LoadExternalSub(path) => self.load_external_subtitle(&path),
                PlayerAction::ResumeSavedPos => {
                    if let Some(sec) = self.state.resume_offer_secs.take() {
                        let s = format!("{sec:.2}");
                        let _ = self.mpv.command(&["seek", &s, "absolute"]);
                        if let Some(wd) = self.rife_live_watchdog.as_mut() {
                            wd.reset_warmup(Instant::now());
                        }
                        self.publish_snapshot();
                    }
                }
                PlayerAction::DismissResumeOffer => {
                    self.state.resume_offer_secs = None;
                    self.publish_snapshot();
                }
                PlayerAction::OpenEq => self.open_eq_panel(),
                PlayerAction::OpenExtract => self.open_extract_panel(),
                PlayerAction::ToggleFullscreen => self.toggle_fullscreen(),
                PlayerAction::HandleEscape => {
                    if self.handle_escape_action() {
                        return true;
                    }
                }
                PlayerAction::Shutdown => return true,
            }
        }
        false
    }

    fn drain_pipe_commands(&mut self) {
        let mut latest_eq: Option<[f32; 10]> = None;
        let mut extract_req: Option<(f64, f64)> = None;

        while let Ok(cmd) = self.pipe_rx.try_recv() {
            match cmd {
                PipeCommand::Eq { g } => latest_eq = Some(g),
                PipeCommand::Extract { start, end } => extract_req = Some((start, end)),
            }
        }

        if let Some(gains) = latest_eq {
            apply_eq_filter(&self.mpv, &gains);
            self.show_toast(strings(self.is_en).multimedia.eq_updated);
        }
        if let Some((start, end)) = extract_req {
            self.start_audio_extraction(start, end);
        }
    }

    fn drain_extract_results(&mut self) {
        let txt = strings(self.is_en).multimedia;
        while let Ok(res) = self.extract_done_rx.try_recv() {
            match res {
                Ok(out) => {
                    let name = out
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.show_toast(&format!("{} {name}", txt.extracted_prefix));
                }
                Err(e) => self.show_toast(&format!("{} {e}", txt.extract_err_prefix)),
            }
        }
    }

    fn drain_rife_results(&mut self) {
        let txt = strings(self.is_en).multimedia;
        while let Ok(res) = self.rife_done_rx.try_recv() {
            match res {
                Ok(out) => {
                    self.deactivate_rife_live();
                    let path_str = out.to_string_lossy().into_owned();
                    let _ = self.mpv.command(&["loadfile", &path_str]);
                    // ERR-31: reproduce el resultado de RIFE offline con Oversample, no con interpolación apagada.
                    self.apply_gpu_tscale("oversample", "0.0", "0.0");
                    self.video_path = out;
                    self.state.smooth = SmoothMode::RifeNcnn;
                    self.show_toast(txt.rife_done);
                }
                Err(e) => self.show_toast(&format!("{} {e}", txt.rife_err_prefix)),
            }
        }
    }

    fn request_smooth(&mut self, mode: SmoothMode) {
        if mode == SmoothMode::RifeNcnn {
            self.state.rife_prompt_seq = self.state.rife_prompt_seq.wrapping_add(1);
            self.publish_snapshot();
            return;
        }
        self.set_smooth(mode);
    }

    fn activate_rife_ncnn(&mut self, model: RifeModel) {
        let txt = strings(self.is_en).multimedia;
        let Some(rife_env) = detect_rife_environment() else {
            self.show_toast(txt.rife_warn_missing);
            self.set_smooth(SmoothMode::GpuOversample);
            return;
        };
        if self.rife_busy.swap(true, Ordering::AcqRel) {
            self.show_toast(txt.rife_processing);
            return;
        }
        self.rife_cancel.store(false, Ordering::Release);
        self.rife_progress.store(0, Ordering::Release);
        let job = ChildJob::new_kill_on_close().ok().map(Arc::new);
        if let Ok(mut slot) = self.rife_job.lock() {
            *slot = job.clone();
        }
        let job_slot = Arc::clone(&self.rife_job);
        let out_slot = Arc::clone(&self.rife_output_path);
        let input = self.video_path.clone();
        let fps = self
            .mpv
            .get_property_string("container-fps")
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|&v| v.is_finite() && v > 0.0)
            .unwrap_or(24.0);
        let cancel = Arc::clone(&self.rife_cancel);
        let busy = Arc::clone(&self.rife_busy);
        let progress = Arc::clone(&self.rife_progress);
        let done_tx = self.rife_done_tx.clone();
        self.show_toast(txt.rife_processing);

        std::thread::spawn(move || {
            let result = unique_rife_output_path(&input).and_then(|out| {
                if let Ok(mut slot) = out_slot.lock() {
                    *slot = Some(out.clone());
                }
                let status = interpolate_video_with_rife(
                    &rife_env,
                    &input,
                    &out,
                    fps,
                    model,
                    Some(&progress),
                    &cancel,
                    job.as_deref(),
                );
                if let Ok(mut slot) = out_slot.lock() {
                    *slot = None;
                }
                match status {
                    Ok(()) => Ok(out),
                    Err(err) => {
                        cleanup_incomplete_rife_artifacts(Some(&out));
                        Err(err)
                    }
                }
            });
            if let Ok(mut slot) = job_slot.lock() {
                *slot = None;
            }
            busy.store(false, Ordering::Release);
            let _ = done_tx.send(result);
        });
    }

    fn handle_client_message(&mut self, args: &[String]) {
        let Some(action) = args.first().map(String::as_str) else {
            return;
        };
        match action {
            "toggle-pause" => {
                let _ = self.mpv.command(&["cycle", "pause"]);
            }
            "seek-back" => {
                let _ = self.mpv.command(&["seek", "-5", "relative"]);
                if let Some(wd) = self.rife_live_watchdog.as_mut() {
                    wd.reset_warmup(Instant::now());
                }
            }
            "seek-fwd" => {
                let _ = self.mpv.command(&["seek", "5", "relative"]);
                if let Some(wd) = self.rife_live_watchdog.as_mut() {
                    wd.reset_warmup(Instant::now());
                }
            }
            // UI-32: pasa siempre por request_smooth (y SmoothMode::next nunca entra en RIFE).
            "toggle-smooth" => self.request_smooth(self.state.smooth.next()),
            "cycle-upscale" => self.set_upscale(self.state.upscale.next()),
            "cycle-shader" => self.set_shader(self.state.shader.next()),
            "open-eq" => self.open_eq_panel(),
            "extract-audio" => self.open_extract_panel(),
            "toggle-fullscreen" => self.toggle_fullscreen(),
            "wake-controls" => {
                self.state.wake_seq = self.state.wake_seq.wrapping_add(1);
                self.publish_snapshot();
            }
            "escape-key" => {
                let _ = self.handle_escape_action();
            }
            _ => {}
        }
    }

    fn toggle_fullscreen(&mut self) {
        self.state.is_fullscreen = !self.state.is_fullscreen;
        if self.state.is_fullscreen {
            self.state.wake_seq = self.state.wake_seq.wrapping_add(1);
        }
        self.publish_snapshot();
    }

    fn handle_escape_action(&mut self) -> bool {
        if self.state.is_fullscreen {
            self.state.is_fullscreen = false;
            self.publish_snapshot();
            false
        } else {
            self.state.should_close = true;
            self.publish_snapshot();
            let _ = self.mpv.command(&["quit"]);
            true
        }
    }

    fn apply_volume(&mut self, vol: f64) {
        let clamped = vol.clamp(0.0, 130.0);
        let v = format!("{clamped:.0}");
        let _ = self.mpv.set_property_string("volume", &v);
        self.state.volume = clamped;
        self.prefs_dirty = true;
        self.last_prefs_save = Instant::now();
        self.publish_snapshot();
    }

    fn toggle_mute(&mut self) {
        let _ = self.mpv.command(&["cycle", "mute"]);
        self.state.muted = !self.state.muted;
        save_player_prefs(&PlayerPrefs {
            volume: self.state.volume,
            muted: self.state.muted,
        });
        self.prefs_dirty = false;
        self.publish_snapshot();
    }

    fn flush_prefs_if_due(&mut self) {
        if self.prefs_dirty && self.last_prefs_save.elapsed() >= Duration::from_millis(450) {
            save_player_prefs(&PlayerPrefs {
                volume: self.state.volume,
                muted: self.state.muted,
            });
            self.prefs_dirty = false;
        }
    }

    fn refresh_mpv_metrics(&mut self) {
        if let Some(pos) = self
            .mpv
            .get_property_string("time-pos")
            .and_then(|v| v.parse::<f64>().ok())
        {
            self.state.position_secs = pos.max(0.0);
        }
        if let Some(dur) = self
            .mpv
            .get_property_string("duration")
            .and_then(|v| v.parse::<f64>().ok())
        {
            self.state.duration_secs = dur.max(0.0);
        }
        if let Some(paused) = self.mpv.get_property_string("pause") {
            self.state.paused = paused == "yes";
        }
        if let Some(vol) = self
            .mpv
            .get_property_string("volume")
            .and_then(|v| v.parse::<f64>().ok())
        {
            let clamped = vol.clamp(0.0, 130.0);
            if (clamped - self.state.volume).abs() >= 0.5 {
                self.state.volume = clamped;
                self.prefs_dirty = true;
                self.last_prefs_save = Instant::now();
            }
        }
        if let Some(muted) = self.mpv.get_property_string("mute") {
            self.state.muted = muted == "yes";
        }
        self.state.rife_active = self.rife_busy.load(Ordering::Acquire);
        self.state.rife_progress = self.rife_progress.load(Ordering::Relaxed);
        self.poll_rife_live_watchdog();
        self.publish_snapshot();
    }

    fn publish_snapshot(&self) {
        if let Ok(mut guard) = self.snap.lock() {
            *guard = self.state.clone();
        }
    }

    fn show_toast(&mut self, msg: &str) {
        self.state.toast = msg.to_string();
        let _ = self.mpv.command(&["show-text", msg, "2400"]);
        self.publish_snapshot();
    }

    fn set_smooth(&mut self, mode: SmoothMode) {
        if mode == SmoothMode::RifeLive {
            self.activate_rife_live();
            return;
        }
        self.deactivate_rife_live();
        self.state.smooth = mode;
        match mode {
            SmoothMode::Off => {
                let _ = self.mpv.set_property_string("interpolation", "no");
                let _ = self
                    .mpv
                    .set_property_string("video-sync", MPV_VIDEO_SYNC_OFF);
            }
            SmoothMode::GpuOversample | SmoothMode::RifeNcnn | SmoothMode::RifeLive => {
                self.apply_gpu_tscale("oversample", "0.0", "0.0");
            }
            SmoothMode::GpuMitchell => {
                self.apply_gpu_tscale("mitchell", "0.0", "0.0");
            }
        }

        let hz = self
            .mpv
            .get_property_string("display-fps")
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|&v| v > 1.0)
            .map(|v| format!(" ({v:.0} Hz)"))
            .unwrap_or_default();
        self.show_toast(&format!("{}{hz}", mode.label()));
    }

    fn deactivate_rife_live(&mut self) {
        self.rife_fsr = false;
        let was_active =
            self.rife_live_watchdog.take().is_some() || self.state.smooth == SmoothMode::RifeLive;
        if was_active {
            let _ = self.mpv.command(&["vf", "remove", RIFE_LIVE_VF_LABEL]);
            let _ = self.mpv.set_property_string("hwdec", MPV_HWDEC_DEFAULT);
        }
    }

    fn current_video_is_hdr(&self) -> bool {
        let gamma = self.mpv.get_property_string("video-params/gamma");
        let primaries = self.mpv.get_property_string("video-params/primaries");
        let colormatrix = self.mpv.get_property_string("video-params/colormatrix");
        let sig_peak = self
            .mpv
            .get_property_string("video-params/sig-peak")
            .and_then(|v| v.parse::<f64>().ok());
        is_hdr_video(
            gamma.as_deref(),
            primaries.as_deref(),
            colormatrix.as_deref(),
            sig_peak,
        )
    }

    fn fallback_rife_live_to_oversample(&mut self, msg: &str) {
        self.deactivate_rife_live();
        self.apply_gpu_tscale("oversample", "0.0", "0.0");
        self.state.smooth = SmoothMode::GpuOversample;
        self.show_toast(msg);
    }

    fn activate_rife_live(&mut self) {
        // La salida conserva los originales. Solo el paso neuronal usa el tope.
        let height = next_inference_height(
            self.mpv
                .get_property_string("video-params/h")
                .and_then(|h| h.parse().ok())
                .unwrap_or(1080),
            None,
            self.state.rife_live_720p,
        );
        self.activate_rife_profile(height, height.is_some() && self.state.rife_fsr_requested);
    }

    fn activate_rife_profile(&mut self, height: Option<u16>, fsr: bool) {
        let txt = strings(self.is_en).multimedia;
        if self.current_video_is_hdr() {
            self.fallback_rife_live_to_oversample(txt.rife_live_hdr_blocked);
            return;
        }
        let Some(live) = detect_rife_live_environment() else {
            self.fallback_rife_live_to_oversample(txt.rife_live_missing);
            return;
        };
        let fsr_available = live.vs_dir.join("otter-rife-vulkan.dll").is_file();
        let missing_fsr = fsr && !fsr_available;
        if missing_fsr {
            self.state.rife_fsr_requested = false;
        }
        let fsr = fsr && fsr_available;
        if self.vsscript_lib.is_none() {
            match load_verified_vsscript(&live) {
                Ok(lib) => self.vsscript_lib = Some(lib),
                Err(e) => {
                    self.fallback_rife_live_to_oversample(&format!("{} {e}", txt.rife_live_failed));
                    return;
                }
            }
        }
        let colormatrix = self.mpv.get_property_string("video-params/colormatrix");
        let spec = match build_vf_add_spec(
            &live,
            self.state.rife_live_720p,
            height,
            colormatrix.as_deref(),
            fsr,
        ) {
            Ok(s) => s,
            Err(e) => {
                self.fallback_rife_live_to_oversample(&format!("{} {e}", txt.rife_live_failed));
                return;
            }
        };

        let _ = self.mpv.command(&["vf", "remove", RIFE_LIVE_VF_LABEL]);
        let _ = self.mpv.set_property_string("hwdec", MPV_HWDEC_RIFE_LIVE);
        // RIFE ya entrega la cadencia final. Evitar una segunda interpolación
        // y usar el reloj de audio durante la reproducción neuronal.
        let _ = self.mpv.set_property_string("interpolation", "no");
        let _ = self
            .mpv
            .set_property_string("video-sync", MPV_VIDEO_SYNC_OFF);

        if let Err(e) = self.mpv.command(&["vf", "add", &spec]) {
            if fsr {
                self.state.rife_fsr_requested = false;
                self.activate_rife_profile(height, false);
                return;
            }
            self.fallback_rife_live_to_oversample(&format!("{} {e}", txt.rife_live_failed));
            return;
        }

        self.inference_height = height;
        self.rife_fsr = fsr;
        self.rife_live_watchdog = Some(RifeLiveWatchdog::new(Instant::now()));
        self.state.smooth = SmoothMode::RifeLive;
        if missing_fsr {
            self.show_toast(txt.rife_fsr_fallback);
        } else {
            self.show_rife_profile();
        }
    }

    fn show_rife_profile(&mut self) {
        let txt = strings(self.is_en).multimedia;
        let label = if let Some(h) = self.inference_height {
            let output = self
                .mpv
                .get_property_string("video-params/h")
                .map(|v| format!(" → {v}p"))
                .unwrap_or_default();
            let scaler = if self.rife_fsr { " · FSR Vulkan" } else { "" };
            format!("{} · {h}p{output}{scaler}", txt.rife_live_active)
        } else if self.state.rife_live_720p {
            format!("{} (720p)", txt.rife_live_active)
        } else {
            txt.rife_live_active.to_string()
        };
        self.show_toast(&label);
    }

    fn refresh_tracks(&mut self) {
        if let Some(json) = self.mpv.get_property_string("track-list") {
            let catalog = parse_mpv_tracks(&json);
            self.state.audio_tracks = catalog.audio;
            self.state.sub_tracks = catalog.subs;
            self.state.current_aid = catalog.current_aid;
            self.state.current_sid = catalog.current_sid;
        }
    }

    fn load_external_subtitle(&mut self, path: &std::path::Path) {
        let txt = strings(self.is_en).multimedia;
        if !path.is_file() || !is_supported_subtitle_path(path) {
            self.show_toast(txt.sub_invalid_toast);
            return;
        }
        let path_str = path.to_string_lossy().into_owned();
        if self.mpv.command(&["sub-add", &path_str, "select"]).is_ok() {
            self.refresh_tracks();
            self.show_toast(txt.sub_loaded_toast);
        } else {
            self.show_toast(txt.sub_invalid_toast);
        }
    }

    fn start_rife_auto_test(&mut self) {
        let txt = strings(self.is_en).multimedia;
        if self.current_video_is_hdr() {
            self.rife_auto_test = None;
            self.state.auto_test_active = false;
            self.fallback_rife_live_to_oversample(txt.rife_live_hdr_blocked);
            return;
        }
        self.state.rife_live_720p = false;
        self.activate_rife_live();
        if self.state.smooth == SmoothMode::RifeLive {
            self.rife_auto_test = Some(RifeAutoTest::start(Instant::now()));
            self.state.auto_test_active = true;
            self.show_toast(txt.rife_autotest_1080p);
        } else {
            self.rife_auto_test = None;
            self.state.auto_test_active = false;
        }
    }

    fn poll_rife_live_watchdog(&mut self) {
        if self.state.smooth != SmoothMode::RifeLive {
            return;
        }
        let txt = strings(self.is_en).multimedia;
        if self.current_video_is_hdr() {
            self.rife_auto_test = None;
            self.state.auto_test_active = false;
            self.fallback_rife_live_to_oversample(txt.rife_live_hdr_blocked);
            return;
        }
        let vf_prop = self.mpv.get_property_string("vf");
        let time_pos = self
            .mpv
            .get_property_string("time-pos")
            .and_then(|v| v.parse::<f64>().ok());
        let duration = self
            .mpv
            .get_property_string("duration")
            .and_then(|v| v.parse::<f64>().ok());
        let speed = self
            .mpv
            .get_property_string("speed")
            .and_then(|v| v.parse::<f64>().ok());
        let drops = self
            .mpv
            .get_property_string("frame-drop-count")
            .and_then(|v| v.parse::<i64>().ok());
        let seeking = self.mpv.get_property_string("seeking").as_deref() == Some("yes");
        let buffering = self.mpv.get_property_string("paused-for-cache").as_deref() == Some("yes")
            || self.mpv.get_property_string("core-idle").as_deref() == Some("yes");
        let eof_reached = self.mpv.get_property_string("eof-reached").as_deref() == Some("yes");

        let now = Instant::now();
        let verdict = self
            .rife_live_watchdog
            .as_mut()
            .map_or(WatchdogVerdict::Healthy, |wd| {
                wd.evaluate(
                    now,
                    WatchdogSample {
                        paused: self.state.paused,
                        seeking,
                        buffering,
                        eof_reached,
                        vf_prop: vf_prop.as_deref(),
                        time_pos,
                        duration,
                        speed,
                        frame_drop_count: drops,
                    },
                )
            });

        // Priorizar el ritmo y la resolución neuronal frente al reescalado FSR.
        if self.rife_fsr && verdict != WatchdogVerdict::Healthy {
            self.state.rife_fsr_requested = false;
            self.activate_rife_profile(self.inference_height, false);
            if self.rife_auto_test.is_some() {
                if self.state.smooth == SmoothMode::RifeLive {
                    self.rife_auto_test = Some(RifeAutoTest::start(Instant::now()));
                } else {
                    self.rife_auto_test = None;
                    self.state.auto_test_active = false;
                }
            }
            return;
        }
        // Cada perfil tiene su propio calentamiento y ventana de prueba.
        if verdict == WatchdogVerdict::TooSlow {
            let source = self
                .mpv
                .get_property_string("video-params/h")
                .and_then(|v| v.parse().ok())
                .unwrap_or_default();
            if let Some(h) =
                next_inference_height(source, self.inference_height, self.state.rife_live_720p)
            {
                self.activate_rife_profile(Some(h), false);
                if self.rife_auto_test.is_some() {
                    if self.state.smooth == SmoothMode::RifeLive {
                        self.rife_auto_test = Some(RifeAutoTest::start(Instant::now()));
                    } else {
                        self.rife_auto_test = None;
                        self.state.auto_test_active = false;
                    }
                }
                return;
            }
        }

        if let Some(auto) = self.rife_auto_test.as_mut() {
            if self.state.paused || seeking || buffering || eof_reached {
                return;
            }
            match auto.step(now, verdict) {
                AutoTestAction::Continue => return,
                AutoTestAction::SwitchTo720p => {
                    self.state.rife_live_720p = true;
                    self.activate_rife_live();
                    if self.state.smooth == SmoothMode::RifeLive {
                        self.show_toast(txt.rife_autotest_720p);
                    } else {
                        self.rife_auto_test = None;
                        self.state.auto_test_active = false;
                        self.show_toast(txt.rife_autotest_rec_oversample);
                    }
                    return;
                }
                AutoTestAction::Finished(rec) => {
                    self.rife_auto_test = None;
                    self.state.auto_test_active = false;
                    match rec {
                        RifeRecommendation::FullRes1080p => {
                            if self.inference_height.is_some() {
                                self.show_rife_profile();
                            } else {
                                self.show_toast(txt.rife_autotest_rec_1080p);
                            }
                        }
                        RifeRecommendation::Cap720p => {
                            self.show_toast(txt.rife_autotest_rec_720p);
                        }
                        RifeRecommendation::OversampleOnly => {
                            self.fallback_rife_live_to_oversample(txt.rife_autotest_rec_oversample);
                        }
                    }
                    return;
                }
            }
        }

        match verdict {
            WatchdogVerdict::Healthy => {}
            WatchdogVerdict::FilterFailed => {
                self.fallback_rife_live_to_oversample(txt.rife_live_failed);
            }
            WatchdogVerdict::TooSlow => {
                self.fallback_rife_live_to_oversample(txt.rife_live_slow_fallback);
            }
        }
    }

    fn apply_gpu_tscale(&self, tscale: &str, blur: &str, clamp: &str) {
        let _ = self
            .mpv
            .set_property_string("video-sync", MPV_VIDEO_SYNC_GPU_TSCALE);
        let _ = self.mpv.set_property_string("interpolation", "yes");
        let _ = self
            .mpv
            .set_property_string("interpolation-threshold", MPV_INTERPOLATION_THRESHOLD);
        let _ = self.mpv.set_property_string("interpolation-preserve", "no");
        let _ = self.mpv.set_property_string("tscale", tscale);
        let _ = self.mpv.set_property_string("tscale-blur", blur);
        let _ = self.mpv.set_property_string("tscale-clamp", clamp);
    }

    fn set_upscale(&mut self, mode: UpscaleMode) {
        self.state.upscale = mode;
        let filter = mode.filter_name();
        let _ = self.mpv.set_property_string("scale", filter);
        let _ = self.mpv.set_property_string("cscale", filter);
        self.show_toast(mode.label());
    }

    fn set_shader(&mut self, preset: ShaderPreset) {
        self.state.shader = preset;
        apply_shader_preset(&self.mpv, preset);
        self.show_toast(preset.label());
        self.publish_snapshot();
    }

    fn open_eq_panel(&mut self) {
        if is_child_alive(&mut self.eq_child) {
            return;
        }
        if let Ok(exe) = sibling_main_exe()
            && let Ok(proc) = Command::new(exe)
                .args([EQ_PANEL, PIPE_ARG, self.pipe_server.pipe_name()])
                .spawn()
        {
            self.eq_child = Some(proc);
        }
    }

    fn open_extract_panel(&mut self) {
        if is_child_alive(&mut self.extract_child) {
            return;
        }
        let dur_ms = (self.state.duration_secs.max(1.0) * 1000.0) as u64;
        if let Ok(exe) = sibling_main_exe() {
            let video_str = self.video_path.to_string_lossy().into_owned();
            let dur_str = dur_ms.to_string();
            if let Ok(proc) = Command::new(exe)
                .args([
                    EXTRACT_PANEL,
                    PIPE_ARG,
                    self.pipe_server.pipe_name(),
                    VIDEO_ARG,
                    &video_str,
                    DURATION_MS_ARG,
                    &dur_str,
                ])
                .spawn()
            {
                self.extract_child = Some(proc);
            }
        }
    }

    fn start_audio_extraction(&mut self, start: f64, end: f64) {
        let txt = strings(self.is_en).multimedia;
        if self.extract_busy.swap(true, Ordering::AcqRel) {
            self.show_toast(txt.extract_already_running);
            return;
        }
        let input = self.video_path.clone();
        let cancel = Arc::clone(&self.extract_cancel);
        let busy = Arc::clone(&self.extract_busy);
        let done_tx = self.extract_done_tx.clone();
        self.show_toast(txt.extracting_flac);

        std::thread::spawn(move || {
            let result = unique_flac_path(&input).and_then(|flac_out| {
                extract_audio_range(&input, &flac_out, start, end, &cancel).map(|()| flac_out)
            });
            busy.store(false, Ordering::Release);
            let _ = done_tx.send(result);
        });
    }
}

fn apply_shader_preset(mpv: &MpvHandle, preset: ShaderPreset) {
    let _ = mpv.command(&["change-list", "glsl-shaders", "clr", ""]);
    if let Ok(paths) = resolve_shader_paths(preset) {
        for path in paths {
            let s = path.to_string_lossy();
            let _ = mpv.command(&["change-list", "glsl-shaders", "append", s.as_ref()]);
        }
    }
}

fn stage_margins(fullscreen: bool, fs_controls: bool) -> (f64, f64) {
    if !fullscreen {
        (TOP_BAR_CSS, DOCK_BAR_CSS)
    } else if fs_controls {
        (0.0, DOCK_BAR_CSS)
    } else {
        (0.0, 0.0)
    }
}

#[component]
pub fn PlayerShellView() -> Element {
    let ctx = use_context::<PlayerLaunchContext>();
    let desktop = use_window();
    let mut lang = use_signal(Lang::load_persisted);
    let theme = use_signal(Theme::load_persisted);
    let is_en = lang.read().is_en();
    let txt = strings(is_en).multimedia;
    let theme_css = theme.read().css_name();

    use_effect(move || {
        sync_document_attrs(theme.read().css_name(), lang.read().html_code());
    });

    let file_name = ctx
        .video_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Video".to_string());

    let logo_data_uri = use_hook(|| {
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(include_bytes!("../../../assets/brand/icon-64.png"))
        )
    });

    let snap_arc = use_hook(|| Arc::new(Mutex::new(PlayerSnapshot::default())));
    let mut ui_snap = use_signal(PlayerSnapshot::default);
    let mut is_fullscreen = use_signal(|| false);
    let mut fs_controls_visible = use_signal(|| false);
    let mut dock_hovered = use_signal(|| false);
    let mut last_wake_seq = use_signal(|| 0u64);
    let mut last_rife_seq = use_signal(|| 0u64);
    let mut show_rife_warn = use_signal(|| false);
    let mut last_wake_at = use_signal(Instant::now);
    let mut init_error = use_signal(|| None::<String>);

    let engine = use_hook(|| {
        let phys = desktop.inner_size();
        let scale = desktop.scale_factor();
        let stage = match VideoChildWindow::create(
            desktop.hwnd(),
            phys.width,
            phys.height,
            scale,
            TOP_BAR_CSS,
            DOCK_BAR_CSS,
        ) {
            Ok(w) => w,
            Err(e) => {
                init_error.set(Some(e));
                return None;
            }
        };

        let wid = stage.raw_wid();
        let (action_tx, action_rx) = mpsc::channel();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop_flag);
        let snap_thread = Arc::clone(&snap_arc);
        let path_thread = ctx.video_path.clone();

        let worker = std::thread::spawn(move || {
            match EngineRuntime::start(wid, path_thread, snap_thread.clone(), action_rx, is_en) {
                Ok(mut rt) => rt.run_loop(&stop_thread),
                Err(e) => {
                    if let Ok(mut g) = snap_thread.lock() {
                        g.toast = e;
                    }
                }
            }
        });

        Some(Arc::new(PlayerEngineHandle {
            video_stage: stage,
            action_tx,
            stop_flag,
            worker: Some(worker),
        }))
    });

    let engine_resize = engine.clone();
    let desktop_resize = desktop.clone();
    use_wry_event_handler(move |event, _| {
        if let Event::WindowEvent {
            event: WindowEvent::Resized(size),
            ..
        } = event
            && let Some(ref eng) = engine_resize
        {
            let (top, bot) = stage_margins(*is_fullscreen.peek(), *fs_controls_visible.peek());
            eng.video_stage.sync_rect(
                size.width,
                size.height,
                desktop_resize.scale_factor(),
                top,
                bot,
            );
        }
    });

    let engine_poll = engine.clone();
    let snap_poll = Arc::clone(&snap_arc);
    let desktop_poll = desktop.clone();
    use_future(move || {
        let engine_poll = engine_poll.clone();
        let snap_poll = Arc::clone(&snap_poll);
        let desktop_poll = desktop_poll.clone();
        async move {
            let mut last_cursor: Option<(i32, i32)> = None;
            let init_sz = desktop_poll.inner_size();
            let mut last_size = (init_sz.width, init_sz.height);
            let hwnd_raw = desktop_poll.hwnd() as isize;

            loop {
                tokio::time::sleep(Duration::from_millis(80)).await;
                let latest = snap_poll.lock().ok().map(|g| g.clone());
                let Some(s) = latest else { continue };

                if s.should_close {
                    desktop_poll.close();
                    break;
                }

                let mut rect_dirty = false;
                let cur_sz = desktop_poll.inner_size();
                if (cur_sz.width, cur_sz.height) != last_size {
                    last_size = (cur_sz.width, cur_sz.height);
                    rect_dirty = true;
                }

                if s.is_fullscreen != *is_fullscreen.peek() {
                    is_fullscreen.set(s.is_fullscreen);
                    desktop_poll.set_fullscreen(s.is_fullscreen);
                    fs_controls_visible.set(s.is_fullscreen);
                    last_wake_at.set(Instant::now());
                    rect_dirty = true;
                }

                // UI-26: `VideoChildWindow` (`WS_CHILD` con `HWND_TOP`) intercepta los eventos del ratón sobre el
                // vídeo; leemos `GetCursorPos` dentro de la ventana para despertar el dock aunque `mpv` no reenvíe
                // `MOUSE_MOVE`.
                if let Some((cx, cy)) = cursor_inside_window(hwnd_raw) {
                    let moved = last_cursor
                        .is_some_and(|(lx, ly)| (cx - lx).abs() >= 2 || (cy - ly).abs() >= 2);
                    last_cursor = Some((cx, cy));
                    if moved && *is_fullscreen.peek() {
                        last_wake_at.set(Instant::now());
                        if !*fs_controls_visible.peek() {
                            fs_controls_visible.set(true);
                            rect_dirty = true;
                        }
                    }
                } else {
                    last_cursor = None;
                }

                if s.rife_prompt_seq != *last_rife_seq.peek() {
                    last_rife_seq.set(s.rife_prompt_seq);
                    if let Some(ref eng) = engine_poll {
                        eng.video_stage.set_visible(false);
                    }
                    show_rife_warn.set(true);
                }

                if s.wake_seq != *last_wake_seq.peek() {
                    last_wake_seq.set(s.wake_seq);
                    last_wake_at.set(Instant::now());
                    if *is_fullscreen.peek() && !*fs_controls_visible.peek() {
                        fs_controls_visible.set(true);
                        rect_dirty = true;
                    }
                }

                if *is_fullscreen.peek()
                    && *fs_controls_visible.peek()
                    && !*dock_hovered.peek()
                    && last_wake_at.peek().elapsed() >= Duration::from_millis(2500)
                {
                    fs_controls_visible.set(false);
                    rect_dirty = true;
                }

                if rect_dirty && let Some(ref eng) = engine_poll {
                    let sz = desktop_poll.inner_size();
                    let (top, bot) =
                        stage_margins(*is_fullscreen.peek(), *fs_controls_visible.peek());
                    eng.video_stage.sync_rect(
                        sz.width,
                        sz.height,
                        desktop_poll.scale_factor(),
                        top,
                        bot,
                    );
                }

                ui_snap.set(s);
            }
        }
    });

    let snap = ui_snap.read();
    let pos_str = format_mmss(snap.position_secs);
    let dur_str = format_mmss(snap.duration_secs);
    let max_dur = format!("{:.1}", snap.duration_secs.max(1.0));
    let cur_pos = format!("{:.1}", snap.position_secs.min(snap.duration_secs.max(1.0)));
    let vol_val = format!("{:.0}", snap.volume);
    let play_glyph = if snap.paused { "\u{E768}" } else { "\u{E769}" };
    let vol_glyph = if snap.muted || snap.volume <= 0.0 {
        "\u{E74F}"
    } else {
        "\u{E767}"
    };
    let smooth_key = snap.smooth.key();
    let upscale_key = snap.upscale.key();
    let shader_key = snap.shader.key();
    let toast_txt = if let Some(ref err) = *init_error.read() {
        err.clone()
    } else {
        snap.toast.clone()
    };

    let fs_now = *is_fullscreen.read();
    let fs_ctrl_now = *fs_controls_visible.read();
    let shell_class = if !fs_now {
        "player-shell"
    } else if fs_ctrl_now {
        "player-shell player-fs-controls"
    } else {
        "player-shell player-fullscreen"
    };

    let (win_drag, win_drag_strip, win_min, win_max, win_close) = (
        desktop.clone(),
        desktop.clone(),
        desktop.clone(),
        desktop.clone(),
        desktop,
    );

    let send_action = {
        let eng = engine.clone();
        move |act: PlayerAction| {
            if let Some(ref e) = eng {
                let _ = e.action_tx.send(act);
            }
        }
    };

    let eng_key = engine.clone();
    let on_keydown = move |ev: KeyboardEvent| {
        let Some(ref e) = eng_key else { return };
        match ev.key() {
            Key::Character(ref c) if c == " " => {
                ev.prevent_default();
                let _ = e.action_tx.send(PlayerAction::TogglePause);
            }
            Key::ArrowLeft => {
                let _ = e.action_tx.send(PlayerAction::SeekRelative(-5.0));
            }
            Key::ArrowRight => {
                let _ = e.action_tx.send(PlayerAction::SeekRelative(5.0));
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("i") => {
                let _ = e.action_tx.send(PlayerAction::CycleSmooth);
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("u") => {
                let _ = e.action_tx.send(PlayerAction::CycleUpscale);
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("s") => {
                let _ = e.action_tx.send(PlayerAction::CycleShader);
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("g") => {
                let _ = e.action_tx.send(PlayerAction::OpenEq);
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("e") => {
                let _ = e.action_tx.send(PlayerAction::OpenExtract);
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("m") => {
                let _ = e.action_tx.send(PlayerAction::ToggleMute);
            }
            Key::Character(ref c) if c.eq_ignore_ascii_case("f") => {
                let _ = e.action_tx.send(PlayerAction::ToggleFullscreen);
            }
            Key::Escape => {
                let _ = e.action_tx.send(PlayerAction::HandleEscape);
            }
            _ => {}
        }
    };

    let sa_play = send_action.clone();
    let sa_rife_confirm = send_action.clone();
    let sa_rife_cancel = send_action.clone();
    let sa_resume = send_action.clone();
    let sa_dismiss_resume = send_action.clone();
    let sa_back = send_action.clone();
    let sa_fwd = send_action.clone();
    let sa_seek = send_action.clone();
    let sa_mute = send_action.clone();
    let sa_vol = send_action.clone();
    let sa_smooth = send_action.clone();
    let sa_rife_720p = send_action.clone();
    let sa_rife_fsr = send_action.clone();
    let sa_rife_autotest = send_action.clone();
    let sa_upscale = send_action.clone();
    let sa_shader = send_action.clone();
    let sa_aid = send_action.clone();
    let sa_sid = send_action.clone();
    let sa_load_sub = send_action.clone();
    let sa_eq = send_action.clone();
    let sa_flac = send_action.clone();
    let sa_fs = send_action;

    let eng_rife_cancel = engine.clone();
    let eng_rife_ok = engine;
    let mut rife_env_ready = use_signal(|| detect_rife_environment().is_some());
    let mut rife_model = use_signal(|| RifeModel::General);
    let mut rife_dl_busy = use_signal(|| false);
    let mut rife_dl_pct = use_signal(|| 0u8);
    let mut rife_dl_err = use_signal(|| Option::<String>::None);
    let rife_dl_cancel = use_hook(|| Arc::new(AtomicBool::new(false)));
    let rife_dl_cancel_close = Arc::clone(&rife_dl_cancel);

    rsx! {
        div {
            class: "{shell_class}",
            "data-theme": "{theme_css}",
            tabindex: 0,
            onkeydown: on_keydown,
            onmousemove: move |_| {
                if *is_fullscreen.peek() {
                    last_wake_at.set(Instant::now());
                    if !*fs_controls_visible.peek() {
                        fs_controls_visible.set(true);
                    }
                }
            },
            if *show_rife_warn.read() {
                ConfirmDialog {
                    title: txt.rife_warn_title.to_string(),
                    subtitle: Some(txt.rife_warn_subtitle.to_string()),
                    confirm_label: txt.rife_confirm_btn.to_string(),
                    cancel_label: strings(is_en).cancel.to_string(),
                    tone: Tone::Warning,
                    on_cancel: move |_| {
                        rife_dl_cancel_close.store(true, Ordering::Release);
                        show_rife_warn.set(false);
                        if let Some(ref eng) = eng_rife_cancel {
                            eng.video_stage.set_visible(true);
                        }
                    },
                    on_confirm: move |_| {
                        show_rife_warn.set(false);
                        if let Some(ref eng) = eng_rife_ok {
                            eng.video_stage.set_visible(true);
                        }
                        sa_rife_confirm(PlayerAction::ConfirmRifeNcnn(*rife_model.read()));
                    },
                    p { class: "text-xs", "{txt.rife_warn_body}" }
                    div { class: "row gap-2 wrap",
                        span { class: "text-xs fw-semibold", "{txt.rife_model_label}" }
                        div { class: "arc-segmented", role: "group",
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if *rife_model.read() == RifeModel::General { "true" } else { "false" },
                                onclick: move |_| rife_model.set(RifeModel::General),
                                "{txt.rife_model_general}"
                            }
                            button {
                                class: "btn btn-sm",
                                "aria-pressed": if *rife_model.read() == RifeModel::Anime { "true" } else { "false" },
                                onclick: move |_| rife_model.set(RifeModel::Anime),
                                "{txt.rife_model_anime}"
                            }
                        }
                    }
                    if !*rife_env_ready.read() {
                        StatusBanner {
                            text: txt.rife_warn_missing.to_string(),
                            tone: Tone::Warning,
                        }
                        div { class: "row gap-2 wrap",
                            button {
                                class: "btn btn-sm btn-primary",
                                disabled: *rife_dl_busy.read(),
                                onclick: move |_| {
                                    let cancel_dl = Arc::clone(&rife_dl_cancel);
                                    cancel_dl.store(false, Ordering::Release);
                                    let pct_arc = Arc::new(AtomicU8::new(0));
                                    let pct_poll = Arc::clone(&pct_arc);
                                    rife_dl_busy.set(true);
                                    rife_dl_err.set(None);
                                    rife_dl_pct.set(0);
                                    spawn(async move {
                                        let mut handle = tokio::task::spawn_blocking(move || {
                                            install_rife_runtime(Some(&pct_arc), &cancel_dl)
                                        });
                                        let res = loop {
                                            tokio::select! {
                                                done = &mut handle => break done,
                                                _ = tokio::time::sleep(std::time::Duration::from_millis(120)) => {
                                                    rife_dl_pct.set(pct_poll.load(Ordering::Relaxed));
                                                }
                                            }
                                        };
                                        match res {
                                            Ok(Ok(())) => {
                                                rife_dl_pct.set(100);
                                                rife_env_ready.set(detect_rife_environment().is_some());
                                            }
                                            Ok(Err(e)) => rife_dl_err.set(Some(e)),
                                            Err(e) => rife_dl_err.set(Some(e.to_string())),
                                        }
                                        rife_dl_busy.set(false);
                                    });
                                },
                                if *rife_dl_busy.read() {
                                    "{txt.rife_installing} ({rife_dl_pct()}%)"
                                } else {
                                    "{txt.rife_install_btn}"
                                }
                            }
                        }
                        if let Some(err) = rife_dl_err.read().as_ref() {
                            StatusBanner { text: err.clone(), tone: Tone::Danger }
                        }
                    }
                }
            }
            header { class: "top-titlebar player-titlebar",
                div {
                    class: "top-brand",
                    onmousedown: move |_| { win_drag.drag(); },
                    img { class: "brand-icon", src: "{logo_data_uri}", alt: "OtterSwiss" }
                    span { class: "top-title fw-semibold", "{txt.player_title}" }
                    span { class: "player-file-pill mono", "{file_name}" }
                }
                div {
                    class: "titlebar-drag",
                    onmousedown: move |_| { win_drag_strip.drag(); },
                }
                div { class: "top-controls",
                    if let Some(resume_sec) = snap.resume_offer_secs {
                        button {
                            class: "btn btn-sm btn-primary player-btn",
                            onclick: move |_| sa_resume(PlayerAction::ResumeSavedPos),
                            "{txt.resume_btn} {format_mmss(resume_sec)}"
                        }
                        button {
                            class: "theme-toggle-btn",
                            title: strings(is_en).close,
                            onclick: move |_| sa_dismiss_resume(PlayerAction::DismissResumeOffer),
                            "\u{E711}"
                        }
                    }
                    if snap.rife_active {
                        span { class: "player-toast mono", "RIFE {snap.rife_progress}%" }
                        button {
                            class: "theme-toggle-btn",
                            title: txt.rife_cancel_btn,
                            onclick: move |_| sa_rife_cancel(PlayerAction::CancelRife),
                            "\u{E711}"
                        }
                    } else if !toast_txt.is_empty() {
                        span { class: "player-toast mono", "{toast_txt}" }
                    }
                    button {
                        class: "theme-toggle-btn",
                        title: strings(is_en).switch_language,
                        onclick: move |_| {
                            let next = lang.read().toggle();
                            lang.set(next);
                            next.save_persisted();
                        },
                        "{lang.read().code()}"
                    }
                    button {
                        class: "win-btn",
                        title: strings(is_en).minimize,
                        onclick: move |_| { win_min.set_minimized(true); },
                        "\u{E921}"
                    }
                    button {
                        class: "win-btn",
                        title: strings(is_en).maximize,
                        onclick: move |_| { win_max.toggle_maximized(); },
                        "\u{E922}"
                    }
                    button {
                        class: "win-btn win-close-btn",
                        title: strings(is_en).close,
                        onclick: move |_| { win_close.close(); },
                        "\u{E8BB}"
                    }
                }
            }

            div { class: "player-stage" }

            footer {
                class: "player-dock",
                onmouseenter: move |_| dock_hovered.set(true),
                onmouseleave: move |_| {
                    dock_hovered.set(false);
                    last_wake_at.set(Instant::now());
                },
                onmousemove: move |_| last_wake_at.set(Instant::now()),
                div { class: "player-seek-row",
                    span { class: "player-time", "{pos_str}" }
                    input {
                        class: "player-seek",
                        r#type: "range",
                        min: "0",
                        max: "{max_dur}",
                        step: "0.5",
                        value: "{cur_pos}",
                        oninput: move |ev| {
                            if let Ok(sec) = ev.value().parse::<f64>() {
                                sa_seek(PlayerAction::SeekAbsolute(sec));
                            }
                        },
                    }
                    span { class: "player-time player-time-end", "{dur_str}" }
                }

                div { class: "player-controls-row",
                    div { class: "player-group",
                        button {
                            class: "btn btn-sm player-btn",
                            title: "-10s",
                            onclick: move |_| sa_back(PlayerAction::SeekRelative(-10.0)),
                            "-10s"
                        }
                        button {
                            class: "btn btn-sm btn-primary player-btn player-play-btn",
                            onclick: move |_| sa_play(PlayerAction::TogglePause),
                            span { class: "fluent-icon", "{play_glyph}" }
                        }
                        button {
                            class: "btn btn-sm player-btn",
                            title: "+10s",
                            onclick: move |_| sa_fwd(PlayerAction::SeekRelative(10.0)),
                            "+10s"
                        }
                        button {
                            class: "btn btn-sm player-btn",
                            onclick: move |_| sa_mute(PlayerAction::ToggleMute),
                            span { class: "fluent-icon", "{vol_glyph}" }
                        }
                        input {
                            class: "player-vol-range",
                            r#type: "range",
                            min: "0",
                            max: "130",
                            step: "1",
                            value: "{vol_val}",
                            oninput: move |ev| {
                                if let Ok(v) = ev.value().parse::<f64>() {
                                    sa_vol(PlayerAction::SetVolume(v));
                                }
                            },
                        }
                    }

                    div { class: "player-group",
                        select {
                            class: "player-select",
                            title: "SmoothMotion (I)",
                            "aria-label": "SmoothMotion",
                            value: "{smooth_key}",
                            onchange: move |ev| {
                                sa_smooth(PlayerAction::SetSmooth(SmoothMode::from_key(&ev.value())));
                            },
                            for sm in SmoothMode::ALL {
                                option { key: "{sm.key()}", value: "{sm.key()}", selected: sm.key() == smooth_key, "{sm.label()}" }
                            }
                        }
                        button {
                            class: if snap.rife_live_720p {
                                "btn btn-sm btn-primary player-btn"
                            } else {
                                "btn btn-sm player-btn"
                            },
                            title: "{txt.rife_live_720p_tip}",
                            "aria-pressed": if snap.rife_live_720p { "true" } else { "false" },
                            onclick: move |_| sa_rife_720p(PlayerAction::ToggleRifeLive720p),
                            "720p"
                        }
                        button {
                            class: if snap.rife_fsr_requested && !snap.rife_live_720p {
                                "btn btn-sm btn-primary player-btn"
                            } else {
                                "btn btn-sm player-btn"
                            },
                            title: "{txt.rife_fsr_tip}",
                            "aria-label": "{txt.rife_fsr_tip}",
                            "aria-pressed": if snap.rife_fsr_requested && !snap.rife_live_720p { "true" } else { "false" },
                            disabled: snap.rife_live_720p,
                            onclick: move |_| sa_rife_fsr(PlayerAction::ToggleRifeFsr),
                            "FSR Vulkan"
                        }
                        button {
                            class: if snap.auto_test_active {
                                "btn btn-sm btn-primary player-btn"
                            } else {
                                "btn btn-sm player-btn"
                            },
                            title: "{txt.rife_autotest_tip}",
                            disabled: snap.auto_test_active,
                            onclick: move |_| sa_rife_autotest(PlayerAction::StartRifeAutoTest),
                            "{txt.rife_autotest_btn}"
                        }
                        if snap.audio_tracks.len() > 1 {
                            select {
                                class: "player-select",
                                title: "{txt.audio_track_tip}",
                                "aria-label": "{txt.audio_track_tip}",
                                value: "{snap.current_aid}",
                                onchange: move |ev| sa_aid(PlayerAction::SetAudioTrack(ev.value())),
                                for tr in snap.audio_tracks.iter() {
                                    option {
                                        key: "aid-{tr.id}",
                                        value: "{tr.id}",
                                        selected: snap.current_aid == tr.id.to_string(),
                                        "{tr.label}"
                                    }
                                }
                            }
                        }
                        if !snap.sub_tracks.is_empty() {
                            select {
                                class: "player-select",
                                title: "{txt.sub_track_tip}",
                                "aria-label": "{txt.sub_track_tip}",
                                value: "{snap.current_sid}",
                                onchange: move |ev| sa_sid(PlayerAction::SetSubTrack(ev.value())),
                                option {
                                    key: "sid-no",
                                    value: "no",
                                    selected: snap.current_sid == "no",
                                    "{txt.sub_off}"
                                }
                                for tr in snap.sub_tracks.iter() {
                                    option {
                                        key: "sid-{tr.id}",
                                        value: "{tr.id}",
                                        selected: snap.current_sid == tr.id.to_string(),
                                        "{tr.label}"
                                    }
                                }
                            }
                        }
                        button {
                            class: "btn btn-sm player-btn",
                            title: "{txt.sub_track_tip}",
                            onclick: move |_| {
                                let send_sub = sa_load_sub.clone();
                                spawn(async move {
                                    let picked = tokio::task::spawn_blocking(|| {
                                        rfd::FileDialog::new()
                                            .add_filter("Subtitles", &["srt", "ass", "ssa", "vtt", "sub"])
                                            .pick_file()
                                    })
                                    .await
                                    .ok()
                                    .flatten();
                                    if let Some(path) = picked {
                                        send_sub(PlayerAction::LoadExternalSub(path));
                                    }
                                });
                            },
                            "{txt.add_sub_btn}"
                        }
                        select {
                            class: "player-select",
                            value: "{upscale_key}",
                            onchange: move |ev| {
                                sa_upscale(PlayerAction::SetUpscale(UpscaleMode::from_key(&ev.value())));
                            },
                            for m in UpscaleMode::ALL {
                                option { key: "{m.key()}", value: "{m.key()}", selected: m.key() == upscale_key, "{m.label()}" }
                            }
                        }
                        select {
                            class: "player-select",
                            value: "{shader_key}",
                            onchange: move |ev| {
                                sa_shader(PlayerAction::SetShader(ShaderPreset::from_key(&ev.value())));
                            },
                            for sh in ShaderPreset::ALL {
                                option { key: "{sh.key()}", value: "{sh.key()}", selected: sh.key() == shader_key, "{sh.label()}" }
                            }
                        }
                        button {
                            class: "btn btn-sm player-btn",
                            title: "EQ (G)",
                            onclick: move |_| sa_eq(PlayerAction::OpenEq),
                            "{txt.eq_btn}"
                        }
                        button {
                            class: "btn btn-sm player-btn",
                            title: "FLAC (E)",
                            onclick: move |_| sa_flac(PlayerAction::OpenExtract),
                            "{txt.flac_btn}"
                        }
                        button {
                            class: "btn btn-sm player-btn",
                            title: "{txt.fullscreen_tip}",
                            onclick: move |_| sa_fs(PlayerAction::ToggleFullscreen),
                            span { class: "fluent-icon", "\u{E740}" }
                        }
                    }
                }
            }
        }
    }
}

fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let rem = total % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{rem:02}")
    } else {
        format!("{mins:02}:{rem:02}")
    }
}

fn register_keybindings(mpv: &MpvHandle) -> Result<(), String> {
    let bindings = "SPACE script-message toggle-pause\n\
                    LEFT script-message seek-back\n\
                    RIGHT script-message seek-fwd\n\
                    i script-message toggle-smooth\n\
                    u script-message cycle-upscale\n\
                    s script-message cycle-shader\n\
                    g script-message open-eq\n\
                    e script-message extract-audio\n\
                    f script-message toggle-fullscreen\n\
                    MBTN_LEFT_DBL script-message toggle-fullscreen\n\
                    MOUSE_MOVE script-message wake-controls\n\
                    ESC script-message escape-key\n";
    mpv.command(&["define-section", "otterswiss", bindings, "default"])?;
    mpv.command(&[
        "enable-section",
        "otterswiss",
        "allow-hide-cursor+allow-vo-dragging",
    ])
}

fn apply_eq_filter(mpv: &MpvHandle, gains: &[f32; 10]) {
    if gains.iter().all(|&g| g.abs() < 0.05) {
        let _ = mpv.set_property_string("af", "");
        return;
    }
    let mut af = String::new();
    for (idx, (&freq, &gain)) in EQ_FREQS.iter().zip(gains.iter()).enumerate() {
        if idx > 0 {
            af.push(',');
        }
        let g = gain.clamp(-12.0, 12.0);
        af.push_str(&format!(
            "equalizer=f={freq}:width_type=q:width=1.41:g={g:.1}"
        ));
    }
    af.push_str(",alimiter=limit=0.95");
    let _ = mpv.set_property_string("af", &af);
}

fn sibling_main_exe() -> Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = current
        .parent()
        .ok_or_else(|| "Sin carpeta padre del ejecutable".to_string())?;
    Ok(dir.join("otter_swiss.exe"))
}

fn is_child_alive(slot: &mut Option<Child>) -> bool {
    let Some(child) = slot.as_mut() else {
        return false;
    };
    match child.try_wait() {
        Ok(None) => true,
        _ => {
            *slot = None;
            false
        }
    }
}

fn kill_child(slot: &mut Option<Child>) {
    if let Some(mut child) = slot.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regresión (`UI-28`, `UI-29`, `UI-31`, `UI-33`): nunca usar `display-resample` en `WS_CHILD`;
    /// Oversample se aplica por defecto con `display-vdrop`, `interpolation=yes` y `hwdec=auto-safe`,
    /// cambiando a `auto-copy-safe` solo mientras `RifeLive` está activo.
    #[test]
    fn av_sync_opciones_seguras() {
        let autosync: u32 = MPV_AUTOSYNC.parse().expect("numérico");
        let threshold: f64 = MPV_INTERPOLATION_THRESHOLD.parse().expect("numérico");
        assert_eq!(MPV_VIDEO_SYNC_OFF, "audio");
        assert_eq!(MPV_VIDEO_SYNC_GPU_TSCALE, "display-vdrop");
        assert_ne!(MPV_VIDEO_SYNC_GPU_TSCALE, "display-resample");
        assert_eq!(MPV_DEFAULT_INTERPOLATION, "yes");
        assert_eq!(MPV_DEFAULT_TSCALE, "oversample");
        assert_eq!(MPV_HWDEC_DEFAULT, "auto-safe");
        assert_eq!(MPV_HWDEC_RIFE_LIVE, "auto-copy-safe");
        assert!(autosync >= 30);
        assert!(threshold > 0.0);
    }

    /// Regresión (`UI-31`, `UI-32`, `UI-33`): el ciclo de la tecla `I` es `Off → Oversample → Mitchell → Off`
    /// y nunca entra en `RifeLive` ni `RifeNcnn`; las claves antiguas caen en `GpuOversample`.
    #[test]
    fn ciclo_tecla_i_y_fallbacks_smooth() {
        assert_eq!(SmoothMode::ALL.len(), 5);
        assert_eq!(SmoothMode::Off.next(), SmoothMode::GpuOversample);
        assert_eq!(SmoothMode::GpuOversample.next(), SmoothMode::GpuMitchell);
        assert_eq!(SmoothMode::GpuMitchell.next(), SmoothMode::Off);
        assert_eq!(SmoothMode::RifeLive.next(), SmoothMode::Off);
        assert_eq!(SmoothMode::RifeNcnn.next(), SmoothMode::Off);
        assert_eq!(SmoothMode::from_key("rife_live"), SmoothMode::RifeLive);
        assert_eq!(
            SmoothMode::from_key("ottermotion_fg"),
            SmoothMode::GpuOversample
        );
        assert_eq!(
            SmoothMode::from_key("gpu_linear"),
            SmoothMode::GpuOversample
        );
        assert_eq!(
            SmoothMode::from_key("gpu_sphinx"),
            SmoothMode::GpuOversample
        );
        assert_eq!(SmoothMode::from_key("gpu_fluid"), SmoothMode::GpuMitchell);
        assert_eq!(PlayerSnapshot::default().smooth, SmoothMode::GpuOversample);
        assert!(!PlayerSnapshot::default().rife_live_720p);
        assert!(!PlayerSnapshot::default().rife_fsr_requested);
        assert_eq!(PlayerSnapshot::default().shader, ShaderPreset::None);
    }
}
