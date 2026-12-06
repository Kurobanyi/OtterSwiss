//! Cálculo por flujo (streaming) y comparación de hashes SHA-256 y SHA-512.

use std::fmt::Write as _;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256, Sha512};

use crate::core::error::{CoreError, CoreResult};

const BUF_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHashResult {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
    pub sha512: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashCompareOutcome {
    Empty,
    MatchesSha256,
    MatchesSha512,
    Mismatch,
}

pub fn compute_file_hashes(path: &Path) -> CoreResult<FileHashResult> {
    let meta = std::fs::metadata(path).map_err(CoreError::sys(
        "No se pudo inspeccionar el archivo para hash: ",
    ))?;
    if !meta.is_file() {
        return Err(CoreError::Validation(
            "La ruta seleccionada no es un archivo regular.".to_string(),
        ));
    }
    let mut file =
        File::open(path).map_err(CoreError::sys("No se pudo abrir el archivo para hash: "))?;
    let mut hasher_256 = Sha256::new();
    let mut hasher_512 = Sha512::new();
    let mut buf = vec![0u8; BUF_SIZE];

    loop {
        let n = file.read(&mut buf).map_err(CoreError::sys(
            "No se pudo leer el archivo durante el cálculo de hash: ",
        ))?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        hasher_256.update(chunk);
        hasher_512.update(chunk);
    }

    Ok(FileHashResult {
        path: path.to_path_buf(),
        size_bytes: meta.len(),
        sha256: to_lower_hex(&hasher_256.finalize()),
        sha512: to_lower_hex(&hasher_512.finalize()),
    })
}

#[must_use]
pub fn compare_hash(computed: &FileHashResult, expected_hex: &str) -> HashCompareOutcome {
    let normalized = expected_hex.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return HashCompareOutcome::Empty;
    }
    if normalized == computed.sha256 {
        return HashCompareOutcome::MatchesSha256;
    }
    if normalized == computed.sha512 {
        return HashCompareOutcome::MatchesSha512;
    }
    HashCompareOutcome::Mismatch
}

fn to_lower_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_known_sha256_and_sha512() {
        let dir = std::env::temp_dir();
        let file = dir.join(format!("otterswiss_hash_test_{}.bin", std::process::id()));
        std::fs::write(&file, b"abc").expect("escribir archivo temporal");
        let res = compute_file_hashes(&file).expect("hash válido");
        let _ = std::fs::remove_file(&file);

        assert_eq!(res.size_bytes, 3);
        assert_eq!(
            res.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            res.sha512,
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        assert_eq!(
            compare_hash(
                &res,
                "  BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD "
            ),
            HashCompareOutcome::MatchesSha256
        );
        assert_eq!(compare_hash(&res, "deadbeef"), HashCompareOutcome::Mismatch);
        assert_eq!(compare_hash(&res, "   "), HashCompareOutcome::Empty);
    }
}
