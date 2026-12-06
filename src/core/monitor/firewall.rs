//! Reglas de Firewall de Windows para bloquear la red de un ejecutable desde el Monitor (SYS-29).
//!
//! Solo se crean reglas propias (`OtterSwiss-Block-…`), de entrada y salida, y solo se borran las que llevan ese
//! prefijo: nunca se toca una regla ajena. Los procesos críticos del sistema no se pueden bloquear.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use crate::core::error::{CoreError, CoreResult};
use crate::core::monitor::protect::is_critical_system_process;
use crate::core::platform::elevation;
use crate::core::platform::folders::system32_dir;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RULE_PREFIX: &str = "OtterSwiss-Block-";

/// Nombre estable de la regla de un ejecutable: prefijo + nombre de archivo saneado + hash FNV-1a de la ruta.
#[must_use]
pub fn rule_name(exe: &Path) -> String {
    let file = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let safe: String = file
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut hash: u32 = 0x811c_9dc5;
    for b in exe.to_string_lossy().to_ascii_lowercase().bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{RULE_PREFIX}{safe}-{hash:08x}")
}

fn validate_target(pid: u32, name: &str, exe: &Path) -> CoreResult<String> {
    if is_critical_system_process(pid, name) {
        return Err(CoreError::Validation(format!(
            "'{name}' es un proceso crítico del sistema y no se puede bloquear"
        )));
    }
    let is_exe = exe
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe || !exe.is_file() {
        return Err(CoreError::Validation(format!(
            "No se encontró el ejecutable '{}'",
            exe.display()
        )));
    }
    let path = exe.to_str().ok_or_else(|| {
        CoreError::Validation(format!("La ruta no es Unicode válido: '{}'", exe.display()))
    })?;
    if path.contains('"') {
        return Err(CoreError::Validation(
            "La ruta del ejecutable contiene comillas".into(),
        ));
    }
    Ok(path.to_string())
}

fn netsh() -> CoreResult<std::path::PathBuf> {
    system32_dir()
        .map(|d| d.join("netsh.exe"))
        .ok_or_else(|| CoreError::system_tool_msg("No se pudo localizar System32"))
}

fn run_netsh(args: &[String]) -> CoreResult<bool> {
    let out = Command::new(netsh()?)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| CoreError::system_tool_msg(format!("No se pudo ejecutar netsh: {e}")))?;
    Ok(out.status.success())
}

fn rule_args(verb: &str, name: &str) -> Vec<String> {
    vec![
        "advfirewall".into(),
        "firewall".into(),
        verb.into(),
        "rule".into(),
        format!("name={name}"),
    ]
}

/// ¿Existe ya una regla de bloqueo de OtterSwiss para este ejecutable?
#[must_use]
pub fn is_blocked(exe: &Path) -> bool {
    run_netsh(&rule_args("show", &rule_name(exe))).unwrap_or(false)
}

/// Bloquea el tráfico de entrada y salida del ejecutable (requiere administrador).
pub fn block_executable(pid: u32, name: &str, exe: &Path) -> CoreResult<()> {
    elevation::require_elevated("Crear una regla de Firewall")?;
    let path = validate_target(pid, name, exe)?;
    let rule = rule_name(exe);
    // Se reemplaza una regla previa propia para no duplicarla.
    let _ = run_netsh(&rule_args("delete", &rule));
    for dir in ["out", "in"] {
        let mut args = rule_args("add", &rule);
        args.extend([
            format!("dir={dir}"),
            "action=block".into(),
            format!("program={path}"),
            "enable=yes".into(),
        ]);
        if !run_netsh(&args)? {
            let _ = run_netsh(&rule_args("delete", &rule));
            return Err(CoreError::system_tool_msg(format!(
                "netsh no pudo crear la regla de Firewall ({dir})"
            )));
        }
    }
    Ok(())
}

/// Quita la regla de bloqueo propia del ejecutable (requiere administrador).
pub fn unblock_executable(exe: &Path) -> CoreResult<()> {
    elevation::require_elevated("Quitar una regla de Firewall")?;
    let rule = rule_name(exe);
    if !rule.starts_with(RULE_PREFIX) {
        return Err(CoreError::Validation("Nombre de regla no válido".into()));
    }
    let _ = run_netsh(&rule_args("delete", &rule))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_nombre_de_regla_es_estable_seguro_y_propio() {
        let a = rule_name(Path::new(r"C:\Program Files\App Uno\app uno.exe"));
        let b = rule_name(Path::new(r"C:\PROGRAM FILES\app uno\app uno.exe"));
        let c = rule_name(Path::new(r"D:\otra\app uno.exe"));
        assert!(a.starts_with(RULE_PREFIX));
        assert!(!a.contains(' '));
        assert!(!a.contains('"'));
        assert_ne!(a, c, "rutas distintas, reglas distintas");
        assert_eq!(a.len(), b.len());
    }

    #[test]
    fn no_se_bloquean_procesos_criticos() {
        let err = validate_target(
            700,
            "lsass.exe",
            Path::new(r"C:\Windows\System32\lsass.exe"),
        );
        assert!(err.is_err());
    }
}
