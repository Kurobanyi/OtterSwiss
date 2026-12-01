//! IPC seguro por Named Pipe (`\\.\pipe\otterswiss_eq_<PID>`) con SDDL de dueño+SYSTEM y persistencia de EQ/reproductor.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, ReadFile,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::core::PCWSTR;

const PIPE_PREFIX: &str = r"\\.\pipe\otterswiss_eq_";
const SDDL_OWNER_SYSTEM: &str = "D:P(A;;GA;;;OW)(A;;GA;;;SY)";
const MAX_LINE_BYTES: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum PipeCommand {
    Eq { g: [f32; 10] },
    Extract { start: f64, end: f64 },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerPrefs {
    pub volume: f64,
    pub muted: bool,
}

impl Default for PlayerPrefs {
    fn default() -> Self {
        Self {
            volume: 100.0,
            muted: false,
        }
    }
}

pub fn pipe_name_for_pid(pid: u32) -> String {
    format!("{PIPE_PREFIX}{pid}")
}

fn app_config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("OtterSwiss"))
}

pub fn eq_profile_path() -> Option<PathBuf> {
    app_config_dir().map(|dir| dir.join("eq_profile.json"))
}

pub fn player_prefs_path() -> Option<PathBuf> {
    app_config_dir().map(|dir| dir.join("player_prefs.json"))
}

pub fn load_player_prefs() -> PlayerPrefs {
    let Some(path) = player_prefs_path() else {
        return PlayerPrefs::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return PlayerPrefs::default();
    };
    let mut prefs = serde_json::from_slice::<PlayerPrefs>(&bytes).unwrap_or_default();
    prefs.volume = if prefs.volume.is_finite() {
        prefs.volume.clamp(0.0, 130.0)
    } else {
        100.0
    };
    prefs
}

pub fn save_player_prefs(prefs: &PlayerPrefs) {
    let Some(path) = player_prefs_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let clamped = PlayerPrefs {
        volume: prefs.volume.clamp(0.0, 130.0),
        muted: prefs.muted,
    };
    if let Ok(json) = serde_json::to_vec_pretty(&clamped) {
        let _ = fs::write(&path, json);
    }
}

pub fn load_eq_profile() -> [f32; 10] {
    let Some(path) = eq_profile_path() else {
        return [0.0; 10];
    };
    let Ok(bytes) = fs::read(&path) else {
        return [0.0; 10];
    };
    let Ok(mut gains) = serde_json::from_slice::<[f32; 10]>(&bytes) else {
        return [0.0; 10];
    };
    for g in &mut gains {
        *g = if g.is_finite() {
            g.clamp(-12.0, 12.0)
        } else {
            0.0
        };
    }
    gains
}

pub fn save_eq_profile(gains: &[f32; 10]) -> Result<(), String> {
    let Some(path) = eq_profile_path() else {
        return Err("No se pudo resolver %APPDATA%".into());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_vec_pretty(gains).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Envía un mensaje JSON acotado al pipe del reproductor sin usar `unsafe`.
pub fn send_pipe_message(pipe_name: &str, cmd: &PipeCommand) -> Result<(), String> {
    if !pipe_name.starts_with(PIPE_PREFIX) {
        return Err("Nombre de pipe no autorizado".into());
    }
    let mut line = serde_json::to_string(cmd).map_err(|e| e.to_string())?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .write(true)
        .open(pipe_name)
        .map_err(|e| e.to_string())?;
    file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` es un descriptor válido devuelto por `CreateNamedPipeW`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct OwnedSd(PSECURITY_DESCRIPTOR);

impl Drop for OwnedSd {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0.0` fue asignado por `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.0)));
            }
        }
    }
}

pub struct PipeServer {
    pipe_name: String,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl PipeServer {
    pub fn start(tx: Sender<PipeCommand>) -> Result<Self, String> {
        let pipe_name = pipe_name_for_pid(std::process::id());
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let pipe_for_thread = pipe_name.clone();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);

        let worker = thread::spawn(move || {
            let pipe_handle = match create_secure_pipe(&pipe_for_thread) {
                Ok(h) => {
                    let _ = ready_tx.send(Ok(()));
                    h
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            run_pipe_loop(pipe_handle, &stop_flag, &tx);
        });

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                pipe_name,
                stop,
                worker: Some(worker),
            }),
            Ok(Err(e)) => {
                let _ = worker.join();
                Err(e)
            }
            Err(_) => {
                let _ = worker.join();
                Err("El hilo del Named Pipe finalizó inesperadamente".into())
            }
        }
    }

    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }
}

impl Drop for PipeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = OpenOptions::new().write(true).open(&self.pipe_name);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn create_secure_pipe(pipe_name: &str) -> Result<OwnedHandle, String> {
    let sddl_w = to_wide_nul(SDDL_OWNER_SYSTEM);
    let mut sd = PSECURITY_DESCRIPTOR::default();

    // SAFETY: `sddl_w` termina en NUL y `sd` recibe el descriptor asignado por Windows.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl_w.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
    }
    .map_err(|e| format!("Error creando SDDL del pipe: {e}"))?;
    let _sd_guard = OwnedSd(sd);

    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: false.into(),
    };

    let name_w = to_wide_nul(pipe_name);
    let open_mode = PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE;
    let pipe_mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;

    // SAFETY: `name_w` termina en NUL y `sa` apunta a un `SECURITY_ATTRIBUTES` válido en este stack.
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name_w.as_ptr()),
            open_mode,
            pipe_mode,
            1,
            0,
            MAX_LINE_BYTES as u32 * 4,
            0,
            Some(&sa),
        )
    };

    if handle == INVALID_HANDLE_VALUE || handle.is_invalid() {
        return Err("No se pudo crear el Named Pipe exclusivo del reproductor".into());
    }
    Ok(OwnedHandle(handle))
}

fn run_pipe_loop(pipe: OwnedHandle, stop: &AtomicBool, tx: &Sender<PipeCommand>) {
    while !stop.load(Ordering::Acquire) {
        // SAFETY: `pipe.0` es un handle válido de Named Pipe en escucha.
        let connected = match unsafe { ConnectNamedPipe(pipe.0, None) } {
            Ok(()) => true,
            Err(e) => e.code() == ERROR_PIPE_CONNECTED.into(),
        };

        if stop.load(Ordering::Acquire) {
            break;
        }
        if !connected {
            continue;
        }

        read_client_lines(pipe.0, stop, tx);

        // SAFETY: desconecta el cliente actual para permitir futuras reconexiones limpias.
        unsafe {
            let _ = DisconnectNamedPipe(pipe.0);
        }
    }
}

fn read_client_lines(handle: HANDLE, stop: &AtomicBool, tx: &Sender<PipeCommand>) {
    let mut acc = Vec::with_capacity(MAX_LINE_BYTES);
    let mut chunk = [0u8; MAX_LINE_BYTES];

    while !stop.load(Ordering::Acquire) {
        let mut read_bytes = 0u32;
        // SAFETY: `handle` está conectado y `chunk` es un búfer escribible de longitud fija.
        let ok = unsafe { ReadFile(handle, Some(&mut chunk), Some(&mut read_bytes), None) }.is_ok();
        if !ok || read_bytes == 0 {
            break;
        }

        for &b in &chunk[..read_bytes as usize] {
            if b == b'\n' {
                if let Ok(cmd) = serde_json::from_slice::<PipeCommand>(&acc) {
                    let _ = tx.send(cmd);
                }
                acc.clear();
            } else if acc.len() < MAX_LINE_BYTES {
                acc.push(b);
            }
        }
    }
}
