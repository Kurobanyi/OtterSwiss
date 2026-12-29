//! IN-02: textos de la vista mini_archive. Un campo por texto; el compilador exige los dos idiomas.

pub struct MiniArchiveStrings {
    pub completed: &'static str,
    pub failed: &'static str,
    pub extracting: &'static str,
    pub compressing_zip: &'static str,
    pub destination: &'static str,
    pub preparing_files: &'static str,
    pub password_required: &'static str,
    pub password_hint: &'static str,
    pub password_placeholder: &'static str,
    pub password_wrong: &'static str,
    pub password_submit: &'static str,
}

pub static ES: MiniArchiveStrings = MiniArchiveStrings {
    completed: "Completado",
    failed: "No se pudo completar",
    extracting: "Descomprimiendo archivo…",
    compressing_zip: "Comprimiendo a ZIP…",
    destination: "Destino",
    preparing_files: "Preparando archivos…",
    password_required: "Contraseña requerida",
    password_hint: "Este archivo está cifrado. Introduce la contraseña para continuar (no se guarda).",
    password_placeholder: "Contraseña…",
    password_wrong: "Contraseña incorrecta. Inténtalo de nuevo.",
    password_submit: "Descomprimir",
};

pub static EN: MiniArchiveStrings = MiniArchiveStrings {
    completed: "Completed",
    failed: "Could not complete",
    extracting: "Extracting archive…",
    compressing_zip: "Compressing to ZIP…",
    destination: "Destination",
    preparing_files: "Preparing files…",
    password_required: "Password required",
    password_hint: "This archive is encrypted. Enter the password to continue (never saved).",
    password_placeholder: "Password…",
    password_wrong: "Incorrect password. Please try again.",
    password_submit: "Extract",
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Ningún texto vacío en ningún idioma.
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN] {
            for f in [
                s.completed,
                s.failed,
                s.extracting,
                s.compressing_zip,
                s.destination,
                s.preparing_files,
                s.password_required,
                s.password_hint,
                s.password_placeholder,
                s.password_wrong,
                s.password_submit,
            ] {
                assert!(!f.trim().is_empty());
            }
        }
    }
}
