//! Enumeración y toggle de tareas programadas con disparador de inicio (Boot / Logon) mediante COM nativo.

use std::path::Path;

use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    IAction, IActionCollection, IExecAction, IRegisteredTask, ITaskDefinition, ITaskFolder,
    ITaskService, ITrigger, ITriggerCollection, TASK_ACTION_EXEC, TASK_ENUM_HIDDEN,
    TASK_TRIGGER_BOOT, TASK_TRIGGER_LOGON, TASK_TRIGGER_TYPE2, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface};

use crate::core::error::{CoreError, CoreResult};
use crate::core::startup::backup::{StartupBackupRecord, record_original_once};
use crate::core::startup::classify::{classify_safety, resolve_inspection_path};
use crate::core::startup::{
    StartupEntry, StartupOrigin, StartupScope, StartupState, TaskStartupTrigger,
    inspect_binary_signature,
};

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
            // SAFETY: emparejado con `CoInitializeEx` en este hilo.
            unsafe { CoUninitialize() };
        }
    }
}

struct RawTaskEntry {
    name: String,
    task_path: String,
    enabled: bool,
    trigger: TaskStartupTrigger,
    exe_raw: String,
    arguments: String,
    description: Option<String>,
}

pub(crate) fn enumerate_startup_tasks(system32: Option<&Path>) -> CoreResult<Vec<StartupEntry>> {
    let raw_tasks = run_in_com_thread(collect_all_startup_tasks)?;
    let mut out = Vec::with_capacity(raw_tasks.len());

    for raw in raw_tasks {
        let executable_path = resolve_inspection_path(&raw.exe_raw, system32);
        let sig = inspect_binary_signature(executable_path.as_deref());
        // Todas las tareas registradas se respaldan en ámbito equipo para requerir permisos de administrador al cambiarlas.
        let scope = StartupScope::Machine;
        let origin = StartupOrigin::ScheduledTask {
            task_path: raw.task_path.clone(),
            trigger: raw.trigger,
        };
        let (safety, safety_reason) = classify_safety(
            &origin,
            executable_path.as_deref(),
            sig.publisher.as_deref(),
            sig.trust,
        );
        let command_raw = if raw.arguments.is_empty() {
            raw.exe_raw.clone()
        } else {
            format!("\"{}\" {}", raw.exe_raw, raw.arguments)
        };

        out.push(StartupEntry {
            id: task_id(&raw.task_path),
            name: raw.name,
            command_raw,
            executable_path,
            arguments: raw.arguments,
            publisher: sig.publisher,
            signature_trust: sig.trust,
            origin,
            scope,
            state: if raw.enabled {
                StartupState::Enabled
            } else {
                StartupState::Disabled
            },
            safety,
            safety_reason,
            requires_elevation: true,
            description: raw.description,
        });
    }

    Ok(out)
}

pub(crate) fn toggle_task_entry(
    task_path: &str,
    scope: StartupScope,
    activate: bool,
) -> CoreResult<StartupState> {
    let owned_path = task_path.to_string();
    let was_enabled = run_in_com_thread(move || {
        let service = connect_task_service()?;
        let task = find_task_by_path(&service, &owned_path)?;
        // SAFETY: `task` es una interfaz COM válida obtenida de `ITaskFolder::GetTask`.
        let prev = unsafe { task.Enabled() }.map_err(com_err("IRegisteredTask::Enabled"))?;
        let prev_bool = prev.as_bool();
        // SAFETY: `task` es válido y cambia únicamente su estado habilitado/deshabilitado.
        unsafe { task.SetEnabled(VARIANT_BOOL::from(activate)) }
            .map_err(com_err("IRegisteredTask::SetEnabled"))?;
        Ok(prev_bool)
    })?;

    if let Err(e) = record_original_once(
        scope,
        StartupBackupRecord::ScheduledTask {
            key_id: task_id(task_path),
            task_path: task_path.to_string(),
            was_enabled,
        },
    ) {
        // Si falla guardar el respaldo, revertir inmediatamente al estado previo (Patrón 1 y 6 de BUGS.md).
        let _ = set_task_enabled_raw(task_path, was_enabled);
        return Err(e);
    }

    Ok(if activate {
        StartupState::Enabled
    } else {
        StartupState::Disabled
    })
}

pub(crate) fn set_task_enabled_raw(task_path: &str, activate: bool) -> CoreResult<()> {
    let owned = task_path.to_string();
    run_in_com_thread(move || {
        let service = connect_task_service()?;
        let task = find_task_by_path(&service, &owned)?;
        // SAFETY: `task` es una interfaz COM válida.
        unsafe { task.SetEnabled(VARIANT_BOOL::from(activate)) }
            .map_err(com_err("IRegisteredTask::SetEnabled"))
    })
}

fn run_in_com_thread<T, F>(f: F) -> CoreResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CoreResult<T> + Send + 'static,
{
    let handle = std::thread::spawn(move || {
        let _guard = ComGuard::init();
        f()
    });
    handle.join().map_err(|_| {
        CoreError::system_tool_msg("El hilo COM del Programador de tareas terminó inesperadamente")
    })?
}

fn connect_task_service() -> CoreResult<ITaskService> {
    // SAFETY: el hilo actual inicializó COM mediante `ComGuard`.
    let service: ITaskService = unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL) }
        .map_err(com_err("CoCreateInstance(TaskScheduler)"))?;
    let empty = VARIANT::default();
    // SAFETY: `service` es válido y los 4 VARIANT vacíos conectan con el equipo local y contexto actual.
    unsafe { service.Connect(&empty, &empty, &empty, &empty) }
        .map_err(com_err("ITaskService::Connect"))?;
    Ok(service)
}

fn find_task_by_path(service: &ITaskService, full_path: &str) -> CoreResult<IRegisteredTask> {
    let (folder_path, task_name) = match full_path.rsplit_once('\\') {
        Some(("", name)) => ("\\", name),
        Some((dir, name)) => (dir, name),
        None => ("\\", full_path),
    };
    // SAFETY: `service` está conectado y los BSTR son válidos.
    let folder: ITaskFolder = unsafe { service.GetFolder(&BSTR::from(folder_path)) }
        .map_err(com_err("ITaskService::GetFolder"))?;
    // SAFETY: `folder` es válido y `task_name` no contiene nulos interiores.
    unsafe { folder.GetTask(&BSTR::from(task_name)) }.map_err(com_err("ITaskFolder::GetTask"))
}

fn collect_all_startup_tasks() -> CoreResult<Vec<RawTaskEntry>> {
    let service = connect_task_service()?;
    // SAFETY: obtiene la carpeta raíz `\` del Programador de tareas.
    let root: ITaskFolder = unsafe { service.GetFolder(&BSTR::from("\\")) }
        .map_err(com_err("ITaskService::GetFolder(\\)"))?;
    let mut out = Vec::new();
    collect_folder_recursive(&root, &mut out, 0);
    Ok(out)
}

fn collect_folder_recursive(folder: &ITaskFolder, out: &mut Vec<RawTaskEntry>, depth: usize) {
    if depth > 16 {
        return;
    }

    // SAFETY: `folder` es una interfaz `ITaskFolder` válida.
    if let Ok(tasks) = unsafe { folder.GetTasks(TASK_ENUM_HIDDEN.0) }
        // SAFETY: `tasks` es una colección válida.
        && let Ok(count) = unsafe { tasks.Count() }
    {
        for idx in 1..=count {
            let var = VARIANT::from(idx);
            // SAFETY: índice 1-based dentro de `1..=count`.
            if let Ok(task) = unsafe { tasks.get_Item(&var) }
                && let Some(parsed) = inspect_registered_task(&task)
            {
                out.push(parsed);
            }
        }
    }

    // SAFETY: enumera subcarpetas de tareas de forma recursiva.
    if let Ok(subfolders) = unsafe { folder.GetFolders(0) }
        // SAFETY: `subfolders` es una colección válida.
        && let Ok(count) = unsafe { subfolders.Count() }
    {
        for idx in 1..=count {
            let var = VARIANT::from(idx);
            // SAFETY: índice 1-based dentro de `1..=count`.
            if let Ok(sub) = unsafe { subfolders.get_Item(&var) } {
                collect_folder_recursive(&sub, out, depth + 1);
            }
        }
    }
}

fn inspect_registered_task(task: &IRegisteredTask) -> Option<RawTaskEntry> {
    // SAFETY: `task` es una interfaz `IRegisteredTask` válida.
    let name = unsafe { task.Name() }.ok()?.to_string();
    // SAFETY: `task` es válido.
    let task_path = unsafe { task.Path() }.ok()?.to_string();
    // SAFETY: `task` es válido.
    let enabled = unsafe { task.Enabled() }.ok()?.as_bool();
    // SAFETY: `task` es válido.
    let def: ITaskDefinition = unsafe { task.Definition() }.ok()?;

    let trigger = find_startup_trigger(&def)?;
    let (exe_raw, arguments) = extract_exec_action(&def)?;
    let description = extract_description(&def);

    Some(RawTaskEntry {
        name,
        task_path,
        enabled,
        trigger,
        exe_raw,
        arguments,
        description,
    })
}

fn find_startup_trigger(def: &ITaskDefinition) -> Option<TaskStartupTrigger> {
    // SAFETY: `def` es una interfaz `ITaskDefinition` válida.
    let triggers: ITriggerCollection = unsafe { def.Triggers() }.ok()?;
    let mut count = 0i32;
    // SAFETY: `triggers` es válido.
    unsafe { triggers.Count(&mut count) }.ok()?;

    for idx in 1..=count {
        // SAFETY: índice 1-based dentro de `1..=count`.
        let Ok(trig): Result<ITrigger, _> = (unsafe { triggers.get_Item(idx) }) else {
            continue;
        };
        let mut ttype = TASK_TRIGGER_TYPE2::default();
        // SAFETY: `trig` es válido.
        if unsafe { trig.Type(&mut ttype) }.is_err() {
            continue;
        }
        if ttype == TASK_TRIGGER_BOOT {
            return Some(TaskStartupTrigger::Boot);
        }
        if ttype == TASK_TRIGGER_LOGON {
            return Some(TaskStartupTrigger::Logon);
        }
    }
    None
}

fn extract_exec_action(def: &ITaskDefinition) -> Option<(String, String)> {
    // SAFETY: `def` es una interfaz `ITaskDefinition` válida.
    let actions: IActionCollection = unsafe { def.Actions() }.ok()?;
    let mut count = 0i32;
    // SAFETY: `actions` es válido.
    unsafe { actions.Count(&mut count) }.ok()?;

    for idx in 1..=count {
        // SAFETY: índice 1-based dentro de `1..=count`.
        let Ok(action): Result<IAction, _> = (unsafe { actions.get_Item(idx) }) else {
            continue;
        };
        let mut atype = windows::Win32::System::TaskScheduler::TASK_ACTION_TYPE::default();
        // SAFETY: `action` es válido.
        if unsafe { action.Type(&mut atype) }.is_err() || atype != TASK_ACTION_EXEC {
            continue;
        }
        let Ok(exec) = action.cast::<IExecAction>() else {
            continue;
        };
        let mut path_bstr = BSTR::new();
        // SAFETY: `exec` es una interfaz `IExecAction` válida.
        if unsafe { exec.Path(&mut path_bstr) }.is_err() {
            continue;
        }
        let exe_path = path_bstr.to_string().trim().to_string();
        if exe_path.is_empty() {
            continue;
        }
        let mut args_bstr = BSTR::new();
        // SAFETY: `exec` es válido; los argumentos son opcionales.
        let args = if unsafe { exec.Arguments(&mut args_bstr) }.is_ok() {
            args_bstr.to_string().trim().to_string()
        } else {
            String::new()
        };
        return Some((exe_path, args));
    }
    None
}

fn extract_description(def: &ITaskDefinition) -> Option<String> {
    // SAFETY: `def` es una interfaz `ITaskDefinition` válida.
    let reg_info = unsafe { def.RegistrationInfo() }.ok()?;
    let mut desc = BSTR::new();
    // SAFETY: `reg_info` es válido.
    unsafe { reg_info.Description(&mut desc) }.ok()?;
    let text = desc.to_string().trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn com_err(context: &'static str) -> impl FnOnce(windows::core::Error) -> CoreError {
    move |e| CoreError::SystemTool {
        message: format!("{context} falló: {e}"),
        source: Some(Box::new(e)),
    }
}

fn task_id(task_path: &str) -> String {
    format!("task:{}", task_path.to_ascii_lowercase())
}
