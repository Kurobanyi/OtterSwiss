//! Motor de audio de alta fidelidad vía `libmpv` en modo headless (`vo=null`, `ao=wasapi`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::core::audio::playlist::TrackItem;
use crate::core::player::ipc::load_eq_profile;
use crate::core::player::mpv_ffi::{MpvEvent, MpvHandle, MpvLibrary};

const EQ_FREQS: [u32; 10] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub paused: bool,
    pub stopped: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f64,
    pub balance: f64, // -100.0 (izq) a +100.0 (der)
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
            bitrate_kbps: 320,
            sample_rate_khz: 44.1,
            channels: 2,
            format_name: "MP3".to_string(),
            title: "OtterSwiss Audio".to_string(),
            artist: "Listo".to_string(),
            spectrum_levels: [0.0; 16],
            spectrum_peaks: [0.0; 16],
            eq_enabled: true,
            eq_gains: [0.0; 10],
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

#[derive(Clone)]
pub struct AudioEngineBridge {
    pub action_tx: Sender<AudioAction>,
    stop_flag: Arc<AtomicBool>,
    worker: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl Drop for AudioEngineBridge {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.action_tx.send(AudioAction::Shutdown);
        if let Ok(mut lock) = self.worker.lock()
            && let Some(w) = lock.take()
        {
            let _ = w.join();
        }
    }
}

pub fn spawn_audio_engine(snap: Arc<Mutex<AudioSnapshot>>) -> Result<AudioEngineBridge, String> {
    let (action_tx, action_rx) = mpsc::channel();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop_flag);

    let worker = std::thread::spawn(move || {
        let Ok(lib) = MpvLibrary::load_from_app_dir() else {
            return;
        };
        let Ok(mpv) = lib.create_with_options(&[
            ("vo", "null"),
            ("vid", "no"),
            ("ao", "wasapi"),
            ("ytdl", "no"),
            ("load-scripts", "no"),
            ("audio-pitch-correction", "yes"),
            ("volume", "100"),
        ]) else {
            return;
        };

        let mut rt = AudioRuntime {
            mpv,
            action_rx,
            snap,
            state: AudioSnapshot::default(),
            sim_phase: 0.0,
            pending_track: None,
        };

        let initial_eq = load_eq_profile();
        rt.state.eq_gains = initial_eq;
        rt.apply_eq_matrix();

        rt.run_loop(&stop_thread);
    });

    Ok(AudioEngineBridge {
        action_tx,
        stop_flag,
        worker: Arc::new(Mutex::new(Some(worker))),
    })
}

struct AudioRuntime {
    mpv: MpvHandle,
    action_rx: Receiver<AudioAction>,
    snap: Arc<Mutex<AudioSnapshot>>,
    state: AudioSnapshot,
    sim_phase: f32,
    pending_track: Option<PathBuf>,
}

impl AudioRuntime {
    fn run_loop(&mut self, stop: &AtomicBool) {
        while !stop.load(Ordering::Acquire) {
            if self.drain_actions() {
                break;
            }

            if let Some(path) = self.pending_track.take() {
                let s = path.to_string_lossy().into_owned();
                if self.mpv.command(&["loadfile", &s]).is_ok() {
                    self.state.stopped = false;
                    self.state.paused = false;
                    let item = TrackItem::from_path(&path);
                    self.state.title = item.title;
                    self.state.artist = item.artist;
                } else {
                    // Reintentar en el siguiente ciclo si libmpv aún estaba inicializando
                    self.pending_track = Some(path);
                }
            }

            match self.mpv.wait_event(0.04) {
                MpvEvent::Shutdown => {
                    self.state.should_close = true;
                    self.publish();
                    break;
                }
                MpvEvent::EndFile => {
                    self.state.stopped = true;
                    self.state.position_secs = 0.0;
                    self.decay_spectrum();
                    self.publish();
                }
                MpvEvent::FileLoaded => {
                    self.state.stopped = false;
                    self.state.paused = false;
                    self.refresh_track_metadata();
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
                AudioAction::PlayTrack(path) => {
                    let s = path.to_string_lossy().into_owned();
                    if self.mpv.command(&["loadfile", &s]).is_ok() {
                        self.state.stopped = false;
                        self.state.paused = false;
                        let item = TrackItem::from_path(&path);
                        self.state.title = item.title;
                        self.state.artist = item.artist;
                    } else {
                        self.pending_track = Some(path);
                    }
                }
                AudioAction::TogglePause => {
                    if !self.state.stopped {
                        let _ = self.mpv.command(&["cycle", "pause"]);
                    }
                }
                AudioAction::Stop => {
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
                    let clamped = bal.clamp(-100.0, 100.0);
                    self.state.balance = clamped;
                    self.apply_pan_balance(clamped);
                }
                AudioAction::SetEqBands(gains) => {
                    self.state.eq_gains = gains;
                    self.apply_eq_matrix();
                }
                AudioAction::ToggleEq(enabled) => {
                    self.state.eq_enabled = enabled;
                    self.apply_eq_matrix();
                }
                AudioAction::Shutdown => return true,
            }
        }
        false
    }

    fn apply_pan_balance(&self, balance: f64) {
        let norm = balance / 100.0;
        let left_gain = if norm > 0.0 { 1.0 - norm } else { 1.0 };
        let right_gain = if norm < 0.0 { 1.0 + norm } else { 1.0 };
        let pan_str = format!("pan=stereo|c0={left_gain:.2}*c0|c1={right_gain:.2}*c1");
        let _ = self.mpv.set_property_string("af-del", "@audio_pan");
        let _ = self
            .mpv
            .command(&["af", "add", &format!("@audio_pan:{pan_str}")]);
    }

    fn apply_eq_matrix(&self) {
        if !self.state.eq_enabled || self.state.eq_gains.iter().all(|&g| g.abs() < 0.05) {
            let _ = self.mpv.set_property_string("af-del", "@audio_eq");
            return;
        }
        let mut af = String::new();
        for (idx, (&freq, &gain)) in EQ_FREQS.iter().zip(self.state.eq_gains.iter()).enumerate() {
            if idx > 0 {
                af.push(',');
            }
            let g = gain.clamp(-12.0, 12.0);
            af.push_str(&format!(
                "equalizer=f={freq}:width_type=q:width=1.41:g={g:.1}"
            ));
        }
        af.push_str(",alimiter=limit=0.95");
        let _ = self.mpv.set_property_string("af-del", "@audio_eq");
        let _ = self.mpv.command(&["af", "add", &format!("@audio_eq:{af}")]);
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
        if let Some(fmt) = self.mpv.get_property_string("file-format") {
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
