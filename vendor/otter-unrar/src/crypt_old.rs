// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Derivación de clave AES-128 + IV para cifrado RAR 3.x/4.x (equivalente a
// `CryptData::SetKey33` de `crypt.cpp`): SHA-1 iterado 2^18 veces sobre la
// contraseña en UTF-16LE concatenada con un salt de 8 bytes.
//
// La implementación está adaptada del módulo `rar30` del crate `rars-crypto`
// (licencia Apache-2.0, https://docs.rs/crate/rars-crypto), incluidos sus
// vectores de prueba.

use crate::crc32::CRC_TABLES;
use crate::sha1::Sha1;

const HASH_ROUNDS: u32 = 0x40000;

/// Construye la clave AES-128 y el IV de arranque de CBC a partir de la
/// contraseña (texto) y el salt de 8 bytes leído de la cabecera del archivo.
pub fn rar3_derive_key_iv(password: &str, salt: &[u8; 8]) -> ([u8; 16], [u8; 16]) {
    let mut raw: Vec<u8> = password
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    raw.extend_from_slice(salt);

    if raw.len() < 64 {
        derive_fast(&raw)
    } else {
        derive_slow(&mut raw)
    }
}

fn finish(sha: Sha1) -> [u8; 16] {
    let digest = sha.finalize();
    let mut key = [0u8; 16];
    for (word_index, chunk) in digest[..16].chunks_exact(4).enumerate() {
        key[word_index * 4..word_index * 4 + 4]
            .copy_from_slice(&[chunk[3], chunk[2], chunk[1], chunk[0]]);
    }
    key
}

fn derive_fast(raw: &[u8]) -> ([u8; 16], [u8; 16]) {
    let mut sha = Sha1::new();
    let mut iv = [0u8; 16];
    for i in 0..HASH_ROUNDS {
        sha.update(raw);
        sha.update(&[
            (i & 0xff) as u8,
            ((i >> 8) & 0xff) as u8,
            ((i >> 16) & 0xff) as u8,
        ]);
        if i % (HASH_ROUNDS / 16) == 0 {
            let digest = sha.clone().finalize();
            iv[(i / (HASH_ROUNDS / 16)) as usize] = digest[19];
        }
    }
    let key = finish(sha);
    (key, iv)
}

/// Variante para entradas largas (contraseña UTF-16 + salt >= 64 bytes): el
/// propio `crypt.cpp` reescribe en el buffer los bloques SHA-1 completos ya
/// consumidos en rondas previas, por lo que hay que reproducir esa mutación.
fn derive_slow(raw: &mut Vec<u8>) -> ([u8; 16], [u8; 16]) {
    let raw_size = raw.len();
    raw.resize(raw_size + 64, 0);
    let mut sha = Sha1::new();
    let mut iv = [0u8; 16];
    let mut pos = 0u32;
    for i in 0..HASH_ROUNDS {
        sha.update(&raw[..raw_size]);
        let end_pos = (pos + raw_size as u32) & !63;
        if end_pos > pos + 64 {
            let mut cur_pos = (pos & !63) + 64;
            while cur_pos != end_pos {
                let off = (cur_pos - pos) as usize;
                rewrite_block(&mut raw[off..off + 64]);
                cur_pos += 64;
            }
        }
        pos = pos.wrapping_add(raw_size as u32);

        sha.update(&[
            (i & 0xff) as u8,
            ((i >> 8) & 0xff) as u8,
            ((i >> 16) & 0xff) as u8,
        ]);
        pos = pos.wrapping_add(3);
        if i % (HASH_ROUNDS / 16) == 0 {
            let digest = sha.clone().finalize();
            iv[(i / (HASH_ROUNDS / 16)) as usize] = digest[19];
        }
    }
    let key = finish(sha);
    (key, iv)
}

/// Reescribe un bloque de 64 bytes ya hasheado con el "message schedule"
/// de SHA-1 (W[64..80]), exactamente como hace `crypt.cpp` para los bloques
/// que la propia contraseña ya atravesó, antes de reusarlos en rondas futuras.
fn rewrite_block(data: &mut [u8]) {
    let mut w = [0u32; 80];
    for (i, chunk) in data.chunks_exact(4).take(16).enumerate() {
        w[i] = u32::from_be_bytes(chunk.try_into().unwrap());
    }
    for i in 16..80 {
        w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
    }
    for (i, word) in w[64..80].iter().enumerate() {
        data[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
}

const RAR20_INIT_SUBST: [u8; 256] = [
    215, 19, 149, 35, 73, 197, 192, 205, 249, 28, 16, 119, 48, 221, 2, 42, 232, 1, 177, 233, 14,
    88, 219, 25, 223, 195, 244, 90, 87, 239, 153, 137, 255, 199, 147, 70, 92, 66, 246, 13, 216, 40,
    62, 29, 217, 230, 86, 6, 71, 24, 171, 196, 101, 113, 218, 123, 93, 91, 163, 178, 202, 67, 44,
    235, 107, 250, 75, 234, 49, 167, 125, 211, 83, 114, 157, 144, 32, 193, 143, 36, 158, 124, 247,
    187, 89, 214, 141, 47, 121, 228, 61, 130, 213, 194, 174, 251, 97, 110, 54, 229, 115, 57, 152,
    94, 105, 243, 212, 55, 209, 245, 63, 11, 164, 200, 31, 156, 81, 176, 227, 21, 76, 99, 139, 188,
    127, 17, 248, 51, 207, 120, 189, 210, 8, 226, 41, 72, 183, 203, 135, 165, 166, 60, 98, 7, 122,
    38, 155, 170, 69, 172, 252, 238, 39, 134, 59, 128, 236, 27, 240, 80, 131, 3, 85, 206, 145, 79,
    154, 142, 159, 220, 201, 133, 74, 64, 20, 129, 224, 185, 138, 103, 173, 182, 43, 34, 254, 82,
    198, 151, 231, 180, 58, 10, 118, 26, 102, 12, 50, 132, 22, 191, 136, 111, 162, 179, 45, 4, 148,
    108, 161, 56, 78, 126, 242, 222, 15, 175, 146, 23, 33, 241, 181, 190, 77, 225, 0, 46, 169, 186,
    68, 95, 237, 65, 53, 208, 253, 168, 9, 18, 100, 52, 116, 184, 160, 96, 109, 37, 30, 106, 140,
    104, 150, 5, 204, 117, 112, 84,
];

fn rar20_subst_long(table: &[u8; 256], value: u32) -> u32 {
    (table[(value & 0xff) as usize] as u32)
        | ((table[((value >> 8) & 0xff) as usize] as u32) << 8)
        | ((table[((value >> 16) & 0xff) as usize] as u32) << 16)
        | ((table[(value >> 24) as usize] as u32) << 24)
}
fn rar20_update_keys(keys: &mut [u32; 4], block: &[u8; 16]) {
    for i in (0..16).step_by(4) {
        keys[0] ^= CRC_TABLES[0][block[i] as usize];
        keys[1] ^= CRC_TABLES[0][block[i + 1] as usize];
        keys[2] ^= CRC_TABLES[0][block[i + 2] as usize];
        keys[3] ^= CRC_TABLES[0][block[i + 3] as usize];
    }
}
fn rar20_crypt_block(block: &mut [u8; 16], keys: &mut [u32; 4], subst: &[u8; 256], decrypt: bool) {
    let input = *block;
    let mut a = u32::from_le_bytes(input[0..4].try_into().unwrap()) ^ keys[0];
    let mut b = u32::from_le_bytes(input[4..8].try_into().unwrap()) ^ keys[1];
    let mut c = u32::from_le_bytes(input[8..12].try_into().unwrap()) ^ keys[2];
    let mut d = u32::from_le_bytes(input[12..16].try_into().unwrap()) ^ keys[3];
    if decrypt {
        for i in (0..32).rev() {
            let t = c.wrapping_add(d.rotate_left(11)) ^ keys[i & 3];
            let ta = a ^ rar20_subst_long(subst, t);
            let t = (d ^ c.rotate_left(17)).wrapping_add(keys[i & 3]);
            let tb = b ^ rar20_subst_long(subst, t);
            a = c;
            b = d;
            c = ta;
            d = tb;
        }
    } else {
        for i in 0..32 {
            let t = c.wrapping_add(d.rotate_left(11)) ^ keys[i & 3];
            let ta = a ^ rar20_subst_long(subst, t);
            let t = (d ^ c.rotate_left(17)).wrapping_add(keys[i & 3]);
            let tb = b ^ rar20_subst_long(subst, t);
            a = c;
            b = d;
            c = ta;
            d = tb;
        }
    }
    block[0..4].copy_from_slice(&(c ^ keys[0]).to_le_bytes());
    block[4..8].copy_from_slice(&(d ^ keys[1]).to_le_bytes());
    block[8..12].copy_from_slice(&(a ^ keys[2]).to_le_bytes());
    block[12..16].copy_from_slice(&(b ^ keys[3]).to_le_bytes());
    if decrypt {
        rar20_update_keys(keys, &input);
    } else {
        rar20_update_keys(keys, block);
    }
}
pub fn rar13_decrypt(password: &str) -> impl FnMut(&mut [u8]) {
    let password = password.as_bytes();
    let password = &password[..password.len().min(127)];
    let mut key = [0u8; 3];
    for &byte in password {
        key[0] = key[0].wrapping_add(byte);
        key[1] ^= byte;
        key[2] = key[2].wrapping_add(byte).rotate_left(1);
    }
    move |data| {
        for byte in data {
            key[1] = key[1].wrapping_add(key[2]);
            key[0] = key[0].wrapping_add(key[1]);
            *byte = byte.wrapping_sub(key[0]);
        }
    }
}

pub fn rar15_decrypt(password: &str) -> impl FnMut(&mut [u8]) {
    let p = password.as_bytes();
    let p = &p[..p.len().min(127)];
    let pass_crc = crate::crc32::crc32_update(0xffff_ffff, p);
    let mut keys = [pass_crc as u16, (pass_crc >> 16) as u16, 0, 0];
    for &b in p {
        let tab = CRC_TABLES[0][b as usize];
        keys[2] ^= b as u16 ^ tab as u16;
        keys[3] = keys[3].wrapping_add((b as u16).wrapping_add((tab >> 16) as u16));
    }
    move |data| {
        for byte in data {
            keys[0] = keys[0].wrapping_add(0x1234);
            let tab = CRC_TABLES[0][((keys[0] & 0x01fe) >> 1) as usize];
            keys[1] ^= tab as u16;
            keys[2] = keys[2].wrapping_sub((tab >> 16) as u16);
            keys[0] ^= keys[2];
            keys[3] = keys[3].rotate_right(1) ^ keys[1];
            keys[3] = keys[3].rotate_right(1);
            keys[0] ^= keys[3];
            *byte ^= (keys[0] >> 8) as u8;
        }
    }
}
pub fn rar20_decrypt(password: &str) -> impl FnMut(&mut [u8]) {
    let p = password.as_bytes();
    let p = &p[..p.len().min(127)];
    let mut keys = [0xd3a3_b879, 0x3f6d_12f7, 0x7515_a235, 0xa4e7_f123];
    let mut subst = RAR20_INIT_SUBST;
    for j in 0..256usize {
        for i in (0..p.len()).step_by(2) {
            let n1 = CRC_TABLES[0][p[i].wrapping_sub(j as u8) as usize] as u8;
            let n2 = CRC_TABLES[0]
                [p.get(i + 1).copied().unwrap_or(0).wrapping_add(j as u8) as usize]
                as u8;
            let mut n = n1;
            let mut k = 1usize;
            while n != n2 {
                let idx = n as usize;
                subst.swap(idx, (idx + i + k) & 0xff);
                n = n.wrapping_add(1);
                k += 1;
            }
        }
    }
    let mut key_data = vec![0u8; p.len().saturating_add(15) & !15];
    key_data[..p.len()].copy_from_slice(p);
    for chunk in key_data.chunks_exact_mut(16) {
        rar20_crypt_block(chunk.try_into().unwrap(), &mut keys, &subst, false);
    }
    move |data| {
        for chunk in data.chunks_exact_mut(16) {
            rar20_crypt_block(chunk.try_into().unwrap(), &mut keys, &subst, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aes::Aes128;

    #[test]
    fn rar3_key_derivation_known_vector() {
        // Vector de referencia (crate `rars-crypto`, password="password",
        // salt=[1,2,3,4,5,6,7,8]), verificado contra UnRAR/7-Zip.
        let salt = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let (key, iv) = rar3_derive_key_iv("password", &salt);

        let mut data = [
            0x5e, 0x59, 0xce, 0xa1, 0x16, 0xca, 0xa2, 0x1d, 0x4d, 0xc5, 0x05, 0xeb, 0xa9, 0x3f,
            0x7b, 0xcd, 0x0d, 0x04, 0xff, 0xea, 0x60, 0x67, 0x3d, 0xaf, 0x6a, 0x8f, 0x02, 0xb2,
            0x03, 0xc8, 0x7d, 0xde,
        ];
        let plain = *b"0123456789abcdefRAR AES CBC data";

        Aes128::new(&key).decrypt_cbc(&iv, &mut data);
        assert_eq!(&data[..], &plain[..]);
    }

    #[test]
    fn rar3_key_derivation_long_password_slow_path() {
        let password = "this-password-is-deliberately-long-enough-to-exceed-64-bytes-utf16";
        let salt = *b"longsalt";
        let (key, iv) = rar3_derive_key_iv(password, &salt);

        let mut data = [
            0xb9, 0xa7, 0xac, 0x4b, 0x81, 0x0a, 0x5c, 0xf1, 0x6e, 0xd4, 0x5a, 0x4c, 0xbc, 0x1e,
            0x2e, 0xef, 0x53, 0x7b, 0x89, 0x63, 0x7a, 0xc5, 0x7a, 0x1e, 0xfc, 0x43, 0x3c, 0x18,
            0xea, 0xfd, 0x54, 0xed,
        ];
        let plain = *b"0123456789abcdefRAR AES CBC data";

        Aes128::new(&key).decrypt_cbc(&iv, &mut data);
        assert_eq!(&data[..], &plain[..]);
    }
}
