use std::path::{Path, PathBuf};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::folders::{
    local_app_data_dir, program_files_dir, program_files_x86_dir, windows_dir,
};
use crate::core::platform::safe_fs::{canonical_dos_path, path_is_strictly_under};

pub const OTTER_SOLUTIONS_URL: &str = "https://ottersolutions.kitkatpelusa.workers.dev";
pub const OTTER_HTML_URL: &str = "https://ottersolutions.kitkatpelusa.workers.dev/#app-OtterHTML";
pub const OTTER_OFFICE_URL: &str =
    "https://ottersolutions.kitkatpelusa.workers.dev/#app-OtterOffice";

/// Aplicaciones hermanas de la suite Otter detectables localmente en Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SuiteApp {
    OtterHtml,
    OtterOffice,
}

impl SuiteApp {
    pub const fn name(self) -> &'static str {
        match self {
            Self::OtterHtml => "OtterHTML",
            Self::OtterOffice => "OtterOffice",
        }
    }

    pub const fn download_url(self) -> &'static str {
        match self {
            Self::OtterHtml => OTTER_HTML_URL,
            Self::OtterOffice => OTTER_OFFICE_URL,
        }
    }
}

/// Genera las rutas candidatas conocidas del ejecutable para `app` bajo `roots`.
pub fn candidate_suite_exe_paths(app: SuiteApp, roots: &[PathBuf]) -> Vec<PathBuf> {
    let (folder, names): (&str, [&str; 2]) = match app {
        SuiteApp::OtterHtml => ("OtterHTML", ["OtterHTML.exe", "otter-html.exe"]),
        SuiteApp::OtterOffice => ("OtterOffice", ["OtterOffice.exe", "otter-office.exe"]),
    };

    let mut out = Vec::with_capacity(roots.len() * names.len());
    for root in roots {
        let app_dir = root.join(folder);
        for exe_name in names {
            out.push(app_dir.join(exe_name));
        }
    }
    out
}

/// Detecta si `app` está instalada localmente en una carpeta estándar de programas
/// (`%LOCALAPPDATA%\Programs`, `Program Files` o `Program Files (x86)`), validando la ruta
/// canónica sin aceptar enlaces fuera de esas raíces.
pub fn detect_suite_app(app: SuiteApp) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = [
        local_app_data_dir().map(|d| d.join("Programs")),
        program_files_dir(),
        program_files_x86_dir(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|root| canonical_dos_path(&root).ok())
    .collect();

    for candidate in candidate_suite_exe_paths(app, &roots) {
        if !candidate.is_file() {
            continue;
        }
        if let Ok(canon) = canonical_dos_path(&candidate)
            && canon.is_file()
            && roots
                .iter()
                .any(|root| path_is_strictly_under(&canon, root))
        {
            return Some(canon);
        }
    }
    None
}

/// Lanza `app` localmente si está instalada (`Ok(true)`); si no, abre su sección de descarga
/// oficial en OtterSolutions (`Ok(false)`).
pub fn open_or_download_suite_app(app: SuiteApp) -> CoreResult<bool> {
    if let Some(exe) = detect_suite_app(app) {
        std::process::Command::new(&exe)
            .spawn()
            .map_err(|e| CoreError::SystemTool {
                message: format!("No se pudo iniciar {}: {e}", app.name()),
                source: Some(Box::new(e)),
            })?;
        return Ok(true);
    }
    open_external_url(app.download_url());
    Ok(false)
}

/// Abre el Explorador en `target` (o en su carpeta si es un archivo). El Explorador se toma de la carpeta de Windows
/// por `SHGetKnownFolderPath`, no de `PATH` ni de `%SystemRoot%`.
pub fn open_folder_in_explorer(target: &Path) {
    let folder = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    if let Some(windows) = windows_dir() {
        let _ = std::process::Command::new(windows.join("explorer.exe"))
            .arg(folder)
            .spawn();
    }
}

/// Abre una URL `https://` en el navegador predeterminado mediante `explorer.exe`
/// (tomado de `SHGetKnownFolderPath`, sin `PATH` ni shell).
pub fn open_external_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    if let Some(windows) = windows_dir() {
        let _ = std::process::Command::new(windows.join("explorer.exe"))
            .arg(url)
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rutas_candidatas_de_suite_otter() {
        let roots = vec![
            PathBuf::from(r"C:\Users\User\AppData\Local\Programs"),
            PathBuf::from(r"C:\Program Files"),
        ];

        let html = candidate_suite_exe_paths(SuiteApp::OtterHtml, &roots);
        assert_eq!(
            html,
            vec![
                roots[0].join("OtterHTML").join("OtterHTML.exe"),
                roots[0].join("OtterHTML").join("otter-html.exe"),
                roots[1].join("OtterHTML").join("OtterHTML.exe"),
                roots[1].join("OtterHTML").join("otter-html.exe"),
            ]
        );

        let office = candidate_suite_exe_paths(SuiteApp::OtterOffice, &roots);
        assert_eq!(
            office,
            vec![
                roots[0].join("OtterOffice").join("OtterOffice.exe"),
                roots[0].join("OtterOffice").join("otter-office.exe"),
                roots[1].join("OtterOffice").join("OtterOffice.exe"),
                roots[1].join("OtterOffice").join("otter-office.exe"),
            ]
        );

        assert!(candidate_suite_exe_paths(SuiteApp::OtterHtml, &[]).is_empty());
        assert_eq!(SuiteApp::OtterHtml.name(), "OtterHTML");
        assert_eq!(SuiteApp::OtterOffice.name(), "OtterOffice");
        assert_eq!(SuiteApp::OtterHtml.download_url(), OTTER_HTML_URL);
        assert_eq!(SuiteApp::OtterOffice.download_url(), OTTER_OFFICE_URL);
    }
}
