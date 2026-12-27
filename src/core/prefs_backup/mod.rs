//! Exportación e importación en JSON de las preferencias de OtterSwiss (idioma y tema).

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::safe_fs::{read_bounded_bytes, write_file_inside};

pub const SETTINGS_APP_NAME: &str = "OtterSwiss";
pub const SETTINGS_FORMAT_VERSION: u32 = 1;
pub const SETTINGS_BACKUP_DIR: &str = "OtterSwiss";
pub const SETTINGS_BACKUP_FILE: &str = "otterswiss-settings.json";
pub const MAX_SETTINGS_BYTES: u64 = 16 * 1024;

/// Códigos de idioma válidos admitidos por la interfaz de OtterSwiss.
pub const VALID_LANG_CODES: &[&str] = &["es", "en", "pt", "fr", "de", "it", "ja", "zh", "lt", "hi"];

/// Claves de tema válidas admitidas por la interfaz de OtterSwiss.
pub const VALID_THEME_KEYS: &[&str] = &[
    "system",
    "dark",
    "light",
    "cyberpunk",
    "nord",
    "emerald",
    "crimson",
    "dracula",
    "tokyonight",
    "solarized",
    "sakura",
    "starrynight",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsBackup {
    pub app: String,
    pub format: u32,
    pub lang: String,
    pub theme: String,
}

impl SettingsBackup {
    pub fn new(lang: &str, theme: &str) -> CoreResult<Self> {
        let backup = Self {
            app: SETTINGS_APP_NAME.to_string(),
            format: SETTINGS_FORMAT_VERSION,
            lang: lang.trim().to_ascii_lowercase(),
            theme: theme.trim().to_ascii_lowercase(),
        };
        validate_settings_backup(&backup)?;
        Ok(backup)
    }
}

/// Valida que el respaldo pertenezca a OtterSwiss, use el formato v1 y contenga idioma y tema válidos.
pub fn validate_settings_backup(backup: &SettingsBackup) -> CoreResult<()> {
    if backup.app != SETTINGS_APP_NAME {
        return Err(CoreError::Validation(format!(
            "Aplicación no reconocida en el archivo de configuración: '{}'",
            backup.app
        )));
    }
    if backup.format != SETTINGS_FORMAT_VERSION {
        return Err(CoreError::Validation(format!(
            "Versión de formato de configuración no soportada: {}",
            backup.format
        )));
    }
    if !VALID_LANG_CODES.contains(&backup.lang.as_str()) {
        return Err(CoreError::Validation(format!(
            "Código de idioma no válido en la configuración: '{}'",
            backup.lang
        )));
    }
    if !VALID_THEME_KEYS.contains(&backup.theme.as_str()) {
        return Err(CoreError::Validation(format!(
            "Clave de tema no válida en la configuración: '{}'",
            backup.theme
        )));
    }
    Ok(())
}

/// Valida y serializa a JSON legible las preferencias de OtterSwiss.
pub fn serialize_settings_backup(backup: &SettingsBackup) -> CoreResult<Vec<u8>> {
    validate_settings_backup(backup)?;
    serde_json::to_vec_pretty(backup).map_err(|e| CoreError::Backup {
        message: format!("Error serializando {SETTINGS_BACKUP_FILE}: {e}"),
        source: Some(Box::new(e)),
    })
}

/// Parsea y valida un JSON de preferencias respetando el límite seguro de tamaño.
pub fn parse_settings_backup(bytes: &[u8]) -> CoreResult<SettingsBackup> {
    if bytes.len() as u64 > MAX_SETTINGS_BYTES {
        return Err(CoreError::Validation(format!(
            "El archivo de configuración excede el límite seguro de {MAX_SETTINGS_BYTES} bytes"
        )));
    }
    let backup: SettingsBackup = serde_json::from_slice(bytes).map_err(|e| CoreError::Backup {
        message: format!("JSON de configuración inválido: {e}"),
        source: Some(Box::new(e)),
    })?;
    validate_settings_backup(&backup)?;
    Ok(backup)
}

/// Ruta estándar del respaldo JSON en la carpeta de configuración del usuario (`%APPDATA%\OtterSwiss\otterswiss-settings.json`).
pub fn settings_backup_path() -> CoreResult<PathBuf> {
    let root = dirs::config_dir().ok_or_else(|| {
        CoreError::Validation(
            "No se pudo determinar la carpeta de configuración del usuario".into(),
        )
    })?;
    Ok(root.join(SETTINGS_BACKUP_DIR).join(SETTINGS_BACKUP_FILE))
}

/// Exporta las preferencias actuales a `%APPDATA%\OtterSwiss\otterswiss-settings.json` de forma segura
/// (sin seguir junctions ni symlinks) y devuelve la ruta final escrita.
pub fn export_settings_backup(lang: &str, theme: &str) -> CoreResult<PathBuf> {
    let backup = SettingsBackup::new(lang, theme)?;
    let json = serialize_settings_backup(&backup)?;
    let root = dirs::config_dir().ok_or_else(|| {
        CoreError::Validation(
            "No se pudo determinar la carpeta de configuración del usuario".into(),
        )
    })?;
    write_file_inside(&root, SETTINGS_BACKUP_DIR, SETTINGS_BACKUP_FILE, &json)
}

/// Importa y valida preferencias desde `path`. Devuelve `Ok(None)` si el archivo no existe.
pub fn import_settings_from_path(path: &Path) -> CoreResult<Option<SettingsBackup>> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(CoreError::Io(e)),
    }
    let bytes = read_bounded_bytes(path, MAX_SETTINGS_BYTES)?;
    parse_settings_backup(&bytes).map(Some)
}

/// Importa y valida preferencias desde la ruta estándar de respaldo del usuario.
pub fn import_settings_backup() -> CoreResult<Option<SettingsBackup>> {
    let path = settings_backup_path()?;
    import_settings_from_path(&path)
}

pub const SUITE_PREFS_DIR: &str = "OtterSuite";
pub const SUITE_PREFS_FILE: &str = "prefs.json";
pub const SUITE_APP_NAME: &str = "OtterSuite";

/// Ruta opcional del perfil compartido de la suite Otter (`%LOCALAPPDATA%\OtterSuite\prefs.json`).
pub fn suite_prefs_path() -> CoreResult<PathBuf> {
    let root = dirs::data_local_dir().ok_or_else(|| {
        CoreError::Validation("No se pudo determinar la carpeta LocalAppData del usuario".into())
    })?;
    Ok(root.join(SUITE_PREFS_DIR).join(SUITE_PREFS_FILE))
}

/// Valida un JSON de perfil compartido de la suite (`app: "OtterSuite"`, `format: 1`, idioma y tema válidos).
pub fn parse_suite_prefs(bytes: &[u8]) -> CoreResult<SettingsBackup> {
    if bytes.len() as u64 > MAX_SETTINGS_BYTES {
        return Err(CoreError::Validation(format!(
            "El archivo de perfil de la suite excede el límite seguro de {MAX_SETTINGS_BYTES} bytes"
        )));
    }
    let backup: SettingsBackup = serde_json::from_slice(bytes).map_err(|e| CoreError::Backup {
        message: format!("JSON de perfil de la suite inválido: {e}"),
        source: Some(Box::new(e)),
    })?;
    if backup.app != SUITE_APP_NAME {
        return Err(CoreError::Validation(format!(
            "Aplicación no reconocida en el perfil de la suite: '{}'",
            backup.app
        )));
    }
    if backup.format != SETTINGS_FORMAT_VERSION {
        return Err(CoreError::Validation(format!(
            "Versión de formato de perfil de la suite no soportada: {}",
            backup.format
        )));
    }
    if !VALID_LANG_CODES.contains(&backup.lang.as_str()) {
        return Err(CoreError::Validation(format!(
            "Código de idioma no válido en el perfil de la suite: '{}'",
            backup.lang
        )));
    }
    if !VALID_THEME_KEYS.contains(&backup.theme.as_str()) {
        return Err(CoreError::Validation(format!(
            "Clave de tema no válida en el perfil de la suite: '{}'",
            backup.theme
        )));
    }
    Ok(backup)
}

/// Guarda idioma y tema en el perfil compartido local (`%LOCALAPPDATA%\OtterSuite\prefs.json`) sin seguir symlinks.
pub fn export_suite_prefs(lang: &str, theme: &str) -> CoreResult<PathBuf> {
    let mut backup = SettingsBackup::new(lang, theme)?;
    backup.app = SUITE_APP_NAME.to_string();
    let json = serde_json::to_vec_pretty(&backup).map_err(|e| CoreError::Backup {
        message: format!("Error serializando {SUITE_PREFS_FILE}: {e}"),
        source: Some(Box::new(e)),
    })?;
    let root = dirs::data_local_dir().ok_or_else(|| {
        CoreError::Validation("No se pudo determinar la carpeta LocalAppData del usuario".into())
    })?;
    write_file_inside(&root, SUITE_PREFS_DIR, SUITE_PREFS_FILE, &json)
}

/// Carga y valida el perfil compartido de la suite desde `path`. Devuelve `Ok(None)` si no existe.
pub fn import_suite_prefs_from_path(path: &Path) -> CoreResult<Option<SettingsBackup>> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(CoreError::Io(e)),
    }
    let bytes = read_bounded_bytes(path, MAX_SETTINGS_BYTES)?;
    parse_suite_prefs(&bytes).map(Some)
}

/// Carga y valida el perfil compartido local (`%LOCALAPPDATA%\OtterSuite\prefs.json`).
pub fn import_suite_prefs() -> CoreResult<Option<SettingsBackup>> {
    let path = suite_prefs_path()?;
    import_suite_prefs_from_path(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::core::test_util::TempDir;

    #[test]
    fn serializa_y_parsea_preferencias_validas() {
        let backup = SettingsBackup::new("ES", "TokyoNight").unwrap();
        assert_eq!(backup.app, "OtterSwiss");
        assert_eq!(backup.format, 1);
        assert_eq!(backup.lang, "es");
        assert_eq!(backup.theme, "tokyonight");

        let json = serialize_settings_backup(&backup).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(value["app"], "OtterSwiss");
        assert_eq!(value["format"], 1);
        assert_eq!(value["lang"], "es");
        assert_eq!(value["theme"], "tokyonight");

        let parsed = parse_settings_backup(&json).unwrap();
        assert_eq!(parsed, backup);
    }

    #[test]
    fn rechaza_valores_o_tamano_invalidos() {
        assert!(SettingsBackup::new("xx", "dark").is_err());
        assert!(SettingsBackup::new("es", "inexistente").is_err());

        let wrong_app = br#"{"app":"OtraApp","format":1,"lang":"es","theme":"dark"}"#;
        assert!(parse_settings_backup(wrong_app).is_err());

        let wrong_format = br#"{"app":"OtterSwiss","format":2,"lang":"es","theme":"dark"}"#;
        assert!(parse_settings_backup(wrong_format).is_err());

        let wrong_lang = br#"{"app":"OtterSwiss","format":1,"lang":"zz","theme":"dark"}"#;
        assert!(parse_settings_backup(wrong_lang).is_err());

        let wrong_theme = br#"{"app":"OtterSwiss","format":1,"lang":"en","theme":"neon"}"#;
        assert!(parse_settings_backup(wrong_theme).is_err());

        let malformed = br#"{"app":"OtterSwiss", "#;
        assert!(parse_settings_backup(malformed).is_err());

        let oversized = vec![b' '; (MAX_SETTINGS_BYTES + 1) as usize];
        assert!(parse_settings_backup(&oversized).is_err());
    }

    #[test]
    fn importa_desde_archivo_y_devuelve_none_si_no_existe() {
        let dir = TempDir::new("prefs-backup");
        let path = dir.join(SETTINGS_BACKUP_FILE);
        assert_eq!(import_settings_from_path(&path).unwrap(), None);

        let expected = SettingsBackup::new("ja", "starrynight").unwrap();
        let json = serialize_settings_backup(&expected).unwrap();
        std::fs::write(&path, json).unwrap();
        assert_eq!(import_settings_from_path(&path).unwrap(), Some(expected));

        std::fs::write(
            &path,
            br#"{"app":"OtterSwiss","format":99,"lang":"es","theme":"dark"}"#,
        )
        .unwrap();
        assert!(import_settings_from_path(&path).is_err());
    }

    #[test]
    fn perfil_compartido_suite_valida_y_carga() {
        let dir = TempDir::new("suite-prefs");
        let path = dir.join(SUITE_PREFS_FILE);
        assert_eq!(import_suite_prefs_from_path(&path).unwrap(), None);

        let valid = br#"{"app":"OtterSuite","format":1,"lang":"en","theme":"nord"}"#;
        std::fs::write(&path, valid).unwrap();
        let loaded = import_suite_prefs_from_path(&path).unwrap().unwrap();
        assert_eq!(loaded.app, SUITE_APP_NAME);
        assert_eq!(loaded.lang, "en");
        assert_eq!(loaded.theme, "nord");

        let wrong_app = br#"{"app":"OtterSwiss","format":1,"lang":"en","theme":"nord"}"#;
        assert!(parse_suite_prefs(wrong_app).is_err());
    }
}
