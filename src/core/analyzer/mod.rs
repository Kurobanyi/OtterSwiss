//! Analizador de espacio en disco y buscador de duplicados.
//!
//! Recorre directorios sin seguir junctions ni symlinks, agrupa carpetas por tamaño para visualización
//! en árbol o treemap, detecta duplicados por etapas (tamaño → hash parcial 16 KB → SHA-256 completo)
//! y envía archivos exclusivamente a la Papelera de reciclaje mediante la API nativa de Windows con vista previa.

pub mod duplicates;
pub mod recycle;
pub mod scanner;

use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirNode {
    pub name: String,
    pub path: PathBuf,
    pub total_size_bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub children: Vec<DirNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedFileInfo {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified: SystemTime,
}

#[derive(Debug, Clone, Default)]
pub struct ScanProgress {
    pub files_scanned: u64,
    pub dirs_scanned: u64,
    pub bytes_scanned: u64,
    pub current_directory: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateFile {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified: SystemTime,
    pub is_selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub file_size: u64,
    pub hash_sha256: String,
    pub files: Vec<DuplicateFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionStrategy {
    KeepOldest,
    KeepNewest,
    UnselectAll,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecyclePreview {
    pub target_paths: Vec<PathBuf>,
    pub total_freed_bytes: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecycleResult {
    pub recycled_count: usize,
    pub freed_bytes: u64,
}
