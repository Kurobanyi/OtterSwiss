//! Enumeración segura de carpetas de inicio (usuario y común) evitando symlinks/junctions y TOCTOU,
//! con resolución nativa de accesos directos `.lnk` vía COM (`IShellLinkW` + `IPersistFile`).

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_FLAGS, FindClose,
    FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR};

use crate::core::error::CoreResult;
use crate::core::platform::folders::{common_startup_dir, startup_dir};
use crate::core::platform::registry::{RegHive, RegLocation, read_raw_value, write_raw_value};
use crate::core::platform::safe_fs::canonical_dos_path;
use crate::core::platform::wide::to_wide_null;
use crate::core::startup::backup::{
    BackupHive, BackupView, StartupBackupRecord, record_original_once,
};
use crate::core::startup::classify::{
    classify_safety, current_windows_filetime, encode_startup_approved, resolve_inspection_path,
};
use crate::core::startup::registry::read_approved_state;
use crate::core::startup::{
    StartupEntry, StartupOrigin, StartupScope, StartupState, inspect_binary_signature,
};

const APPROVED_FOLDER_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
const REG_BINARY_TYPE: u32 = 3;

struct FindHandle(HANDLE);

impl Drop for FindHandle {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE && !self.0.is_invalid() {
            // SAFETY: el handle proviene de `FindFirstFileExW` y solo se cierra aquí.
            let _ = unsafe { FindClose(self.0) };
        }
    }
}

struct ComApartmentGuard {
    should_uninit: bool,
}

impl ComApartmentGuard {
    fn init_sta() -> Self {
        // SAFETY: inicializa COM en el hilo de trabajo dedicado; `Drop` equilibrará con `CoUninitialize`.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComApartmentGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: emparejado con `CoInitializeEx` exitoso en el mismo hilo.
            unsafe { CoUninitialize() };
        }
    }
}

struct RawFolderItem {
    scope: StartupScope,
    file_name: String,
    item_path: PathBuf,
    is_lnk: bool,
}

pub(crate) fn enumerate_folder_entries(system32: Option<&Path>) -> CoreResult<Vec<StartupEntry>> {
    let mut raw_items = Vec::new();
    if let Some(dir) = startup_dir() {
        collect_folder_items(&dir, StartupScope::User, &mut raw_items);
    }
    if let Some(dir) = common_startup_dir() {
        collect_folder_items(&dir, StartupScope::Machine, &mut raw_items);
    }

    if raw_items.is_empty() {
        return Ok(Vec::new());
    }

    let resolved_targets = resolve_shortcuts_in_sta(raw_items);
    let mut entries = Vec::with_capacity(resolved_targets.len());

    for (item, target_cmd) in resolved_targets {
        let loc = scope_to_reg_location(item.scope);
        let state = read_approved_state(loc, APPROVED_FOLDER_SUBKEY, &item.file_name);
        let (raw_exe, arguments) = match target_cmd {
            Some((exe, args)) => (exe, args),
            None => (item.item_path.to_string_lossy().into_owned(), String::new()),
        };
        let command_raw = if arguments.is_empty() {
            raw_exe.clone()
        } else {
            format!("\"{raw_exe}\" {arguments}")
        };

        let executable_path = resolve_inspection_path(&raw_exe, system32);
        let sig = inspect_binary_signature(executable_path.as_deref());
        let display_name = item
            .item_path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&item.file_name)
            .to_string();

        let origin = StartupOrigin::StartupFolder {
            scope: item.scope,
            file_name: item.file_name.clone(),
            item_path: item.item_path.clone(),
        };
        let (safety, safety_reason) = classify_safety(
            &origin,
            executable_path.as_deref(),
            sig.publisher.as_deref(),
            sig.trust,
        );

        entries.push(StartupEntry {
            id: folder_id(item.scope, &item.file_name),
            name: display_name,
            command_raw,
            executable_path,
            arguments,
            publisher: sig.publisher,
            signature_trust: sig.trust,
            origin,
            scope: item.scope,
            state,
            safety,
            safety_reason,
            requires_elevation: item.scope == StartupScope::Machine,
            description: None,
        });
    }

    Ok(entries)
}

pub(crate) fn toggle_folder_entry(
    scope: StartupScope,
    file_name: &str,
    activate: bool,
) -> CoreResult<StartupState> {
    let loc = scope_to_reg_location(scope);
    loc.ensure_writable()?;

    // Patrón 6 de BUGS.md: si falla leer el valor previo, abortar.
    let prev = read_raw_value(loc, APPROVED_FOLDER_SUBKEY, file_name)?;
    let (had_previous, previous_raw) = match prev {
        Some(v) => (true, Some(v.bytes.into_owned())),
        None => (false, None),
    };

    record_original_once(
        scope,
        StartupBackupRecord::RegistryStartupApproved {
            key_id: folder_id(scope, file_name),
            hive: match scope {
                StartupScope::User => BackupHive::Hkcu,
                StartupScope::Machine => BackupHive::Hklm,
            },
            view: BackupView::Native,
            subkey: APPROVED_FOLDER_SUBKEY.to_string(),
            value_name: file_name.to_string(),
            had_previous,
            previous_raw,
        },
    )?;

    let encoded = encode_startup_approved(activate, current_windows_filetime());
    write_raw_value(
        loc,
        APPROVED_FOLDER_SUBKEY,
        file_name,
        REG_BINARY_TYPE,
        &encoded,
    )?;

    Ok(if activate {
        StartupState::Enabled
    } else {
        StartupState::Disabled
    })
}

fn collect_folder_items(dir: &Path, scope: StartupScope, out: &mut Vec<RawFolderItem>) {
    let Ok(canonical_dir) = canonical_dos_path(dir) else {
        return;
    };
    let pattern = canonical_dir.join("*");
    let pattern_w = to_wide_null(&pattern);
    let mut find_data = WIN32_FIND_DATAW::default();

    // SAFETY: `pattern_w` termina en NUL y `find_data` es válido para escritura; el handle queda en `FindHandle`.
    let Ok(raw_handle) = (unsafe {
        FindFirstFileExW(
            PCWSTR(pattern_w.as_ptr()),
            FindExInfoBasic,
            (&mut find_data as *mut WIN32_FIND_DATAW).cast::<c_void>(),
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_FLAGS(0),
        )
    }) else {
        return;
    };
    let handle = FindHandle(raw_handle);

    loop {
        let file_name = from_wide_slice(&find_data.cFileName);
        let attrs = find_data.dwFileAttributes;
        let is_dot = file_name == "." || file_name == "..";
        let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY.0) != 0;
        let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0;
        let is_desktop_ini = file_name.eq_ignore_ascii_case("desktop.ini");

        if !is_dot && !is_dir && !is_reparse && !is_desktop_ini && !file_name.is_empty() {
            let item_path = canonical_dir.join(&file_name);
            let is_lnk = item_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            out.push(RawFolderItem {
                scope,
                file_name,
                item_path,
                is_lnk,
            });
        }

        // SAFETY: `handle.0` está abierto y `find_data` es válido.
        match unsafe { FindNextFileW(handle.0, &mut find_data) } {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => break,
            Err(_) => break,
        }
    }
}

fn resolve_shortcuts_in_sta(
    items: Vec<RawFolderItem>,
) -> Vec<(RawFolderItem, Option<(String, String)>)> {
    let handle = std::thread::spawn(move || {
        let _com = ComApartmentGuard::init_sta();
        items
            .into_iter()
            .map(|item| {
                let target = if item.is_lnk {
                    resolve_single_lnk(&item.item_path)
                } else {
                    None
                };
                (item, target)
            })
            .collect::<Vec<_>>()
    });
    handle.join().unwrap_or_default()
}

fn resolve_single_lnk(lnk_path: &Path) -> Option<(String, String)> {
    // SAFETY: ejecutado en hilo con apartamento COM inicializado (`ComApartmentGuard`).
    let link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let persist: IPersistFile = link.cast().ok()?;
    let path_w = to_wide_null(lnk_path);
    // SAFETY: `path_w` es una ruta válida terminada en NUL.
    unsafe { persist.Load(PCWSTR(path_w.as_ptr()), STGM_READ) }.ok()?;

    let mut target_buf = [0u16; 1024];
    let mut find_data = WIN32_FIND_DATAW::default();
    // SAFETY: `target_buf` tiene capacidad fija de 1024 UTF-16 y `find_data` es válido.
    unsafe { link.GetPath(&mut target_buf, &mut find_data, 0) }.ok()?;
    let target = from_wide_slice(&target_buf);
    if target.is_empty() {
        return None;
    }

    let mut args_buf = [0u16; 1024];
    // SAFETY: `args_buf` tiene capacidad fija de 1024 UTF-16.
    let args = if unsafe { link.GetArguments(&mut args_buf) }.is_ok() {
        from_wide_slice(&args_buf)
    } else {
        String::new()
    };

    Some((target, args))
}

fn from_wide_slice(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

fn scope_to_reg_location(scope: StartupScope) -> RegLocation {
    match scope {
        StartupScope::User => RegLocation::native(RegHive::Hkcu),
        StartupScope::Machine => RegLocation::native(RegHive::Hklm),
    }
}

fn folder_id(scope: StartupScope, file_name: &str) -> String {
    let s = match scope {
        StartupScope::User => "user",
        StartupScope::Machine => "machine",
    };
    format!("folder:{s}:{}", file_name.to_ascii_lowercase())
}
