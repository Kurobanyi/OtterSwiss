//! Instantáneas antes/después (tiempo de arranque Evento 100, RAM en reposo y procesos).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::folders;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemSnapshot {
    pub captured_at_utc: String,
    pub boot_time_ms: Option<u64>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub process_count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotHistory {
    pub before: Option<SystemSnapshot>,
    pub after: Option<SystemSnapshot>,
}

pub fn load_snapshots() -> CoreResult<SnapshotHistory> {
    let path = snapshots_path()?;
    if !path.exists() {
        return Ok(SnapshotHistory::default());
    }
    let raw = std::fs::read_to_string(&path)
        .map_err(CoreError::sys("No se pudo leer snapshots.json: "))?;
    serde_json::from_str(&raw)
        .map_err(|e| CoreError::Validation(format!("snapshots.json inválido: {e}")))
}

pub fn save_snapshots(history: &SnapshotHistory) -> CoreResult<()> {
    let path = snapshots_path()?;
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(history)
        .map_err(|e| CoreError::Validation(format!("No se pudo serializar snapshots.json: {e}")))?;
    std::fs::write(&tmp, json)
        .map_err(CoreError::sys("No se pudo escribir snapshots.json.tmp: "))?;
    std::fs::rename(&tmp, &path)
        .map_err(CoreError::sys("No se pudo reemplazar snapshots.json: "))?;
    Ok(())
}

/// Captura la instantánea actual del sistema sin inventar datos faltantes.
pub fn capture_snapshot() -> CoreResult<SystemSnapshot> {
    let (ram_used_mb, ram_total_mb) = read_ram_usage_mb()?;
    let process_count = count_running_processes()?;
    let boot_time_ms = query_last_boot_time_ms();
    Ok(SystemSnapshot {
        captured_at_utc: now_epoch_label(),
        boot_time_ms,
        ram_used_mb,
        ram_total_mb,
        process_count,
    })
}

/// Registra instantánea `before` (si aún no existe o si se solicita reiniciar línea base).
pub fn record_before(reset: bool) -> CoreResult<SnapshotHistory> {
    let mut history = load_snapshots().unwrap_or_default();
    if reset || history.before.is_none() {
        history.before = Some(capture_snapshot()?);
        if reset {
            history.after = None;
        }
        save_snapshots(&history)?;
    }
    Ok(history)
}

/// Registra instantánea `after` tras aplicar optimizaciones.
pub fn record_after() -> CoreResult<SnapshotHistory> {
    let mut history = load_snapshots().unwrap_or_default();
    if history.before.is_none() {
        history.before = Some(capture_snapshot()?);
    }
    history.after = Some(capture_snapshot()?);
    save_snapshots(&history)?;
    Ok(history)
}

/// Consulta el último Evento 100 en `Microsoft-Windows-Diagnostics-Performance/Operational`.
/// Devuelve `None` si no existe el evento (nunca un valor inventado).
#[must_use]
pub fn query_last_boot_time_ms() -> Option<u64> {
    let wevtutil = folders::system32_dir()?.join("wevtutil.exe");
    let out = Command::new(&wevtutil)
        .args([
            "qe",
            "Microsoft-Windows-Diagnostics-Performance/Operational",
            "/q:*[System[(EventID=100)]]",
            "/c:1",
            "/rd:true",
            "/f:xml",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let xml = String::from_utf8_lossy(&out.stdout);
    parse_boot_time_ms(&xml)
}

#[must_use]
pub fn parse_boot_time_ms(xml: &str) -> Option<u64> {
    for pattern in ["Name='BootTime'>", "Name=\"BootTime\">"] {
        if let Some(pos) = xml.find(pattern) {
            let after = &xml[pos + pattern.len()..];
            if let Some(end) = after.find("</Data>")
                && let Ok(val) = after[..end].trim().parse::<u64>()
            {
                return Some(val);
            }
        }
    }
    None
}

fn snapshots_path() -> CoreResult<PathBuf> {
    let base = folders::local_app_data_dir()
        .ok_or_else(|| CoreError::system_tool_msg("No se pudo localizar LocalAppData"))?;
    let dir = base.join("OtterSwiss");
    std::fs::create_dir_all(&dir).map_err(CoreError::sys(
        "No se pudo crear el directorio de métricas: ",
    ))?;
    Ok(dir.join("snapshots.json"))
}

fn now_epoch_label() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("epoch:{secs}")
}

fn read_ram_usage_mb() -> CoreResult<(u64, u64)> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: u32::try_from(std::mem::size_of::<MEMORYSTATUSEX>())
            .map_err(|e| CoreError::Validation(format!("tamaño MEMORYSTATUSEX inválido: {e}")))?,
        ..Default::default()
    };
    // SAFETY: `mem.dwLength` está inicializado con el tamaño exacto de `MEMORYSTATUSEX`.
    unsafe { GlobalMemoryStatusEx(&raw mut mem) }
        .map_err(CoreError::sys("GlobalMemoryStatusEx falló: "))?;
    let total_mb = mem.ullTotalPhys / (1024 * 1024);
    let avail_mb = mem.ullAvailPhys / (1024 * 1024);
    let used_mb = total_mb.saturating_sub(avail_mb);
    Ok((used_mb, total_mb))
}

fn count_running_processes() -> CoreResult<u32> {
    // SAFETY: `TH32CS_SNAPPROCESS` con PID 0 toma una instantánea de procesos del sistema.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .map_err(CoreError::sys("CreateToolhelp32Snapshot falló: "))?;

    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(std::mem::size_of::<PROCESSENTRY32W>())
            .map_err(|e| CoreError::Validation(format!("tamaño PROCESSENTRY32W inválido: {e}")))?,
        ..Default::default()
    };
    let mut count: u32 = 0;
    // SAFETY: `snap` es un handle válido de snapshot y `entry.dwSize` está inicializado.
    if unsafe { Process32FirstW(snap, &raw mut entry) }.is_ok() {
        count = count.saturating_add(1);
        // SAFETY: `snap` y `entry` siguen siendo válidos durante la iteración.
        while unsafe { Process32NextW(snap, &raw mut entry) }.is_ok() {
            count = count.saturating_add(1);
        }
    }
    // SAFETY: `snap` es un handle válido que se cierra una sola vez.
    unsafe {
        let _ = CloseHandle(snap);
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_boot_time_from_event_100_xml() {
        let sample = "<Event><EventData><Data Name='BootStartTime'>2026-01-01</Data><Data Name='BootTime'>18420</Data></EventData></Event>";
        assert_eq!(parse_boot_time_ms(sample), Some(18420));

        let double_quoted =
            r#"<Event><EventData><Data Name="BootTime">9540</Data></EventData></Event>"#;
        assert_eq!(parse_boot_time_ms(double_quoted), Some(9540));
    }

    #[test]
    fn missing_boot_time_returns_none() {
        assert_eq!(parse_boot_time_ms(""), None);
        assert_eq!(parse_boot_time_ms("<Event/>"), None);
    }

    #[test]
    fn capture_snapshot_reads_live_ram_and_processes() {
        let snap = capture_snapshot().expect("snapshot válido");
        assert!(snap.ram_total_mb > 0);
        assert!(snap.process_count > 0);
    }
}
