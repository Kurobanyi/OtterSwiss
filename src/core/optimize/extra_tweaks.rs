//! Ajustes opcionales fuera del registro: servicios opt-in (con detección de impresoras),
//! tareas programadas de telemetría vía COM (`ITaskService`) y comandos nativos de System32 (`powercfg`).

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Services::{
    SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_QUERY_CONFIG,
};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};

use crate::core::error::{CoreError, CoreResult};
use crate::core::optimize::backup::{CommandSnapshot, TaskSnapshot};
use crate::core::optimize::engine::OptInAvailability;
use crate::core::optimize::tweaks_catalog::{
    CommandTweakKind, ServiceTargetAction, ServiceTweakSpec, is_allowed_command_id,
    is_allowed_task_path,
};
use crate::core::platform::folders::system32_dir;
use crate::core::platform::registry::{RegHive, RegLocation, read_raw_value, reg_type_to_u32};
use crate::core::platform::services::{open_service, query_service_start_config};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PRINTERS_SUBKEY: &str = r"SYSTEM\CurrentControlSet\Control\Print\Printers";
const HIBERNATE_SUBKEY: &str = r"SYSTEM\CurrentControlSet\Control\Power";
const HIBERNATE_VALUE: &str = "HibernateEnabled";

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init() -> Self {
        // SAFETY: inicializa el apartamento COM del hilo de trabajo dedicado.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: emparejado con `CoInitializeEx` en este mismo hilo.
            unsafe { CoUninitialize() };
        }
    }
}

/// Enumera los nombres de las impresoras instaladas (físicas y virtuales como PDF) desde el registro.
#[must_use]
pub fn list_installed_printers() -> Vec<String> {
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(key) = root.open_subkey_with_flags(PRINTERS_SUBKEY, KEY_READ | KEY_WOW64_64KEY) else {
        return Vec::new();
    };
    let mut names: Vec<String> = key.enum_keys().filter_map(Result::ok).collect();
    names.sort_unstable();
    names
}

/// Consulta el estado actual de un servicio opt-in y su disponibilidad (instalado / impresoras).
pub fn query_service_opt_in_state(spec: &ServiceTweakSpec) -> (bool, OptInAvailability) {
    let Ok(Some(svc)) = open_service(spec.service_name, SERVICE_QUERY_CONFIG) else {
        return (false, OptInAvailability::NotInstalledOnEdition);
    };
    let is_active = query_service_start_config(spec.service_name, &svc)
        .map(|(start_type, _)| match spec.action {
            ServiceTargetAction::DisableAndStop => start_type == SERVICE_DISABLED.0,
            ServiceTargetAction::ManualStart => start_type == SERVICE_DEMAND_START.0,
        })
        .unwrap_or(false);

    if spec.requires_no_printers {
        let printers = list_installed_printers();
        if !printers.is_empty() {
            return (
                is_active,
                OptInAvailability::BlockedPrintersInstalled(printers),
            );
        }
    }

    (is_active, OptInAvailability::Available)
}

/// Devuelve `Some(true)` si la tarea existe y está habilitada, `Some(false)` si está deshabilitada,
/// o `None` si no existe en esta edición de Windows.
pub fn query_task_enabled(task_path: &str) -> Option<bool> {
    let owned = task_path.to_string();
    run_in_com_thread(move || {
        let service = connect_task_service()?;
        let Some(task) = find_task_optional(&service, &owned) else {
            return Ok(None);
        };
        // SAFETY: `task` es una interfaz COM válida obtenida de `ITaskFolder::GetTask`.
        let enabled = unsafe { task.Enabled() }.map_err(com_err("IRegisteredTask::Enabled"))?;
        Ok(Some(enabled.as_bool()))
    })
    .ok()
    .flatten()
}

/// Cambia el estado de una tarea autorizada y devuelve su estado `Enabled` previo.
pub fn set_task_enabled(task_path: &str, enabled: bool) -> CoreResult<bool> {
    if !is_allowed_task_path(task_path) {
        return Err(CoreError::Validation(format!(
            "Tarea fuera de la tabla única rechazada: '{task_path}'"
        )));
    }
    let owned = task_path.to_string();
    run_in_com_thread(move || {
        let service = connect_task_service()?;
        let task = find_task_required(&service, &owned)?;
        // SAFETY: `task` es una interfaz COM válida obtenida de `ITaskFolder::GetTask`.
        let prev = unsafe { task.Enabled() }.map_err(com_err("IRegisteredTask::Enabled"))?;
        let prev_bool = prev.as_bool();
        // SAFETY: `task` es válido y actualiza únicamente su flag `Enabled`.
        unsafe { task.SetEnabled(VARIANT_BOOL::from(enabled)) }
            .map_err(com_err("IRegisteredTask::SetEnabled"))?;
        Ok(prev_bool)
    })
}

/// Restaura una tarea desde su snapshot. Devuelve `Ok(None)` si no está instalada,
/// `Ok(Some(true))` si se restauró, o `Ok(Some(false))` si fue modificada por el usuario y `!force`.
pub fn restore_task_snapshot(snap: &TaskSnapshot, force: bool) -> CoreResult<Option<bool>> {
    if !snap.is_valid() {
        return Err(CoreError::Validation(format!(
            "Snapshot de tarea inválido rechazado: '{}'",
            snap.task_path
        )));
    }
    let owned = snap.task_path.clone();
    let prev_enabled = snap.previous_enabled;
    let applied_enabled = snap.applied_enabled;
    run_in_com_thread(move || {
        let service = connect_task_service()?;
        let Some(task) = find_task_optional(&service, &owned) else {
            return Ok(None);
        };
        if !force {
            // SAFETY: `task` es una interfaz COM válida.
            let current = unsafe { task.Enabled() }
                .map_err(com_err("IRegisteredTask::Enabled"))?
                .as_bool();
            if current != applied_enabled {
                return Ok(Some(false));
            }
        }
        // SAFETY: `task` es válido y restaura su estado `Enabled` original.
        unsafe { task.SetEnabled(VARIANT_BOOL::from(prev_enabled)) }
            .map_err(com_err("IRegisteredTask::SetEnabled"))?;
        Ok(Some(true))
    })
}

/// Comprueba si el ajuste de comando está actualmente activo.
#[must_use]
pub fn is_command_tweak_active(kind: CommandTweakKind) -> bool {
    match kind {
        CommandTweakKind::DisableHibernation => is_hibernation_disabled(),
    }
}

/// Aplica o revierte un ajuste de comando nativo de System32.
pub fn apply_command_tweak(kind: CommandTweakKind, activate: bool) -> CoreResult<()> {
    match kind {
        CommandTweakKind::DisableHibernation => run_powercfg_hibernate(!activate),
    }
}

/// Restaura el estado previo de un ajuste de comando desde su snapshot.
pub fn restore_command_snapshot(snap: &CommandSnapshot) -> CoreResult<bool> {
    if !snap.is_valid() || !is_allowed_command_id(&snap.command_id) {
        return Err(CoreError::Validation(format!(
            "Snapshot de comando inválido rechazado: '{}'",
            snap.command_id
        )));
    }
    match snap.command_id.as_str() {
        "cmd_hibernation_off" => {
            run_powercfg_hibernate(!snap.previous_applied)?;
            Ok(true)
        }
        other => Err(CoreError::Validation(format!(
            "Comando no soportado: '{other}'"
        ))),
    }
}

fn is_hibernation_disabled() -> bool {
    let Ok(Some(raw)) = read_raw_value(
        RegLocation::native(RegHive::Hklm),
        HIBERNATE_SUBKEY,
        HIBERNATE_VALUE,
    ) else {
        return false;
    };
    reg_type_to_u32(&raw.vtype) == 4 && *raw.bytes == 0u32.to_le_bytes()
}

fn run_powercfg_hibernate(activate: bool) -> CoreResult<()> {
    let powercfg = system32_dir()
        .ok_or_else(|| CoreError::power_msg("No se pudo localizar la carpeta System32"))?
        .join("powercfg.exe");
    let arg = if activate { "on" } else { "off" };
    let out = Command::new(&powercfg)
        .args(["/h", arg])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(CoreError::sys("No se pudo ejecutar powercfg /h: "))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("código {}", out.status.code().unwrap_or(-1))
        } else {
            stderr
        };
        return Err(CoreError::power_msg(format!(
            "powercfg /h {arg} falló: {detail}"
        )));
    }
    Ok(())
}

fn run_in_com_thread<T, F>(f: F) -> CoreResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CoreResult<T> + Send + 'static,
{
    let handle = std::thread::Builder::new()
        .name("otterswiss-opt-com".into())
        .spawn(move || {
            let _com = ComGuard::init();
            f()
        })
        .map_err(CoreError::sys(
            "No se pudo crear el hilo COM de optimización: ",
        ))?;

    handle.join().map_err(|_| {
        CoreError::system_tool_msg("El hilo COM de optimización terminó inesperadamente")
    })?
}

fn connect_task_service() -> CoreResult<ITaskService> {
    // SAFETY: COM fue inicializado en este hilo por `ComGuard::init`.
    let service: ITaskService = unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL) }
        .map_err(com_err("CoCreateInstance(TaskScheduler)"))?;
    let empty = VARIANT::default();
    // SAFETY: `service` es un objeto COM válido; cuatro `VARIANT::default()` conectan al equipo local.
    unsafe { service.Connect(&empty, &empty, &empty, &empty) }
        .map_err(com_err("ITaskService::Connect"))?;
    Ok(service)
}

fn split_task_path(task_path: &str) -> (&str, &str) {
    let trimmed = task_path.trim();
    match trimmed.rfind('\\') {
        Some(0) => ("\\", &trimmed[1..]),
        Some(idx) => (&trimmed[..idx], &trimmed[idx + 1..]),
        None => ("\\", trimmed),
    }
}

fn find_task_optional(service: &ITaskService, task_path: &str) -> Option<IRegisteredTask> {
    let (folder_path, name) = split_task_path(task_path);
    // SAFETY: `service` está conectado al Programador de tareas local.
    let folder: ITaskFolder = unsafe { service.GetFolder(&BSTR::from(folder_path)) }.ok()?;
    // SAFETY: `folder` es una interfaz `ITaskFolder` válida.
    unsafe { folder.GetTask(&BSTR::from(name)) }.ok()
}

fn find_task_required(service: &ITaskService, task_path: &str) -> CoreResult<IRegisteredTask> {
    let (folder_path, name) = split_task_path(task_path);
    // SAFETY: `service` está conectado al Programador de tareas local.
    let folder: ITaskFolder = unsafe { service.GetFolder(&BSTR::from(folder_path)) }
        .map_err(com_err("ITaskService::GetFolder"))?;
    // SAFETY: `folder` es una interfaz `ITaskFolder` válida.
    unsafe { folder.GetTask(&BSTR::from(name)) }.map_err(com_err("ITaskFolder::GetTask"))
}

fn com_err(ctx: &'static str) -> impl FnOnce(windows::core::Error) -> CoreError {
    move |e| CoreError::SystemTool {
        message: format!("{ctx}: {e}"),
        source: Some(Box::new(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_task_path_separa_carpeta_y_nombre() {
        assert_eq!(
            split_task_path(r"\Microsoft\Windows\Application Experience\ProgramDataUpdater"),
            (
                r"\Microsoft\Windows\Application Experience",
                "ProgramDataUpdater"
            )
        );
        assert_eq!(split_task_path(r"\MiTarea"), ("\\", "MiTarea"));
        assert_eq!(split_task_path("MiTarea"), ("\\", "MiTarea"));
    }
}
