//! Respaldo atómico separado por ámbito (usuario vs. equipo) para el Gestor de Inicio.
//! Patrón 4 de BUGS.md: valida cada entrada del JSON antes de aplicarla como administrador.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::System::Services::SERVICE_CHANGE_CONFIG;

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::folders::local_app_data_dir;
use crate::core::platform::handles::ScHandle;
use crate::core::platform::json_file::{read_backup, write_backup};
use crate::core::platform::registry::{
    HKCU_OTHER_ACCOUNT, RegHive, RegLocation, RegView, delete_value_if_present, write_raw_value,
};
use crate::core::platform::safe_fs::{
    canonical_dos_path, delete_verified_file, path_is_strictly_under,
};
use crate::core::platform::services::{open_service, set_service_start_type};
use crate::core::security::data_dir::ensure_admin_only_data_dir;
use crate::core::startup::{StartupRollbackReport, StartupScope};

const BACKUP_VERSION: u32 = 1;
const MAX_BACKUP_BYTES: u64 = 1024 * 1024;
const USER_BACKUP_FILE: &str = "startup_user_backup.json";
const MACHINE_BACKUP_FILE: &str = "startup_machine_backup.json";
const REG_BINARY_TYPE: u32 = 3;

const ALLOWED_APPROVED_SUBKEYS: &[&str] = &[
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
];
const RUN_ONCE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BackupHive {
    Hkcu,
    Hklm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BackupView {
    Native,
    Wow64_32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind")]
pub(crate) enum StartupBackupRecord {
    RegistryStartupApproved {
        key_id: String,
        hive: BackupHive,
        view: BackupView,
        subkey: String,
        value_name: String,
        had_previous: bool,
        previous_raw: Option<Vec<u8>>,
    },
    RegistryRunOnce {
        key_id: String,
        hive: BackupHive,
        view: BackupView,
        subkey: String,
        value_name: String,
        original_kind: u32,
        original_data: Vec<u8>,
    },
    ScheduledTask {
        key_id: String,
        task_path: String,
        was_enabled: bool,
    },
    WindowsService {
        key_id: String,
        service_name: String,
        previous_start_type: u32,
        previous_delayed: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StartupBackupFile {
    pub version: u32,
    pub records: Vec<StartupBackupRecord>,
}

impl Default for StartupBackupFile {
    fn default() -> Self {
        Self {
            version: BACKUP_VERSION,
            records: Vec::new(),
        }
    }
}

impl StartupBackupRecord {
    pub fn key_id(&self) -> &str {
        match self {
            Self::RegistryStartupApproved { key_id, .. }
            | Self::RegistryRunOnce { key_id, .. }
            | Self::ScheduledTask { key_id, .. }
            | Self::WindowsService { key_id, .. } => key_id,
        }
    }
}

/// Registra el estado original de un ítem si aún no tiene entrada en el respaldo (preserva el estado inicial real).
pub(crate) fn record_original_once(
    scope: StartupScope,
    record: StartupBackupRecord,
) -> CoreResult<()> {
    validate_record(&record, scope)?;
    let path = backup_path_for_scope(scope)?;
    let mut file: StartupBackupFile = read_backup(
        &path,
        MAX_BACKUP_BYTES,
        "no se modifica la entrada de inicio para proteger el respaldo",
    )?
    .unwrap_or_default();

    if file.records.iter().any(|r| r.key_id() == record.key_id()) {
        return Ok(());
    }
    file.records.push(record);
    write_backup(&path, &file)
}

pub(crate) fn pop_run_once_record(
    scope: StartupScope,
    key_id: &str,
) -> CoreResult<Option<StartupBackupRecord>> {
    let path = backup_path_for_scope(scope)?;
    let Some(mut file) = read_backup::<StartupBackupFile>(
        &path,
        MAX_BACKUP_BYTES,
        "no se pudo leer el respaldo RunOnce",
    )?
    else {
        return Ok(None);
    };

    let Some(pos) = file.records.iter().position(|r| r.key_id() == key_id) else {
        return Ok(None);
    };
    let rec = file.records.remove(pos);
    if file.records.is_empty() {
        let _ = remove_backup_file(&path);
    } else {
        write_backup(&path, &file)?;
    }
    Ok(Some(rec))
}

pub(crate) fn backed_up_run_once_entries(scope: StartupScope) -> Vec<StartupBackupRecord> {
    let Ok(path) = backup_path_for_scope(scope) else {
        return Vec::new();
    };
    let Ok(Some(file)) =
        read_backup::<StartupBackupFile>(&path, MAX_BACKUP_BYTES, "solo lectura de respaldo")
    else {
        return Vec::new();
    };
    file.records
        .into_iter()
        .filter(|r| matches!(r, StartupBackupRecord::RegistryRunOnce { .. }))
        .collect()
}

pub(crate) fn backed_up_service_names() -> HashSet<String> {
    if !matches!(elevation::is_elevated(), Ok(true)) {
        return HashSet::new();
    }
    let Ok(path) = backup_path_for_scope(StartupScope::Machine) else {
        return HashSet::new();
    };
    let Ok(Some(file)) =
        read_backup::<StartupBackupFile>(&path, MAX_BACKUP_BYTES, "solo lectura de respaldo")
    else {
        return HashSet::new();
    };
    file.records
        .into_iter()
        .filter_map(|r| match r {
            StartupBackupRecord::WindowsService { service_name, .. } => {
                Some(service_name.to_ascii_lowercase())
            }
            _ => None,
        })
        .collect()
}

pub fn has_user_backup() -> bool {
    let Ok(dir) = user_backup_dir() else {
        return false;
    };
    dir.join(USER_BACKUP_FILE).exists()
}

pub fn has_machine_backup() -> bool {
    let Ok(dir) = ensure_admin_only_data_dir() else {
        return false;
    };
    dir.join(MACHINE_BACKUP_FILE).exists()
}

pub fn rollback_accessible() -> StartupRollbackReport {
    let mut report = StartupRollbackReport::default();
    if has_user_backup() && !elevation::shell_user_differs() {
        let user_rb = rollback_scope(StartupScope::User);
        report.restored += user_rb.restored;
        report.failed_items.extend(user_rb.failed_items);
    }
    if matches!(elevation::is_elevated(), Ok(true)) && has_machine_backup() {
        let machine_rb = rollback_scope(StartupScope::Machine);
        report.restored += machine_rb.restored;
        report.failed_items.extend(machine_rb.failed_items);
    }
    report
}

pub fn rollback_machine_only() -> StartupRollbackReport {
    if !matches!(elevation::is_elevated(), Ok(true)) {
        return StartupRollbackReport {
            restored: 0,
            failed_items: vec!["Se requieren permisos de administrador".to_string()],
        };
    }
    rollback_scope(StartupScope::Machine)
}

fn rollback_scope(scope: StartupScope) -> StartupRollbackReport {
    let mut report = StartupRollbackReport::default();
    let path = match backup_path_for_scope(scope) {
        Ok(p) => p,
        Err(e) => {
            report.failed_items.push(e.to_string());
            return report;
        }
    };

    let file: StartupBackupFile = match read_backup(
        &path,
        MAX_BACKUP_BYTES,
        "no se puede revertir con seguridad",
    ) {
        Ok(Some(f)) => f,
        Ok(None) => return report,
        Err(e) => {
            report.failed_items.push(e.to_string());
            return report;
        }
    };

    let mut remaining = Vec::new();
    for rec in file.records {
        if let Err(e) = validate_record(&rec, scope).and_then(|()| apply_backup_record(&rec)) {
            report.failed_items.push(format!("{}: {e}", rec.key_id()));
            remaining.push(rec);
        } else {
            report.restored += 1;
        }
    }

    if remaining.is_empty() {
        if let Err(e) = remove_backup_file(&path) {
            report
                .failed_items
                .push(format!("No se pudo limpiar {}: {e}", path.display()));
        }
    } else if let Err(e) = write_backup(
        &path,
        &StartupBackupFile {
            version: BACKUP_VERSION,
            records: remaining,
        },
    ) {
        report
            .failed_items
            .push(format!("No se pudo actualizar el respaldo: {e}"));
    }

    report
}

fn apply_backup_record(rec: &StartupBackupRecord) -> CoreResult<()> {
    match rec {
        StartupBackupRecord::RegistryStartupApproved {
            hive,
            view,
            subkey,
            value_name,
            had_previous,
            previous_raw,
            ..
        } => {
            let loc = to_reg_location(*hive, *view);
            if *had_previous {
                let bytes = previous_raw.as_ref().ok_or_else(|| {
                    CoreError::Validation("Respaldo StartupApproved sin bytes previos".into())
                })?;
                write_raw_value(loc, subkey, value_name, REG_BINARY_TYPE, bytes)
            } else {
                delete_value_if_present(loc, subkey, value_name)
            }
        }
        StartupBackupRecord::RegistryRunOnce {
            hive,
            view,
            subkey,
            value_name,
            original_kind,
            original_data,
            ..
        } => {
            let loc = to_reg_location(*hive, *view);
            write_raw_value(loc, subkey, value_name, *original_kind, original_data)
        }
        StartupBackupRecord::ScheduledTask {
            task_path,
            was_enabled,
            ..
        } => crate::core::startup::tasks::set_task_enabled_raw(task_path, *was_enabled),
        StartupBackupRecord::WindowsService {
            service_name,
            previous_start_type,
            previous_delayed,
            ..
        } => {
            let svc: ScHandle =
                open_service(service_name, SERVICE_CHANGE_CONFIG)?.ok_or_else(|| {
                    CoreError::service_msg(service_name.clone(), "Servicio no encontrado")
                })?;
            set_service_start_type(service_name, &svc, *previous_start_type, *previous_delayed)
        }
    }
}

pub(crate) fn validate_record(rec: &StartupBackupRecord, scope: StartupScope) -> CoreResult<()> {
    match rec {
        StartupBackupRecord::RegistryStartupApproved {
            hive,
            subkey,
            value_name,
            previous_raw,
            ..
        } => {
            validate_hive_scope(*hive, scope)?;
            if !ALLOWED_APPROVED_SUBKEYS
                .iter()
                .any(|allowed| subkey.eq_ignore_ascii_case(allowed))
            {
                return Err(CoreError::Validation(format!(
                    "Subclave StartupApproved no permitida en respaldo: {subkey}"
                )));
            }
            validate_value_name(value_name)?;
            if let Some(bytes) = previous_raw
                && bytes.len() > 64
            {
                return Err(CoreError::Validation(
                    "Valor StartupApproved excede tamaño máximo permitido".into(),
                ));
            }
            Ok(())
        }
        StartupBackupRecord::RegistryRunOnce {
            hive,
            subkey,
            value_name,
            original_data,
            ..
        } => {
            validate_hive_scope(*hive, scope)?;
            if !subkey.eq_ignore_ascii_case(RUN_ONCE_SUBKEY) {
                return Err(CoreError::Validation(format!(
                    "Subclave RunOnce no permitida en respaldo: {subkey}"
                )));
            }
            validate_value_name(value_name)?;
            if original_data.len() > 8192 {
                return Err(CoreError::Validation(
                    "Valor RunOnce excede tamaño máximo permitido".into(),
                ));
            }
            Ok(())
        }
        StartupBackupRecord::ScheduledTask { task_path, .. } => {
            if !task_path.starts_with('\\') || task_path.contains("..") || task_path.contains('\0')
            {
                return Err(CoreError::Validation(format!(
                    "Ruta de tarea inválida en respaldo: {task_path}"
                )));
            }
            Ok(())
        }
        StartupBackupRecord::WindowsService {
            service_name,
            previous_start_type,
            ..
        } => {
            if scope != StartupScope::Machine {
                return Err(CoreError::Validation(
                    "Un servicio no puede residir en respaldo de usuario".into(),
                ));
            }
            if service_name.is_empty()
                || service_name.len() > 256
                || service_name.contains(['\\', '/', '\0'])
            {
                return Err(CoreError::Validation(format!(
                    "Nombre de servicio inválido en respaldo: {service_name}"
                )));
            }
            if !matches!(*previous_start_type, 2..=4) {
                return Err(CoreError::Validation(format!(
                    "StartType inválido ({previous_start_type}) para servicio '{service_name}'"
                )));
            }
            Ok(())
        }
    }
}

fn validate_hive_scope(hive: BackupHive, scope: StartupScope) -> CoreResult<()> {
    match (hive, scope) {
        (BackupHive::Hkcu, StartupScope::User) | (BackupHive::Hklm, StartupScope::Machine) => {
            Ok(())
        }
        _ => Err(CoreError::Validation(
            "El ámbito del respaldo no coincide con la colmena del registro".into(),
        )),
    }
}

fn validate_value_name(name: &str) -> CoreResult<()> {
    if name.is_empty() || name.len() > 512 || name.contains('\0') {
        return Err(CoreError::Validation(
            "Nombre de valor de registro inválido en respaldo".into(),
        ));
    }
    Ok(())
}

fn user_backup_dir() -> CoreResult<PathBuf> {
    if elevation::shell_user_differs() {
        return Err(CoreError::Validation(HKCU_OTHER_ACCOUNT.to_string()));
    }
    let base = local_app_data_dir().ok_or_else(|| {
        CoreError::Validation(
            "No se pudo resolver LocalAppData (FOLDERID_LocalAppData)".to_string(),
        )
    })?;
    let target = base.join("OtterSwiss");
    match std::fs::symlink_metadata(&target) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(CoreError::trust_msg(format!(
                    "Ruta '{}' es un symlink o archivo no válido",
                    target.display()
                )));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(&target)?;
        }
        Err(e) => return Err(CoreError::Io(e)),
    }
    let base_canon = canonical_dos_path(&base)?;
    let target_canon = canonical_dos_path(&target)?;
    if !path_is_strictly_under(&target_canon, &base_canon) {
        return Err(CoreError::Validation(format!(
            "La carpeta '{}' está redirigida fuera de LocalAppData",
            target.display()
        )));
    }
    Ok(target_canon)
}

fn backup_path_for_scope(scope: StartupScope) -> CoreResult<PathBuf> {
    match scope {
        StartupScope::User => Ok(user_backup_dir()?.join(USER_BACKUP_FILE)),
        StartupScope::Machine => Ok(ensure_admin_only_data_dir()?.join(MACHINE_BACKUP_FILE)),
    }
}

fn remove_backup_file(path: &Path) -> CoreResult<()> {
    if !path.exists() {
        return Ok(());
    }
    delete_verified_file(path)
}

fn to_reg_location(hive: BackupHive, view: BackupView) -> RegLocation {
    let h = match hive {
        BackupHive::Hkcu => RegHive::Hkcu,
        BackupHive::Hklm => RegHive::Hklm,
    };
    let v = match view {
        BackupView::Native => RegView::Native,
        BackupView::Wow64_32 => RegView::Wow64_32,
    };
    RegLocation { hive: h, view: v }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_claves_arbitrarias_en_respaldo_maquina() {
        let bad_reg = StartupBackupRecord::RegistryStartupApproved {
            key_id: "test".into(),
            hive: BackupHive::Hklm,
            view: BackupView::Native,
            subkey: r"Software\Evil\Key".into(),
            value_name: "Payload".into(),
            had_previous: false,
            previous_raw: None,
        };
        assert!(validate_record(&bad_reg, StartupScope::Machine).is_err());

        let cross_hive = StartupBackupRecord::RegistryStartupApproved {
            key_id: "test2".into(),
            hive: BackupHive::Hklm,
            view: BackupView::Native,
            subkey: ALLOWED_APPROVED_SUBKEYS[0].into(),
            value_name: "App".into(),
            had_previous: false,
            previous_raw: None,
        };
        assert!(validate_record(&cross_hive, StartupScope::User).is_err());

        let bad_svc = StartupBackupRecord::WindowsService {
            key_id: "svc".into(),
            service_name: r"bad\service".into(),
            previous_start_type: 2,
            previous_delayed: false,
        };
        assert!(validate_record(&bad_svc, StartupScope::Machine).is_err());
    }
}
