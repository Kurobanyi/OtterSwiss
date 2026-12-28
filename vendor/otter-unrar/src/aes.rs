// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Descifrado AES-128-CBC y AES-256-CBC con selección en tiempo de compilación
// para archivos cifrados RAR 5.0/7.0 (equivalente a `rijndael.cpp`).

#[cfg(any(test, not(feature = "accelerated")))]
mod portable;
#[cfg(not(feature = "accelerated"))]
pub use portable::{Aes128, Aes256};

#[cfg(feature = "accelerated")]
mod accelerated {
    use ::aes::cipher::{block_padding::NoPadding, BlockDecryptMut, InnerIvInit, KeyInit};

    macro_rules! cipher {
        ($name:ident, $size:literal) => {
            pub struct $name(::aes::$name);

            impl $name {
                pub fn new(key: &[u8; $size]) -> Self {
                    Self(::aes::$name::new(key.into()))
                }

                pub fn decrypt_cbc(&self, iv: &[u8; 16], data: &mut [u8]) {
                    // El formato RAR guarda el tamaño real por separado.
                    let cipher = cbc::Decryptor::inner_iv_init(self.0.clone(), iv.into());
                    cipher
                        .decrypt_padded_mut::<NoPadding>(data)
                        .expect("bloques AES completos");
                }
            }
        };
    }

    cipher!(Aes128, 16);
    cipher!(Aes256, 32);
}

#[cfg(feature = "accelerated")]
pub use accelerated::{Aes128, Aes256};

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "accelerated")]
    #[test]
    fn portable_matches_rustcrypto_across_cbc_chunks() {
        let iv = [0x92; 16];
        let input: Vec<u8> = (0..131104usize).map(|i| (i * 77 + i / 127) as u8).collect();
        macro_rules! compare {
            ($ty:ident, $key:expr) => {{
                let mut expected = input.clone();
                $ty::new(&$key).decrypt_cbc(&iv, &mut expected);
                let mut actual = input.clone();
                let cipher = portable::$ty::new(&$key);
                let mut prev = iv;
                for chunk in actual.chunks_mut(65536) {
                    let next = chunk[chunk.len() - 16..].try_into().unwrap();
                    cipher.decrypt_cbc(&prev, chunk);
                    prev = next;
                }
                assert!(actual == expected);
            }};
        }
        compare!(Aes128, [0x42; 16]);
        compare!(Aes256, [0x7c; 32]);
    }

    #[test]
    fn fips197_aes128_decrypt_vector() {
        // Vector oficial FIPS 197 Apéndice B (AES-128)
        let key: [u8; 16] = [
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ];
        let pt: [u8; 16] = [
            0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37,
            0x07, 0x34,
        ];
        let mut ct: [u8; 16] = [
            0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a,
            0x0b, 0x32,
        ];
        Aes128::new(&key).decrypt_cbc(&[0; 16], &mut ct);
        assert_eq!(ct, pt);
    }

    #[test]
    fn fips197_aes256_decrypt_vector() {
        // Vector oficial FIPS 197 Apéndice C.3 (AES-256)
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let mut ct: [u8; 16] = [
            0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf, 0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49,
            0x60, 0x89,
        ];
        let pt: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        Aes256::new(&key).decrypt_cbc(&[0; 16], &mut ct);
        assert_eq!(ct, pt);
    }
}
