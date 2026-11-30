//! Detección de archivos duplicados por etapas (pipeline de 3 niveles: tamaño → hash parcial 16 KB → SHA-256 completo).

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::core::analyzer::{DuplicateFile, DuplicateGroup, ScannedFileInfo, SelectionStrategy};
use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::safe_fs::open_verified_file_read;

const PARTIAL_HASH_BYTES: usize = 16 * 1024;
const STREAM_BUFFER_BYTES: usize = 64 * 1024;

/// Analiza la lista de archivos escaneados y devuelve los grupos de duplicados encontrados.
pub fn find_duplicate_groups(
    files: &[ScannedFileInfo],
    cancel: &AtomicBool,
    on_group_progress: Option<&dyn Fn(usize, usize)>,
) -> CoreResult<Vec<DuplicateGroup>> {
    let mut size_map: HashMap<u64, Vec<&ScannedFileInfo>> = HashMap::new();
    for f in files {
        if f.size_bytes > 0 {
            size_map.entry(f.size_bytes).or_default().push(f);
        }
    }
    size_map.retain(|_, list| list.len() >= 2);

    if size_map.is_empty() {
        return Ok(Vec::new());
    }

    let mut partial_map: HashMap<(u64, String), Vec<&ScannedFileInfo>> = HashMap::new();
    for (&size, candidates) in &size_map {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        for file in candidates {
            if let Ok(partial_hash) = compute_partial_hash(&file.path) {
                partial_map
                    .entry((size, partial_hash))
                    .or_default()
                    .push(file);
            }
        }
    }
    partial_map.retain(|_, list| list.len() >= 2);

    let total_groups_to_check = partial_map.len();
    let mut checked_groups_count = 0usize;

    let mut full_hash_map: HashMap<(u64, String), Vec<&ScannedFileInfo>> = HashMap::new();
    for ((size, _), candidates) in partial_map {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        for file in candidates {
            if let Ok(full_hash) = compute_full_sha256(&file.path, cancel) {
                full_hash_map
                    .entry((size, full_hash))
                    .or_default()
                    .push(file);
            }
        }
        checked_groups_count += 1;
        if let Some(cb) = on_group_progress {
            cb(checked_groups_count, total_groups_to_check);
        }
    }
    full_hash_map.retain(|_, list| list.len() >= 2);

    let mut result: Vec<DuplicateGroup> = full_hash_map
        .into_iter()
        .map(|((file_size, hash_sha256), items)| {
            let files = items
                .into_iter()
                .map(|item| DuplicateFile {
                    path: item.path.clone(),
                    size_bytes: item.size_bytes,
                    modified: item.modified,
                    is_selected: false,
                })
                .collect();
            DuplicateGroup {
                file_size,
                hash_sha256,
                files,
            }
        })
        .collect();

    result.sort_by(|a, b| {
        let wasted_a = a
            .file_size
            .saturating_mul(a.files.len().saturating_sub(1) as u64);
        let wasted_b = b
            .file_size
            .saturating_mul(b.files.len().saturating_sub(1) as u64);
        wasted_b.cmp(&wasted_a)
    });

    Ok(result)
}

/// Aplica una estrategia de selección automática sobre los grupos de duplicados.
pub fn apply_selection_strategy(groups: &mut [DuplicateGroup], strategy: SelectionStrategy) {
    for group in groups {
        match strategy {
            SelectionStrategy::UnselectAll => {
                for f in &mut group.files {
                    f.is_selected = false;
                }
            }
            SelectionStrategy::KeepOldest => {
                let oldest_idx = group
                    .files
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, f)| f.modified)
                    .map(|(idx, _)| idx)
                    .unwrap_or(0);

                for (idx, f) in group.files.iter_mut().enumerate() {
                    f.is_selected = idx != oldest_idx;
                }
            }
            SelectionStrategy::KeepNewest => {
                let newest_idx = group
                    .files
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, f)| f.modified)
                    .map(|(idx, _)| idx)
                    .unwrap_or(0);

                for (idx, f) in group.files.iter_mut().enumerate() {
                    f.is_selected = idx != newest_idx;
                }
            }
        }
    }
}

fn compute_partial_hash(path: &Path) -> CoreResult<String> {
    let (mut file, _info) = open_verified_file_read(path, false, None)?;
    let mut buf = [0u8; PARTIAL_HASH_BYTES];
    let bytes_read = file.read(&mut buf).map_err(CoreError::Io)?;
    let mut hasher = Sha256::new();
    hasher.update(&buf[..bytes_read]);
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn compute_full_sha256(path: &Path, cancel: &AtomicBool) -> CoreResult<String> {
    let (mut file, _info) = open_verified_file_read(path, false, None)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; STREAM_BUFFER_BYTES];

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        let n = file.read(&mut buf).map_err(CoreError::Io)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn estrategia_de_seleccion_conserva_antiguo_o_nuevo() {
        let now = std::time::SystemTime::now();
        let mut group = DuplicateGroup {
            file_size: 1024,
            hash_sha256: "abc".into(),
            files: vec![
                DuplicateFile {
                    path: "c:\\a.txt".into(),
                    size_bytes: 1024,
                    modified: now - Duration::from_secs(100),
                    is_selected: false,
                },
                DuplicateFile {
                    path: "c:\\b.txt".into(),
                    size_bytes: 1024,
                    modified: now - Duration::from_secs(10),
                    is_selected: false,
                },
            ],
        };

        apply_selection_strategy(
            std::slice::from_mut(&mut group),
            SelectionStrategy::KeepOldest,
        );
        assert!(!group.files[0].is_selected);
        assert!(group.files[1].is_selected);

        apply_selection_strategy(
            std::slice::from_mut(&mut group),
            SelectionStrategy::KeepNewest,
        );
        assert!(group.files[0].is_selected);
        assert!(!group.files[1].is_selected);
    }
}
