// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port del lector de cabeceras RAR 1.5 - 4.x (`arcread.cpp`, `headers.hpp`).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

use crate::aes::Aes128;
use crate::crc32::{crc32, crc32_update};
use crate::crypt_old::rar3_derive_key_iv;
use crate::headers5::RAR4_SIGNATURE;

pub const RAR14_SIGNATURE: [u8; 4] = *b"RE~^";

pub const HEAD3_MAIN: u8 = 0x73;
pub const HEAD3_FILE: u8 = 0x74;
pub const HEAD3_SERVICE: u8 = 0x7A;
pub const HEAD3_ENDARC: u8 = 0x7B;

pub const MHD_SOLID: u16 = 0x0008;
pub const MHD_PASSWORD: u16 = 0x0080;

pub const LHD_SPLIT_BEFORE: u16 = 0x0001;
pub const LHD_SPLIT_AFTER: u16 = 0x0002;
pub const LHD_PASSWORD: u16 = 0x0004;
pub const LHD_SOLID: u16 = 0x0010;
pub const LHD_WINDOWMASK: u16 = 0x00E0;
pub const LHD_DIRECTORY: u16 = 0x00E0;
pub const LHD_LARGE: u16 = 0x0100;
pub const LHD_SALT: u16 = 0x0400;
pub const LONG_BLOCK: u16 = 0x8000;

#[derive(Debug, Clone)]
pub struct OldFileEntry {
    pub name: String,
    pub is_dir: bool,
    pub service: bool,
    pub unix_mode: Option<u32>,
    pub owner: crate::extract::Owner,
    pub is_link: bool,
    #[allow(dead_code)]
    pub is_solid: bool,
    pub is_encrypted: bool,
    pub split_before: bool,
    pub split_after: bool,
    pub unp_ver: u8,
    pub method: u8, // 0 = store, 1..5 = compressed
    #[allow(dead_code)]
    pub win_size: usize,
    pub unpacked_size: u64,
    pub packed_size: u64,
    pub crc32: u32,
    pub old_checksum: bool,
    pub versioned: bool,
    pub mtime: Option<u64>,
    pub data_offset: u64,
    /// Salt de 8 bytes (presente si `LHD_SALT`), necesario junto con la
    /// contraseña para derivar la clave AES-128 de archivos cifrados.
    pub salt: Option<[u8; 8]>,
}

#[derive(Debug)]
pub struct OldArchive {
    pub entries: Vec<OldFileEntry>,
    pub is_volume: bool,
    pub new_numbering: bool,
    pub next_volume: Option<bool>,
    #[allow(dead_code)]
    pub is_solid: bool,
    #[allow(dead_code)]
    pub has_encrypted_headers: bool,
}

fn read_exact_or_eof(file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(total)
}

// RAR3 guarda una versión OEM seguida de grupos de cuatro operaciones
// para reconstruir el nombre UTF-16. Los tramos copiados usan el índice
// actual del nombre decodificado, no un cursor OEM separado.
fn unicode_name(oem: &[u8], encoded: &[u8]) -> Option<String> {
    let (&high, mut bytes) = encoded.split_first()?;
    let high = u16::from(high) << 8;
    let mut name = Vec::with_capacity(oem.len());
    while let Some((&flags, rest)) = bytes.split_first() {
        bytes = rest;
        for shift in [6, 4, 2, 0] {
            let Some((&arg, rest)) = bytes.split_first() else { break; };
            bytes = rest;
            match (flags >> shift) & 3 {
                0 => name.push(u16::from(arg)),
                1 => name.push(high | u16::from(arg)),
                2 => {
                    let (&upper, rest) = bytes.split_first()?;
                    bytes = rest;
                    name.push(u16::from_le_bytes([arg, upper]));
                }
                _ => {
                    let count = usize::from(arg & 0x7f) + 2;
                    let start = name.len();
                    let source = oem.get(start..start + count)?;
                    if arg & 0x80 != 0 {
                        let (&delta, rest) = bytes.split_first()?;
                        bytes = rest;
                        name.extend(source.iter().map(|&c| high | u16::from(c.wrapping_add(delta))));
                    } else {
                        name.extend(source.iter().map(|&c| u16::from(c)));
                    }
                }
            }
        }
    }
    if name.is_empty() || name.contains(&0) { return None; }
    Some(String::from_utf16_lossy(&name))
}

/// Parsea las cabeceras de un archivo RAR 1.5 - 4.x en modo streaming.
pub fn parse_rar_old_file(file: &mut File, password: Option<&str>, list_service: bool) -> Result<OldArchive, String> {
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    let start = file.stream_position().map_err(|e| e.to_string())?;

    let mut sig = [0u8; 7];
    let n = read_exact_or_eof(file, &mut sig).map_err(|e| e.to_string())?;
    if n == 7 && sig[..4] == RAR14_SIGNATURE {
        return parse_rar14(file, &sig, file_len).map_err(|err| err.to_string());
    }
    if n < 7 || sig != RAR4_SIGNATURE {
        return Err("El archivo no tiene firma RAR 1.5-4.x".to_string());
    }

    let mut pos = start + 7;
    let mut entries: Vec<OldFileEntry> = Vec::new();
    let mut is_solid = false;
    let mut has_encrypted_headers = false;
    let mut is_volume = false;
    let mut new_numbering = false;
    let mut next_volume = None;

    while pos + 7 <= file_len {
        crate::limits::check_time()?;
        file.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let encrypted = has_encrypted_headers && pos > start + 7;
        let (hdr, head_end) = if encrypted {
            let Some(pwd) = password else {
                return Err("Cabeceras cifradas RAR3/4 (-hp): pase -p<contraseña>".to_string());
            };
            let mut salt = [0u8; 8];
            if read_exact_or_eof(file, &mut salt).map_err(|e| e.to_string())? < salt.len() {
                return Err(format!("Salt de cabecera RAR3/4 truncado en offset {pos:#x}"));
            }
            let mut first_block = [0u8; 16];
            if read_exact_or_eof(file, &mut first_block).map_err(|e| e.to_string())? < first_block.len() {
                return Err(format!("Cabecera cifrada RAR3/4 truncada en offset {pos:#x}"));
            }
            let (key, iv) = rar3_derive_key_iv(pwd, &salt);
            let aes = Aes128::new(&key);
            let mut first_plain = first_block;
            aes.decrypt_cbc(&iv, &mut first_plain);
            let head_size = u16::from_le_bytes([first_plain[5], first_plain[6]]) as usize;
            if head_size < 7 {
                return Err(format!("Cabecera cifrada RAR3/4 inválida en offset {pos:#x} (password incorrecta o size={head_size})"));
            }
            let encrypted_size = head_size.checked_add(15).ok_or_else(|| "Cabecera RAR3/4 demasiado grande".to_string())? & !15;
            let physical_end = pos.checked_add(8 + encrypted_size as u64)
                .ok_or_else(|| format!("Cabecera RAR3/4 inválida en offset {pos:#x}"))?;
            if physical_end > file_len {
                return Err(format!("Cabecera cifrada RAR3/4 truncada en offset {pos:#x}"));
            }
            let mut encrypted_bytes = vec![0u8; encrypted_size];
            encrypted_bytes[..16].copy_from_slice(&first_block);
            if encrypted_size > 16 {
                file.read_exact(&mut encrypted_bytes[16..]).map_err(|e| e.to_string())?;
            }
            aes.decrypt_cbc(&iv, &mut encrypted_bytes);
            (encrypted_bytes[..head_size].to_vec(), physical_end)
        } else {
            let mut short_hdr = [0u8; 7];
            if read_exact_or_eof(file, &mut short_hdr).map_err(|e| e.to_string())? < 7 {
                break;
            }
            let head_size = u16::from_le_bytes([short_hdr[5], short_hdr[6]]) as usize;
            if head_size < 7 {
                return Err(format!("Cabecera RAR3/4 inválida en offset {pos:#x} (size={head_size})"));
            }
            let physical_end = pos.checked_add(head_size as u64)
                .ok_or_else(|| format!("Cabecera RAR3/4 inválida en offset {pos:#x}"))?;
            if physical_end > file_len {
                return Err(format!("Cabecera RAR3/4 truncada en offset {pos:#x}"));
            }
            let mut hdr = vec![0u8; head_size];
            hdr[..7].copy_from_slice(&short_hdr);
            if head_size > 7 {
                file.read_exact(&mut hdr[7..]).map_err(|e| e.to_string())?;
            }
            (hdr, physical_end)
        };
        let short_hdr = &hdr[..7];
        let head_crc = u16::from_le_bytes([short_hdr[0], short_hdr[1]]);
        let head_type = short_hdr[2];
        let head_flags = u16::from_le_bytes([short_hdr[3], short_hdr[4]]);
        // En RAR 1.5-4.x el CRC de cabecera son los 16 bits bajos de CRC32(&hdr[2..]).
        let mut calc_crc = crc32(&hdr[2..]) as u16;
        // Los subbloques antiguos incluyen los datos en el CRC de cabecera.
        if head_type == 0x77 && hdr.len() >= 11 && calc_crc != head_crc {
            let mut left = u32::from_le_bytes(hdr[7..11].try_into().unwrap()) as u64;
            if left > file_len - head_end {
                return Err("Subbloque RAR truncado".into());
            }
            let mut crc = crc32_update(!0, &hdr[2..]);
            let mut buf = [0; 8192];
            while left != 0 {
                let count = left.min(buf.len() as u64) as usize;
                file.read_exact(&mut buf[..count]).map_err(|err| err.to_string())?;
                crc = crc32_update(crc, &buf[..count]);
                left -= count as u64;
            }
            calc_crc = !crc as u16;
        }
        if calc_crc != head_crc && head_type != HEAD3_ENDARC {
            return Err(format!(
                "CRC16 de cabecera RAR3/4 inválido en offset {pos:#x}: esperado {head_crc:#06x}, obtenido {calc_crc:#06x}"
            ));
        }

        let add_size = if (head_flags & LONG_BLOCK) != 0 && hdr.len() >= 11 {
            u32::from_le_bytes([hdr[7], hdr[8], hdr[9], hdr[10]]) as u64
        } else {
            0
        };

        let mut data_size = add_size;

        match head_type {
            HEAD3_MAIN => {
                is_volume = (head_flags & 0x0001) != 0;
                new_numbering = (head_flags & 0x0010) != 0;
                is_solid = (head_flags & MHD_SOLID) != 0;
                has_encrypted_headers = (head_flags & MHD_PASSWORD) != 0;
            }
            HEAD3_FILE | HEAD3_SERVICE => {
                if hdr.len() < 32 {
                    return Err(format!("Cabecera FILE RAR3/4 demasiado corta en {pos:#x}"));
                }
                let pack_low = u32::from_le_bytes([hdr[7], hdr[8], hdr[9], hdr[10]]) as u64;
                let unp_low = u32::from_le_bytes([hdr[11], hdr[12], hdr[13], hdr[14]]) as u64;
                let file_crc = u32::from_le_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]);
                let unp_ver = hdr[24];
                let method = hdr[25].saturating_sub(0x30);
                let name_size = u16::from_le_bytes([hdr[26], hdr[27]]) as usize;
                let file_attr = u32::from_le_bytes([hdr[28], hdr[29], hdr[30], hdr[31]]);

                let mut off = 32usize;
                let (pack_high, unp_high) = if (head_flags & LHD_LARGE) != 0 && off + 8 <= hdr.len() {
                    let ph = u32::from_le_bytes([hdr[off], hdr[off + 1], hdr[off + 2], hdr[off + 3]]) as u64;
                    let uh = u32::from_le_bytes([hdr[off + 4], hdr[off + 5], hdr[off + 6], hdr[off + 7]]) as u64;
                    off += 8;
                    (ph, uh)
                } else {
                    (0, 0)
                };

                let packed_size = (pack_high << 32) | pack_low;
                let unpacked_size = (unp_high << 32) | unp_low;
                data_size = packed_size;

                let name_end = (off + name_size).min(hdr.len());
                let raw_name = &hdr[off..name_end];
                let name_bytes = raw_name.split(|&b| b == 0).next().unwrap_or(raw_name);
                let name = if head_type == HEAD3_FILE && head_flags & 0x0200 != 0
                    && name_bytes.len() < raw_name.len()
                {
                    unicode_name(name_bytes, &raw_name[name_bytes.len() + 1..])
                        .unwrap_or_else(|| String::from_utf8_lossy(name_bytes).into_owned())
                } else {
                    String::from_utf8_lossy(name_bytes).into_owned()
                };
                off = name_end;

                let salt = if (head_flags & LHD_SALT) != 0 && off + 8 <= hdr.len() {
                    let s: [u8; 8] = hdr[off..off + 8].try_into().unwrap();
                    Some(s)
                } else {
                    None
                };

                let mut is_dir = (head_flags & LHD_WINDOWMASK) == LHD_DIRECTORY;
                if unp_ver < 20 && (file_attr & 0x10) != 0 {
                    is_dir = true;
                }
                let win_size = if is_dir {
                    0
                } else {
                    0x10000usize << ((head_flags & LHD_WINDOWMASK) >> 5)
                };

                if head_type == HEAD3_SERVICE && name == "UOW" {
                    let end = hdr.len().saturating_sub(if salt.is_some() { 8 } else { 0 });
                    if let Some(raw) = hdr.get(off..end) {
                        if let Some(separator) = raw.iter().position(|&b| b == 0) {
                            let (user, group) = (&raw[..separator], &raw[separator + 1..]);
                            if let Some(previous) = entries.iter_mut().rev().find(|entry| !entry.service) {
                                previous.owner.user = std::str::from_utf8(user).ok().filter(|s| !s.is_empty()).map(str::to_owned);
                                previous.owner.group = std::str::from_utf8(group).ok().map(|s| s.trim_end_matches('\0')).filter(|s| !s.is_empty()).map(str::to_owned);
                            }
                        }
                    }
                }

                if head_type == HEAD3_FILE || list_service {
                    entries.push(OldFileEntry {
                        name,
                        is_dir,
                        service: head_type == HEAD3_SERVICE,
                        unix_mode: (hdr[15] == 3 && unp_ver >= 20).then_some(file_attr),
                        owner: Default::default(),
                        is_link: hdr[15] == 3 && file_attr & 0xf000 == 0xa000,
                        is_solid: (head_flags & LHD_SOLID) != 0,
                        is_encrypted: (head_flags & LHD_PASSWORD) != 0,
                        split_before: (head_flags & LHD_SPLIT_BEFORE) != 0,
                        split_after: (head_flags & LHD_SPLIT_AFTER) != 0,
                        unp_ver,
                        method,
                        win_size,
                        unpacked_size,
                        packed_size,
                        crc32: file_crc,
                        old_checksum: false,
                        mtime: crate::cli::dos_time(u32::from_le_bytes(hdr[20..24].try_into().unwrap())),
                        versioned: head_flags & 0x0800 != 0,
                        data_offset: head_end,
                        salt,
                    });
                }
            }
            HEAD3_ENDARC => {
                next_volume = Some((head_flags & 0x0001) != 0);
                break;
            }
            0x75..=0x79 if list_service => {
                let name = match head_type {
                    0x75 => "CMT",
                    0x76 => "AV",
                    0x77 => "SUB",
                    0x78 => "RR",
                    _ => "SIGN",
                };
                entries.push(OldFileEntry {
                    name: name.into(),
                    is_dir: false,
                    is_link: false,
                    service: true,
                    unix_mode: None,
                    owner: Default::default(),
                    is_solid: false,
                    is_encrypted: false,
                    split_before: false,
                    split_after: false,
                    unp_ver: 0,
                    method: 0,
                    win_size: 0,
                    unpacked_size: add_size,
                    packed_size: add_size,
                    crc32: 0,
                    old_checksum: false,
                    mtime: None,
                    versioned: false,
                    data_offset: head_end,
                    salt: None,
                });
            }
            _ => {}
        }

        let next_pos = head_end.checked_add(data_size).filter(|end| *end <= file_len)
            .ok_or_else(|| format!("Datos RAR3/4 truncados en offset {head_end:#x}"))?;
        if next_pos <= pos {
            break;
        }
        pos = next_pos;
    }

    Ok(OldArchive {
        entries,
        is_volume,
        new_numbering,
        next_volume,
        is_solid,
        has_encrypted_headers,
    })
}

/// RAR 1.4 guarda el tamaño de la cabecera principal junto a la firma.
/// Los registros de archivo tienen un prefijo fijo de 21 bytes.
fn parse_rar14(file: &mut File, main: &[u8; 7], file_len: u64) -> io::Result<OldArchive> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Cabecera RAR 1.4 inválida");
    let mut pos = u16::from_le_bytes([main[4], main[5]]) as u64;
    if !(7..=file_len).contains(&pos) {
        return Err(invalid());
    }
    let is_solid = main[6] & 8 != 0;
    let mut entries = Vec::new();
    let mut seen_file = false;
    while pos < file_len {
        crate::limits::check_time().map_err(io::Error::other)?;
        file.seek(SeekFrom::Start(pos))?;
        let mut header = [0; 21];
        file.read_exact(&mut header)?;
        let packed_size = u32::from_le_bytes(header[..4].try_into().unwrap()) as u64;
        let unpacked_size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as u64;
        let checksum = u16::from_le_bytes([header[8], header[9]]);
        let size = u16::from_le_bytes([header[10], header[11]]) as usize;
        let name_len = header[19] as usize;
        if size < header.len() + name_len || size as u64 > file_len - pos {
            return Err(invalid());
        }
        let data_offset = pos + size as u64;
        if packed_size > file_len - data_offset {
            return Err(invalid());
        }
        let mut name = vec![0; name_len];
        file.read_exact(&mut name)?;
        let flags = header[17] as u16;
        let is_dir = header[16] & 0x10 != 0;
        entries.push(OldFileEntry {
            name: String::from_utf8_lossy(&name).into_owned(),
            is_dir,
            service: false,
            unix_mode: None,
                    owner: Default::default(),
            is_link: false,
            is_solid: seen_file && is_solid,
            is_encrypted: flags & LHD_PASSWORD != 0,
            split_before: flags & LHD_SPLIT_BEFORE != 0,
            split_after: flags & LHD_SPLIT_AFTER != 0,
            unp_ver: if header[18] == 2 { 13 } else { 10 },
            method: header[20],
            win_size: 65536,
            unpacked_size,
            packed_size,
            crc32: checksum.into(),
            old_checksum: true,
            mtime: crate::cli::dos_time(u32::from_le_bytes(header[12..16].try_into().unwrap())),
            versioned: false,
            data_offset,
            salt: None,
        });
        seen_file |= !is_dir;
        pos = data_offset + packed_size;
    }
    Ok(OldArchive {
        entries,
        is_volume: main[6] & 1 != 0,
        new_numbering: false,
        next_volume: None,
        is_solid,
        has_encrypted_headers: false,
    })
}

#[cfg(test)]
#[test]
fn decodes_rar3_utf16_name_with_oem_runs() {
    // 3, 2, 0, 1: copia "ab", UTF-16 U+96EA, '.', y U+015A.
    assert_eq!(unicode_name(b"ab?.?", &[1, 0xe1, 0, 0xea, 0x96, b'.', b'Z']).as_deref(), Some("ab雪.Ś"));
    assert_eq!(unicode_name(b"A", &[1, 0xc0, 127]), None);
}
