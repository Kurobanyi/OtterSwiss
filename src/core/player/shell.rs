//! Registro limpio en `HKCU` del menú contextual para archivos de video sin ensuciar carpetas ni otros tipos.

use std::path::PathBuf;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const SHELL_PATH: &str = r"Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer";

/// Registra "Reproducir con OtterSwiss (Interpolado)" en el usuario actual apuntando a `otterswiss-player.exe`.
pub fn register_video_shell_extension() -> Result<(), String> {
    let player_exe = resolve_player_exe()?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let (key, _) = hkcu.create_subkey(SHELL_PATH).map_err(|e| e.to_string())?;
    key.set_value("", &"Reproducir con OtterSwiss (Interpolado)")
        .map_err(|e| e.to_string())?;
    key.set_value("Icon", &format!("{},0", player_exe.display()))
        .map_err(|e| e.to_string())?;
    key.set_value("MultiSelectModel", &"Single")
        .map_err(|e| e.to_string())?;

    let (cmd_key, _) = hkcu
        .create_subkey(format!(r"{SHELL_PATH}\command"))
        .map_err(|e| e.to_string())?;
    cmd_key
        .set_value("", &format!("\"{}\" \"%1\"", player_exe.display()))
        .map_err(|e| e.to_string())?;

    Ok(())
}

/// Elimina la entrada del menú contextual de video en `HKCU`.
pub fn unregister_video_shell_extension() -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.delete_subkey_all(SHELL_PATH) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn resolve_player_exe() -> Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = current
        .parent()
        .ok_or_else(|| "No se pudo resolver la carpeta del ejecutable".to_string())?;
    Ok(dir.join("otterswiss-player.exe"))
}
