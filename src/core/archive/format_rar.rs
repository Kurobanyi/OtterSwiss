//! Formato RAR (solo extracción) usando el motor nativo en Rust `otter_unrar` (OtterUnrar).

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use otter_unrar::{RarArchive, RarEvent};

use super::paths::sanitize_archive_rel_path;
use super::progress::{ArchiveProgress, TelemetryCtx};
use super::staging::{
    create_staging_dir, discard_staging, finalize_staging_dir, read_zone_identifier,
};
use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::safe_fs::create_verified_new_file;

pub(super) fn extract_rar(
    archive_path: &Path,
    dest_dir: &Path,
    max_quota_bytes: u64,
    cancel: &AtomicBool,
    progress: Option<&Arc<Mutex<ArchiveProgress>>>,
) -> CoreResult<u64> {
    let zone = read_zone_identifier(archive_path);
    let archive = RarArchive::open(archive_path, None).map_err(|e| CoreError::Archive {
        message: format!("Error abriendo archivo RAR: {e}"),
        source: None,
    })?;

    let total_files = archive.entries().len();
    let total_uncompressed = archive.total_uncompressed_bytes();

    let mut tel = TelemetryCtx::new(progress);
    tel.init(total_files, total_uncompressed);

    let (parent, tmp_dir) = create_staging_dir(dest_dir)?;
    let mut active_file: Option<(File, String)> = None;
    let mut written = 0u64;
    let mut files_done = 0usize;

    let res = archive.extract_all(
        |event| match event {
            RarEvent::Begin { entry, .. } => {
                if cancel.load(Ordering::Relaxed) {
                    return Err(CoreError::Cancelled);
                }
                if entry.is_link {
                    files_done += 1;
                    return Ok(false);
                }
                let rel_path = sanitize_archive_rel_path(&entry.name)?;
                let rel_display = rel_path.to_string_lossy().into_owned();
                let out_path = tmp_dir.join(&rel_path);
                files_done += 1;

                if entry.is_dir {
                    std::fs::create_dir_all(&out_path)?;
                    tel.tick(Some(&rel_display), written, files_done, false);
                    return Ok(false);
                }

                if let Some(p) = out_path.parent() {
                    std::fs::create_dir_all(p)?;
                }
                let (out_file, _) = create_verified_new_file(&out_path, true)?;
                active_file = Some((out_file, rel_display));
                Ok(true)
            }
            RarEvent::Chunk { data, .. } => {
                if cancel.load(Ordering::Relaxed) {
                    return Err(CoreError::Cancelled);
                }
                written = written.saturating_add(data.len() as u64);
                if written > max_quota_bytes {
                    return Err(CoreError::archive_msg(format!(
                        "Límite de cuota ({max_quota_bytes} bytes) excedido"
                    )));
                }
                if let Some((ref mut out_file, ref rel_display)) = active_file {
                    out_file.write_all(data)?;
                    tel.tick(Some(rel_display), written, files_done, false);
                }
                Ok(true)
            }
            RarEvent::End { .. } => {
                if let Some((out_file, rel_display)) = active_file.take() {
                    out_file.sync_all()?;
                    tel.tick(Some(&rel_display), written, files_done, false);
                }
                Ok(true)
            }
        },
        |msg| CoreError::Archive {
            message: format!("Error extrayendo RAR: {msg}"),
            source: None,
        },
    );

    drop(active_file);
    if let Err(e) = res {
        discard_staging(&tmp_dir, parent);
        return Err(e);
    }

    finalize_staging_dir(&tmp_dir, dest_dir, parent, zone.as_deref())?;
    tel.finish(written, files_done);
    Ok(written)
}
