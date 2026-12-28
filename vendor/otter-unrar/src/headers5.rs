// UnRAR source code may be used in any software to handle RAR archives
// without limitations free of charge, but cannot be used to develop RAR
// (WinRAR) compatible archiver and to re-create RAR compression algorithm,
// which is proprietary.
//
// Constantes y utilidades de cabecera RAR 5.0/7.0 (`headers5.hpp` y `arcread.cpp`).

pub const RAR5_SIGNATURE: [u8; 8] = [0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x01, 0x00];
pub const RAR4_SIGNATURE: [u8; 7] = [0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x00];

// Tipos de bloque RAR 5.0
pub const HEAD5_MAIN: u64 = 1;
pub const HEAD5_FILE: u64 = 2;
pub const HEAD5_SERVICE: u64 = 3;
pub const HEAD5_CRYPT: u64 = 4;
pub const HEAD5_ENDARC: u64 = 5;

// Flags comunes de bloque
pub const HFL_EXTRA: u64 = 0x0001;
pub const HFL_DATA: u64 = 0x0002;
pub const HFL_SPLITBEFORE: u64 = 0x0008;
pub const HFL_SPLITAFTER: u64 = 0x0010;

// Flags de archivo (FHFL_*)
pub const FHFL_DIRECTORY: u64 = 0x0001;
pub const FHFL_UTIME: u64 = 0x0002;
pub const FHFL_CRC32: u64 = 0x0004;
pub const FHFL_UNPUNKNOWN: u64 = 0x0008;

// Extra records de archivo
pub const FHEXTRA_CRYPT: u64 = 0x01;
pub const FHEXTRA_HASH: u64 = 0x02;
pub const FHEXTRA_HASH_BLAKE2: u64 = 0x00;

#[derive(Debug)]
pub enum ParseError {
    NotRar5,
    BadHeaderCrc {
        offset: usize,
        expected: u32,
        actual: u32,
    },
    Truncated {
        offset: usize,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRar5 => write!(f, "El archivo no tiene firma RAR 5.0/7.0"),
            Self::BadHeaderCrc {
                offset,
                expected,
                actual,
            } => write!(
                f,
                "CRC32 de cabecera inválido en offset {offset:#x}: esperado {expected:#010x}, obtenido {actual:#010x}"
            ),
            Self::Truncated { offset } => write!(f, "Archivo truncado en offset {offset:#x}"),
        }
    }
}

impl std::error::Error for ParseError {}

pub(crate) fn decode_dict_size(comp_info: u64) -> (usize, bool, u8, u8, bool) {
    let algo = (comp_info & 0x3F) as u8;
    let is_solid = (comp_info & 0x40) != 0;
    let method = ((comp_info >> 7) & 0x07) as u8;
    let dict_bits = (comp_info >> 10) & 0x1F;
    let dict_fract = (comp_info >> 15) & 0x1F;
    let rar5_compat = (comp_info & 0x0010_0000) != 0;

    let base = 0x20000usize
        .checked_shl(dict_bits as u32)
        .unwrap_or(0x1000_0000);
    let dict_size = if algo >= 1 && !rar5_compat {
        base + (base / 32).saturating_mul(dict_fract as usize)
    } else {
        base
    };
    let extra_dist = algo >= 1 && !rar5_compat;
    (dict_size.max(0x20000), is_solid, method, algo, extra_dist)
}
