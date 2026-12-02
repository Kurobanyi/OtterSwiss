//! Salud y reparación nativa de Windows (SFC, DISM, Winsock/DNS, diagnósticos de reposo y puntos de restauración).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::time::Duration;

use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{PCSTR, PCWSTR};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::process::{run_captured, system32_dir};

const QUICK_TIMEOUT: Duration = Duration::from_secs(30);
const REPAIR_TIMEOUT: Duration = Duration::from_secs(900);

const BEGIN_SYSTEM_CHANGE: u32 = 100;
const END_SYSTEM_CHANGE: u32 = 101;
const MODIFY_SETTINGS: u32 = 12;
const ERROR_SERVICE_DISABLED: u32 = 1058;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairAction {
    RestorePoint,
    DismCheck,
    DismRestore,
    SfcScan,
    NetworkReset,
    PowerRequests,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairReport {
    pub action: RepairAction,
    pub success: bool,
    pub output: String,
}

#[repr(C, packed(1))]
struct RestorePointInfoW {
    dw_event_type: u32,
    dw_restore_pt_type: u32,
    ll_sequence_number: i64,
    sz_description: [u16; 256],
}

#[repr(C, packed(1))]
#[derive(Default)]
struct StateMgrStatus {
    n_status: u32,
    ll_sequence_number: i64,
}

type FnSrSetRestorePointW =
    unsafe extern "system" fn(*const RestorePointInfoW, *mut StateMgrStatus) -> i32;

struct DllGuard(HMODULE);

impl Drop for DllGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` fue devuelto por `LoadLibraryExW` y se libera una sola vez al salir.
            unsafe {
                let _ = FreeLibrary(self.0);
            }
        }
    }
}

/// Ejecuta una acción de reparación o diagnóstico del sistema desde `System32` con salida capturada.
pub fn run_repair_action(action: RepairAction) -> CoreResult<RepairReport> {
    elevation::require_elevated("Reparación y diagnóstico del sistema")?;
    match action {
        RepairAction::RestorePoint => create_restore_point(),
        RepairAction::DismCheck => run_sys_tool(
            action,
            "dism.exe",
            &["/Online", "/Cleanup-Image", "/CheckHealth"],
            Duration::from_secs(120),
        ),
        RepairAction::DismRestore => run_sys_tool(
            action,
            "dism.exe",
            &["/Online", "/Cleanup-Image", "/RestoreHealth"],
            REPAIR_TIMEOUT,
        ),
        RepairAction::SfcScan => run_sys_tool(action, "sfc.exe", &["/scannow"], REPAIR_TIMEOUT),
        RepairAction::NetworkReset => run_network_reset(),
        RepairAction::PowerRequests => {
            run_sys_tool(action, "powercfg.exe", &["/requests"], QUICK_TIMEOUT)
        }
    }
}

fn run_sys_tool(
    action: RepairAction,
    exe_name: &str,
    args: &[&str],
    timeout: Duration,
) -> CoreResult<RepairReport> {
    let exe = system32_dir()?.join(exe_name);
    let out = run_captured(&exe, args, timeout)?;
    let combined = combine_output(&out.stdout, &out.stderr);
    Ok(RepairReport {
        action,
        success: out.success,
        output: combined,
    })
}

fn run_network_reset() -> CoreResult<RepairReport> {
    let sys32 = system32_dir()?;
    let netsh = run_captured(
        &sys32.join("netsh.exe"),
        &["winsock", "reset"],
        QUICK_TIMEOUT,
    )?;
    let ipcfg = run_captured(&sys32.join("ipconfig.exe"), &["/flushdns"], QUICK_TIMEOUT)?;

    let text_a = combine_output(&netsh.stdout, &netsh.stderr);
    let text_b = combine_output(&ipcfg.stdout, &ipcfg.stderr);
    let output = [text_a, text_b]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    Ok(RepairReport {
        action: RepairAction::NetworkReset,
        success: netsh.success && ipcfg.success,
        output,
    })
}

fn combine_output(stdout: &str, stderr: &str) -> String {
    let clean = |raw: &str| -> String {
        raw.chars()
            .filter(|&c| c != '\0')
            .collect::<String>()
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    };

    let out_clean = clean(stdout);
    let err_clean = clean(stderr);
    match (out_clean.is_empty(), err_clean.is_empty()) {
        (false, true) => out_clean,
        (true, false) => err_clean,
        (false, false) => format!("{out_clean}\n{err_clean}"),
        (true, true) => String::new(),
    }
}

fn create_restore_point() -> CoreResult<RepairReport> {
    let dll_path = system32_dir()?.join("srclient.dll");
    let wide: Vec<u16> = OsStr::new(&dll_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: `wide` termina en NUL y apunta a `srclient.dll` dentro de `System32`.
    let module =
        unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
            .map_err(CoreError::sys("No se pudo cargar srclient.dll: "))?;
    let _guard = DllGuard(module);

    // SAFETY: `c"SRSetRestorePointW"` es una cadena C válida y `module` está cargado.
    let proc_addr = unsafe { GetProcAddress(module, PCSTR(c"SRSetRestorePointW".as_ptr().cast())) }
        .ok_or_else(|| CoreError::system_tool_msg("srclient.dll no exporta SRSetRestorePointW"))?;
    // SAFETY: firma oficial Win32 `BOOL SRSetRestorePointW(PRESTOREPOINTINFOW, PSTATEMGRSTATUS)`.
    let sr_set_restore_point: FnSrSetRestorePointW =
        unsafe { std::mem::transmute_copy(&proc_addr) };

    let mut desc = [0u16; 256];
    for (dst, ch) in desc
        .iter_mut()
        .zip("OtterSwiss — Punto de restauración".encode_utf16())
    {
        *dst = ch;
    }

    let begin_info = RestorePointInfoW {
        dw_event_type: BEGIN_SYSTEM_CHANGE,
        dw_restore_pt_type: MODIFY_SETTINGS,
        ll_sequence_number: 0,
        sz_description: desc,
    };
    let mut status = StateMgrStatus::default();

    // SAFETY: punteros válidos hacia estructuras en el stack para iniciar el punto de restauración.
    let ok_begin = unsafe { sr_set_restore_point(&begin_info, &mut status) };
    let begin_code = status.n_status;
    let seq = status.ll_sequence_number;
    if ok_begin == 0 {
        if begin_code == ERROR_SERVICE_DISABLED {
            return Err(CoreError::system_tool_msg(
                "La Protección del sistema (Puntos de restauración) está desactivada en Windows.",
            ));
        }
        return Err(CoreError::system_tool_msg(format!(
            "No se pudo crear el punto de restauración (código {begin_code})."
        )));
    }

    let end_info = RestorePointInfoW {
        dw_event_type: END_SYSTEM_CHANGE,
        dw_restore_pt_type: MODIFY_SETTINGS,
        ll_sequence_number: seq,
        sz_description: [0u16; 256],
    };
    let mut end_status = StateMgrStatus::default();
    // SAFETY: cierra el punto de restauración iniciado con el número de secuencia `seq`.
    let ok_end = unsafe { sr_set_restore_point(&end_info, &mut end_status) };
    let end_code = end_status.n_status;
    if ok_end == 0 {
        return Err(CoreError::system_tool_msg(format!(
            "No se pudo finalizar el punto de restauración (código {end_code})."
        )));
    }

    Ok(RepairReport {
        action: RepairAction::RestorePoint,
        success: true,
        output: format!("Punto de restauración #{seq} creado correctamente."),
    })
}
