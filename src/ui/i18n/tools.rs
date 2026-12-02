//! IN-02: textos de la vista tools. Un campo por texto; el compilador exige los dos idiomas.

pub struct ToolsStrings {
    pub confirm_remove_menu_desc: &'static str,
    pub confirm_remove_menu_title: &'static str,
    pub essential_official_windows_libraries: &'static str,
    pub explorer_context_menu: &'static str,
    pub gaming_runtimes: &'static str,
    pub install: &'static str,
    pub installing_please_keep_otterswiss_open: &'static str,
    pub missing: &'static str,
    pub failed: &'static str,
    pub categories_label: &'static str,
    pub not_installed: &'static str,
    pub right_click_compress_zip_extract: &'static str,
    pub install_selected: fn(&dyn std::fmt::Display) -> String,
    pub repair_title: &'static str,
    pub repair_note: &'static str,
    pub repair_running: &'static str,
    pub repair_done_ok: &'static str,
    pub repair_done_warn: &'static str,
    pub action_restore_point: &'static str,
    pub action_dism_check: &'static str,
    pub action_dism_restore: &'static str,
    pub action_sfc: &'static str,
    pub action_net_reset: &'static str,
    pub action_power_requests: &'static str,
}

pub static ES: ToolsStrings = ToolsStrings {
    confirm_remove_menu_desc: "Comprimir y Extraer dejan de aparecer al hacer clic derecho en el Explorador. Puedes volver a instalarlo cuando quieras.",
    confirm_remove_menu_title: "¿Quitar el menú contextual?",
    essential_official_windows_libraries: "Bibliotecas oficiales esenciales",
    explorer_context_menu: "Menú contextual del Explorador",
    gaming_runtimes: "Dependencias para juegos",
    install: "Instalar",
    installing_please_keep_otterswiss_open: "No cierres OtterSwiss hasta que termine.",
    missing: "Faltante",
    failed: "Error",
    categories_label: "Categorías",
    not_installed: "No instalado",
    right_click_compress_zip_extract: "Agrega Comprimir (.zip) y Extraer al clic derecho",
    install_selected: |selected_count| format!("Instalar ({selected_count})"),
    repair_title: "Salud y reparación del sistema",
    repair_note: "Herramientas nativas de Windows (requiere abrir OtterSwiss como administrador).",
    repair_running: "Ejecutando tarea del sistema…",
    repair_done_ok: "Operación completada correctamente.",
    repair_done_warn: "La herramienta terminó con advertencias o errores.",
    action_restore_point: "Punto de restauración",
    action_dism_check: "DISM CheckHealth",
    action_dism_restore: "DISM RestoreHealth",
    action_sfc: "SFC /scannow",
    action_net_reset: "Reset Winsock + DNS",
    action_power_requests: "Diagnóstico de reposo",
};

pub static EN: ToolsStrings = ToolsStrings {
    confirm_remove_menu_desc: "Compress and Extract stop showing up when you right-click in File Explorer. You can install it again at any time.",
    confirm_remove_menu_title: "Remove the context menu?",
    essential_official_windows_libraries: "Essential official Windows libraries",
    explorer_context_menu: "Explorer context menu",
    gaming_runtimes: "Gaming runtimes",
    install: "Install",
    installing_please_keep_otterswiss_open: "Keep OtterSwiss open until it finishes.",
    missing: "Missing",
    failed: "Failed",
    categories_label: "Categories",
    not_installed: "Not installed",
    right_click_compress_zip_extract: "Adds Compress (.zip) and Extract to the right-click menu",
    install_selected: |selected_count| format!("Install ({selected_count})"),
    repair_title: "System health & repair",
    repair_note: "Native Windows repair tools (requires running OtterSwiss as administrator).",
    repair_running: "Running system task…",
    repair_done_ok: "Operation completed successfully.",
    repair_done_warn: "The tool finished with warnings or errors.",
    action_restore_point: "Create restore point",
    action_dism_check: "DISM CheckHealth",
    action_dism_restore: "DISM RestoreHealth",
    action_sfc: "SFC /scannow",
    action_net_reset: "Reset Winsock + DNS",
    action_power_requests: "Wake requests",
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Ningún texto vacío en ningún idioma y elipsis tipográficas correctas.
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN] {
            for f in [
                s.confirm_remove_menu_desc,
                s.confirm_remove_menu_title,
                s.essential_official_windows_libraries,
                s.explorer_context_menu,
                s.gaming_runtimes,
                s.install,
                s.installing_please_keep_otterswiss_open,
                s.missing,
                s.failed,
                s.categories_label,
                s.not_installed,
                s.right_click_compress_zip_extract,
                s.repair_title,
                s.repair_note,
                s.repair_running,
                s.repair_done_ok,
                s.repair_done_warn,
                s.action_restore_point,
                s.action_dism_check,
                s.action_dism_restore,
                s.action_sfc,
                s.action_net_reset,
                s.action_power_requests,
            ] {
                assert!(!f.trim().is_empty());
                assert!(!f.contains("..."), "usar «…»: {f}");
            }
        }
    }
}
