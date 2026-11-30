//! IN-02: textos del Analizador de espacio y Buscador de duplicados en español e inglés.

pub struct AnalyzerStrings {
    pub tab_title: &'static str,
    pub section_title: &'static str,
    pub section_desc: &'static str,
    pub subtab_space: &'static str,
    pub subtab_duplicates: &'static str,
    pub select_drive: &'static str,
    pub btn_scan: &'static str,
    pub btn_cancel: &'static str,
    pub scanning_progress:
        fn(&dyn std::fmt::Display, &dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub hashing_progress: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub scan_cancelled: &'static str,
    pub duplicates_cancelled: &'static str,
    pub prompt_select_scan: &'static str,
    pub prompt_find_duplicates: &'static str,
    pub skip_system_folders: &'static str,
    pub btn_find_duplicates: &'static str,
    pub btn_cancel_duplicates: &'static str,
    pub sort_label: &'static str,
    pub sort_size: &'static str,
    pub sort_name: &'static str,
    pub sort_items: &'static str,
    pub view_list: &'static str,
    pub view_treemap: &'static str,
    pub folder_items: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub btn_up_level: &'static str,
    pub btn_open_explorer: &'static str,
    pub btn_keep_oldest: &'static str,
    pub btn_keep_newest: &'static str,
    pub btn_unselect_all: &'static str,
    pub btn_recycle_selected: &'static str,
    pub selected_summary: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub no_duplicates_found: &'static str,
    pub confirm_recycle_title: &'static str,
    pub confirm_recycle_desc: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub recycle_warning: &'static str,
    pub recycle_success: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub group_header: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub empty_folder: &'static str,
}

pub static ES: AnalyzerStrings = AnalyzerStrings {
    tab_title: "Espacio",
    section_title: "Analizador de espacio y duplicados",
    section_desc: "Visualiza qué carpetas consumen tu disco y encuentra duplicados para enviarlos a la Papelera.",
    subtab_space: "Distribución de espacio",
    subtab_duplicates: "Archivos duplicados",
    select_drive: "Unidad:",
    btn_scan: "Analizar unidad",
    btn_cancel: "Cancelar análisis",
    scanning_progress: |files, dirs, size| {
        format!("Escaneando… {files} archivos en {dirs} carpetas ({size})")
    },
    hashing_progress: |done, total| format!("Comparando firmas SHA-256… {done} de {total} grupos"),
    scan_cancelled: "Análisis cancelado por el usuario.",
    duplicates_cancelled: "Búsqueda de duplicados cancelada por el usuario.",
    prompt_select_scan: "Selecciona una unidad o carpeta y pulsa «Analizar unidad» para comenzar el escaneo.",
    prompt_find_duplicates: "Pulsa «Buscar duplicados» para comparar los archivos escaneados por tamaño, firma parcial y SHA-256.",
    skip_system_folders: "Omitir carpetas del sistema (Windows, Archivos de programa)",
    btn_find_duplicates: "Buscar duplicados",
    btn_cancel_duplicates: "Cancelar búsqueda",
    sort_label: "Ordenar:",
    sort_size: "Tamaño",
    sort_name: "Nombre",
    sort_items: "Archivos",
    view_list: "Lista",
    view_treemap: "Treemap",
    folder_items: |dirs, files| format!("{dirs} carpetas, {files} archivos"),
    btn_up_level: "Subir un nivel",
    btn_open_explorer: "Abrir carpeta",
    btn_keep_oldest: "Conservar más antiguos",
    btn_keep_newest: "Conservar más nuevos",
    btn_unselect_all: "Deseleccionar todo",
    btn_recycle_selected: "Mover a la Papelera",
    selected_summary: |count, size| {
        format!("Seleccionados: {count} archivos ({size} recuperables)")
    },
    no_duplicates_found: "No se encontraron archivos duplicados con los filtros actuales.",
    confirm_recycle_title: "¿Mover archivos a la Papelera de reciclaje?",
    confirm_recycle_desc: |count, size| {
        format!("Se enviarán {count} archivos ({size}) a la Papelera de reciclaje de Windows.")
    },
    recycle_warning: "Los archivos podrán restaurarse desde la Papelera si los necesitas más adelante.",
    recycle_success: |count, size| {
        format!("Se enviaron {count} archivos a la Papelera ({size} liberados).")
    },
    group_header: |count, size| format!("{count} copias idénticas • {size} cada una"),
    empty_folder: "Esta carpeta no contiene subdirectorios.",
};

pub static EN: AnalyzerStrings = AnalyzerStrings {
    tab_title: "Disk Space",
    section_title: "Disk space analyzer & duplicates",
    section_desc: "Inspect directory disk consumption and safely find duplicate files to recycle.",
    subtab_space: "Space Distribution",
    subtab_duplicates: "Duplicate Files",
    select_drive: "Drive:",
    btn_scan: "Analyze drive",
    btn_cancel: "Cancel analysis",
    scanning_progress: |files, dirs, size| {
        format!("Scanning… {files} files in {dirs} folders ({size})")
    },
    hashing_progress: |done, total| format!("Comparing SHA-256 hashes… {done} of {total} groups"),
    scan_cancelled: "Scan cancelled by the user.",
    duplicates_cancelled: "Duplicate search cancelled by the user.",
    prompt_select_scan: "Select a drive or directory and click \"Analyze drive\" to begin scanning.",
    prompt_find_duplicates: "Click \"Find duplicates\" to compare scanned files by size, partial hash and SHA-256.",
    skip_system_folders: "Skip system folders (Windows, Program Files)",
    btn_find_duplicates: "Find duplicates",
    btn_cancel_duplicates: "Cancel search",
    sort_label: "Sort:",
    sort_size: "Size",
    sort_name: "Name",
    sort_items: "Files",
    view_list: "List",
    view_treemap: "Treemap",
    folder_items: |dirs, files| format!("{dirs} folders, {files} files"),
    btn_up_level: "Up one level",
    btn_open_explorer: "Open folder",
    btn_keep_oldest: "Keep oldest",
    btn_keep_newest: "Keep newest",
    btn_unselect_all: "Deselect all",
    btn_recycle_selected: "Move to Recycle Bin",
    selected_summary: |count, size| format!("Selected: {count} files ({size} recoverable)"),
    no_duplicates_found: "No duplicate files found with the current filters.",
    confirm_recycle_title: "Move files to Recycle Bin?",
    confirm_recycle_desc: |count, size| {
        format!("Will send {count} files ({size}) to the Windows Recycle Bin.")
    },
    recycle_warning: "Files can be restored from the Recycle Bin if needed later.",
    recycle_success: |count, size| format!("Sent {count} files to the Recycle Bin ({size} freed)."),
    group_header: |count, size| format!("{count} identical copies • {size} each"),
    empty_folder: "This folder contains no subdirectories.",
};

#[cfg(test)]
mod tests {
    use super::*;

    /// IN-06: ningún texto vacío y los que llevan puntos suspensivos usan «…».
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN] {
            for f in [
                s.tab_title,
                s.section_title,
                s.section_desc,
                s.subtab_space,
                s.subtab_duplicates,
                s.select_drive,
                s.btn_scan,
                s.btn_cancel,
                s.scan_cancelled,
                s.duplicates_cancelled,
                s.prompt_select_scan,
                s.prompt_find_duplicates,
                s.skip_system_folders,
                s.btn_find_duplicates,
                s.btn_cancel_duplicates,
                s.sort_label,
                s.sort_size,
                s.sort_name,
                s.sort_items,
                s.view_list,
                s.view_treemap,
                s.btn_up_level,
                s.btn_open_explorer,
                s.btn_keep_oldest,
                s.btn_keep_newest,
                s.btn_unselect_all,
                s.btn_recycle_selected,
                s.no_duplicates_found,
                s.confirm_recycle_title,
                s.recycle_warning,
                s.empty_folder,
            ] {
                assert!(!f.trim().is_empty());
                assert!(!f.contains("..."), "usar «…»: {f}");
            }
        }
    }
}
