use std::io;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::folders::{program_files_dir, program_files_x86_dir};
use crate::core::platform::safe_fs::{canonical_dos_path, path_is_strictly_under};

#[derive(Clone, Copy)]
enum SiblingExe {
    Main,
    Player,
    Audio,
}

const MENU_ENTRIES: &[MenuEntrySpec] = &[
    MenuEntrySpec {
        subkey: r"Software\Classes\Directory\Background\shell\OtterSwiss",
        label: "Abrir OtterSwiss",
        cmd_template: "\"{exe}\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\Directory\shell\OtterSwissCompress",
        label: "Comprimir carpeta a .zip (OtterSwiss)",
        cmd_template: "\"{exe}\" --compress-zip \"%V\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\*\shell\OtterSwissCompress",
        label: "Comprimir a .zip (OtterSwiss)",
        cmd_template: "\"{exe}\" --compress-zip \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.zip\shell\OtterSwissExtract",
        label: "Extraer aquí con OtterSwiss",
        cmd_template: "\"{exe}\" --extract \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.7z\shell\OtterSwissExtract",
        label: "Extraer aquí con OtterSwiss",
        cmd_template: "\"{exe}\" --extract \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.tar\shell\OtterSwissExtract",
        label: "Extraer aquí con OtterSwiss",
        cmd_template: "\"{exe}\" --extract \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.gz\shell\OtterSwissExtract",
        label: "Extraer aquí con OtterSwiss",
        cmd_template: "\"{exe}\" --extract \"%1\"",
        // UI-15: solo se extraen .tar.gz; un .gz suelto no debe ofrecer el verbo.
        applies_to: Some("System.FileName:\"*.tar.gz\""),
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.tgz\shell\OtterSwissExtract",
        label: "Extraer aquí con OtterSwiss",
        cmd_template: "\"{exe}\" --extract \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer",
        label: "Reproducir con OtterSwiss (Interpolado)",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Player,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\audio\shell\OtterSwissAudio",
        label: "Reproducir con OtterSwiss Audio",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Audio,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\Directory\shell\OtterSwissAudioFolder",
        label: "Reproducir carpeta con OtterSwiss Audio",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Audio,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.stl\shell\OtterSwiss3D",
        label: "Abrir con OtterSwiss (Visor 3D)",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.obj\shell\OtterSwiss3D",
        label: "Abrir con OtterSwiss (Visor 3D)",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.glb\shell\OtterSwiss3D",
        label: "Abrir con OtterSwiss (Visor 3D)",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
    MenuEntrySpec {
        subkey: r"Software\Classes\SystemFileAssociations\.gltf\shell\OtterSwiss3D",
        label: "Abrir con OtterSwiss (Visor 3D)",
        cmd_template: "\"{exe}\" \"%1\"",
        applies_to: None,
        target: SiblingExe::Main,
    },
];

const OPEN_WITH_3D_EXTS: &[&str] = &[".stl", ".obj", ".glb", ".gltf"];
const MESH_PROGID: &str = "OtterSwiss.Mesh3D";
const APP_REG_SUBKEY: &str = r"Software\Classes\Applications\otter_swiss.exe";

struct MenuEntrySpec {
    subkey: &'static str,
    label: &'static str,
    cmd_template: &'static str,
    /// Filtro AQS del verbo (`AppliesTo`); `None` = todos los archivos de la clase.
    applies_to: Option<&'static str>,
    target: SiblingExe,
}

pub fn is_installed() -> CoreResult<bool> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let primary = MENU_ENTRIES[0].subkey;
    let cmd_key_path = format!(r"{}\command", primary);

    match hklm.open_subkey_with_flags(&cmd_key_path, KEY_READ | KEY_WOW64_64KEY) {
        Ok(key) => {
            let cmd: String = key.get_value("").unwrap_or_default();
            // CL-16: `"exe"` contiene a `exe`, así que basta con buscar la ruta.
            let current_exe = std::env::current_exe()?.to_string_lossy().to_string();
            Ok(cmd.contains(&current_exe))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(CoreError::Registry {
            path: cmd_key_path,
            message: format!("Error verificando menú contextual: {}", e),
            source: Some(Box::new(e)),
        }),
    }
}

pub fn install() -> CoreResult<()> {
    elevation::require_elevated("Registrar menú contextual en HKLM")?;

    let current_exe = std::env::current_exe()?;
    // El menú vive en HKLM (lo ven todos los usuarios) y cada clic eleva este ejecutable: solo se registra
    // si está instalado en Program Files, donde un usuario sin privilegios no puede reemplazarlo ni dejar
    // DLLs a su lado (SEC-13). Una copia portable en Descargas no lo registra.
    let exe_canon = canonical_dos_path(&current_exe)?;
    let in_program_files = [program_files_dir(), program_files_x86_dir()]
        .into_iter()
        .flatten()
        .filter_map(|pf| canonical_dos_path(&pf).ok())
        .any(|pf| path_is_strictly_under(&exe_canon, &pf));
    if !in_program_files {
        return Err(CoreError::Validation(format!(
            "El menú contextual solo se registra con OtterSwiss instalado en Program Files (ejecutable actual: '{}')",
            exe_canon.display()
        )));
    }
    // CL-15: una ruta que no es Unicode válido no se escribe con pérdida en el registro: se rechaza.
    let exe_str = exe_canon
        .to_str()
        .ok_or_else(|| {
            CoreError::Validation(format!(
                "La ruta del ejecutable no es Unicode válido: '{}'",
                exe_canon.display()
            ))
        })?
        .to_string();
    let exe_dir = exe_canon.parent();
    let player_str = exe_dir
        .map(|d| d.join("otterswiss-player.exe"))
        .filter(|p| p.is_file())
        .and_then(|p| p.to_str().map(str::to_string));
    let audio_str = exe_dir
        .map(|d| d.join("otterswiss-audio.exe"))
        .filter(|p| p.is_file())
        .and_then(|p| p.to_str().map(str::to_string));

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    for entry in MENU_ENTRIES {
        let target_exe = match entry.target {
            SiblingExe::Main => Some(exe_str.as_str()),
            SiblingExe::Player => player_str.as_deref(),
            SiblingExe::Audio => audio_str.as_deref(),
        };
        let Some(target_exe) = target_exe else {
            continue;
        };

        let _ = hklm.delete_subkey_all(entry.subkey);

        let (menu_key, _) = hklm
            .create_subkey_with_flags(entry.subkey, KEY_WRITE | KEY_WOW64_64KEY)
            .map_err(|e| CoreError::Registry {
                path: entry.subkey.to_string(),
                message: format!("Error creando clave de menú contextual: {}", e),
                source: Some(Box::new(e)),
            })?;

        menu_key.set_value("", &entry.label)?;
        menu_key.set_value("Icon", &format!("{},0", target_exe))?;
        if matches!(entry.target, SiblingExe::Player | SiblingExe::Audio) {
            menu_key.set_value("MultiSelectModel", &"Single")?;
        }
        if let Some(filter) = entry.applies_to {
            menu_key.set_value("AppliesTo", &filter)?;
        }

        let (cmd_key, _) = menu_key
            .create_subkey_with_flags("command", KEY_WRITE | KEY_WOW64_64KEY)
            .map_err(|e| CoreError::Registry {
                path: format!(r"{}\command", entry.subkey),
                message: format!("Error creando comando de menú contextual: {}", e),
                source: Some(Box::new(e)),
            })?;

        let final_cmd = entry.cmd_template.replace("{exe}", target_exe);
        cmd_key.set_value("", &final_cmd)?;
    }

    install_open_with_3d(&hklm, &exe_str)?;

    notify_shell_assoc_changed();
    Ok(())
}

pub fn uninstall() -> CoreResult<()> {
    elevation::require_elevated("Eliminar menú contextual de HKLM")?;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for entry in MENU_ENTRIES {
        match hklm.delete_subkey_all(entry.subkey) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(CoreError::Registry {
                    path: entry.subkey.to_string(),
                    message: format!("Error eliminando clave de menú contextual: {}", e),
                    source: Some(Box::new(e)),
                });
            }
        }
    }

    uninstall_open_with_3d(&hklm);

    notify_shell_assoc_changed();
    Ok(())
}

fn install_open_with_3d(hklm: &RegKey, exe_str: &str) -> CoreResult<()> {
    let open_cmd = format!("\"{}\" \"%1\"", exe_str);
    let icon_val = format!("{},0", exe_str);

    let _ = hklm.delete_subkey_all(APP_REG_SUBKEY);
    let (app_key, _) = hklm
        .create_subkey_with_flags(APP_REG_SUBKEY, KEY_WRITE | KEY_WOW64_64KEY)
        .map_err(|e| CoreError::Registry {
            path: APP_REG_SUBKEY.to_string(),
            message: format!("Error registrando Applications\\otter_swiss.exe: {}", e),
            source: Some(Box::new(e)),
        })?;
    app_key.set_value("FriendlyAppName", &"OtterSwiss")?;
    let (app_cmd, _) =
        app_key.create_subkey_with_flags(r"shell\open\command", KEY_WRITE | KEY_WOW64_64KEY)?;
    app_cmd.set_value("", &open_cmd)?;
    let (sup_key, _) =
        app_key.create_subkey_with_flags("SupportedTypes", KEY_WRITE | KEY_WOW64_64KEY)?;
    for ext in OPEN_WITH_3D_EXTS {
        sup_key.set_value(ext, &"")?;
    }

    let progid_subkey = format!(r"Software\Classes\{}", MESH_PROGID);
    let _ = hklm.delete_subkey_all(&progid_subkey);
    let (prog_key, _) =
        hklm.create_subkey_with_flags(&progid_subkey, KEY_WRITE | KEY_WOW64_64KEY)?;
    prog_key.set_value("", &"Modelo 3D (OtterSwiss)")?;
    let (prog_icon, _) =
        prog_key.create_subkey_with_flags("DefaultIcon", KEY_WRITE | KEY_WOW64_64KEY)?;
    prog_icon.set_value("", &icon_val)?;
    let (prog_cmd, _) =
        prog_key.create_subkey_with_flags(r"shell\open\command", KEY_WRITE | KEY_WOW64_64KEY)?;
    prog_cmd.set_value("", &open_cmd)?;

    for ext in OPEN_WITH_3D_EXTS {
        let list_subkey = format!(r"Software\Classes\{}\OpenWithList\otter_swiss.exe", ext);
        let _ = hklm.create_subkey_with_flags(&list_subkey, KEY_WRITE | KEY_WOW64_64KEY)?;
        let progids_subkey = format!(r"Software\Classes\{}\OpenWithProgids", ext);
        let (progids_key, _) =
            hklm.create_subkey_with_flags(&progids_subkey, KEY_WRITE | KEY_WOW64_64KEY)?;
        progids_key.set_value(MESH_PROGID, &"")?;
    }

    Ok(())
}

fn uninstall_open_with_3d(hklm: &RegKey) {
    let _ = hklm.delete_subkey_all(APP_REG_SUBKEY);
    let _ = hklm.delete_subkey_all(format!(r"Software\Classes\{}", MESH_PROGID));
    for ext in OPEN_WITH_3D_EXTS {
        let _ = hklm.delete_subkey_all(format!(
            r"Software\Classes\{}\OpenWithList\otter_swiss.exe",
            ext
        ));
        if let Ok(key) = hklm.open_subkey_with_flags(
            format!(r"Software\Classes\{}\OpenWithProgids", ext),
            KEY_WRITE | KEY_WOW64_64KEY,
        ) {
            let _ = key.delete_value(MESH_PROGID);
        }
    }
}

fn notify_shell_assoc_changed() {
    // SAFETY: notificación sin datos (SHCNE_ASSOCCHANGED con punteros nulos).
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regresión (`SYS-28`): el menú contextual debe conservar las entradas de video y audio.
    #[test]
    fn el_menu_incluye_reproductor_de_video_y_audio() {
        assert!(
            MENU_ENTRIES
                .iter()
                .any(|e| e.subkey.contains(r"video\shell\OtterSwissPlayer")),
            "Falta OtterSwissPlayer en MENU_ENTRIES"
        );
        assert!(
            MENU_ENTRIES
                .iter()
                .any(|e| e.subkey.contains(r"audio\shell\OtterSwissAudio")),
            "Falta OtterSwissAudio en MENU_ENTRIES"
        );
    }

    /// Regresión: las 4 extensiones 3D soportadas deben tener entrada en menú contextual y "Abrir con".
    #[test]
    fn el_menu_incluye_los_cuatro_formatos_3d() {
        for ext in crate::core::cli::MESH_EXTENSIONS {
            let dot_ext = format!(".{}", ext);
            assert!(
                OPEN_WITH_3D_EXTS.contains(&dot_ext.as_str()),
                "Falta {dot_ext} en OPEN_WITH_3D_EXTS"
            );
            let expected = format!(r"{}\shell\OtterSwiss3D", dot_ext);
            assert!(
                MENU_ENTRIES.iter().any(|e| e.subkey.contains(&expected)),
                "Falta {expected} en MENU_ENTRIES"
            );
        }
    }

    /// AR-12: las órdenes del menú contextual solo usan flags que `CliCommand::parse` entiende.
    #[test]
    fn el_menu_solo_usa_flags_de_la_cli() {
        for entry in MENU_ENTRIES {
            for word in entry.cmd_template.split_whitespace() {
                if word.starts_with("--") {
                    assert!(
                        crate::core::cli::RELAUNCH_FLAGS.contains(&word),
                        "{word} no está en core::cli"
                    );
                }
            }
        }
    }
}
