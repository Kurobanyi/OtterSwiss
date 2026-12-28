// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Port fiel de `crc.cpp` (UnRAR 7.2.4): CRC-32 IEEE 802.3 con Slicing-by-16.

const POLY: u32 = 0xEDB8_8320;

const fn build_crc_tables() -> [[u32; 256]; 16] {
    let mut tables = [[0u32; 256]; 16];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            c = if (c & 1) != 0 {
                (c >> 1) ^ POLY
            } else {
                c >> 1
            };
            j += 1;
        }
        tables[0][i] = c;
        i += 1;
    }
    let mut i = 0;
    while i < 256 {
        let mut c = tables[0][i];
        let mut j = 1;
        while j < 16 {
            c = tables[0][(c & 0xFF) as usize] ^ (c >> 8);
            tables[j][i] = c;
            j += 1;
        }
        i += 1;
    }
    tables
}

pub static CRC_TABLES: [[u32; 256]; 16] = build_crc_tables();

/// Actualiza un CRC-32 en progreso usando Slicing-by-16 (equivalente a `CRC32()` en `crc.cpp`).
/// Procesa bloques de 16 bytes con 4 lecturas `u32` (sin divisiones ni bounds checks extra).
#[inline]
pub fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    #[cfg(feature = "accelerated")]
    if data.len() >= 128 {
        let mut hasher = crc32fast::Hasher::new_with_initial(!crc);
        hasher.update(data);
        return !hasher.finalize();
    }
    let t = &CRC_TABLES;
    let t0 = &t[0];
    let t1 = &t[1];
    let t2 = &t[2];
    let t3 = &t[3];
    let t4 = &t[4];
    let t5 = &t[5];
    let t6 = &t[6];
    let t7 = &t[7];
    let t8 = &t[8];
    let t9 = &t[9];
    let t10 = &t[10];
    let t11 = &t[11];
    let t12 = &t[12];
    let t13 = &t[13];
    let t14 = &t[14];
    let t15 = &t[15];

    let mut rem = data;
    // Alinear a 8 bytes para lecturas u64 óptimas en x86_64/aarch64
    let align_offset = rem.as_ptr().align_offset(8).min(rem.len());
    let (prefix, rest) = rem.split_at(align_offset);
    for &b in prefix {
        crc = t0[(crc ^ (b as u32)) as u8 as usize] ^ (crc >> 8);
    }
    rem = rest;

    while rem.len() >= 16 {
        let (chunk, next) = rem.split_at(16);
        let d0 = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) ^ crc;
        let d1 = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let d2 = u32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
        let d3 = u32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]);
        crc = t15[d0 as u8 as usize]
            ^ t14[(d0 >> 8) as u8 as usize]
            ^ t13[(d0 >> 16) as u8 as usize]
            ^ t12[(d0 >> 24) as u8 as usize]
            ^ t11[d1 as u8 as usize]
            ^ t10[(d1 >> 8) as u8 as usize]
            ^ t9[(d1 >> 16) as u8 as usize]
            ^ t8[(d1 >> 24) as u8 as usize]
            ^ t7[d2 as u8 as usize]
            ^ t6[(d2 >> 8) as u8 as usize]
            ^ t5[(d2 >> 16) as u8 as usize]
            ^ t4[(d2 >> 24) as u8 as usize]
            ^ t3[d3 as u8 as usize]
            ^ t2[(d3 >> 8) as u8 as usize]
            ^ t1[(d3 >> 16) as u8 as usize]
            ^ t0[(d3 >> 24) as u8 as usize];
        rem = next;
    }

    for &b in rem {
        crc = t0[(crc ^ (b as u32)) as u8 as usize] ^ (crc >> 8);
    }
    crc
}

#[inline]
pub fn crc32(data: &[u8]) -> u32 {
    crc32_update(0xFFFF_FFFF, data) ^ 0xFFFF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrar_reference_crc32_vectors() {
        assert_eq!(crc32(b"testtesttest"), 0x4460_8e84);
        assert_eq!(crc32_update(0, b"te\x80st"), 0xB2E5_C5AE);

        let mut b = [0u8; 300];
        for i in 0..14 {
            b[i] = 0x7fu8.wrapping_add(i as u8);
        }
        assert_eq!(crc32(&b[..14]), 0x1DFA_75DA);

        for (i, byte) in b.iter_mut().enumerate() {
            *byte = i as u8;
        }
        let mut r32 = crc32_update(0xFFFF_FFFF, &b);
        for i in 300..1024 {
            r32 = crc32_update(r32, &[i as u8]);
        }
        assert_eq!(r32 ^ 0xFFFF_FFFF, 0xB70B_4C26);
    }
}
