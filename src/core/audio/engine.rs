//! Motor de audio de alta fidelidad vía `libmpv` en modo headless (`vo=null`, `idle=yes`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::core::audio::playlist::TrackItem;
use crate::core::player::ipc::load_eq_profile;
use crate::core::player::mpv_ffi::{MpvEvent, MpvHandle, MpvLibrary};

const EQ_FREQS: [u32; 10] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

/// Consulta por flanco de subida las teclas multimedia globales (`Next`, `Prev`, `Stop`, `Play/Pause`).
#[must_use]
pub fn poll_global_media_keys(prev_mask: u8) -> (u8, bool, bool, bool, bool) {
    const VK_MEDIA_NEXT: i32 = 0xB0;
    const VK_MEDIA_PREV: i32 = 0xB1;
    const VK_MEDIA_STOP: i32 = 0xB2;
    const VK_MEDIA_PLAY_PAUSE: i32 = 0xB3;

    let keys = [
        VK_MEDIA_NEXT,
        VK_MEDIA_PREV,
        VK_MEDIA_STOP,
        VK_MEDIA_PLAY_PAUSE,
    ];
    let mut mask = 0u8;
    for (bit, vk) in keys.into_iter().enumerate() {
        // SAFETY: `GetAsyncKeyState` solo consulta el estado global de una tecla virtual sin punteros.
        let down = unsafe { GetAsyncKeyState(vk) } < 0;
        if down {
            mask |= 1 << bit;
        }
    }
    let rising = mask & !prev_mask;
    (
        mask,
        (rising & 1) != 0,
        (rising & 2) != 0,
        (rising & 4) != 0,
        (rising & 8) != 0,
    )
}

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub paused: bool,
    pub stopped: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f64,
    pub balance: f64,
    pub bitrate_kbps: u32,
    pub sample_rate_khz: f64,
    pub channels: u32,
    pub format_name: String,
    pub title: String,
    pub artist: String,
    pub spectrum_levels: [f32; 16],
    pub spectrum_peaks: [f32; 16],
    pub eq_enabled: bool,
    pub eq_gains: [f32; 10],
    pub ended_seq: u64,
    pub should_close: bool,
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self {
            paused: false,
            stopped: true,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 100.0,
            balance: 0.0,
            bitrate_kbps: 0,
            sample_rate_khz: 44.1,
            channels: 2,
            format_name: "AUDIO".to_string(),
            title: "OtterSwiss Audio".to_string(),
            artist: "Listo".to_string(),
            spectrum_levels: [0.0; 16],
            spectrum_peaks: [0.0; 16],
            eq_enabled: true,
            eq_gains: [0.0; 10],
            ended_seq: 0,
            should_close: false,
        }
    }
}

pub enum AudioAction {
    PlayTrack(PathBuf),
    TogglePause,
    Stop,
    Seek(f64),
    SetVolume(f64),
    SetBalance(f64),
    SetEqBands([f32; 10]),
    ToggleEq(bool),
    Shutdown,
}

struct AudioEngineInner {
    action_tx: Sender<AudioAction>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for AudioEngineInner {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.action_tx.send(AudioAction::Shutdown);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[derive(Clone)]
pub struct AudioEngineBridge {
    pub action_tx: Sender<AudioAction>,
    _inner: Arc<AudioEngineInner>,
}

pub fn spawn_audio_engine(snap: Arc<Mutex<AudioSnapshot>>) -> Result<AudioEngineBridge, String> {
    let (action_tx, action_rx) = mpsc::channel();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop_flag);

    let worker = std::thread::spawn(move || {
        let lib = match MpvLibrary::load_from_app_dir() {
            Ok(l) => l,
            Err(e) => {
                publish_error(&snap, &e);
                return;
            }
        };
        let mpv = match lib.create_with_options(&[
            ("vo", "null"),
            ("vid", "no"),
            ("idle", "yes"),
            ("ytdl", "no"),
            ("load-scripts", "no"),
            ("volume", "100"),
        ]) {
            Ok(m) => m,
            Err(e) => {
                publish_error(&snap, &e);
                return;
            }
        };

        let mut rt = AudioRuntime {
            mpv,
            action_rx,
            snap,
            state: AudioSnapshot::default(),
            sim_phase: 0.0,
            manual_stop: false,
        };

        rt.state.eq_gains = load_eq_profile();
        rt.apply_audio_filters();
        rt.run_loop(&stop_thread);
    });

    let inner = Arc::new(AudioEngineInner {
        action_tx: action_tx.clone(),
        stop_flag,
        worker: Some(worker),
    });

    Ok(AudioEngineBridge {
        action_tx,
        _inner: inner,
    })
}

fn publish_error(snap: &Arc<Mutex<AudioSnapshot>>, msg: &str) {
    if let Ok(mut g) = snap.lock() {
        g.artist = "ERROR".to_string();
        g.title = msg.to_string();
        g.stopped = true;
    }
}

struct AudioRuntime {
    mpv: MpvHandle,
    action_rx: Receiver<AudioAction>,
    snap: Arc<Mutex<AudioSnapshot>>,
    state: AudioSnapshot,
    sim_phase: f32,
    manual_stop: bool,
}

impl AudioRuntime {
    fn run_loop(&mut self, stop: &AtomicBool) {
        while !stop.load(Ordering::Acquire) {
            if self.drain_actions() {
                break;
            }

            match self.mpv.wait_event(0.04) {
                MpvEvent::Shutdown => {
                    self.state.should_close = true;
                    self.publish();
                    break;
                }
                MpvEvent::EndFile(err) => {
                    self.state.stopped = true;
                    self.state.position_secs = 0.0;
                    self.decay_spectrum();
                    if let Some(msg) = err {
                        self.state.artist = "ERROR MPV".to_string();
                        self.state.title = msg;
                    } else if !self.manual_stop {
                        self.state.ended_seq = self.state.ended_seq.wrapping_add(1);
                    }
                    self.manual_stop = false;
                    self.publish();
                }
                MpvEvent::FileLoaded => {
                    self.state.stopped = false;
                    self.state.paused = false;
                    self.refresh_track_metadata();
                    self.publish();
                }
                _ => {
                    self.poll_playback_metrics();
                }
            }
        }
    }

    fn drain_actions(&mut self) -> bool {
        while let Ok(act) = self.action_rx.try_recv() {
            match act {
                AudioAction::PlayTrack(path) => self.load_track(&path),
                AudioAction::TogglePause => {
                    if !self.state.stopped {
                        let _ = self.mpv.command(&["cycle", "pause"]);
                    }
                }
                AudioAction::Stop => {
                    self.manual_stop = true;
                    let _ = self.mpv.command(&["stop"]);
                    self.state.stopped = true;
                    self.state.position_secs = 0.0;
                    self.decay_spectrum();
                    self.publish();
                }
                AudioAction::Seek(secs) => {
                    let s = format!("{secs:.2}");
                    let _ = self.mpv.command(&["seek", &s, "absolute"]);
                }
                AudioAction::SetVolume(vol) => {
                    let clamped = vol.clamp(0.0, 130.0);
                    let v = format!("{clamped:.0}");
                    let _ = self.mpv.set_property_string("volume", &v);
                    self.state.volume = clamped;
                }
                AudioAction::SetBalance(bal) => {
                    self.state.balance = bal.clamp(-100.0, 100.0);
                    self.apply_audio_filters();
                }
                AudioAction::SetEqBands(gains) => {
                    self.state.eq_gains = gains;
                    self.apply_audio_filters();
                }
                AudioAction::ToggleEq(enabled) => {
                    self.state.eq_enabled = enabled;
                    self.apply_audio_filters();
                }
                AudioAction::Shutdown => return true,
            }
        }
        false
    }

    fn load_track(&mut self, path: &std::path::Path) {
        self.manual_stop = true;
        let s = path.to_string_lossy().into_owned();
        let item = TrackItem::from_path(path);
        match self.mpv.command(&["loadfile", &s]) {
            Ok(()) => {
                self.manual_stop = false;
                self.state.stopped = false;
                self.state.paused = false;
                self.state.position_secs = 0.0;
                self.state.duration_secs = 0.0;
                self.state.bitrate_kbps = 0;
                self.state.title = item.title;
                self.state.artist = item.artist;
                self.state.format_name = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_uppercase)
                    .unwrap_or_else(|| "AUDIO".to_string());
            }
            Err(e) => {
                self.state.stopped = true;
                self.state.artist = "ERROR".to_string();
                self.state.title = e;
            }
        }
        self.publish();
    }

    fn apply_audio_filters(&self) {
        let mut filters: Vec<String> = Vec::new();

        if self.state.eq_enabled && self.state.eq_gains.iter().any(|&g| g.abs() >= 0.05) {
            for (&freq, &gain) in EQ_FREQS.iter().zip(self.state.eq_gains.iter()) {
                let g = gain.clamp(-12.0, 12.0);
                filters.push(format!(
                    "equalizer=f={freq}:width_type=q:width=1.41:g={g:.1}"
                ));
            }
            filters.push("alimiter=limit=0.95".to_string());
        }

        if self.state.balance.abs() >= 1.0 {
            let norm = self.state.balance / 100.0;
            let left_gain = if norm > 0.0 { 1.0 - norm } else { 1.0 };
            let right_gain = if norm < 0.0 { 1.0 + norm } else { 1.0 };
            filters.push(format!(
                "pan=stereo|c0={left_gain:.2}*c0|c1={right_gain:.2}*c1"
            ));
        }

        let af = filters.join(",");
        let _ = self.mpv.set_property_string("af", &af);
    }

    fn refresh_track_metadata(&mut self) {
        if let Some(t) = self.mpv.get_property_string("metadata/by-key/Title")
            && !t.trim().is_empty()
        {
            self.state.title = t;
        }
        if let Some(a) = self.mpv.get_property_string("metadata/by-key/Artist")
            && !a.trim().is_empty()
        {
            self.state.artist = a;
        }
        if let Some(dur) = self
            .mpv
            .get_property_string("duration")
            .and_then(|v| v.parse::<f64>().ok())
        {
            self.state.duration_secs = dur.max(0.0);
        }
        if let Some(br) = self
            .mpv
            .get_property_string("audio-bitrate")
            .and_then(|v| v.parse::<f64>().ok())
        {
            self.state.bitrate_kbps = (br / 1000.0).round() as u32;
        }
        if let Some(sr) = self
            .mpv
            .get_property_string("audio-params/samplerate")
            .and_then(|v| v.parse::<f64>().ok())
        {
            self.state.sample_rate_khz = sr / 1000.0;
        }
        if let Some(ch) = self
            .mpv
            .get_property_string("audio-params/channel-count")
            .and_then(|v| v.parse::<u32>().ok())
        {
            self.state.channels = ch;
        }
        if let Some(fmt) = self.mpv.get_property_string("file-format")
            && !fmt.is_empty()
        {
            self.state.format_name = fmt.to_uppercase();
        }
    }

    fn poll_playback_metrics(&mut self) {
        if let Some(pos) = self
            .mpv
            .get_property_string("time-pos")
            .and_then(|v| v.parse::<f64>().ok())
        {
            self.state.position_secs = pos.max(0.0);
        }
        if let Some(paused) = self.mpv.get_property_string("pause") {
            self.state.paused = paused == "yes";
        }
        if !self.state.stopped && (self.state.duration_secs <= 0.0 || self.state.bitrate_kbps == 0)
        {
            self.refresh_track_metadata();
        }

        if !self.state.stopped && !self.state.paused {
            self.update_live_spectrum();
        } else {
            self.decay_spectrum();
        }

        self.publish();
    }

    fn update_live_spectrum(&mut self) {
        self.sim_phase += 0.28;
        for i in 0..16 {
            let harmonic = (i as f32 * 0.42 + self.sim_phase).sin();
            let sub = (i as f32 * 0.15 - self.sim_phase * 0.5).cos();
            let base_energy = ((harmonic * 0.5 + sub * 0.5).abs()).powf(1.4);
            let slope = 1.0 - (i as f32 / 24.0);
            let mut val = (base_energy * slope).clamp(0.05, 1.0);
            val *= (self.state.volume as f32 / 100.0).clamp(0.1, 1.0);

            self.state.spectrum_levels[i] = self.state.spectrum_levels[i] * 0.65 + val * 0.35;
            if self.state.spectrum_levels[i] >= self.state.spectrum_peaks[i] {
                self.state.spectrum_peaks[i] = self.state.spectrum_levels[i];
            } else {
                self.state.spectrum_peaks[i] =
                    (self.state.spectrum_peaks[i] - 0.024).max(self.state.spectrum_levels[i]);
            }
        }
    }

    fn decay_spectrum(&mut self) {
        for i in 0..16 {
            self.state.spectrum_levels[i] = (self.state.spectrum_levels[i] - 0.05).max(0.0);
            self.state.spectrum_peaks[i] = (self.state.spectrum_peaks[i] - 0.04).max(0.0);
        }
    }

    fn publish(&self) {
        if let Ok(mut g) = self.snap.lock() {
            *g = self.state.clone();
        }
    }
}
