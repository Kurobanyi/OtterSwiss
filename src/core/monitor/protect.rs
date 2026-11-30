//! Protección contra la terminación accidental de procesos esenciales del sistema operativo.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

use crate::core::error::{CoreError, CoreResult};

/// Nombres de ejecutables críticos de Windows cuyo cierre provoca inestabilidad inmediata o pantalla azul (BSoD).
const CRITICAL_SYSTEM_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "explorer.exe",
];

/// Comprueba si un proceso por PID o nombre pertenece al núcleo intocable del sistema.
pub fn is_critical_system_process(pid: u32, name: &str) -> bool {
    if pid <= 4 {
        return true;
    }
    let lower = name.trim().to_ascii_lowercase();
    CRITICAL_SYSTEM_PROCESSES.iter().any(|&crit| lower == crit)
}

/// Finaliza un proceso por su PID garantizando previamente que no esté en la lista protegida.
pub fn terminate_process_safe(pid: u32, name: &str) -> CoreResult<()> {
    if is_critical_system_process(pid, name) {
        return Err(CoreError::Validation(format!(
            "No se permite finalizar el proceso crítico del sistema '{name}' (PID {pid})"
        )));
    }

    // SAFETY: se solicita exclusivamente el permiso estricto `PROCESS_TERMINATE` para el PID indicado.
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) }.map_err(|e| {
        CoreError::SystemTool {
            message: format!("No se pudo abrir el proceso {pid} para terminarlo: {e}"),
            source: Some(Box::new(e)),
        }
    })?;

    // SAFETY: `handle` es un descriptor válido abierto con `PROCESS_TERMINATE`; código de salida 1.
    let term_res = unsafe { TerminateProcess(handle, 1) };
    // SAFETY: liberación obligatoria del descriptor del proceso.
    unsafe {
        let _ = CloseHandle(handle);
    };

    term_res.map_err(|e| CoreError::SystemTool {
        message: format!("TerminateProcess falló en PID {pid}: {e}"),
        source: Some(Box::new(e)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protege_procesos_criticos_y_permite_procesos_comunes() {
        assert!(is_critical_system_process(0, "System Idle Process"));
        assert!(is_critical_system_process(4, "System"));
        assert!(is_critical_system_process(1234, "csrss.exe"));
        assert!(is_critical_system_process(5678, "lsass.exe"));

        assert!(!is_critical_system_process(9999, "notepad.exe"));
        assert!(!is_critical_system_process(8888, "chrome.exe"));
        assert!(!is_critical_system_process(7777, "discord.exe"));
    }
}
