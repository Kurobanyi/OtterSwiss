// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// API de biblioteca nativa de OtterUnrar para integración directa en OtterSwiss.

#![allow(dead_code)]

mod aes;
mod bit_input;
mod blake2s;
mod crc32;
mod crypt_old;
mod headers5;
mod headers_old;
mod limits;
mod ppmd;
mod sha1;
mod sha256;
mod stream;
mod unpack15;
mod unpack20;
mod unpack30;
mod unpack50;
mod vint;
mod volumes;

/// Subconjunto mínimo usado por `headers_old.rs`.
mod cli {
    fn timestamp(
        year: u32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Option<u64> {
        if !(1970..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || hour > 23
            || minute > 59
            || second > 59
        {
            return None;
        }
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = [
            31,
            28 + u32::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        let m = month as usize - 1;
        if day == 0 || day > days[m] {
            return None;
        }
        let leaps = |y: u32| y / 4 - y / 100 + y / 400;
        let n = (year - 1970) * 365 + leaps(year - 1) - leaps(1969)
            + days[..m].iter().sum::<u32>()
            + day
            - 1;
        Some(n as u64 * 86400 + (hour * 3600 + minute * 60 + second) as u64)
    }

    pub fn dos_time(t: u32) -> Option<u64> {
        timestamp(
            1980 + (t >> 25),
            (t >> 21) & 15,
            (t >> 16) & 31,
            (t >> 11) & 31,
            (t >> 5) & 63,
            (t & 31) * 2,
        )
    }
}

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use aes::{Aes128, Aes256};
use blake2s::Blake2sp;
use crc32::crc32_update;
use headers5::{RAR4_SIGNATURE, RAR5_SIGNATURE};
use headers_old::{OldFileEntry, RAR14_SIGNATURE};
use sha256::{hmac_sha256, pbkdf2_rar5};
use stream::StreamEntry;
use unpack15::Unpacker15;
use unpack20::Unpacker20;
use unpack30::Unpacker30;
use unpack50::Unpacker50;
use volumes::Entry;

const STREAM_BUF_SIZE: usize = 256 * 1024;

/// Metadatos de una entrada dentro de un archivo RAR.
#[derive(Debug, Clone)]
pub struct RarEntryMeta {
    pub name: String,
    pub is_dir: bool,
    pub is_link: bool,
    pub unpacked_size: u64,
    pub unknown_unp_size: bool,
    pub is_encrypted: bool,
    pub copy_of: Option<String>,
}

/// Evento emitido durante la extracción de un archivo RAR.
pub enum RarEvent<'a> {
    /// Inicio de una entrada. Devolver `Ok(false)` omite escribir sus bytes (en sólidos sigue decodificando).
    Begin {
        entry: &'a RarEntryMeta,
        index: usize,
        total: usize,
    },
    /// Bloque descomprimido perteneciente a la entrada actual.
    Chunk {
        entry: &'a RarEntryMeta,
        data: &'a [u8],
    },
    /// Fin de entrada tras verificar tamaño, CRC32 y BLAKE2sp.
    End {
        entry: &'a RarEntryMeta,
        written: u64,
    },
}

enum RarKind {
    V5(Vec<Entry<StreamEntry>>),
    Old(Vec<Entry<OldFileEntry>>),
}

/// Archivo RAR abierto en modo lectura/descompresión (soporta RAR 1.4, 1.5–4.x, 5.0/7.0 y SFX).
pub struct RarArchive {
    kind: RarKind,
    meta: Vec<RarEntryMeta>,
    password: Option<String>,
}

impl RarArchive {
    /// Abre y analiza las cabeceras del archivo RAR en `path`.
    pub fn open(path: &Path, password: Option<&str>) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("Error abriendo RAR: {e}"))?;
        let fmt = detect_format(&mut file)?;
        let (kind, meta) = if fmt == 4 {
            let entries = volumes::read_old(path, file, password)?;
            let meta = entries
                .iter()
                .map(|e| RarEntryMeta {
                    name: e.name.clone(),
                    is_dir: e.is_dir,
                    is_link: false,
                    unpacked_size: e.unpacked_size,
                    unknown_unp_size: false,
                    is_encrypted: e.is_encrypted,
                    copy_of: None,
                })
                .collect();
            (RarKind::Old(entries), meta)
        } else {
            let mut entries = volumes::read_rar5(path, file, password)?;
            plan_windows(&mut entries);
            let meta = entries
                .iter()
                .map(|e| RarEntryMeta {
                    name: e.name.clone(),
                    is_dir: e.is_dir,
                    is_link: e.is_link,
                    unpacked_size: e.unpacked_size,
                    unknown_unp_size: e.unknown_unp_size,
                    is_encrypted: e.is_encrypted,
                    copy_of: e.copy_of.clone(),
                })
                .collect();
            (RarKind::V5(entries), meta)
        };
        Ok(Self {
            kind,
            meta,
            password: password.map(str::to_owned),
        })
    }

    pub fn entries(&self) -> &[RarEntryMeta] {
        &self.meta
    }

    pub fn total_uncompressed_bytes(&self) -> u64 {
        self.meta
            .iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.unpacked_size)
            .fold(0u64, u64::saturating_add)
    }

    /// Extrae secuencialmente todas las entradas del archivo emitiendo `RarEvent` a un único closure.
    pub fn extract_all<E>(
        &self,
        on_event: impl FnMut(RarEvent<'_>) -> Result<bool, E>,
        map_err: impl Fn(String) -> E,
    ) -> Result<u64, E> {
        self.extract_indices(0..self.meta.len(), on_event, map_err)
    }

    /// Un receptor por trabajador. Cada grupo conserva el orden del diccionario.
    pub fn extract_parallel<E: Send, F>(
        &self,
        limit: usize,
        receiver: impl Fn() -> F + Sync,
        map_err: impl Fn(String) -> E + Sync,
    ) -> Result<u64, E>
    where
        F: FnMut(RarEvent<'_>) -> Result<bool, E>,
    {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        if limit <= 1 || self.meta.len() < 2 {
            return self.extract_all(receiver(), map_err);
        }
        let mut starts = vec![0];
        let window = match &self.kind {
            RarKind::Old(entries) => {
                // Los formatos antiguos pueden compartir varios estados de descompresión.
                if entries.iter().any(|e| e.is_solid) {
                    return self.extract_all(receiver(), map_err);
                }
                starts.extend(1..entries.len());
                // Reservar también espacio para PPMd y los decodificadores antiguos.
                256usize << 20
            }
            RarKind::V5(entries) => {
                if entries.iter().any(|e| e.copy_of.is_some()) {
                    return self.extract_all(receiver(), map_err);
                }
                let solid = entries.iter().any(|e| e.is_solid);
                starts.extend((1..entries.len()).filter(|&i| !solid || entries[i].starts_group()));
                entries
                    .iter()
                    .filter(|e| e.method != 0)
                    .map(|e| e.window_size)
                    .max()
                    .unwrap_or(0)
                    .max(1 << 20)
            }
        };
        let workers = limit.min(64).min(starts.len()).min((1usize << 30) / window);
        if workers <= 1 {
            return self.extract_all(receiver(), map_err);
        }
        starts.push(self.meta.len());
        let next = AtomicUsize::new(0);
        let stopped = AtomicBool::new(false);
        let run = || {
            let indices = std::iter::from_fn(|| {
                let group = next.fetch_add(1, Ordering::Relaxed);
                Some(*starts.get(group)?..*starts.get(group + 1)?)
            })
            .flatten()
            .take_while(|_| !stopped.load(Ordering::Relaxed));
            let result = self.extract_indices(indices, receiver(), &map_err);
            if result.is_err() {
                stopped.store(true, Ordering::Relaxed);
            }
            result
        };
        std::thread::scope(|scope| {
            let handles: Vec<_> = (1..workers)
                .filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, run).ok())
                .collect();
            let mut result = run();
            for handle in handles {
                let other = handle
                    .join()
                    .unwrap_or_else(|_| Err(map_err("Fallo de trabajador RAR".into())));
                result = result.and_then(|sum| other.map(|n| sum.saturating_add(n)));
            }
            result
        })
    }

    fn extract_indices<E>(
        &self,
        indices: impl Iterator<Item = usize>,
        mut on_event: impl FnMut(RarEvent<'_>) -> Result<bool, E>,
        map_err: impl Fn(String) -> E,
    ) -> Result<u64, E> {
        let mut stream_buf = vec![0u8; STREAM_BUF_SIZE];
        let pwd = self.password.as_deref();
        let total = self.meta.len();
        let mut total_written = 0u64;

        match &self.kind {
            RarKind::Old(entries) => {
                let mut u15 = None;
                let mut u20 = None;
                let mut u30 = None;
                for idx in indices {
                    let e = &entries[idx];
                    let meta = &self.meta[idx];
                    let emit = on_event(RarEvent::Begin {
                        entry: meta,
                        index: idx,
                        total,
                    })?;
                    if e.is_dir {
                        on_event(RarEvent::End {
                            entry: meta,
                            written: 0,
                        })?;
                        continue;
                    }
                    let mut chunk_err: Option<E> = None;
                    let res = process_old_entry(
                        e,
                        pwd,
                        &mut u15,
                        &mut u20,
                        &mut u30,
                        &mut stream_buf,
                        |chunk| {
                            if emit && chunk_err.is_none() {
                                if let Err(err) = on_event(RarEvent::Chunk {
                                    entry: meta,
                                    data: chunk,
                                }) {
                                    chunk_err = Some(err);
                                }
                            }
                        },
                    );
                    if let Some(err) = chunk_err {
                        return Err(err);
                    }
                    let (written, actual_crc) = res.map_err(&map_err)?;
                    if written != e.unpacked_size || actual_crc != e.crc32 {
                        return Err(map_err(format!("CRC o tamaño inválido en '{}'", e.name)));
                    }
                    total_written = total_written.saturating_add(written);
                    on_event(RarEvent::End {
                        entry: meta,
                        written,
                    })?;
                }
            }
            RarKind::V5(entries) => {
                let mut unpacker = None;
                for idx in indices {
                    let e = &entries[idx];
                    let meta = &self.meta[idx];
                    let emit = on_event(RarEvent::Begin {
                        entry: meta,
                        index: idx,
                        total,
                    })?;
                    if e.is_dir {
                        on_event(RarEvent::End {
                            entry: meta,
                            written: 0,
                        })?;
                        continue;
                    }
                    if let Some(ref target) = e.copy_of {
                        let mut replay = None;
                        let source = copy_source(
                            &entries[..idx],
                            target,
                            e.unpacked_size,
                            pwd,
                            &mut stream_buf,
                            &mut replay,
                        )
                        .map_err(&map_err)?;
                        let mut chunk_err: Option<E> = None;
                        let res = process_rar5_entry(
                            source,
                            pwd,
                            &mut replay,
                            &mut stream_buf,
                            |chunk| {
                                if emit && chunk_err.is_none() {
                                    if let Err(err) = on_event(RarEvent::Chunk {
                                        entry: meta,
                                        data: chunk,
                                    }) {
                                        chunk_err = Some(err);
                                    }
                                }
                            },
                        );
                        if let Some(err) = chunk_err {
                            return Err(err);
                        }
                        let (written, actual_crc, actual_blake) = res.map_err(&map_err)?;
                        let size_ok = e.unknown_unp_size || written == e.unpacked_size;
                        let crc_ok = source.crc32.map(|c| c == actual_crc).unwrap_or(true);
                        let blake_ok = match (source.blake2sp, actual_blake) {
                            (Some(exp), Some(act)) => exp == act,
                            _ => true,
                        };
                        if !size_ok || !crc_ok || !blake_ok {
                            return Err(map_err(format!(
                                "CRC, hash o tamaño inválido en '{}'",
                                e.name
                            )));
                        }
                        total_written = total_written.saturating_add(written);
                        on_event(RarEvent::End {
                            entry: meta,
                            written,
                        })?;
                        continue;
                    }
                    let mut chunk_err: Option<E> = None;
                    let res = process_rar5_entry(e, pwd, &mut unpacker, &mut stream_buf, |chunk| {
                        if emit && chunk_err.is_none() {
                            if let Err(err) = on_event(RarEvent::Chunk {
                                entry: meta,
                                data: chunk,
                            }) {
                                chunk_err = Some(err);
                            }
                        }
                    });
                    if let Some(err) = chunk_err {
                        return Err(err);
                    }
                    let (written, actual_crc, actual_blake) = res.map_err(&map_err)?;
                    let size_ok = e.unknown_unp_size || written == e.unpacked_size;
                    let crc_ok = e.crc32.map(|c| c == actual_crc).unwrap_or(true);
                    let blake_ok = match (e.blake2sp, actual_blake) {
                        (Some(exp), Some(act)) => exp == act,
                        _ => true,
                    };
                    if !size_ok || !crc_ok || !blake_ok {
                        return Err(map_err(format!(
                            "CRC, hash o tamaño inválido en '{}'",
                            e.name
                        )));
                    }
                    total_written = total_written.saturating_add(written);
                    on_event(RarEvent::End {
                        entry: meta,
                        written,
                    })?;
                }
            }
        }
        Ok(total_written)
    }
}

fn convert_crc_to_mac(crc: u32, hash_key: &[u8; 32]) -> u32 {
    let digest = hmac_sha256(hash_key, &crc.to_le_bytes());
    let mut out = 0u32;
    for (i, &b) in digest.iter().enumerate() {
        out ^= (b as u32) << ((i & 3) * 8);
    }
    out
}

fn copy_stored(
    reader: &mut dyn Read,
    buf: &mut [u8],
    mut remaining: u64,
    mut sink: impl FnMut(&[u8]),
) -> Result<(), String> {
    loop {
        let n = reader.read(buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let count = remaining.min(n as u64) as usize;
        sink(&buf[..count]);
        remaining -= count as u64;
    }
    if remaining != 0 {
        return Err("Datos almacenados truncados".into());
    }
    Ok(())
}

fn plan_windows(entries: &mut [Entry<StreamEntry>]) {
    let solid = entries.iter().any(|e| e.is_solid);
    let budget = 1usize << 30;
    for e in entries {
        if e.method == 0 {
            continue;
        }
        let size = e
            .dict_size
            .checked_next_power_of_two()
            .unwrap_or(usize::MAX);
        let probe = !solid
            && size >= 16 << 20
            && e.packed_size <= 4 << 20
            && e.unpacked_size >= e.packed_size * 64;
        e.header.probe = probe;
        e.header.window_size = if probe {
            size.min(budget).max(0x20000)
        } else {
            size
        };
    }
}

fn process_rar5_entry(
    entry: &Entry<StreamEntry>,
    password: Option<&str>,
    unpacker: &mut Option<Unpacker50>,
    stream_buf: &mut [u8],
    mut out_cb: impl FnMut(&[u8]),
) -> Result<(u64, u32, Option<[u8; 32]>), String> {
    limits::check_time()?;
    let mut crc = 0xFFFF_FFFFu32;
    let mut blake = entry.blake2sp.map(|_| Blake2sp::new());
    let mut written = 0u64;

    let mut sink = |chunk: &[u8]| {
        if entry.crc32.is_some() {
            crc = crc32_update(crc, chunk);
        }
        if let Some(ref mut b) = blake {
            b.update(chunk);
        }
        written += chunk.len() as u64;
        out_cb(chunk);
    };

    let mut reader = entry.reader();
    let mut hash_key_for_mac: Option<[u8; 32]> = None;

    if entry.is_encrypted {
        let Some(pwd) = password else {
            return Err("Archivo cifrado RAR5: se requiere contraseña".to_string());
        };
        let Some(ref crypt) = entry.crypt else {
            return Err("Parámetros FHEXTRA_CRYPT incompletos".to_string());
        };
        let (key, hash_key, psw_check_val) =
            pbkdf2_rar5(pwd.as_bytes(), &crypt.salt, crypt.lg2_count);
        if let Some(expected_chk) = crypt.psw_check {
            let mut actual_chk = [0u8; 8];
            for (i, &b) in psw_check_val.iter().enumerate() {
                actual_chk[i % 8] ^= b;
            }
            if actual_chk != expected_chk {
                return Err("Contraseña incorrecta (psw_check no coincide)".to_string());
            }
        }
        if crypt.use_hash_mac {
            hash_key_for_mac = Some(hash_key);
        }
        if entry.packed_size % 16 != 0 {
            return Err("Tamaño cifrado RAR5 inválido".to_string());
        }
        let aes = Aes256::new(&key);
        reader.cbc(crypt.iv, move |iv, data| aes.decrypt_cbc(iv, data));
    }
    if entry.method == 0 {
        copy_stored(&mut reader, stream_buf, entry.unpacked_size, &mut sink)?;
    } else {
        let mut packed = Vec::new();
        let (window, mut input) = if entry.probe {
            let n = entry.packed_size as usize;
            let bytes = if n <= stream_buf.len() {
                &mut stream_buf[..n]
            } else {
                packed.resize(n, 0);
                packed.as_mut_slice()
            };
            reader.read_exact(bytes).map_err(|e| e.to_string())?;
            let measured = Unpacker50::measure_window(
                &mut bit_input::BitInput::new(bytes),
                entry.unpacked_size,
                entry.extra_dist,
            )
            .unwrap_or(entry.dict_size);
            limits::check_time()?;
            let needed = measured.checked_next_power_of_two().unwrap_or(usize::MAX);
            (needed, bit_input::BitInput::new(bytes))
        } else {
            (
                entry.window_size,
                bit_input::BitInput::packed(&mut reader, entry.packed_size, stream_buf)?,
            )
        };
        if window > 1 << 30 {
            return Err("La ventana necesaria supera 1 GiB".into());
        }
        if !entry.is_solid && unpacker.as_ref().is_some_and(|u| u.win_size < window) {
            *unpacker = None;
        }
        let decoder = unpacker.get_or_insert_with(|| Unpacker50::new(window));
        let result = decoder.unpack_entry(
            &mut input,
            entry.unpacked_size,
            entry.is_solid,
            entry.extra_dist,
            &mut sink,
        );
        input.finish()?;
        result?;
    }

    limits::check_time()?;
    let mut final_crc = crc ^ 0xFFFF_FFFF;
    let mut final_blake = blake.map(Blake2sp::finalize);
    if let Some(ref hk) = hash_key_for_mac {
        final_crc = convert_crc_to_mac(final_crc, hk);
        if let Some(b) = final_blake {
            final_blake = Some(hmac_sha256(hk, &b));
        }
    }
    Ok((written, final_crc, final_blake))
}

fn copy_source<'a>(
    previous: &'a [Entry<StreamEntry>],
    target: &str,
    size: u64,
    password: Option<&str>,
    buf: &mut [u8],
    unpacker: &mut Option<Unpacker50>,
) -> Result<&'a Entry<StreamEntry>, String> {
    let mut end = previous.len();
    let mut name = target;
    let index = loop {
        let index = previous[..end]
            .iter()
            .rposition(|e| e.name == name && !e.versioned)
            .ok_or_else(|| format!("Referencia no encontrada: {name}"))?;
        let source = &previous[index];
        if source.is_dir || source.unpacked_size != size {
            return Err("Referencia de archivo incompatible".into());
        }
        if let Some(next) = &source.copy_of {
            end = index;
            name = next;
        } else {
            break index;
        }
    };
    let mut start = index;
    while start > 0 && previous[start].is_solid {
        start -= 1;
    }
    for item in &previous[start..index] {
        if !item.is_dir && item.copy_of.is_none() {
            process_rar5_entry(item, password, unpacker, buf, |_| {})?;
        }
    }
    Ok(&previous[index])
}

fn process_old_entry(
    entry: &Entry<OldFileEntry>,
    password: Option<&str>,
    unpacker15: &mut Option<Unpacker15>,
    unpacker20: &mut Option<Unpacker20>,
    unpacker30: &mut Option<Unpacker30>,
    stream_buf: &mut [u8],
    mut out_cb: impl FnMut(&[u8]),
) -> Result<(u64, u32), String> {
    limits::check_time()?;
    let mut crc = 0xFFFF_FFFFu32;
    let mut checksum = 0u16;
    let mut written = 0u64;
    let mut sink = |chunk: &[u8]| {
        if entry.old_checksum {
            for &byte in chunk {
                checksum = checksum.wrapping_add(u16::from(byte)).rotate_left(1);
            }
        } else {
            crc = crc32_update(crc, chunk);
        }
        written += chunk.len() as u64;
        out_cb(chunk);
    };

    let mut reader = entry.reader();
    if entry.is_encrypted {
        let pwd = password.ok_or("Archivo cifrado: se requiere contraseña")?;
        match entry.unp_ver {
            10 | 13 => reader.decrypt(1, crypt_old::rar13_decrypt(pwd)),
            15 => reader.decrypt(1, crypt_old::rar15_decrypt(pwd)),
            20 | 26 => reader.decrypt(16, crypt_old::rar20_decrypt(pwd)),
            29 => {
                let salt = entry.salt.ok_or("Falta salt de archivo RAR3/4")?;
                let (key, iv) = crypt_old::rar3_derive_key_iv(pwd, &salt);
                let aes = Aes128::new(&key);
                reader.cbc(iv, move |iv, data| aes.decrypt_cbc(iv, data));
            }
            version => return Err(format!("Cifrado RAR v{version} desconocido")),
        }
    }

    if entry.method == 0 {
        copy_stored(&mut reader, stream_buf, entry.unpacked_size, &mut sink)?;
    } else {
        let mut input = bit_input::BitInput::packed(&mut reader, entry.packed_size, stream_buf)?;
        if !entry.is_solid {
            if unpacker15
                .as_ref()
                .is_some_and(|u| u.win_size < entry.win_size)
            {
                *unpacker15 = None;
            }
            if unpacker20
                .as_ref()
                .is_some_and(|u| u.win_size < entry.win_size)
            {
                *unpacker20 = None;
            }
            if unpacker30
                .as_ref()
                .is_some_and(|u| u.win_size < entry.win_size)
            {
                *unpacker30 = None;
            }
        }
        let result = match entry.unp_ver {
            10 | 13 | 15 => unpacker15
                .get_or_insert_with(|| Unpacker15::new(entry.win_size))
                .unpack_entry(&mut input, entry.unpacked_size, entry.is_solid, &mut sink),
            20 | 26 => unpacker20
                .get_or_insert_with(|| Unpacker20::new(entry.win_size))
                .unpack_entry(&mut input, entry.unpacked_size, entry.is_solid, &mut sink),
            29 => unpacker30
                .get_or_insert_with(|| Unpacker30::new(entry.win_size))
                .unpack_entry(&mut input, entry.unpacked_size, entry.is_solid, &mut sink),
            version => return Err(format!("Compresión RAR v{version} desconocida")),
        };
        input.finish()?;
        result?;
    }

    limits::check_time()?;
    Ok((
        written,
        if entry.old_checksum {
            checksum.into()
        } else {
            !crc
        },
    ))
}

fn detect_format(file: &mut File) -> Result<u8, String> {
    fn signature(bytes: &[u8]) -> Option<u8> {
        if bytes.starts_with(&RAR5_SIGNATURE) {
            Some(5)
        } else if bytes.starts_with(&RAR4_SIGNATURE) {
            Some(4)
        } else {
            None
        }
    }
    let mut sig = [0u8; 8];
    let n = file.read(&mut sig).map_err(|e| e.to_string())?;
    file.rewind().map_err(|e| e.to_string())?;
    if n >= 7 && sig.starts_with(&RAR14_SIGNATURE) {
        return Ok(4);
    }
    if let Some(fmt) = signature(&sig[..n]) {
        return Ok(fmt);
    }
    const MAX_SFX: usize = 4 * 1024 * 1024;
    let mut buf = vec![0; 64 * 1024 + 7];
    let (mut offset, mut keep) = (0, 0);
    while offset <= MAX_SFX {
        limits::check_time()?;
        let n = file.read(&mut buf[keep..]).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let len = n + keep;
        for (i, bytes) in buf[..len].windows(8).take(MAX_SFX + 1 - offset).enumerate() {
            if let Some(fmt) = signature(bytes) {
                file.seek(SeekFrom::Start((offset + i) as u64))
                    .map_err(|e| e.to_string())?;
                return Ok(fmt);
            }
        }
        keep = len.min(7);
        buf.copy_within(len - keep..len, 0);
        offset += len - keep;
    }
    Err("El archivo no tiene firma RAR 5.0/7.0 ni RAR 1.5-4.x".into())
}
