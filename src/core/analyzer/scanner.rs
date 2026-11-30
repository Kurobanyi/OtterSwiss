//! Escaneo paralelo y cancelable de espacio en disco usando `FindFirstFileExW` / `FindNextFileW`.
//!
//! Omite de forma estricta reparse points (symlinks, junctions de NTFS y montajes) para evitar bucles
//! infinitos y saltos no deseados a otros volúmenes o carpetas críticas del sistema.

use std::cmp::Reverse;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_FLAGS, FindClose,
    FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, WIN32_FIND_DATAW,
};
use windows::core::PCWSTR;

use crate::core::analyzer::{DirNode, ScanProgress, ScannedFileInfo};
use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::safe_fs::canonical_dos_path;
use crate::core::platform::wide::to_wide_null;

const MAX_DIRECTORY_DEPTH: usize = 64;
const PROGRESS_NOTIFICATION_INTERVAL: u64 = 500;
const WINDOWS_TICK_100NS_IN_SEC: u64 = 10_000_000;
const SECS_BETWEEN_1601_AND_1970: u64 = 11_644_473_600;

struct FindHandleGuard(HANDLE);

impl Drop for FindHandleGuard {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE && !self.0.is_invalid() {
            // SAFETY: el handle proviene de `FindFirstFileExW` y se cierra aquí sin reuso.
            let _ = unsafe { FindClose(self.0) };
        }
    }
}

struct AtomicScanCounters {
    files: AtomicU64,
    dirs: AtomicU64,
    bytes: AtomicU64,
}

impl AtomicScanCounters {
    fn new() -> Self {
        Self {
            files: AtomicU64::new(0),
            dirs: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
        }
    }

    fn record_dir(&self, dir: &Path, cb: Option<&(dyn Fn(&ScanProgress) + Sync)>) {
        let dirs = self.dirs.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        let files = self.files.load(Ordering::Relaxed);
        if let Some(notify) = cb
            && files
                .saturating_add(dirs)
                .is_multiple_of(PROGRESS_NOTIFICATION_INTERVAL)
        {
            notify(&ScanProgress {
                files_scanned: files,
                dirs_scanned: dirs,
                bytes_scanned: self.bytes.load(Ordering::Relaxed),
                current_directory: dir.to_path_buf(),
            });
        }
    }

    fn record_file(&self, size: u64, dir: &Path, cb: Option<&(dyn Fn(&ScanProgress) + Sync)>) {
        let files = self.files.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        let bytes = self
            .bytes
            .fetch_add(size, Ordering::Relaxed)
            .saturating_add(size);
        let dirs = self.dirs.load(Ordering::Relaxed);
        if let Some(notify) = cb
            && files
                .saturating_add(dirs)
                .is_multiple_of(PROGRESS_NOTIFICATION_INTERVAL)
        {
            notify(&ScanProgress {
                files_scanned: files,
                dirs_scanned: dirs,
                bytes_scanned: bytes,
                current_directory: dir.to_path_buf(),
            });
        }
    }

    fn snapshot(&self, dir: &Path) -> ScanProgress {
        ScanProgress {
            files_scanned: self.files.load(Ordering::Relaxed),
            dirs_scanned: self.dirs.load(Ordering::Relaxed),
            bytes_scanned: self.bytes.load(Ordering::Relaxed),
            current_directory: dir.to_path_buf(),
        }
    }
}

struct ImmediateScan {
    total_size_bytes: u64,
    file_count: u64,
    child_dirs: Vec<PathBuf>,
    files: Vec<ScannedFileInfo>,
}

/// Escanea un árbol de directorios en paralelo y de forma cancelable, construyendo el árbol de tamaños y archivos.
pub fn scan_directory_tree(
    root: &Path,
    cancel: &AtomicBool,
    on_progress: Option<&(dyn Fn(&ScanProgress) + Sync)>,
) -> CoreResult<(DirNode, Vec<ScannedFileInfo>)> {
    let canonical_root = canonical_dos_path(root)?;
    let counters = AtomicScanCounters::new();
    counters.record_dir(&canonical_root, on_progress);

    let root_name = dir_display_name(&canonical_root);
    let immediate = scan_immediate(&canonical_root, cancel, &counters, on_progress)?;

    let mut total_size_bytes = immediate.total_size_bytes;
    let mut file_count = immediate.file_count;
    let mut dir_count = immediate.child_dirs.len() as u64;
    let mut files_out = immediate.files;
    let mut children = scan_children_parallel(
        immediate.child_dirs,
        cancel,
        &counters,
        on_progress,
        &mut files_out,
    )?;

    for child in &children {
        total_size_bytes = total_size_bytes.saturating_add(child.total_size_bytes);
        file_count = file_count.saturating_add(child.file_count);
        dir_count = dir_count.saturating_add(child.dir_count);
    }

    children.sort_by_key(|a| Reverse(a.total_size_bytes));
    if let Some(notify) = on_progress {
        notify(&counters.snapshot(&canonical_root));
    }

    Ok((
        DirNode {
            name: root_name,
            path: canonical_root,
            total_size_bytes,
            file_count,
            dir_count,
            children,
        },
        files_out,
    ))
}

fn scan_children_parallel(
    child_dirs: Vec<PathBuf>,
    cancel: &AtomicBool,
    counters: &AtomicScanCounters,
    on_progress: Option<&(dyn Fn(&ScanProgress) + Sync)>,
    files_out: &mut Vec<ScannedFileInfo>,
) -> CoreResult<Vec<DirNode>> {
    if child_dirs.is_empty() {
        return Ok(Vec::new());
    }

    let worker_count = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4)
        .clamp(2, 8)
        .min(child_dirs.len());

    let queue: Mutex<VecDeque<PathBuf>> = Mutex::new(child_dirs.into_iter().collect());
    let shared_nodes: Mutex<Vec<DirNode>> = Mutex::new(Vec::new());
    let shared_files: Mutex<Vec<ScannedFileInfo>> = Mutex::new(Vec::new());
    let first_err: Mutex<Option<CoreError>> = Mutex::new(None);

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| {
                let mut local_files = Vec::new();
                let mut local_nodes = Vec::new();
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        let mut err_guard = first_err.lock().unwrap_or_else(|p| p.into_inner());
                        if err_guard.is_none() {
                            *err_guard = Some(CoreError::Cancelled);
                        }
                        break;
                    }
                    let next_dir = {
                        let mut q = queue.lock().unwrap_or_else(|p| p.into_inner());
                        q.pop_front()
                    };
                    let Some(dir_path) = next_dir else {
                        break;
                    };
                    match scan_dir_recursive(
                        &dir_path,
                        1,
                        cancel,
                        counters,
                        on_progress,
                        &mut local_files,
                    ) {
                        Ok(node) => local_nodes.push(node),
                        Err(e) => {
                            let mut err_guard = first_err.lock().unwrap_or_else(|p| p.into_inner());
                            if err_guard.is_none() {
                                *err_guard = Some(e);
                            }
                            break;
                        }
                    }
                }
                if !local_nodes.is_empty() {
                    let mut nodes_guard = shared_nodes.lock().unwrap_or_else(|p| p.into_inner());
                    nodes_guard.extend(local_nodes);
                }
                if !local_files.is_empty() {
                    let mut files_guard = shared_files.lock().unwrap_or_else(|p| p.into_inner());
                    files_guard.extend(local_files);
                }
            });
        }
    });

    if let Some(err) = first_err.into_inner().unwrap_or_else(|p| p.into_inner()) {
        return Err(err);
    }

    let collected_files = shared_files.into_inner().unwrap_or_else(|p| p.into_inner());
    files_out.extend(collected_files);
    Ok(shared_nodes.into_inner().unwrap_or_else(|p| p.into_inner()))
}

fn scan_dir_recursive(
    dir: &Path,
    depth: usize,
    cancel: &AtomicBool,
    counters: &AtomicScanCounters,
    on_progress: Option<&(dyn Fn(&ScanProgress) + Sync)>,
    files_out: &mut Vec<ScannedFileInfo>,
) -> CoreResult<DirNode> {
    if cancel.load(Ordering::Relaxed) {
        return Err(CoreError::Cancelled);
    }

    let dir_name = dir_display_name(dir);
    if depth >= MAX_DIRECTORY_DEPTH {
        return Ok(DirNode {
            name: dir_name,
            path: dir.to_path_buf(),
            total_size_bytes: 0,
            file_count: 0,
            dir_count: 0,
            children: Vec::new(),
        });
    }

    counters.record_dir(dir, on_progress);
    let immediate = scan_immediate(dir, cancel, counters, on_progress)?;
    let mut total_size_bytes = immediate.total_size_bytes;
    let mut file_count = immediate.file_count;
    let mut dir_count = immediate.child_dirs.len() as u64;
    files_out.extend(immediate.files);

    let mut children = Vec::with_capacity(immediate.child_dirs.len());
    for child_path in immediate.child_dirs {
        let child_node = scan_dir_recursive(
            &child_path,
            depth + 1,
            cancel,
            counters,
            on_progress,
            files_out,
        )?;
        total_size_bytes = total_size_bytes.saturating_add(child_node.total_size_bytes);
        file_count = file_count.saturating_add(child_node.file_count);
        dir_count = dir_count.saturating_add(child_node.dir_count);
        children.push(child_node);
    }

    children.sort_by_key(|a| Reverse(a.total_size_bytes));

    Ok(DirNode {
        name: dir_name,
        path: dir.to_path_buf(),
        total_size_bytes,
        file_count,
        dir_count,
        children,
    })
}

fn scan_immediate(
    dir: &Path,
    cancel: &AtomicBool,
    counters: &AtomicScanCounters,
    on_progress: Option<&(dyn Fn(&ScanProgress) + Sync)>,
) -> CoreResult<ImmediateScan> {
    let pattern = dir.join("*");
    let pattern_w = to_wide_null(&pattern);
    let mut find_data = WIN32_FIND_DATAW::default();

    // SAFETY: `pattern_w` termina en NUL; `find_data` recibe resultados; el descriptor queda en `FindHandleGuard`.
    let raw_handle = unsafe {
        FindFirstFileExW(
            PCWSTR(pattern_w.as_ptr()),
            FindExInfoBasic,
            (&mut find_data as *mut WIN32_FIND_DATAW).cast::<c_void>(),
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_FLAGS(0),
        )
    };

    let Ok(handle_val) = raw_handle else {
        return Ok(ImmediateScan {
            total_size_bytes: 0,
            file_count: 0,
            child_dirs: Vec::new(),
            files: Vec::new(),
        });
    };

    let guard = FindHandleGuard(handle_val);
    let mut total_size_bytes: u64 = 0;
    let mut file_count: u64 = 0;
    let mut child_dirs = Vec::new();
    let mut files = Vec::new();

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }

        let item_name = wide_slice_to_string(&find_data.cFileName);
        let attrs = find_data.dwFileAttributes;
        let is_special = item_name == "." || item_name == "..";
        let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0;
        let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY.0) != 0;

        if !is_special && !is_reparse && !item_name.is_empty() {
            let child_path = dir.join(&item_name);
            if is_dir {
                child_dirs.push(child_path);
            } else {
                let size =
                    ((find_data.nFileSizeHigh as u64) << 32) | (find_data.nFileSizeLow as u64);
                let modified = filetime_to_system_time(&find_data.ftLastWriteTime);
                total_size_bytes = total_size_bytes.saturating_add(size);
                file_count = file_count.saturating_add(1);
                counters.record_file(size, dir, on_progress);
                files.push(ScannedFileInfo {
                    path: child_path,
                    size_bytes: size,
                    modified,
                });
            }
        }

        // SAFETY: `guard.0` es válido y `find_data` recibe la siguiente entrada.
        match unsafe { FindNextFileW(guard.0, &mut find_data) } {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => break,
            Err(_) => break,
        }
    }

    Ok(ImmediateScan {
        total_size_bytes,
        file_count,
        child_dirs,
        files,
    })
}

fn dir_display_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.to_string_lossy().into_owned())
}

fn filetime_to_system_time(ft: &FILETIME) -> SystemTime {
    let intervals = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    let epoch_diff_intervals = SECS_BETWEEN_1601_AND_1970.saturating_mul(WINDOWS_TICK_100NS_IN_SEC);

    if intervals >= epoch_diff_intervals {
        let nanos = intervals
            .saturating_sub(epoch_diff_intervals)
            .saturating_mul(100);
        UNIX_EPOCH + Duration::from_nanos(nanos)
    } else {
        UNIX_EPOCH
    }
}

fn wide_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_de_filetime_a_system_time() {
        let ft_zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        assert_eq!(filetime_to_system_time(&ft_zero), UNIX_EPOCH);

        let intervals_1970 = SECS_BETWEEN_1601_AND_1970 * WINDOWS_TICK_100NS_IN_SEC;
        let ft_1970 = FILETIME {
            dwLowDateTime: (intervals_1970 & 0xFFFF_FFFF) as u32,
            dwHighDateTime: (intervals_1970 >> 32) as u32,
        };
        assert_eq!(filetime_to_system_time(&ft_1970), UNIX_EPOCH);
    }
}
