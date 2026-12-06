//! Detección de identidad de paquete MSIX (Microsoft Store).

use std::sync::OnceLock;

use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, WIN32_ERROR};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

static IS_PACKAGED: OnceLock<bool> = OnceLock::new();

/// Indica si el proceso actual se ejecuta con identidad de paquete MSIX (Microsoft Store).
///
/// El resultado se consulta una sola vez mediante `GetCurrentPackageFullName` y se almacena
/// en caché en un `OnceLock`.
#[must_use]
pub fn is_packaged() -> bool {
    *IS_PACKAGED.get_or_init(detect_packaged)
}

/// `true` cuando el binario fue compilado con `--features ms-store` o corre dentro de un contenedor MSIX.
#[must_use]
pub fn is_store_build() -> bool {
    cfg!(feature = "ms-store") || is_packaged()
}

fn detect_packaged() -> bool {
    let mut len: u32 = 0;
    // SAFETY: `len` apunta a un `u32` válido en la pila y pasar `None` como búfer
    // consulta únicamente si el proceso tiene identidad de paquete sin escribir memoria.
    let err = unsafe { GetCurrentPackageFullName(&raw mut len, None) };
    is_packaged_from_win32_error(err)
}

const fn is_packaged_from_win32_error(err: WIN32_ERROR) -> bool {
    err.0 == ERROR_INSUFFICIENT_BUFFER.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_SUCCESS};

    #[test]
    fn insufficient_buffer_means_packaged() {
        assert!(is_packaged_from_win32_error(ERROR_INSUFFICIENT_BUFFER));
    }

    #[test]
    fn no_package_error_means_unpackaged() {
        assert!(!is_packaged_from_win32_error(APPMODEL_ERROR_NO_PACKAGE));
    }

    #[test]
    fn success_without_buffer_does_not_claim_packaged() {
        assert!(!is_packaged_from_win32_error(ERROR_SUCCESS));
    }

    #[test]
    fn is_packaged_is_consistent_across_calls() {
        let first = is_packaged();
        let second = is_packaged();
        assert_eq!(first, second);
    }

    #[test]
    fn store_build_reflects_feature_flag() {
        if cfg!(feature = "ms-store") {
            assert!(is_store_build());
        } else {
            assert_eq!(is_store_build(), is_packaged());
        }
    }
}
