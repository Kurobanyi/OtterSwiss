//! Arquitectura multilingüe de OtterSwiss (10 idiomas con verificación estricta de compilación).

pub mod analyzer;
pub mod archiver;
pub mod cleaner;
pub mod core_text;
pub mod dashboard;
pub mod debloater;
pub mod dns;
pub mod drivers;
pub mod hardware;
pub mod mini_archive;
pub mod monitor;
pub mod msg;
pub mod multimedia;
pub mod sensors;
pub mod settings;
pub mod shell;
pub mod startup;
pub mod strings;
pub mod tools;
pub mod uninstaller;

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

pub use msg::Msg;
pub use strings::{Strings, plural};

use crate::ui::prefs;

const PREF_FILE: &str = "lang.json";
static ACTIVE_LANG: AtomicU8 = AtomicU8::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Es,
    En,
    Pt,
    Fr,
    De,
    It,
    Ja,
    Zh,
    Lt,
    Hi,
}

impl Lang {
    /// Todos los idiomas disponibles en la interfaz, en orden de presentación.
    pub const ALL: [Self; 10] = [
        Self::Es,
        Self::En,
        Self::Pt,
        Self::Fr,
        Self::De,
        Self::It,
        Self::Ja,
        Self::Zh,
        Self::Lt,
        Self::Hi,
    ];

    pub fn is_en(self) -> bool {
        !matches!(self, Self::Es)
    }

    pub fn toggle(self) -> Self {
        let idx = Self::ALL.iter().position(|&l| l == self).unwrap_or(0);
        let next = Self::ALL[(idx + 1) % Self::ALL.len()];
        next.set_active();
        next
    }

    /// Etiqueta corta del botón de idioma.
    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "ES",
            Self::En => "EN",
            Self::Pt => "PT",
            Self::Fr => "FR",
            Self::De => "DE",
            Self::It => "IT",
            Self::Ja => "JA",
            Self::Zh => "ZH",
            Self::Lt => "LT",
            Self::Hi => "HI",
        }
    }

    /// Nombre nativo del idioma para el selector en Configuración.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
            Self::Pt => "Português",
            Self::Fr => "Français",
            Self::De => "Deutsch",
            Self::It => "Italiano",
            Self::Ja => "日本語",
            Self::Zh => "中文",
            Self::Lt => "Lietuvių",
            Self::Hi => "हिन्दी",
        }
    }

    /// Código BCP 47 para `<html lang>` (IN-07): Narrador y NVDA eligen la voz con él.
    pub fn html_code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
            Self::Pt => "pt",
            Self::Fr => "fr",
            Self::De => "de",
            Self::It => "it",
            Self::Ja => "ja",
            Self::Zh => "zh",
            Self::Lt => "lt",
            Self::Hi => "hi",
        }
    }

    /// Resuelve un código BCP 47 / JSON (`"es"`, `"en"`, …) a su variante [`Lang`].
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|l| l.html_code().eq_ignore_ascii_case(code))
    }

    /// Registra el idioma activo para las vistas que aún consultan `strings(en)`.
    pub fn set_active(self) {
        ACTIVE_LANG.store(self as u8, Ordering::Relaxed);
    }

    fn active() -> Self {
        Self::ALL
            .get(ACTIVE_LANG.load(Ordering::Relaxed) as usize)
            .copied()
            .unwrap_or_default()
    }

    /// IN-01: sin preferencia guardada se usa el idioma de Windows (español si es español, si no inglés).
    pub fn from_system() -> Self {
        if crate::core::platform::user_settings::user_ui_language_is_spanish() {
            Self::Es
        } else {
            Self::En
        }
    }

    /// Catálogo de textos del idioma (IN-02).
    pub fn t(self) -> &'static Strings {
        match self {
            Self::Es => &strings::ES,
            Self::En => &strings::EN,
            Self::Pt => &strings::PT,
            Self::Fr => &strings::FR,
            Self::De => &strings::DE,
            Self::It => &strings::IT,
            Self::Ja => &strings::JA,
            Self::Zh => &strings::ZH,
            Self::Lt => &strings::LT,
            Self::Hi => &strings::HI,
        }
    }

    pub fn load_persisted() -> Self {
        let lang = prefs::load(PREF_FILE).unwrap_or_else(Self::from_system);
        lang.set_active();
        lang
    }

    pub fn save_persisted(self) {
        self.set_active();
        prefs::save(PREF_FILE, &self);
    }
}

/// Catálogo para las vistas que ya tienen `en: bool` a mano.
pub fn strings(en: bool) -> &'static Strings {
    if !en {
        &strings::ES
    } else {
        match Lang::active() {
            Lang::Es => &strings::EN,
            other => other.t(),
        }
    }
}

/// Elige entre los dos textos de un dato bilingüe de core (la política de privacidad de un proveedor de DNS, la
/// descripción de una app de la tienda): core guarda el par y la interfaz escoge según el idioma.
pub fn pick<'a>(en: bool, es_text: &'a str, en_text: &'a str) -> &'a str {
    if en { en_text } else { es_text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diez_idiomas_completos_y_ciclo_cerrado() {
        assert_eq!(Lang::ALL.len(), 10);
        let mut cur = Lang::Es;
        for _ in 0..10 {
            assert!(!cur.code().is_empty());
            assert!(!cur.html_code().is_empty());
            assert!(!cur.native_name().is_empty());
            cur = cur.toggle();
        }
        assert_eq!(cur, Lang::Es);
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.html_code()), Some(lang));
            assert!(
                crate::core::prefs_backup::VALID_LANG_CODES.contains(&lang.html_code()),
                "falta {} en VALID_LANG_CODES",
                lang.html_code()
            );
        }
        assert_eq!(
            crate::core::prefs_backup::VALID_LANG_CODES.len(),
            Lang::ALL.len()
        );
        assert_eq!(Lang::from_code("xx"), None);
    }
}
