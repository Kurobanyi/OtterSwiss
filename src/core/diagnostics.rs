//! Diagnóstico de arranque, cierres inesperados (últimos 30 días) y reporte de batería.
//! Módulo estrictamente de solo lectura salvo la generación del HTML oficial de `powercfg /batteryreport`.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::core::error::{CoreError, CoreResult};
use crate::core::optimize::metrics;
use crate::core::platform::folders;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashEventKind {
    KernelPower41,
    BugCheck1001,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashEventEntry {
    pub kind: CrashEventKind,
    pub timestamp_utc: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootCrashDiagnostics {
    pub last_boot_ms: Option<u64>,
    pub kernel_power_count: usize,
    pub bugcheck_count: usize,
    pub recent_events: Vec<CrashEventEntry>,
    pub has_battery: bool,
}

/// Detecta mediante `GetSystemPowerStatus` si el equipo cuenta con batería instalada.
#[must_use]
pub fn has_system_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` es una estructura válida en la pila pasada por puntero mutable.
    if unsafe { GetSystemPowerStatus(&raw mut status) }.is_err() {
        return false;
    }
    status.BatteryFlag != 255 && (status.BatteryFlag & 128) == 0
}

/// Lee los últimos 30 días de eventos Kernel-Power 41 y BugCheck 1001, más el último Evento 100.
pub fn run_boot_and_crash_diagnostics() -> CoreResult<BootCrashDiagnostics> {
    let last_boot_ms = metrics::query_last_boot_time_ms();
    let has_battery = has_system_battery();
    let wevtutil = folders::system32_dir()
        .ok_or_else(|| CoreError::system_tool_msg("No se pudo localizar System32"))?
        .join("wevtutil.exe");
    let query = "*[System[((EventID=41 and Provider[@Name='Microsoft-Windows-Kernel-Power']) or (EventID=1001 and Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'])) and TimeCreated[timediff(@SystemTime) <= 2592000000]]]";
    let out = Command::new(&wevtutil)
        .args([
            "qe",
            "System",
            &format!("/q:{query}"),
            "/c:40",
            "/rd:true",
            "/f:xml",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(CoreError::sys(
            "No se pudo consultar eventos System con wevtutil: ",
        ))?;

    let recent_events = if out.status.success() {
        let xml = String::from_utf8_lossy(&out.stdout);
        parse_crash_events_xml(&xml)
    } else {
        Vec::new()
    };

    let kernel_power_count = recent_events
        .iter()
        .filter(|e| e.kind == CrashEventKind::KernelPower41)
        .count();
    let bugcheck_count = recent_events
        .iter()
        .filter(|e| e.kind == CrashEventKind::BugCheck1001)
        .count();

    Ok(BootCrashDiagnostics {
        last_boot_ms,
        kernel_power_count,
        bugcheck_count,
        recent_events,
        has_battery,
    })
}

/// Genera un reporte HTML oficial de batería en la ruta indicada (`powercfg /batteryreport`).
pub fn generate_battery_report(dest: &Path) -> CoreResult<()> {
    if !has_system_battery() {
        return Err(CoreError::Validation(
            "No se detectó ninguna batería en este equipo.".to_string(),
        ));
    }
    let powercfg = folders::system32_dir()
        .ok_or_else(|| CoreError::power_msg("No se pudo localizar System32"))?
        .join("powercfg.exe");
    let dest_str = dest.to_string_lossy().into_owned();
    let out = Command::new(&powercfg)
        .args(["/batteryreport", "/output", &dest_str])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(CoreError::sys(
            "No se pudo ejecutar powercfg /batteryreport: ",
        ))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::power_msg(format!(
            "powercfg /batteryreport falló: {stderr}"
        )));
    }
    Ok(())
}

#[must_use]
pub fn parse_crash_events_xml(xml: &str) -> Vec<CrashEventEntry> {
    let mut events = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<Event") {
        let from_start = &rest[start..];
        let Some(end) = from_start.find("</Event>") else {
            break;
        };
        let block = &from_start[..end + "</Event>".len()];
        if let Some(entry) = parse_single_event_block(block) {
            events.push(entry);
        }
        rest = &from_start[end + "</Event>".len()..];
    }
    events
}

fn parse_single_event_block(block: &str) -> Option<CrashEventEntry> {
    let event_id = extract_tag_text(block, "EventID")?;
    let kind = match event_id.trim() {
        "41" => CrashEventKind::KernelPower41,
        "1001" => CrashEventKind::BugCheck1001,
        _ => return None,
    };
    let timestamp_utc = extract_attr(block, "SystemTime").unwrap_or_default();
    let detail = match kind {
        CrashEventKind::KernelPower41 => {
            let code = extract_data_named(block, "BugcheckCode").unwrap_or_else(|| "0".to_string());
            format!("Kernel-Power 41 (BugcheckCode={code})")
        }
        CrashEventKind::BugCheck1001 => {
            let param1 =
                extract_data_named(block, "param1").unwrap_or_else(|| "BugCheck".to_string());
            format!("BugCheck 1001 ({param1})")
        }
    };
    Some(CrashEventEntry {
        kind,
        timestamp_utc,
        detail,
    })
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let pos = xml.find(&open)?;
    let after_open = &xml[pos..];
    let gt = after_open.find('>')?;
    let content = &after_open[gt + 1..];
    let close = format!("</{tag}>");
    let end = content.find(&close)?;
    Some(content[..end].trim().to_string())
}

fn extract_attr(xml: &str, attr: &str) -> Option<String> {
    for quote in ['\'', '"'] {
        let pat = format!("{attr}={quote}");
        if let Some(pos) = xml.find(&pat) {
            let after = &xml[pos + pat.len()..];
            if let Some(end) = after.find(quote) {
                return Some(after[..end].to_string());
            }
        }
    }
    None
}

fn extract_data_named(xml: &str, name: &str) -> Option<String> {
    for quote in ['\'', '"'] {
        let pat = format!("Name={quote}{name}{quote}>");
        if let Some(pos) = xml.find(&pat) {
            let after = &xml[pos + pat.len()..];
            if let Some(end) = after.find("</Data>") {
                return Some(after[..end].trim().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kernel_power_and_bugcheck_events() {
        let sample = r#"
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Microsoft-Windows-Kernel-Power'/>
    <EventID>41</EventID>
    <TimeCreated SystemTime='2026-11-28T14:20:00Z'/>
  </System>
  <EventData>
    <Data Name='BugcheckCode'>239</Data>
  </EventData>
</Event>
<Event>
  <System>
    <Provider Name="Microsoft-Windows-WER-SystemErrorReporting"/>
    <EventID>1001</EventID>
    <TimeCreated SystemTime="2026-11-29T09:10:00Z"/>
  </System>
  <EventData>
    <Data Name="param1">0x000000ef (0x0, 0x0, 0x0, 0x0)</Data>
  </EventData>
</Event>"#;
        let parsed = parse_crash_events_xml(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].kind, CrashEventKind::KernelPower41);
        assert!(parsed[0].detail.contains("239"));
        assert_eq!(parsed[1].kind, CrashEventKind::BugCheck1001);
        assert!(parsed[1].detail.contains("0x000000ef"));
    }
}
