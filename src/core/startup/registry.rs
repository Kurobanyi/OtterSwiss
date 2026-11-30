//! Enumeración y toggle de claves de inicio en el Registro (`Run`, `RunOnce`, vista de 32 bits y `StartupApproved`).

use std::path::Path;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::registry::{
    RegHive, RegLocation, RegView, delete_value_if_present, read_raw_value, reg_type_to_u32,
    write_raw_value,
};
use crate::core::startup::backup::{
    BackupHive, BackupView, StartupBackupRecord, backed_up_run_once_entries, pop_run_once_record,
    record_original_once,
};
use crate::core::startup::classify::{
    classify_safety, current_windows_filetime, decode_startup_approved, encode_startup_approved,
    parse_command_line, resolve_inspection_path,
};
use crate::core::startup::{
    StartupEntry, StartupOrigin, StartupRegHive, StartupRegView, StartupScope, StartupState,
    inspect_binary_signature,
};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_ONCE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
const APPROVED_RUN_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APPROVED_RUN32_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";
const REG_BINARY_TYPE: u32 = 3;

pub(crate) fn enumerate_registry_entries(system32: Option<&Path>) -> CoreResult<Vec<StartupEntry>> {
    let mut entries = Vec::new();
    let targets = [
        (StartupRegHive::Hkcu, StartupRegView::Native64, false),
        (StartupRegHive::Hkcu, StartupRegView::Native64, true),
        (StartupRegHive::Hklm, StartupRegView::Native64, false),
        (StartupRegHive::Hklm, StartupRegView::Native64, true),
        (StartupRegHive::Hklm, StartupRegView::Wow64_32, false),
        (StartupRegHive::Hklm, StartupRegView::Wow64_32, true),
    ];

    for (hive, view, is_run_once) in targets {
        read_run_location(hive, view, is_run_once, system32, &mut entries);
    }

    append_backed_up_run_once(StartupScope::User, system32, &mut entries);
    if matches!(elevation::is_elevated(), Ok(true)) {
        append_backed_up_run_once(StartupScope::Machine, system32, &mut entries);
    }

    Ok(entries)
}

pub(crate) fn toggle_registry_entry(
    hive: StartupRegHive,
    view: StartupRegView,
    is_run_once: bool,
    value_name: &str,
    activate: bool,
) -> CoreResult<StartupState> {
    let scope = hive_to_scope(hive);
    let loc = to_reg_location(hive, view);
    loc.ensure_writable()?;

    if is_run_once {
        return toggle_run_once_entry(hive, view, scope, loc, value_name, activate);
    }

    let approved_subkey = approved_subkey_for_view(view);
    // Patrón 6 de BUGS.md: si falla leer el estado previo, abortar sin asumir ausente.
    let prev = read_raw_value(loc, approved_subkey, value_name)?;
    let (had_previous, previous_raw) = match prev {
        Some(v) => (true, Some(v.bytes.into_owned())),
        None => (false, None),
    };

    record_original_once(
        scope,
        StartupBackupRecord::RegistryStartupApproved {
            key_id: registry_id(hive, view, false, value_name),
            hive: to_backup_hive(hive),
            view: to_backup_view(view),
            subkey: approved_subkey.to_string(),
            value_name: value_name.to_string(),
            had_previous,
            previous_raw,
        },
    )?;

    let encoded = encode_startup_approved(activate, current_windows_filetime());
    write_raw_value(loc, approved_subkey, value_name, REG_BINARY_TYPE, &encoded)?;

    Ok(if activate {
        StartupState::Enabled
    } else {
        StartupState::Disabled
    })
}

pub(crate) fn run_key_label(
    hive: StartupRegHive,
    view: StartupRegView,
    is_run_once: bool,
) -> String {
    let h = match hive {
        StartupRegHive::Hkcu => "HKCU",
        StartupRegHive::Hklm => "HKLM",
    };
    let tail = if is_run_once { "RunOnce" } else { "Run" };
    match view {
        StartupRegView::Native64 => {
            format!(r"{h}\Software\Microsoft\Windows\CurrentVersion\{tail}")
        }
        StartupRegView::Wow64_32 => {
            format!(r"{h}\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\{tail}")
        }
    }
}

pub(crate) fn startup_approved_run_label(hive: StartupRegHive, view: StartupRegView) -> String {
    let h = match hive {
        StartupRegHive::Hkcu => "HKCU",
        StartupRegHive::Hklm => "HKLM",
    };
    let tail = match view {
        StartupRegView::Native64 => "Run",
        StartupRegView::Wow64_32 => "Run32",
    };
    format!(r"{h}\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{tail}")
}

fn read_run_location(
    hive: StartupRegHive,
    view: StartupRegView,
    is_run_once: bool,
    system32: Option<&Path>,
    out: &mut Vec<StartupEntry>,
) {
    let subkey = if is_run_once {
        RUN_ONCE_SUBKEY
    } else {
        RUN_SUBKEY
    };
    let loc = to_reg_location(hive, view);
    let Some(key) = open_read_key(loc, subkey) else {
        return;
    };

    for item in key.enum_values().flatten() {
        let (value_name, val) = item;
        if value_name.is_empty() {
            continue;
        }
        let command_raw = decode_reg_string(&val.bytes);
        if command_raw.is_empty() {
            continue;
        }
        let state = if is_run_once {
            StartupState::Enabled
        } else {
            read_approved_state(loc, approved_subkey_for_view(view), &value_name)
        };
        out.push(build_entry(
            hive,
            view,
            is_run_once,
            value_name,
            command_raw,
            state,
            system32,
        ));
    }
}

fn append_backed_up_run_once(
    scope: StartupScope,
    system32: Option<&Path>,
    out: &mut Vec<StartupEntry>,
) {
    for rec in backed_up_run_once_entries(scope) {
        let StartupBackupRecord::RegistryRunOnce {
            key_id,
            hive,
            view,
            value_name,
            original_data,
            ..
        } = rec
        else {
            continue;
        };
        if out.iter().any(|e| e.id == key_id) {
            continue;
        }
        let reg_hive = match hive {
            BackupHive::Hkcu => StartupRegHive::Hkcu,
            BackupHive::Hklm => StartupRegHive::Hklm,
        };
        let reg_view = match view {
            BackupView::Native => StartupRegView::Native64,
            BackupView::Wow64_32 => StartupRegView::Wow64_32,
        };
        let command_raw = decode_reg_string(&original_data);
        out.push(build_entry(
            reg_hive,
            reg_view,
            true,
            value_name,
            command_raw,
            StartupState::Disabled,
            system32,
        ));
    }
}

fn toggle_run_once_entry(
    hive: StartupRegHive,
    view: StartupRegView,
    scope: StartupScope,
    loc: RegLocation,
    value_name: &str,
    activate: bool,
) -> CoreResult<StartupState> {
    let key_id = registry_id(hive, view, true, value_name);
    if activate {
        let rec = pop_run_once_record(scope, &key_id)?.ok_or_else(|| {
            CoreError::backup_msg(format!("Sin respaldo RunOnce para {value_name}"))
        })?;
        let StartupBackupRecord::RegistryRunOnce {
            original_kind,
            original_data,
            ..
        } = rec
        else {
            return Err(CoreError::Validation(
                "Tipo de respaldo RunOnce inesperado".into(),
            ));
        };
        write_raw_value(
            loc,
            RUN_ONCE_SUBKEY,
            value_name,
            original_kind,
            &original_data,
        )?;
        Ok(StartupState::Enabled)
    } else {
        let current = read_raw_value(loc, RUN_ONCE_SUBKEY, value_name)?.ok_or_else(|| {
            CoreError::Validation(format!("La entrada RunOnce '{value_name}' ya no existe"))
        })?;
        record_original_once(
            scope,
            StartupBackupRecord::RegistryRunOnce {
                key_id,
                hive: to_backup_hive(hive),
                view: to_backup_view(view),
                subkey: RUN_ONCE_SUBKEY.to_string(),
                value_name: value_name.to_string(),
                original_kind: reg_type_to_u32(&current.vtype),
                original_data: current.bytes.into_owned(),
            },
        )?;
        delete_value_if_present(loc, RUN_ONCE_SUBKEY, value_name)?;
        Ok(StartupState::Disabled)
    }
}

fn build_entry(
    hive: StartupRegHive,
    view: StartupRegView,
    is_run_once: bool,
    value_name: String,
    command_raw: String,
    state: StartupState,
    system32: Option<&Path>,
) -> StartupEntry {
    let (raw_exe, arguments) = parse_command_line(&command_raw);
    let executable_path = resolve_inspection_path(&raw_exe, system32);
    let sig = inspect_binary_signature(executable_path.as_deref());
    let scope = hive_to_scope(hive);
    let origin = StartupOrigin::RegistryRun {
        hive,
        view,
        is_run_once,
        value_name: value_name.clone(),
    };
    let (safety, safety_reason) = classify_safety(
        &origin,
        executable_path.as_deref(),
        sig.publisher.as_deref(),
        sig.trust,
    );

    StartupEntry {
        id: registry_id(hive, view, is_run_once, &value_name),
        name: value_name,
        command_raw,
        executable_path,
        arguments,
        publisher: sig.publisher,
        signature_trust: sig.trust,
        origin,
        scope,
        state,
        safety,
        safety_reason,
        requires_elevation: scope == StartupScope::Machine,
        description: None,
    }
}

pub(crate) fn read_approved_state(
    loc: RegLocation,
    approved_subkey: &str,
    value_name: &str,
) -> StartupState {
    match read_raw_value(loc, approved_subkey, value_name) {
        Ok(Some(val)) => match decode_startup_approved(&val.bytes) {
            Some(false) => StartupState::Disabled,
            _ => StartupState::Enabled,
        },
        _ => StartupState::Enabled,
    }
}

fn open_read_key(loc: RegLocation, subkey: &str) -> Option<RegKey> {
    let root = match loc.hive {
        RegHive::Hkcu => RegKey::predef(HKEY_CURRENT_USER),
        RegHive::Hklm => RegKey::predef(HKEY_LOCAL_MACHINE),
    };
    let flags = match loc.view {
        RegView::Native => KEY_READ,
        RegView::Wow64_32 => KEY_READ | KEY_WOW64_32KEY,
    };
    root.open_subkey_with_flags(subkey, flags).ok()
}

fn decode_reg_string(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let words: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|&w| w != 0)
        .collect();
    String::from_utf16_lossy(&words).trim().to_string()
}

fn registry_id(
    hive: StartupRegHive,
    view: StartupRegView,
    is_run_once: bool,
    value_name: &str,
) -> String {
    let h = match hive {
        StartupRegHive::Hkcu => "hkcu",
        StartupRegHive::Hklm => "hklm",
    };
    let v = match view {
        StartupRegView::Native64 => "64",
        StartupRegView::Wow64_32 => "32",
    };
    let k = if is_run_once { "runonce" } else { "run" };
    format!("reg:{h}:{v}:{k}:{}", value_name.to_ascii_lowercase())
}

fn approved_subkey_for_view(view: StartupRegView) -> &'static str {
    match view {
        StartupRegView::Native64 => APPROVED_RUN_SUBKEY,
        StartupRegView::Wow64_32 => APPROVED_RUN32_SUBKEY,
    }
}

fn hive_to_scope(hive: StartupRegHive) -> StartupScope {
    match hive {
        StartupRegHive::Hkcu => StartupScope::User,
        StartupRegHive::Hklm => StartupScope::Machine,
    }
}

fn to_reg_location(hive: StartupRegHive, view: StartupRegView) -> RegLocation {
    RegLocation {
        hive: match hive {
            StartupRegHive::Hkcu => RegHive::Hkcu,
            StartupRegHive::Hklm => RegHive::Hklm,
        },
        view: match view {
            StartupRegView::Native64 => RegView::Native,
            StartupRegView::Wow64_32 => RegView::Wow64_32,
        },
    }
}

fn to_backup_hive(hive: StartupRegHive) -> BackupHive {
    match hive {
        StartupRegHive::Hkcu => BackupHive::Hkcu,
        StartupRegHive::Hklm => BackupHive::Hklm,
    }
}

fn to_backup_view(view: StartupRegView) -> BackupView {
    match view {
        StartupRegView::Native64 => BackupView::Native,
        StartupRegView::Wow64_32 => BackupView::Wow64_32,
    }
}
