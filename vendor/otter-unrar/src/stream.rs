// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Lectura en streaming de archivos RAR 5.0/7.0 para evitar cargar el archivo completo en RAM.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

use crate::aes::Aes256;
use crate::crc32::crc32;
use crate::headers5::{
    decode_dict_size, ParseError, FHEXTRA_CRYPT, FHEXTRA_HASH, FHEXTRA_HASH_BLAKE2,
    FHFL_CRC32, FHFL_DIRECTORY, FHFL_UNPUNKNOWN, FHFL_UTIME, HEAD5_CRYPT, HEAD5_ENDARC, HEAD5_FILE,
    HEAD5_MAIN, HEAD5_SERVICE, HFL_DATA, HFL_EXTRA, HFL_SPLITAFTER, HFL_SPLITBEFORE,
    RAR5_SIGNATURE,
};
use crate::sha256::{pbkdf2_rar5, sha256};
use crate::vint::read_vint;

#[derive(Debug, Clone)]
pub struct Crypt5Params {
    pub use_hash_mac: bool,
    pub lg2_count: u8,
    pub salt: [u8; 16],
    pub iv: [u8; 16],
    pub psw_check: Option<[u8; 8]>,
}

#[derive(Debug, Clone)]
pub struct StreamEntry {
    pub name: String,
    pub is_dir: bool,
    pub service: bool,
    pub link_target: Option<String>,
    pub unix_mode: Option<u32>,
    pub owner: crate::extract::Owner,
    pub is_link: bool,
    pub hard_link: bool,
    pub is_solid: bool,
    pub is_encrypted: bool,
    pub crypt: Option<Crypt5Params>,
    pub versioned: bool,
    pub copy_of: Option<String>,
    pub split_before: bool,
    pub split_after: bool,
    #[allow(dead_code)]
    pub algo_version: u8,
    pub method: u8,
    pub dict_size: usize,
    pub window_size: usize,
    pub window_budget: usize,
    pub probe: bool,
    pub extra_dist: bool,
    pub unpacked_size: u64,
    pub unknown_unp_size: bool,
    pub packed_size: u64,
    pub crc32: Option<u32>,
    pub blake2sp: Option<[u8; 32]>,
    #[allow(dead_code)]
    pub mtime: Option<u64>,
    pub data_offset: u64,
}

impl StreamEntry {
    pub fn output_size(&self) -> Option<u64> {
        if !self.unknown_unp_size {
            Some(self.unpacked_size)
        } else if self.method == 0 {
            Some(self.packed_size)
        } else {
            None
        }
    }


    pub fn starts_group(&self) -> bool {
        !self.is_dir && self.method != 0 && !self.is_solid && self.copy_of.is_none()
    }
}

#[derive(Debug)]
pub struct StreamArchive5 {
    pub entries: Vec<StreamEntry>,
    pub volume_number: Option<u64>,
    pub next_volume: bool,
    pub has_encrypted_headers: bool,
    #[allow(dead_code)]
    pub is_solid: bool,
}

fn read_exact_or_eof(file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut read_total = 0;
    while read_total < buf.len() {
        match file.read(&mut buf[read_total..]) {
            Ok(0) => break,
            Ok(n) => read_total += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(read_total)
}

fn read_unix_owner(bytes: &[u8], pos: &mut usize) -> Result<crate::extract::Owner, String> {
    let invalid = "Datos de propietario RAR5 truncados o inválidos";
    let flags = read_vint(bytes, pos).ok_or(invalid)?;
    let mut name = |flag| -> Result<Option<String>, String> {
        if flags & flag == 0 { return Ok(None); }
        let len = usize::try_from(read_vint(bytes, pos).ok_or(invalid)?).map_err(|_| invalid)?;
        let end = pos.checked_add(len).filter(|&end| end <= bytes.len()).ok_or(invalid)?;
        let value = std::str::from_utf8(&bytes[*pos..end]).map_err(|_| invalid)?;
        *pos = end;
        Ok((!value.is_empty()).then(|| value.to_owned()))
    };
    let user = name(1)?;
    let group = name(2)?;
    let mut id = |flag| -> Result<Option<u32>, String> {
        if flags & flag == 0 { return Ok(None); }
        let value = u32::try_from(read_vint(bytes, pos).ok_or(invalid)?).map_err(|_| invalid)?;
        if value == u32::MAX { return Err(invalid.into()); }
        Ok(Some(value))
    };
    Ok(crate::extract::Owner {
        uid: id(4)?,
        gid: id(8)?,
        user,
        group,
    })
}

/// Parsea solo las cabeceras de un archivo RAR 5.0/7.0 saltando las áreas de datos con `seek()`.
/// Soporta cabeceras cifradas (`-hp` / `HEAD5_CRYPT`) si se proporciona `password`.
pub fn parse_rar5_file(file: &mut File, password: Option<&str>, list_service: bool) -> Result<StreamArchive5, String> {
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    let start = file.stream_position().map_err(|e| e.to_string())?;

    let mut sig = [0u8; 8];
    if read_exact_or_eof(file, &mut sig).map_err(|e| e.to_string())? < 8 || sig != RAR5_SIGNATURE {
        return Err(ParseError::NotRar5.to_string());
    }

    let mut pos = start + 8;
    let mut entries = Vec::new();
    let mut is_solid = false;
    let mut volume_number = None;
    let mut next_volume = false;
    let mut header_key: Option<[u8; 32]> = None;

    if file_len < start + 15 { return Err("Cabecera RAR5 truncada".into()); }
    while pos < file_len {
        crate::limits::check_time()?;
        if file_len - pos < 7 { return Err("Cabecera RAR5 truncada".into()); }
        file.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;

        let (head_crc, vint_len, header_buf, head_end) = if let Some(ref hkey) = header_key {
            // Cabecera cifrada: 16 bytes IV + bloques AES-256-CBC de 16 bytes
            if pos + 32 > file_len {
                return Err("Cabecera cifrada RAR5 truncada".into());
            }
            let mut iv = [0u8; 16];
            file.read_exact(&mut iv).map_err(|e| e.to_string())?;
            let mut first_ct = [0u8; 16];
            file.read_exact(&mut first_ct).map_err(|e| e.to_string())?;
            let mut first_blk = first_ct;
            let aes = Aes256::new(hkey);
            aes.decrypt_cbc(&iv, &mut first_blk);

            let head_crc =
                u32::from_le_bytes([first_blk[0], first_blk[1], first_blk[2], first_blk[3]]);
            let mut p = 4usize;
            let head_size = read_vint(&first_blk, &mut p).ok_or_else(|| {
                "Cabecera cifrada RAR5 inválida o contraseña incorrecta".to_string()
            })?;
            if head_size > 0x1fffff {
                return Err("Cabecera RAR5 demasiado grande".into());
            }
            let vint_len = p - 4;
            let total_plain = p
                .checked_add(head_size as usize)
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
            let aligned_total = total_plain
                .checked_add(15)
                .map(|v| v & !15)
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
            let head_end = pos
                .checked_add(16)
                .and_then(|v| v.checked_add(aligned_total as u64))
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
            if head_end > file_len {
                return Err(ParseError::Truncated { offset: pos as usize }.to_string());
            }
            let mut full_plain = vec![0u8; aligned_total];
            full_plain[..16].copy_from_slice(&first_blk);
            if aligned_total > 16 {
                file.read_exact(&mut full_plain[16..])
                    .map_err(|e| e.to_string())?;
                // Continuar CBC directamente usando el primer bloque cifrado como IV
                aes.decrypt_cbc(&first_ct, &mut full_plain[16..]);
            }
            let header_buf = full_plain[4..total_plain].to_vec();
            (head_crc, vint_len, header_buf, head_end)
        } else {
            let mut prefix = [0u8; 14]; // 4 bytes CRC + hasta 10 bytes vint header_size
            let n = read_exact_or_eof(file, &mut prefix).map_err(|e| e.to_string())?;
            if n < 7 {
                break;
            }
            let head_crc = u32::from_le_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]);
            let mut p = 4usize;
            let head_size = read_vint(&prefix[..n], &mut p)
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
            if head_size > 0x1fffff { return Err("Cabecera RAR5 demasiado grande".into()); }
            let vint_len = p - 4;
            let head_body_start = pos + p as u64;
            let head_end = head_body_start
                .checked_add(head_size)
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
            if head_end > file_len {
                return Err(ParseError::Truncated { offset: pos as usize }.to_string());
            }

            let mut header_buf = vec![0u8; vint_len + head_size as usize];
            header_buf[..vint_len].copy_from_slice(&prefix[4..p]);
            file.seek(SeekFrom::Start(head_body_start))
                .map_err(|e| e.to_string())?;
            file.read_exact(&mut header_buf[vint_len..])
                .map_err(|e| e.to_string())?;
            (head_crc, vint_len, header_buf, head_end)
        };

        let actual_crc = crc32(&header_buf);
        if actual_crc != head_crc {
            if header_key.is_some() {
                return Err("contraseña incorrecta o cabecera cifrada RAR5 dañada".to_string());
            }
            return Err(ParseError::BadHeaderCrc {
                offset: pos as usize,
                expected: head_crc,
                actual: actual_crc,
            }
            .to_string());
        }

        let mut hpos = vint_len;
        let head_type = read_vint(&header_buf, &mut hpos)
            .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
        let head_flags = read_vint(&header_buf, &mut hpos)
            .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
        let extra_size = if (head_flags & HFL_EXTRA) != 0 {
            read_vint(&header_buf, &mut hpos)
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?
                as usize
        } else {
            0
        };
        let data_size = if (head_flags & HFL_DATA) != 0 {
            read_vint(&header_buf, &mut hpos)
                .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?
        } else {
            0
        };

        let data_start = head_end;
        let data_end = data_start
            .checked_add(data_size)
            .ok_or_else(|| ParseError::Truncated {
                offset: data_start as usize,
            }
            .to_string())?;
        if data_end > file_len {
            return Err(ParseError::Truncated {
                offset: data_start as usize,
            }
            .to_string());
        }

        match head_type {
            HEAD5_MAIN => {
                let arc_flags = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                if (arc_flags & 0x0001) != 0 {
                    volume_number = Some(if (arc_flags & 0x0002) != 0 {
                        read_vint(&header_buf, &mut hpos)
                            .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?
                    } else {
                        0
                    });
                }
                if (arc_flags & 0x0004) != 0 {
                    is_solid = true;
                }
            }
            HEAD5_CRYPT => {
                let Some(pwd) = password else {
                    return Err("Cabeceras cifradas (-hp): pase -p<contraseña>".to_string());
                };
                let _crypt_ver = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| "HEAD5_CRYPT inválido".to_string())?;
                let enc_flags = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| "HEAD5_CRYPT inválido".to_string())?;
                if hpos + 1 + 16 > header_buf.len() {
                    return Err("HEAD5_CRYPT truncado".to_string());
                }
                let lg2_count = header_buf[hpos];
                if lg2_count > 24 {
                    return Err("Coste KDF RAR5 fuera de rango".into());
                }
                hpos += 1;
                let mut salt = [0u8; 16];
                salt.copy_from_slice(&header_buf[hpos..hpos + 16]);
                hpos += 16;

                let (key, _, psw_check_val) = pbkdf2_rar5(pwd.as_bytes(), &salt, lg2_count);
                if (enc_flags & 0x01) != 0 && hpos + 12 <= header_buf.len() {
                    let expected_chk = &header_buf[hpos..hpos + 8];
                    let csum = &header_buf[hpos + 8..hpos + 12];
                    let chk_digest = sha256(expected_chk);
                    if &chk_digest[..4] == csum {
                        let mut actual_chk = [0u8; 8];
                        for (i, &b) in psw_check_val.iter().enumerate() {
                            actual_chk[i % 8] ^= b;
                        }
                        if actual_chk != expected_chk {
                            return Err("contraseña incorrecta para cabeceras (-hp)".to_string());
                        }
                    }
                }
                header_key = Some(key);
            }
            HEAD5_FILE | HEAD5_SERVICE if head_type == HEAD5_FILE || list_service => {
                let file_flags = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                let unpacked_size = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                let attrs = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                let mut mtime = if (file_flags & FHFL_UTIME) != 0 {
                    if hpos + 4 > header_buf.len() {
                        return Err(ParseError::Truncated { offset: hpos }.to_string());
                    }
                    let t = u32::from_le_bytes([
                        header_buf[hpos],
                        header_buf[hpos + 1],
                        header_buf[hpos + 2],
                        header_buf[hpos + 3],
                    ]);
                    hpos += 4;
                    Some(t as u64)
                } else {
                    None
                };
                let file_crc = if (file_flags & FHFL_CRC32) != 0 {
                    if hpos + 4 > header_buf.len() {
                        return Err(ParseError::Truncated { offset: hpos }.to_string());
                    }
                    let c = u32::from_le_bytes([
                        header_buf[hpos],
                        header_buf[hpos + 1],
                        header_buf[hpos + 2],
                        header_buf[hpos + 3],
                    ]);
                    hpos += 4;
                    Some(c)
                } else {
                    None
                };
                let comp_info = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                let host_os = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                let name_len = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?
                    as usize;
                if name_len > header_buf.len().saturating_sub(hpos) {
                    return Err(ParseError::Truncated { offset: hpos }.to_string());
                }
                let mut name = String::from_utf8_lossy(&header_buf[hpos..hpos + name_len]).into_owned();
                hpos += name_len;

                let (dict_size, entry_solid, method, algo_version, extra_dist) =
                    decode_dict_size(comp_info);
                if method != 0 && dict_size as u64 > (64u64 << 30) {
                    return Err("Diccionario RAR fuera de rango".into());
                }

                let mut is_encrypted = false;
                let mut versioned = false;
                let mut is_link = false;
                let mut hard_link = false;
                let mut copy_of = None;
                let mut link_target = None;
                let mut owner = crate::extract::Owner::default();
                let mut crypt_params: Option<Crypt5Params> = None;
                let mut blake2sp_hash = None;
                let extra_end = hpos.checked_add(extra_size).filter(|&n| n <= header_buf.len())
                    .ok_or("Área extra RAR5 truncada")?;
                while hpos < extra_end {
                    let rec_size = match read_vint(&header_buf, &mut hpos) {
                        Some(v) => v as usize,
                        None => break,
                    };
                    let rec_end = hpos.checked_add(rec_size).filter(|&n| n <= extra_end && n > hpos)
                        .ok_or("Registro extra RAR5 inválido")?;
                    let rec_type = match read_vint(&header_buf, &mut hpos) {
                        Some(v) => v,
                        None => break,
                    };
                    match rec_type {
                        3 => {
                            let record = &header_buf[..rec_end];
                            let flags=read_vint(record,&mut hpos).ok_or("Tiempo RAR5 truncado")?;
                            if flags & 2 != 0 {
                                let bytes=record.get(hpos..).ok_or("Tiempo RAR5 truncado")?;
                                mtime=if flags & 1 != 0 {
                                    Some(u32::from_le_bytes(bytes.get(..4).ok_or("Tiempo Unix truncado")?.try_into().unwrap()) as u64)
                                } else {
                                    let ticks=u64::from_le_bytes(bytes.get(..8).ok_or("Tiempo Windows truncado")?.try_into().unwrap());
                                    (ticks/10_000_000).checked_sub(11_644_473_600)
                                };
                            }
                        }
                        4 => {
                            let record = &header_buf[..rec_end];
                            read_vint(record, &mut hpos).ok_or("Versión RAR5 truncada")?;
                            let version = read_vint(record, &mut hpos).ok_or("Versión RAR5 truncada")?;
                            if version != 0 {
                                if versioned { return Err("Versión RAR5 duplicada".into()); }
                                versioned = true;
                                name.push_str(&format!(";{version}"));
                            }
                        }
                        5 => {
                            let record = &header_buf[..rec_end];
                            let kind = read_vint(record, &mut hpos).ok_or("Redirección RAR5 truncada")?;
                            if is_link || copy_of.is_some() || !(1..=5).contains(&kind) {
                                return Err("Redirección RAR5 desconocida o duplicada".into());
                            }
                            is_link = matches!(kind, 1..=3);
                            hard_link = kind == 4;
                            // Las referencias se resuelven solo con entradas del RAR.
                            // Nunca se abre la ruta indicada en el sistema de destino.
                            if data_size != 0 {
                                return Err("Referencia RAR5 con datos propios".into());
                            }
                            read_vint(record, &mut hpos).ok_or("Referencia RAR5 truncada")?;
                            let len = read_vint(record, &mut hpos).ok_or("Falta nombre RAR5")?;
                            let len = usize::try_from(len).map_err(|_| "Nombre demasiado largo")?;
                            if len == 0 || len > rec_end.saturating_sub(hpos) {
                                return Err("Referencia RAR5 inválida".into());
                            }
                            let target = std::str::from_utf8(&record[hpos..hpos + len])
                                .map_err(|_| "Referencia RAR5 no UTF-8")?.to_owned();
                            if is_link {
                                link_target = Some(target);
                            } else {
                                copy_of = Some(target);
                            }
                        }
                        6 => owner = read_unix_owner(&header_buf[..rec_end], &mut hpos)?,
                        FHEXTRA_CRYPT => {
                            is_encrypted = true;
                            if let (Some(_ver), Some(cflags)) =
                                (read_vint(&header_buf, &mut hpos), read_vint(&header_buf, &mut hpos))
                            {
                                if hpos + 1 + 16 + 16 <= rec_end {
                                    let lg2_count = header_buf[hpos];
                                    if lg2_count > 24 {
                                        return Err("Coste KDF RAR5 fuera de rango".into());
                                    }
                                    hpos += 1;
                                    let mut salt = [0u8; 16];
                                    salt.copy_from_slice(&header_buf[hpos..hpos + 16]);
                                    hpos += 16;
                                    let mut iv = [0u8; 16];
                                    iv.copy_from_slice(&header_buf[hpos..hpos + 16]);
                                    hpos += 16;
                                    let psw_check = if (cflags & 0x01) != 0 && hpos + 8 <= rec_end {
                                        let mut chk = [0u8; 8];
                                        chk.copy_from_slice(&header_buf[hpos..hpos + 8]);
                                        Some(chk)
                                    } else {
                                        None
                                    };
                                    crypt_params = Some(Crypt5Params {
                                        use_hash_mac: (cflags & 0x02) != 0,
                                        lg2_count,
                                        salt,
                                        iv,
                                        psw_check,
                                    });
                                }
                            }
                        }
                        FHEXTRA_HASH => {
                            if let Some(hash_type) = read_vint(&header_buf, &mut hpos) {
                                if hash_type == FHEXTRA_HASH_BLAKE2 && hpos + 32 <= rec_end {
                                    let mut h = [0u8; 32];
                                    h.copy_from_slice(&header_buf[hpos..hpos + 32]);
                                    blake2sp_hash = Some(h);
                                }
                            }
                        }
                        _ => {}
                    }
                    hpos = rec_end;
                }

                entries.push(StreamEntry {
                    name,
                    service: head_type == HEAD5_SERVICE,
                    link_target,
                    unix_mode: (host_os == 1).then_some(attrs as u32),
                    owner,
                    is_link,
                    hard_link,
                    is_dir: (file_flags & FHFL_DIRECTORY) != 0,
                    is_solid: entry_solid,
                    is_encrypted,
                    crypt: crypt_params,
                    versioned,
                    copy_of,
                    split_before: (head_flags & HFL_SPLITBEFORE) != 0,
                    split_after: (head_flags & HFL_SPLITAFTER) != 0,
                    algo_version,
                    method,
                    dict_size,
                    window_size: dict_size,
                    window_budget: 0,
                    probe: false,
                    extra_dist,
                    unpacked_size,
                    unknown_unp_size: (file_flags & FHFL_UNPUNKNOWN) != 0,
                    packed_size: data_size,
                    crc32: file_crc,
                    blake2sp: blake2sp_hash,
                    mtime,
                    data_offset: data_start,
                });
            }
            HEAD5_SERVICE => {}
            HEAD5_ENDARC => {
                let flags = read_vint(&header_buf, &mut hpos)
                    .ok_or_else(|| ParseError::Truncated { offset: pos as usize }.to_string())?;
                next_volume = (flags & 1) != 0;
                break;
            }
            _ => {}
        }

        pos = data_end;
    }

    Ok(StreamArchive5 {
        entries,
        is_solid,
        volume_number,
        next_volume,
        has_encrypted_headers: header_key.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crc32::crc32;
    use std::io::Write;

    fn push_vint(buf: &mut Vec<u8>, mut v: u64) {
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            buf.push(b);
            if v == 0 {
                break;
            }
        }
    }

    fn build_block(htype: u64, hflags: u64, body: &[u8]) -> Vec<u8> {
        let mut inner = Vec::new();
        push_vint(&mut inner, htype);
        push_vint(&mut inner, hflags);
        inner.extend_from_slice(body);

        let mut size_plus_inner = Vec::new();
        push_vint(&mut size_plus_inner, inner.len() as u64);
        size_plus_inner.extend_from_slice(&inner);

        let c = crc32(&size_plus_inner);
        let mut out = Vec::with_capacity(4 + size_plus_inner.len());
        out.extend_from_slice(&c.to_le_bytes());
        out.extend_from_slice(&size_plus_inner);
        out
    }

    #[test]
    fn invalid_headers_are_rejected() {
        let path = std::env::temp_dir().join(format!("unrar-invalid-{}.rar", std::process::id()));
        let mut extreme = vec![0; 4];
        push_vint(&mut extreme, u64::MAX);
        let mut corrupt = build_block(HEAD5_MAIN, 0, &[0]);
        corrupt[0] ^= 1;
        let mut name = vec![0; 5];
        push_vint(&mut name, u64::MAX);
        let mut dict = vec![0; 3];
        push_vint(&mut dict, (31 << 10) | 128);
        dict.extend_from_slice(&[0, 0]);
        for body in [vec![], vec![0; 6], extreme, corrupt, build_block(HEAD5_FILE, 0, &name), build_block(HEAD5_FILE, 0, &dict)] {
            let mut rar = RAR5_SIGNATURE.to_vec();
            rar.extend(body);
            std::fs::write(&path, rar).unwrap();
            assert!(parse_rar5_file(&mut File::open(&path).unwrap(), None, false).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn stream_rar5_requires_password_for_head5_crypt() {
        let mut rar = Vec::new();
        rar.extend_from_slice(&crate::headers5::RAR5_SIGNATURE);
        // HEAD5_CRYPT (type=4): kdf_count (1 byte) + salt (16 bytes) + iv (16 bytes)
        let mut crypt_body = Vec::new();
        push_vint(&mut crypt_body, 0); // crypt version 0
        push_vint(&mut crypt_body, 0); // enc flags 0
        crypt_body.push(15); // kdf_count
        crypt_body.extend_from_slice(&[0x11u8; 16]); // salt
        crypt_body.extend_from_slice(&[0x22u8; 16]); // iv
        rar.extend_from_slice(&build_block(HEAD5_CRYPT, 0, &crypt_body));

        let path = std::env::temp_dir().join("otterunrar_test_crypt.rar");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(&rar).unwrap();
        }
        let mut f = File::open(&path).unwrap();
        let err = parse_rar5_file(&mut f, None, false).err().unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(err.contains("-p"));
    }

    #[test]
    fn stream_rar5_parses_store_file_and_endarc() {
        let mut rar = Vec::new();
        rar.extend_from_slice(&crate::headers5::RAR5_SIGNATURE);
        // HEAD5_MAIN (type=1): main_flags=0
        rar.extend_from_slice(&build_block(HEAD5_MAIN, 0, &[0u8]));

        // HEAD5_FILE (type=2): file_flags=0, unpacked_size=4, attr=0, comp_info=0, host_os=0, name="a.txt"
        let payload = b"hola";
        let mut fbody = Vec::new();
        push_vint(&mut fbody, 0); // file_flags
        push_vint(&mut fbody, payload.len() as u64); // unpacked_size
        push_vint(&mut fbody, 0); // attr
        push_vint(&mut fbody, 0); // comp_info (method=0, v50)
        push_vint(&mut fbody, 0); // host_os
        push_vint(&mut fbody, 5); // name_len
        fbody.extend_from_slice(b"a.txt");
        let mut fh = Vec::new();
        push_vint(&mut fh, HEAD5_FILE);
        push_vint(&mut fh, HFL_DATA);
        push_vint(&mut fh, payload.len() as u64);
        fh.extend_from_slice(&fbody);
        let mut sized = Vec::new();
        push_vint(&mut sized, fh.len() as u64);
        sized.extend_from_slice(&fh);
        let c = crc32(&sized);
        rar.extend_from_slice(&c.to_le_bytes());
        rar.extend_from_slice(&sized);
        rar.extend_from_slice(&payload[..]);

        // HEAD5_ENDARC (type=5)
        rar.extend_from_slice(&build_block(HEAD5_ENDARC, 0, &[0u8]));

        let path = std::env::temp_dir().join("otterunrar_test_store.rar");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(&rar).unwrap();
        }
        let mut f = File::open(&path).unwrap();
        let arch = parse_rar5_file(&mut f, None, false).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(arch.entries.len(), 1);
        assert_eq!(arch.entries[0].name, "a.txt");
        assert_eq!(arch.entries[0].unpacked_size, 4);
        assert_eq!(arch.entries[0].method, 0);
        assert!(!arch.entries[0].unknown_unp_size);
    }

    #[test]
    fn stream_rar5_sets_unknown_unp_size_flag() {
        let mut rar = Vec::new();
        rar.extend_from_slice(&crate::headers5::RAR5_SIGNATURE);
        rar.extend_from_slice(&build_block(HEAD5_MAIN, 0, &[0u8]));

        let payload = b"hola";
        let mut fbody = Vec::new();
        push_vint(&mut fbody, FHFL_UNPUNKNOWN);
        push_vint(&mut fbody, 0);
        push_vint(&mut fbody, 0);
        push_vint(&mut fbody, 0);
        push_vint(&mut fbody, 0);
        push_vint(&mut fbody, 5);
        fbody.extend_from_slice(b"b.txt");
        let mut fh = Vec::new();
        push_vint(&mut fh, HEAD5_FILE);
        push_vint(&mut fh, HFL_DATA);
        push_vint(&mut fh, payload.len() as u64);
        fh.extend_from_slice(&fbody);
        let mut sized = Vec::new();
        push_vint(&mut sized, fh.len() as u64);
        sized.extend_from_slice(&fh);
        let c = crc32(&sized);
        rar.extend_from_slice(&c.to_le_bytes());
        rar.extend_from_slice(&sized);
        rar.extend_from_slice(&payload[..]);
        rar.extend_from_slice(&build_block(HEAD5_ENDARC, 0, &[0u8]));

        let path = std::env::temp_dir().join("otterunrar_test_unknown_size.rar");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(&rar).unwrap();
        }
        let mut f = File::open(&path).unwrap();
        let arch = parse_rar5_file(&mut f, None, false).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(arch.entries.len(), 1);
        assert!(arch.entries[0].unknown_unp_size);
    }

    #[test]
    fn stream_rar5_rejects_oversized_header() {
        let mut rar = Vec::new();
        rar.extend_from_slice(&crate::headers5::RAR5_SIGNATURE);
        rar.extend_from_slice(&0u32.to_le_bytes());
        push_vint(&mut rar, 0x200000);
        rar.extend_from_slice(&[0u8; 16]);

        let path = std::env::temp_dir().join("otterunrar_test_oversized_hdr.rar");
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(&rar).unwrap();
        }
        let mut f = File::open(&path).unwrap();
        let err = parse_rar5_file(&mut f, None, false).err().unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(err.contains("demasiado grande"));
    }
}
