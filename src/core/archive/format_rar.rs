//! Formato RAR (solo extracción) usando el motor nativo en Rust `otter_unrar` (OtterUnrar).

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use otter_unrar::{RarArchive, RarEvent, RarExtractError};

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
    password: Option<&str>,
    max_quota_bytes: u64,
    cancel: &AtomicBool,
    progress: Option<&Arc<Mutex<ArchiveProgress>>>,
) -> CoreResult<u64> {
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8);
    extract_with_workers(
        archive_path,
        dest_dir,
        password,
        max_quota_bytes,
        cancel,
        progress,
        workers,
    )
}

fn extract_with_workers(
    archive_path: &Path,
    dest_dir: &Path,
    password: Option<&str>,
    max_quota_bytes: u64,
    cancel: &AtomicBool,
    progress: Option<&Arc<Mutex<ArchiveProgress>>>,
    workers: usize,
) -> CoreResult<u64> {
    let zone = read_zone_identifier(archive_path);
    let had_password = password.is_some();
    let archive = RarArchive::open(archive_path, password)
        .map_err(|e| classify_open_error(&e, had_password))?;

    let any_encrypted = archive.entries().iter().any(|item| item.is_encrypted);
    if !had_password && any_encrypted {
        return Err(CoreError::PasswordRequired);
    }

    let total_files = archive.entries().len();
    let total_uncompressed = archive.total_uncompressed_bytes();

    let tel = TelemetryCtx::new(progress);
    tel.init(total_files, total_uncompressed);

    let (parent, tmp_dir) = create_staging_dir(dest_dir)?;
    let totals = &Mutex::new((tel, 0u64, 0usize));
    let lock_totals = || {
        totals
            .lock()
            .map_err(|_| CoreError::archive_msg("Fallo en el estado de extracción RAR"))
    };
    let tmp = &tmp_dir;
    let res = archive.extract_parallel_detailed(
        workers,
        || {
            let mut active: Option<(File, String)> = None;
            move |event: RarEvent<'_>| {
                if cancel.load(Ordering::Relaxed) {
                    return Err(CoreError::Cancelled);
                }
                match event {
                    RarEvent::Begin { entry: item, .. } => {
                        if item.is_link {
                            return Ok(false);
                        }
                        let rel = sanitize_archive_rel_path(&item.name)?;
                        let path = tmp.join(&rel);
                        if item.is_dir {
                            std::fs::create_dir_all(path)?;
                            return Ok(false);
                        }
                        if let Some(parent) = path.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let (file, _) = create_verified_new_file(&path, true)?;
                        active = Some((file, rel.to_string_lossy().into_owned()));
                    }
                    RarEvent::Chunk { data, .. } => {
                        if let Some((file, name)) = active.as_mut() {
                            // Una reserva global por bloque, sin bloquear la E/S de otros archivos.
                            {
                                let mut guard = lock_totals()?;
                                guard.1 =
                                    reserve_bytes(guard.1, data.len() as u64, max_quota_bytes)?;
                            }
                            file.write_all(data)?;
                            if progress.is_some() {
                                let mut guard = lock_totals()?;
                                let (tel, written, done) = &mut *guard;
                                tel.tick(Some(name), *written, *done, false);
                            }
                        }
                    }
                    RarEvent::End { .. } => {
                        let name = if let Some((file, name)) = active.take() {
                            drop(file);
                            Some(name)
                        } else {
                            None
                        };
                        let mut guard = lock_totals()?;
                        let (tel, written, done) = &mut *guard;
                        *done += 1;
                        tel.tick(name.as_deref(), *written, *done, false);
                    }
                }
                Ok(true)
            }
        },
        |err: RarExtractError| classify_extract_error(&err.message, err.is_locked, had_password),
    );
    let guard = match res.and_then(|_| lock_totals()) {
        Ok(guard) => guard,
        Err(err) => {
            discard_staging(&tmp_dir, parent);
            return Err(err);
        }
    };
    if cancel.load(Ordering::Relaxed) {
        discard_staging(&tmp_dir, parent);
        return Err(CoreError::Cancelled);
    }
    finalize_staging_dir(&tmp_dir, dest_dir, parent, zone.as_deref())?;
    guard.0.finish(guard.1, guard.2);
    Ok(guard.1)
}

fn classify_open_error(err: &str, had_password: bool) -> CoreError {
    let low = err.to_ascii_lowercase();
    if !had_password
        && (low.contains("se requiere contraseña")
            || low.contains("pase -p")
            || low.contains("(-hp)"))
    {
        return CoreError::PasswordRequired;
    }
    if had_password
        && (low.contains("contraseña incorrecta")
            || low.contains("password incorrecta")
            || low.contains("crc16 de cabecera")
            || low.contains("cabecera cifrada"))
    {
        return CoreError::InvalidPassword;
    }
    CoreError::archive_msg(format!("Error abriendo archivo RAR: {err}"))
}

fn classify_extract_error(err: &str, is_locked: bool, had_password: bool) -> CoreError {
    let low = err.to_ascii_lowercase();
    if !had_password
        && (low.contains("se requiere contraseña")
            || low.contains("pase -p")
            || low.contains("(-hp)"))
    {
        return CoreError::PasswordRequired;
    }
    // En RAR 3/4 una clave incorrecta descifra basura y falla por CRC, tamaño o descompresión.
    if had_password
        && (is_locked
            || low.contains("contraseña incorrecta")
            || low.contains("password incorrecta")
            || low.contains("psw_check"))
    {
        return CoreError::InvalidPassword;
    }
    CoreError::archive_msg(format!("Error extrayendo RAR: {err}"))
}

fn reserve_bytes(written: u64, chunk: u64, limit: u64) -> CoreResult<u64> {
    written
        .checked_add(chunk)
        .filter(|&n| n <= limit)
        .ok_or_else(|| CoreError::archive_msg(format!("Límite de cuota ({limit} bytes) excedido")))
}

#[cfg(test)]
mod tests;
