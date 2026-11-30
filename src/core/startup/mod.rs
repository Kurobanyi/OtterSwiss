//! Gestor de programas de inicio de Windows: enumeración read-only, vista previa (dry run),
//! activación/desactivación no destructiva, respaldo atómico y reversión.

pub mod backup;
pub mod classify;
pub mod folder;
pub mod registry;
pub mod services;
pub mod tasks;

use std::collections::HashSet;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HANDLE;

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::folders::system32_dir;
use crate::core::platform::safe_fs::open_verified_file_read;
use crate::core::security::authenticode::{
    AuthenticodeInspection, SignatureTrust, inspect_authenticode_on_handle,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupScope {
    User,
    Machine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupRegHive {
    Hkcu,
    Hklm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupRegView {
    Native64,
    Wow64_32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStartupTrigger {
    Boot,
    Logon,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupOrigin {
    RegistryRun {
        hive: StartupRegHive,
        view: StartupRegView,
        is_run_once: bool,
        value_name: String,
    },
    StartupFolder {
        scope: StartupScope,
        file_name: String,
        item_path: PathBuf,
    },
    ScheduledTask {
        task_path: String,
        trigger: TaskStartupTrigger,
    },
    WindowsService {
        service_name: String,
        delayed: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupState {
    Enabled,
    Disabled,
    DelayedAutoStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyAdvice {
    Normal,
    DoNotTouch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyReason {
    CriticalWindowsService,
    SystemDriver,
    WindowsMaintenanceTask,
    CoreWindowsComponent,
    SecuritySoftware,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command_raw: String,
    pub executable_path: Option<PathBuf>,
    pub arguments: String,
    pub publisher: Option<String>,
    pub signature_trust: SignatureTrust,
    pub origin: StartupOrigin,
    pub scope: StartupScope,
    pub state: StartupState,
    pub safety: SafetyAdvice,
    pub safety_reason: Option<SafetyReason>,
    pub requires_elevation: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupDryRun {
    pub entry_id: String,
    pub entry_name: String,
    pub target_enable: bool,
    pub mechanism: StartupMechanism,
    pub target_detail: String,
    pub current_state: StartupState,
    pub next_state: StartupState,
    pub requires_elevation: bool,
    pub is_critical_warning: bool,
    pub safety_reason: Option<SafetyReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupMechanism {
    StartupApprovedRegistry,
    StartupApprovedFolder,
    RunOnceBackup,
    RunOnceRestore,
    TaskSchedulerCom,
    ServiceControlManager,
}

#[derive(Debug, Clone, Default)]
pub struct StartupRollbackReport {
    pub restored: usize,
    pub failed_items: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StartupScanResult {
    pub entries: Vec<StartupEntry>,
    pub warnings: Vec<String>,
}

/// Enumera todas las fuentes de inicio (Registro Run/RunOnce, carpetas Startup,
/// Programador de tareas y Servicios automáticos) en modo solo lectura.
pub fn scan_startup_entries() -> StartupScanResult {
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    let sys32 = system32_dir();

    match registry::enumerate_registry_entries(sys32.as_deref()) {
        Ok(items) => entries.extend(items),
        Err(e) => warnings.push(format!("Registro: {e}")),
    }

    match folder::enumerate_folder_entries(sys32.as_deref()) {
        Ok(items) => entries.extend(items),
        Err(e) => warnings.push(format!("Carpetas de inicio: {e}")),
    }

    match tasks::enumerate_startup_tasks(sys32.as_deref()) {
        Ok(items) => entries.extend(items),
        Err(e) => warnings.push(format!("Tareas programadas: {e}")),
    }

    let backed_up_services = backup::backed_up_service_names();
    match services::enumerate_startup_services(&backed_up_services, sys32.as_deref()) {
        Ok(items) => entries.extend(items),
        Err(e) => warnings.push(format!("Servicios: {e}")),
    }

    let mut seen_ids = HashSet::with_capacity(entries.len());
    entries.retain(|item| seen_ids.insert(item.id.clone()));

    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });

    StartupScanResult { entries, warnings }
}

/// Calcula sin efectos secundarios el plan de cambio (dry run) para mostrarlo al usuario antes de confirmar.
pub fn preview_toggle(item: &StartupEntry, activate: bool) -> StartupDryRun {
    let (mechanism, target_detail) = match &item.origin {
        StartupOrigin::RegistryRun {
            hive,
            view,
            is_run_once: true,
            value_name,
        } => (
            if activate {
                StartupMechanism::RunOnceRestore
            } else {
                StartupMechanism::RunOnceBackup
            },
            format!(
                "{}\\{}",
                registry::run_key_label(*hive, *view, true),
                value_name
            ),
        ),
        StartupOrigin::RegistryRun {
            hive,
            view,
            is_run_once: false,
            value_name,
        } => (
            StartupMechanism::StartupApprovedRegistry,
            format!(
                "{}\\{}",
                registry::startup_approved_run_label(*hive, *view),
                value_name
            ),
        ),
        StartupOrigin::StartupFolder {
            scope, file_name, ..
        } => (
            StartupMechanism::StartupApprovedFolder,
            format!(
                "{}\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder\\{}",
                if *scope == StartupScope::User {
                    "HKCU"
                } else {
                    "HKLM"
                },
                file_name
            ),
        ),
        StartupOrigin::ScheduledTask { task_path, .. } => {
            (StartupMechanism::TaskSchedulerCom, task_path.clone())
        }
        StartupOrigin::WindowsService { service_name, .. } => (
            StartupMechanism::ServiceControlManager,
            service_name.clone(),
        ),
    };

    let next_state = if activate {
        match &item.origin {
            StartupOrigin::WindowsService { delayed: true, .. } => StartupState::DelayedAutoStart,
            _ => StartupState::Enabled,
        }
    } else {
        StartupState::Disabled
    };

    StartupDryRun {
        entry_id: item.id.clone(),
        entry_name: item.name.clone(),
        target_enable: activate,
        mechanism,
        target_detail,
        current_state: item.state,
        next_state,
        requires_elevation: item.requires_elevation,
        is_critical_warning: item.safety == SafetyAdvice::DoNotTouch,
        safety_reason: item.safety_reason,
    }
}

/// Activa o desactiva una entrada de inicio guardando respaldo atómico previo.
pub fn apply_toggle(item: &StartupEntry, activate: bool) -> CoreResult<StartupState> {
    if item.requires_elevation {
        elevation::require_elevated("Modificar este elemento de inicio del equipo")?;
    } else if item.scope == StartupScope::User && elevation::shell_user_differs() {
        return Err(CoreError::SystemTool {
            message: "No se modifican entradas del usuario cuando OtterSwiss se ejecutó elevado con otra cuenta (SYS-24)".to_string(),
            source: Some(Box::new(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "shell user differs",
            ))),
        });
    }

    match &item.origin {
        StartupOrigin::RegistryRun {
            hive,
            view,
            is_run_once,
            value_name,
        } => registry::toggle_registry_entry(*hive, *view, *is_run_once, value_name, activate),
        StartupOrigin::StartupFolder {
            scope, file_name, ..
        } => folder::toggle_folder_entry(*scope, file_name, activate),
        StartupOrigin::ScheduledTask { task_path, .. } => {
            tasks::toggle_task_entry(task_path, item.scope, activate)
        }
        StartupOrigin::WindowsService { service_name, .. } => {
            services::toggle_service_entry(service_name, activate)
        }
    }
}

/// Revierte todos los cambios accesibles desde el contexto actual (usuario y, si está elevado, equipo).
pub fn rollback_accessible() -> StartupRollbackReport {
    backup::rollback_accessible()
}

/// Revierte únicamente los cambios de ámbito equipo (usado por `rollback::revert_all_changes`).
pub fn rollback_machine_only() -> StartupRollbackReport {
    backup::rollback_machine_only()
}

pub fn has_any_accessible_backup() -> bool {
    backup::has_user_backup()
        || (matches!(elevation::is_elevated(), Ok(true)) && backup::has_machine_backup())
}

pub fn has_machine_backup() -> bool {
    backup::has_machine_backup()
}

pub(crate) fn inspect_binary_signature(path: Option<&Path>) -> AuthenticodeInspection {
    let Some(p) = path else {
        return AuthenticodeInspection {
            trust: SignatureTrust::Unknown,
            publisher: None,
        };
    };
    let Ok((file, _info)) = open_verified_file_read(p, false, None) else {
        return AuthenticodeInspection {
            trust: SignatureTrust::Unknown,
            publisher: None,
        };
    };
    let handle = HANDLE(file.as_raw_handle());
    inspect_authenticode_on_handle(p, handle)
}
