//! Eliminación segura de archivos enviándolos exclusivamente a la Papelera de reciclaje mediante Win32.
//!
//! Nunca ejecuta borrado directo en disco. Requiere confirmación y genera vista previa (Dry Run).

use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
    SHFileOperationW,
};
use windows::core::PCWSTR;

use crate::core::analyzer::{RecyclePreview, RecycleResult};
use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::wide::to_wide_null;

/// Genera la vista previa del reciclaje comprobando existencia y calculando el espacio total a liberar.
pub fn preview_recycle(paths: &[PathBuf]) -> RecyclePreview {
    let mut target_paths = Vec::new();
    let mut total_freed_bytes: u64 = 0;

    for p in paths {
        let clean = strip_extended_prefix(p);
        if clean.exists()
            && clean.is_file()
            && let Ok(meta) = std::fs::symlink_metadata(&clean)
            && !meta.file_type().is_symlink()
        {
            total_freed_bytes = total_freed_bytes.saturating_add(meta.len());
            target_paths.push(clean);
        }
    }

    RecyclePreview {
        file_count: target_paths.len(),
        total_freed_bytes,
        target_paths,
    }
}

/// Envía los archivos seleccionados a la Papelera de reciclaje de Windows con capacidad de restauración nativa.
pub fn move_to_recycle_bin(paths: &[PathBuf]) -> CoreResult<RecycleResult> {
    let preview = preview_recycle(paths);
    if preview.target_paths.is_empty() {
        return Ok(RecycleResult {
            recycled_count: 0,
            freed_bytes: 0,
        });
    }

    // `SHFileOperationW` exige una lista de rutas terminadas cada una en NUL más un NUL final extra (doble NUL),
    // y no acepta el prefijo `\\?\`.
    let mut double_null_wide: Vec<u16> = Vec::new();
    for p in &preview.target_paths {
        let mut w = to_wide_null(p);
        double_null_wide.append(&mut w);
    }
    double_null_wide.push(0);

    let flags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16;
    let mut op = SHFILEOPSTRUCTW {
        hwnd: Default::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(double_null_wide.as_ptr()),
        pTo: PCWSTR::null(),
        fFlags: flags,
        fAnyOperationsAborted: Default::default(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };

    // SAFETY: `double_null_wide` cuenta con doble terminador NUL y `pFrom` apunta a esa memoria viva.
    let res = unsafe { SHFileOperationW(&mut op) };

    if res != 0 {
        return Err(CoreError::SystemTool {
            message: format!("SHFileOperationW (Papelera) falló con código {res}"),
            source: Some(Box::new(std::io::Error::from_raw_os_error(res))),
        });
    }

    if op.fAnyOperationsAborted.as_bool() {
        return Err(CoreError::Cancelled);
    }

    Ok(RecycleResult {
        recycled_count: preview.file_count,
        freed_bytes: preview.total_freed_bytes,
    })
}

fn strip_extended_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vista_previa_de_archivos_inexistentes_es_vacia() {
        let preview = preview_recycle(&[
            PathBuf::from(r"C:\archivo_que_no_existe_123.txt"),
            PathBuf::from(r"C:\otro_falso_456.tmp"),
        ]);
        assert_eq!(preview.file_count, 0);
        assert_eq!(preview.total_freed_bytes, 0);
        assert!(preview.target_paths.is_empty());
    }
}
