//! IN-02: textos de la ventana (título, aviso de actualización), de la cola de instalación y de los diálogos
//! nativos que salen antes de abrir Dioxus (WebView2 que falta, error inesperado).

pub struct ShellStrings {
    pub window_title: &'static str,
    pub window_title_archiver: &'static str,
    pub webview2_title: &'static str,
    pub webview2_ask: &'static str,
    pub webview2_not_detected: &'static str,
    pub webview2_failed: fn(&dyn std::fmt::Display) -> String,
    pub panic_title: &'static str,
    pub panic_intro: &'static str,
    pub panic_unknown: &'static str,
    pub download_and_install: &'static str,
    pub release_notes: &'static str,
    pub update_available_v: fn(&dyn std::fmt::Display) -> String,
    pub current_version_v_new_version: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub downloading: fn(&dyn std::fmt::Display) -> String,
    pub installing_dep: fn(&dyn std::fmt::Display) -> String,
    pub dep_installed: fn(&dyn std::fmt::Display) -> String,
    pub queue_apps: fn(&dyn std::fmt::Display) -> String,
    pub standard_mode: &'static str,
    pub standard_mode_hint: &'static str,
    pub relaunch_as_admin: &'static str,
    pub navigation: &'static str,
    /// Etiquetas de sección en la barra de navegación, en el orden de `ActiveTab::ALL`.
    pub page_labels: [&'static str; 13],
    /// Descripción bajo el título de cada página, en el orden de `ActiveTab::ALL`.
    pub page_descriptions: [&'static str; 13],
}

pub static ES: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Suite Nativa Win32",
    window_title_archiver: "OtterSwiss — Archivador",
    webview2_title: "OtterSwiss — Falta WebView2",
    webview2_ask: "OtterSwiss necesita Microsoft Edge WebView2 Runtime para mostrar su ventana y no está instalado.\n\n\
        ¿Descargarlo e instalarlo ahora desde Microsoft? (unos 2 MB, verificado antes de ejecutarse)",
    webview2_not_detected: "WebView2 se instaló pero todavía no se detecta. Vuelve a abrir OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "No se pudo instalar WebView2: {e}\n\nInstálalo desde \
             https://developer.microsoft.com/microsoft-edge/webview2/ y vuelve a abrir OtterSwiss."
        )
    },
    panic_title: "OtterSwiss — Error inesperado",
    panic_intro: "OtterSwiss se cerró por un error inesperado:",
    panic_unknown: "error desconocido",
    download_and_install: "Descargar e instalar",
    release_notes: "Notas de la versión:",
    update_available_v: |a0| format!("Actualización disponible: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Versión actual: v{pkg_ver} → Nueva versión: v{a1}")
    },
    downloading: |a0| format!("Descargando {a0}%…"),
    installing_dep: |dep_id| format!("Instalando '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' instalado."),
    queue_apps: |apps| format!("Cola: {apps}…"),
    standard_mode: "Modo estándar",
    standard_mode_hint: "Lo que cambia el sistema (optimizar, Debloater, DNS, drivers, tienda, servicios/equipo al inicio) y parte de la limpieza piden administrador; el resto funciona así.",
    relaunch_as_admin: "Reabrir como administrador",
    navigation: "Secciones",
    page_labels: [
        "Inicio",
        "Limpiador",
        "Debloater",
        "DNS",
        "Drivers",
        "Archivos",
        "Herramientas",
        "Desinstalador",
        "Arranque",
        "Espacio",
        "Monitor",
        "Hardware",
        "Sensores",
    ],
    page_descriptions: [
        "Resumen del equipo y optimización con respaldo para revertir.",
        "Libera espacio borrando temporales, cachés y la papelera.",
        "Quita apps preinstaladas y desactiva anuncios y telemetría.",
        "Mide y cambia los servidores DNS de tus adaptadores de red.",
        "Revisa tus dispositivos y busca drivers actualizados.",
        "Comprime y extrae archivos ZIP, 7Z y TAR.GZ.",
        "Instala apps, runtimes y el menú contextual del Explorador.",
        "Desinstala programas y borra lo que dejan atrás.",
        "Controla qué programas, tareas y servicios arrancan con Windows.",
        "Analiza el consumo de espacio en disco y encuentra duplicados para reciclar.",
        "Supervisa el rendimiento del sistema en tiempo real y revisa conexiones de red.",
        "Especificaciones detalladas de tu equipo y salud S.M.A.R.T./NVMe.",
        "Temperaturas de CPU y GPU en tiempo real.",
    ],
};

pub static EN: ShellStrings = ShellStrings {
    window_title: "OtterSwiss — Native Win32 Suite",
    window_title_archiver: "OtterSwiss — Archiver",
    webview2_title: "OtterSwiss — WebView2 required",
    webview2_ask: "OtterSwiss needs the Microsoft Edge WebView2 Runtime to show its window, and it is not installed.\n\n\
        Download and install it now from Microsoft? (about 2 MB, verified before running)",
    webview2_not_detected: "WebView2 was installed but is not detected yet. Restart OtterSwiss.",
    webview2_failed: |e| {
        format!(
            "WebView2 could not be installed: {e}\n\nInstall it from \
             https://developer.microsoft.com/microsoft-edge/webview2/ and open OtterSwiss again."
        )
    },
    panic_title: "OtterSwiss — Unexpected error",
    panic_intro: "OtterSwiss closed because of an unexpected error:",
    panic_unknown: "unknown error",
    download_and_install: "Download and Install",
    release_notes: "Release Notes:",
    update_available_v: |a0| format!("Update available: v{a0}"),
    current_version_v_new_version: |pkg_ver, a1| {
        format!("Current version: v{pkg_ver} → New version: v{a1}")
    },
    downloading: |a0| format!("Downloading {a0}%…"),
    installing_dep: |dep_id| format!("Installing '{dep_id}'…"),
    dep_installed: |dep_id| format!("'{dep_id}' installed."),
    queue_apps: |apps| format!("Queue: {apps}…"),
    standard_mode: "Standard mode",
    standard_mode_hint: "What changes the system (optimizer, Debloater, DNS, drivers, store, machine/service startup) and part of the cleanup need an administrator; the rest works as is.",
    relaunch_as_admin: "Reopen as administrator",
    navigation: "Sections",
    page_labels: [
        "Home",
        "Cleaner",
        "Debloater",
        "DNS",
        "Drivers",
        "Archiver",
        "Tools & Store",
        "Uninstaller",
        "Startup",
        "Space",
        "Monitor",
        "Hardware",
        "Sensors",
    ],
    page_descriptions: [
        "System overview and optimization with a backup to revert.",
        "Free up space by deleting temporary files, caches and the Recycle Bin.",
        "Remove preinstalled apps and turn off ads and telemetry.",
        "Measure and change the DNS servers of your network adapters.",
        "Review your devices and look for updated drivers.",
        "Compress and extract ZIP, 7Z and TAR.GZ files.",
        "Install apps, runtimes and the File Explorer context menu.",
        "Uninstall programs and remove what they leave behind.",
        "Manage which apps, tasks and services launch with Windows.",
        "Analyze disk space usage and safely find duplicates to recycle.",
        "Monitor system performance in live and inspect active network connections.",
        "Detailed PC specifications and S.M.A.R.T./NVMe storage health.",
        "Live CPU and GPU temperatures.",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Ningún texto vacío en ningún idioma.
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN] {
            for f in [
                s.download_and_install,
                s.release_notes,
                s.window_title,
                s.window_title_archiver,
                s.webview2_title,
                s.webview2_ask,
                s.webview2_not_detected,
                s.panic_title,
                s.panic_intro,
                s.panic_unknown,
                s.standard_mode,
                s.standard_mode_hint,
                s.relaunch_as_admin,
                s.navigation,
            ]
            .into_iter()
            .chain(s.page_labels)
            .chain(s.page_descriptions)
            {
                assert!(!f.trim().is_empty());
            }
        }
    }
}
