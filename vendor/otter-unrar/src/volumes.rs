// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::blake2s::Blake2sp;
use crate::crc32::crc32_update;
use crate::headers_old::{parse_rar_old_file, OldFileEntry};
use crate::stream::{parse_rar5_file, StreamEntry};

struct Segment {
    path: Arc<Path>,
    offset: u64,
    size: u64,
    crc: Option<u32>,
    digest: Option<[u8; 32]>,
}

// El hash de cada parte intermedia cubre los bytes comprimidos tal como
// están en disco. El de la última parte se verifica sobre la salida completa.
struct PackedHash {
    crc: Option<u32>,
    blake: Option<Blake2sp>,
}

impl PackedHash {
    fn new(part: &Segment) -> Self {
        Self {
            crc: part.crc.map(|_| !0),
            blake: part.digest.map(|_| Blake2sp::new()),
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        if let Some(crc) = &mut self.crc {
            *crc = crc32_update(*crc, bytes);
        }
        if let Some(blake) = &mut self.blake {
            blake.update(bytes);
        }
    }

    fn finish(self, part: &Segment) -> io::Result<()> {
        if self.crc.map(|c| !c) != part.crc || self.blake.map(Blake2sp::finalize) != part.digest {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Hash incorrecto en {}", part.path.display()),
            ));
        }
        Ok(())
    }
}

pub struct Entry<T> {
    pub(crate) header: T,
    segments: Vec<Segment>,
}

impl<T> Deref for Entry<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.header
    }
}

// Lee hasta llenar el búfer, aun si un bloque cifrado cruza varios volúmenes.
type Transform = Box<dyn FnMut(&mut [u8])>;

pub struct PackedReader<'a> {
    transform: Option<Transform>,
    alignment: usize,
    parts: &'a [Segment],
    current: Option<(File, u64, PackedHash)>,
}

impl<T> Entry<T> {
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.segments.iter().map(|s| s.path.as_ref())
    }

    pub fn reader(&self) -> PackedReader<'_> {
        PackedReader {
            transform: None,
            alignment: 1,
            parts: &self.segments,
            current: None,
        }
    }
}

impl PackedReader<'_> {
    pub fn decrypt(&mut self, alignment: usize, transform: impl FnMut(&mut [u8]) + 'static) {
        self.alignment = alignment;
        self.transform = Some(Box::new(transform));
    }

    pub fn cbc(&mut self, mut iv: [u8; 16], decrypt: impl Fn(&[u8; 16], &mut [u8]) + 'static) {
        self.decrypt(16, move |chunk| {
            let next = chunk[chunk.len() - 16..].try_into().unwrap();
            decrypt(&iv, chunk);
            iv = next;
        });
    }
}

impl Read for PackedReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut used = 0;
        while used < buf.len() {
            crate::limits::check_time().map_err(io::Error::other)?;
            let Some(part) = self.parts.first() else {
                break;
            };
            if self.current.is_none() {
                let mut file = File::open(&part.path)?;
                file.seek(SeekFrom::Start(part.offset))?;
                self.current = Some((file, part.size, PackedHash::new(part)));
            }
            let (file, left, hash) = self.current.as_mut().unwrap();
            let count = (*left).min((buf.len() - used) as u64) as usize;
            file.read_exact(&mut buf[used..used + count])?;
            hash.update(&buf[used..used + count]);
            used += count;
            *left -= count as u64;
            if *left == 0 {
                self.current.take().unwrap().2.finish(part)?;
                self.parts = &self.parts[1..];
            }
        }
        if used % self.alignment != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Bloque cifrado incompleto",
            ));
        }
        if used != 0 {
            if let Some(transform) = &mut self.transform {
                transform(&mut buf[..used]);
            }
        }
        Ok(used)
    }
}

trait Header {
    fn segment(&self, path: Arc<Path>) -> Segment;
    fn packed_hash(&self) -> (Option<u32>, Option<[u8; 32]>);
    fn service(&self) -> bool;
    fn split_before(&self) -> bool;
    fn split_after(&self) -> bool;
    fn append(&mut self, next: Self) -> Result<(), String>;
}

macro_rules! segment_fields {
    () => {
        fn segment(&self, path: Arc<Path>) -> Segment {
            let (crc, digest) = self.packed_hash();
            Segment {
                path,
                crc,
                digest,
                offset: self.data_offset,
                size: self.packed_size,
            }
        }
        fn service(&self) -> bool {
            self.service
        }
        fn split_before(&self) -> bool {
            self.split_before
        }
        fn split_after(&self) -> bool {
            self.split_after
        }
    };
}

impl Header for OldFileEntry {
    fn packed_hash(&self) -> (Option<u32>, Option<[u8; 32]>) {
        let present = self.split_after && self.unp_ver >= 20 && self.crc32 != u32::MAX;
        (present.then_some(self.crc32), None)
    }

    segment_fields!();

    fn append(&mut self, next: Self) -> Result<(), String> {
        if self.name != next.name
            || self.is_dir
            || next.is_dir
            || self.method != next.method
            || self.unp_ver != next.unp_ver
            || self.is_encrypted != next.is_encrypted
        {
            return Err(format!("Continuación RAR3/4 inválida para '{}'", self.name));
        }
        self.packed_size = joined_size(self.packed_size, next.packed_size)?;
        self.split_after = next.split_after;
        self.crc32 = next.crc32;
        Ok(())
    }
}

impl Header for StreamEntry {
    fn packed_hash(&self) -> (Option<u32>, Option<[u8; 32]>) {
        if self.split_after {
            (self.crc32, self.blake2sp)
        } else {
            (None, None)
        }
    }

    segment_fields!();

    fn append(&mut self, next: Self) -> Result<(), String> {
        if self.name != next.name
            || self.is_dir
            || next.is_dir
            || self.method != next.method
            || self.algo_version != next.algo_version
            || self.is_encrypted != next.is_encrypted
        {
            return Err(format!("Continuación RAR5 inválida para '{}'", self.name));
        }
        self.packed_size = joined_size(self.packed_size, next.packed_size)?;
        self.split_after = next.split_after;
        self.crc32 = next.crc32;
        self.blake2sp = next.blake2sp;
        // La primera parte aporta el IV para el flujo CBC. La última indica
        // si el hash de los datos descomprimidos está autenticado.
        if let (Some(first), Some(last)) = (&mut self.crypt, &next.crypt) {
            first.use_hash_mac = last.use_hash_mac;
        }
        Ok(())
    }
}

fn joined_size(first: u64, second: u64) -> Result<u64, String> {
    first
        .checked_add(second)
        .ok_or_else(|| "Tamaño comprimido fuera de rango".to_string())
}

struct Volume<T> {
    entries: Vec<T>,
    is_volume: bool,
    numbered: bool,
    number: Option<u64>,
    encrypted: bool,
    more: Option<bool>,
}

pub fn read_old(
    path: &Path,
    first: File,
    password: Option<&str>,
    list_service: bool,
) -> Result<Archive<OldFileEntry>, String> {
    read_volumes(path, first, |file| {
        let archive = parse_rar_old_file(file, password, list_service)?;
        Ok(Volume {
            entries: archive.entries,
            is_volume: archive.is_volume,
            numbered: archive.new_numbering,
            number: None,
            encrypted: archive.has_encrypted_headers,
            more: archive.next_volume,
        })
    })
}

pub fn read_rar5(
    path: &Path,
    first: File,
    password: Option<&str>,
    list_service: bool,
) -> Result<Archive<StreamEntry>, String> {
    read_volumes(path, first, |file| {
        let archive = parse_rar5_file(file, password, list_service)?;
        Ok(Volume {
            entries: archive.entries,
            is_volume: archive.volume_number.is_some(),
            numbered: true,
            number: archive.volume_number,
            encrypted: archive.has_encrypted_headers,
            more: Some(archive.next_volume),
        })
    })
}

pub struct Archive<T> {
    pub entries: Vec<Entry<T>>,
    pub paths: Vec<Arc<Path>>,
}

fn read_volumes<T: Header>(
    first_path: &Path,
    mut file: File,
    mut parse: impl FnMut(&mut File) -> Result<Volume<T>, String>,
) -> Result<Archive<T>, String> {
    let mut path: Arc<Path> = Arc::from(first_path);
    let mut entries = Vec::new();
    let mut paths = Vec::new();
    let mut pending: Option<Entry<T>> = None;
    let mut first_encrypted = None;
    let mut index = 0u64;
    let mut requested = None;
    loop {
        let volume = parse(&mut file).map_err(|err| format!("{}: {err}", path.display()))?;
        if index == 0 && requested.is_none() {
            if let Some(number) = volume.number.filter(|&n| n > 0) {
                let first =
                    first_name(&path, number).ok_or("No se identifica el primer volumen")?;
                requested = Some((number, path.clone()));
                file = File::open(&first).map_err(|err| format!("{}: {err}", first.display()))?;
                path = Arc::from(first);
                continue;
            }
        }
        if let Some((number, original)) = &requested {
            if index == *number {
                if path != *original {
                    return Err("Nombre de volumen incoherente".into());
                }
                requested = None;
            }
        }
        if index > 0 && !volume.is_volume
            || volume.number.is_some_and(|number| number != index)
            || first_encrypted.is_some_and(|encrypted| encrypted != volume.encrypted)
        {
            return Err(format!("Volumen inesperado: {}", path.display()));
        }
        first_encrypted = Some(volume.encrypted);

        paths.push(path.clone());
        for header in volume.entries {
            let segment = header.segment(path.clone());
            if header.service() {
                entries.push(Entry {
                    header,
                    segments: vec![segment],
                });
                continue;
            }
            let entry = match pending.take() {
                Some(mut entry) if header.split_before() => {
                    entry.header.append(header)?;
                    entry.segments.push(segment);
                    entry
                }
                None if !header.split_before() => Entry {
                    header,
                    segments: vec![segment],
                },
                _ => return Err(format!("Falta una parte del archivo en {}", path.display())),
            };
            if entry.header.split_after() {
                pending = Some(entry);
            } else {
                entries.push(entry);
            }
        }

        let required = pending.is_some() || volume.more == Some(true);
        if !required && requested.is_some() {
            return Err("La serie termina antes del volumen solicitado".into());
        }
        if !required && (volume.more.is_some() || !volume.is_volume) {
            return Ok(Archive { entries, paths });
        }
        let Some(next) = next_name(&path, volume.numbered) else {
            if !required {
                return Ok(Archive { entries, paths });
            }
            return Err(format!(
                "No se puede determinar el siguiente volumen de {}",
                path.display()
            ));
        };
        file = match File::open(&next) {
            Ok(file) => file,
            Err(err) if !required && err.kind() == io::ErrorKind::NotFound => {
                return Ok(Archive { entries, paths })
            }
            Err(err) => {
                return Err(format!(
                    "No se pudo abrir el volumen {}: {err}",
                    next.display()
                ))
            }
        };
        path = Arc::from(next);
        index += 1;
    }
}

// RAR5 numera internamente desde cero. Conserva el ancho de .partNN.rar.
fn first_name(path: &Path, index: u64) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let (stem, extension) = name.rsplit_once('.')?;
    let prefix = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &stem[prefix.len()..];
    let first = digits.parse::<u64>().ok()?.checked_sub(index)?;
    let width = digits.len();
    Some(path.with_file_name(format!("{prefix}{first:0width$}.{extension}")))
}

fn next_name(path: &Path, numbered: bool) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let (stem, ext) = name.rsplit_once('.')?;
    if numbered {
        let first_digit = stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let digits = &stem[first_digit..];
        if let Ok(number) = digits.parse::<u64>() {
            let next = number.checked_add(1)?;
            return Some(path.with_file_name(format!(
                "{}{:0width$}.{}",
                &stem[..first_digit],
                next,
                ext,
                width = digits.len()
            )));
        }
    }
    let lower = ext.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let next_ext = if lower == "rar" {
        "r00".to_string()
    } else if bytes.len() == 3 && (b'r'..=b'z').contains(&bytes[0]) {
        let number = lower.get(1..)?.parse::<u8>().ok()?;
        if number < 99 {
            format!("{}{:02}", char::from(bytes[0]), number + 1)
        } else if bytes[0] < b'z' {
            format!("{}00", char::from(bytes[0] + 1))
        } else {
            return None;
        }
    } else {
        return None;
    };
    let next_ext = if ext.as_bytes()[0].is_ascii_uppercase() {
        next_ext.to_ascii_uppercase()
    } else {
        next_ext
    };
    Some(path.with_extension(next_ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cbc_preserves_chaining_across_parts_and_reads() {
        let path = std::env::temp_dir().join(format!("unrar-cbc-{}.bin", std::process::id()));
        let mut data: Vec<u8> = (0..131104).map(|i| (i * 31) as u8).collect();
        std::fs::write(&path, &data).unwrap();
        let part = |offset, size| Segment {
            path: Arc::from(path.as_path()),
            offset,
            size,
            crc: None,
            digest: None,
        };
        let entry = Entry {
            header: (),
            segments: vec![part(0, 9), part(9, 65534), part(65543, 65561)],
        };
        let mut reader = entry.reader();
        let aes = crate::aes::Aes256::new(&[1; 32]);
        aes.decrypt_cbc(&[2; 16], &mut data);
        reader.cbc([2; 16], move |iv, bytes| aes.decrypt_cbc(iv, bytes));
        let mut actual = vec![0; data.len()];
        for chunk in actual.chunks_mut(65536) {
            reader.read_exact(chunk).unwrap();
        }
        assert_eq!(data, actual);
        std::fs::remove_file(path).unwrap();
    }
}
