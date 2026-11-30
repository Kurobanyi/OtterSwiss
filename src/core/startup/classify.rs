//! Lógica pura de clasificación: parsing de líneas de comando, codec `StartupApproved` y detección de componentes críticos.

use std::path::{Path, PathBuf};

use crate::core::security::authenticode::SignatureTrust;
use crate::core::startup::{SafetyAdvice, SafetyReason, StartupOrigin};

const WINDOWS_EPOCH_DIFF_SECS: u64 = 11_644_473_600;

const CRITICAL_SERVICES: &[&str] = &[
    "audiodg",
    "audioendpointbuilder",
    "audiosrv",
    "bfe",
    "brokerinfrastructure",
    "coremessagingregistrar",
    "cryptsvc",
    "dcomlaunch",
    "dhcp",
    "dnscache",
    "eventlog",
    "fontcache",
    "gpsvc",
    "keyiso",
    "lsm",
    "mpssvc",
    "ncbservice",
    "netprofm",
    "nsi",
    "plugplay",
    "power",
    "profsvc",
    "rpcss",
    "samss",
    "schedule",
    "securityhealthservice",
    "sense",
    "staterepository",
    "systemeventsbroker",
    "themes",
    "timebrokersvc",
    "trustedinstaller",
    "userinit",
    "vaultsvc",
    "wdnissvc",
    "windefend",
    "wscsvc",
    "wuauserv",
];

const CRITICAL_BINARIES: &[&str] = &[
    "ctfmon.exe",
    "explorer.exe",
    "lsass.exe",
    "securityhealthsystray.exe",
    "services.exe",
    "svchost.exe",
    "userinit.exe",
    "wininit.exe",
    "winlogon.exe",
];

const SECURITY_PUBLISHER_KEYWORDS: &[&str] = &[
    "bitdefender",
    "crowdstrike",
    "eset",
    "kaspersky",
    "malwarebytes",
    "mcafee",
    "norton",
    "sentinelone",
    "sophos",
    "symantec",
    "trend micro",
    "windows defender",
];

const EXECUTABLE_EXTENSIONS: &[&str] = &[
    ".exe", ".com", ".bat", ".cmd", ".msc", ".dll", ".vbs", ".js", ".wsf", ".lnk",
];

/// Separa una línea de comandos de Windows en `(ejecutable, argumentos)` respetando comillas, espacios y Unicode.
pub fn parse_command_line(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), String::new());
    }

    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.find('"') {
            let exe = rest[..end_quote].trim().to_string();
            let args = rest[end_quote + 1..].trim().to_string();
            return (exe, args);
        }
        return (rest.trim().to_string(), String::new());
    }

    let lower = trimmed.to_ascii_lowercase();
    let mut best_split: Option<usize> = None;
    for ext in EXECUTABLE_EXTENSIONS {
        let mut search_from = 0;
        while let Some(rel_idx) = lower[search_from..].find(ext) {
            let end_idx = search_from + rel_idx + ext.len();
            let boundary_ok = trimmed[end_idx..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace());
            if boundary_ok && best_split.is_none_or(|prev| end_idx < prev) {
                best_split = Some(end_idx);
                break;
            }
            search_from = end_idx;
        }
    }

    if let Some(idx) = best_split {
        let exe = trimmed[..idx].trim().to_string();
        let args = trimmed[idx..].trim().to_string();
        return (exe, args);
    }

    match trimmed.split_once(char::is_whitespace) {
        Some((exe, args)) => (exe.trim().to_string(), args.trim().to_string()),
        None => (trimmed.to_string(), String::new()),
    }
}

/// Resuelve la ruta del ejecutable únicamente para inspección de firma en disco (solo lectura).
pub fn resolve_inspection_path(raw_exe: &str, system32: Option<&Path>) -> Option<PathBuf> {
    let cleaned = raw_exe.trim().trim_matches('"');
    if cleaned.is_empty() {
        return None;
    }

    let expanded = expand_known_vars_for_inspection(cleaned);
    let candidate = PathBuf::from(&expanded);
    if candidate.is_absolute() {
        return candidate.exists().then_some(candidate);
    }

    if !expanded.contains('\\')
        && !expanded.contains('/')
        && let Some(sys32) = system32
    {
        let sys_candidate = sys32.join(&expanded);
        if sys_candidate.exists() {
            return Some(sys_candidate);
        }
    }

    None
}

/// Decodifica el registro `REG_BINARY` de 12 bytes de `StartupApproved`.
/// Primer byte par (`0x02`, `0x04`, `0x06`) = habilitado; impar (`0x03`, `0x05`, `0x07`) = deshabilitado.
pub fn decode_startup_approved(bytes: &[u8]) -> Option<bool> {
    let first = *bytes.first()?;
    if bytes.len() < 12 {
        return None;
    }
    Some(first.is_multiple_of(2))
}

/// Codifica un valor `StartupApproved` de 12 bytes (`[estado(4), FILETIME_UTC(8)]`).
pub fn encode_startup_approved(activate: bool, windows_filetime_100ns: u64) -> [u8; 12] {
    let mut out = [0u8; 12];
    if activate {
        out[0] = 0x02;
    } else {
        out[0] = 0x03;
        out[4..12].copy_from_slice(&windows_filetime_100ns.to_le_bytes());
    }
    out
}

pub fn current_windows_filetime() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs().saturating_add(WINDOWS_EPOCH_DIFF_SECS)).saturating_mul(10_000_000))
        .unwrap_or(0)
}

/// Clasifica si un elemento de inicio debe marcarse como "No recomendado tocar".
pub fn classify_safety(
    origin: &StartupOrigin,
    exe_path: Option<&Path>,
    publisher: Option<&str>,
    trust: SignatureTrust,
) -> (SafetyAdvice, Option<SafetyReason>) {
    match origin {
        StartupOrigin::WindowsService { service_name, .. } => {
            let lower = service_name.to_ascii_lowercase();
            if CRITICAL_SERVICES.contains(&lower.as_str()) {
                return (
                    SafetyAdvice::DoNotTouch,
                    Some(SafetyReason::CriticalWindowsService),
                );
            }
            if let Some(path) = exe_path {
                let p_low = path.to_string_lossy().to_ascii_lowercase();
                if p_low.contains("\\windows\\system32\\drivers\\") {
                    return (SafetyAdvice::DoNotTouch, Some(SafetyReason::SystemDriver));
                }
            }
        }
        StartupOrigin::ScheduledTask { task_path, .. } => {
            let p_low = task_path.to_ascii_lowercase();
            if p_low.starts_with("\\microsoft\\windows\\") {
                return (
                    SafetyAdvice::DoNotTouch,
                    Some(SafetyReason::WindowsMaintenanceTask),
                );
            }
        }
        StartupOrigin::RegistryRun { .. } | StartupOrigin::StartupFolder { .. } => {
            if let Some(path) = exe_path {
                let file_low = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_ascii_lowercase)
                    .unwrap_or_default();
                let full_low = path.to_string_lossy().to_ascii_lowercase();
                if CRITICAL_BINARIES.contains(&file_low.as_str())
                    && (full_low.contains("\\windows\\system32\\")
                        || full_low.contains("\\windows\\")
                        || trust == SignatureTrust::SignedTrusted)
                {
                    return (
                        SafetyAdvice::DoNotTouch,
                        Some(SafetyReason::CoreWindowsComponent),
                    );
                }
            }
        }
    }

    if let Some(pub_name) = publisher {
        let pub_low = pub_name.to_ascii_lowercase();
        if SECURITY_PUBLISHER_KEYWORDS
            .iter()
            .any(|kw| pub_low.contains(kw))
        {
            return (
                SafetyAdvice::DoNotTouch,
                Some(SafetyReason::SecuritySoftware),
            );
        }
    }

    (SafetyAdvice::Normal, None)
}

fn expand_known_vars_for_inspection(input: &str) -> String {
    let mut out = input.to_string();
    let pairs = [
        "%SystemRoot%",
        "%WinDir%",
        "%ProgramFiles%",
        "%ProgramFiles(x86)%",
        "%ProgramW6432%",
        "%ProgramData%",
        "%LocalAppData%",
        "%AppData%",
        "%UserProfile%",
    ];
    for var in pairs {
        let key = var.trim_matches('%');
        if let Some(val) = std::env::var_os(key) {
            let val_str = val.to_string_lossy();
            out = replace_ascii_case_insensitive(&out, var, &val_str);
        }
    }
    out
}

fn replace_ascii_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    let h_low = haystack.to_ascii_lowercase();
    let n_low = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut last = 0;
    for (idx, _) in h_low.match_indices(&n_low) {
        result.push_str(&haystack[last..idx]);
        result.push_str(replacement);
        last = idx + needle.len();
    }
    result.push_str(&haystack[last..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::startup::{StartupRegHive, StartupRegView};

    #[test]
    fn parsea_comandos_con_comillas_espacios_y_unicode() {
        let (exe, args) =
            parse_command_line(r#""C:\Program Files\Mi Nutria\Señal App.exe" --tray --lang=es"#);
        assert_eq!(exe, r"C:\Program Files\Mi Nutria\Señal App.exe");
        assert_eq!(args, "--tray --lang=es");

        let (exe2, args2) =
            parse_command_line(r"C:\Program Files (x86)\Vendor\Agent Tool.exe /silent");
        assert_eq!(exe2, r"C:\Program Files (x86)\Vendor\Agent Tool.exe");
        assert_eq!(args2, "/silent");

        let (exe3, args3) = parse_command_line("rundll32.exe shell32.dll,Control_RunDLL");
        assert_eq!(exe3, "rundll32.exe");
        assert_eq!(args3, "shell32.dll,Control_RunDLL");
    }

    #[test]
    fn codec_startup_approved_es_reversible() {
        let enabled = encode_startup_approved(true, 123_456_789);
        assert_eq!(decode_startup_approved(&enabled), Some(true));
        assert_eq!(enabled, [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

        let disabled = encode_startup_approved(false, 133_000_000_000_000_000);
        assert_eq!(decode_startup_approved(&disabled), Some(false));
        assert_eq!(disabled[0], 0x03);
        assert_eq!(decode_startup_approved(&[0x02, 0x00]), None);
    }

    #[test]
    fn clasifica_criticos_y_terceros() {
        let svc = StartupOrigin::WindowsService {
            service_name: "WinDefend".into(),
            delayed: false,
        };
        assert_eq!(
            classify_safety(&svc, None, None, SignatureTrust::Unknown),
            (
                SafetyAdvice::DoNotTouch,
                Some(SafetyReason::CriticalWindowsService)
            )
        );

        let task = StartupOrigin::ScheduledTask {
            task_path: r"\Microsoft\Windows\Defrag\ScheduledDefrag".into(),
            trigger: crate::core::startup::TaskStartupTrigger::Boot,
        };
        assert_eq!(
            classify_safety(&task, None, None, SignatureTrust::Unknown),
            (
                SafetyAdvice::DoNotTouch,
                Some(SafetyReason::WindowsMaintenanceTask)
            )
        );

        let app = StartupOrigin::RegistryRun {
            hive: StartupRegHive::Hkcu,
            view: StartupRegView::Native64,
            is_run_once: false,
            value_name: "MiApp".into(),
        };
        let path = Path::new(r"C:\Users\Test\AppData\Local\MiApp\miapp.exe");
        assert_eq!(
            classify_safety(
                &app,
                Some(path),
                Some("MiApp Inc"),
                SignatureTrust::SignedTrusted
            ),
            (SafetyAdvice::Normal, None)
        );
    }
}
