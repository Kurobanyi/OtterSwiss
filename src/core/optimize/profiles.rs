//! Perfiles exportables de tweaks opt-in (JSON versionado validado contra la whitelist) y
//! despacho para CLI sin ventana (`--list-profiles`, `--apply <perfil>`).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::error::{CoreError, CoreResult};
use crate::core::optimize::engine::{OptimizationEngine, OptimizationProfile};
use crate::core::optimize::metrics;
use crate::core::optimize::tweaks_catalog::{
    find_command_tweak, find_registry_tweak, find_service_tweak, find_task_tweak,
};

pub const PROFILE_SCHEMA_VERSION: u32 = 1;
const MAX_PROFILE_BYTES: u64 = 256 * 1024;

pub static BUILTIN_OPTIN_PRESETS: &[BuiltinOptInPreset] = &[
    BuiltinOptInPreset {
        id: "gaming",
        name: "Gaming",
        description: "Minimiza interrupciones en segundo plano y retardo de menú sin tocar seguridad crítica.",
        tweaks: &[
            "kbd_sticky_keys",
            "kbd_filter_keys",
            "kbd_toggle_keys",
            "kbd_menu_show_delay",
            "power_throttling_off",
            "wu_no_auto_reboot",
            "svc_retail_demo",
        ],
    },
    BuiltinOptInPreset {
        id: "privacy",
        name: "Privacidad",
        description: "Desactiva ID de publicidad, experiencias personalizadas, Bing en Inicio, sugerencias y tareas CEIP.",
        tweaks: &[
            "privacy_recall_off",
            "privacy_advertising_id",
            "privacy_tailored_experiences",
            "privacy_activity_feed",
            "privacy_publish_activities",
            "privacy_upload_activities",
            "privacy_bing_search",
            "privacy_search_suggestions",
            "privacy_cdm_start",
            "privacy_cdm_tips",
            "privacy_cdm_settings_1",
            "privacy_cdm_settings_2",
            "privacy_cdm_system_pane",
            "privacy_feedback_siuf",
            "delivery_opt_lan",
            "task_compat_appraiser",
            "task_program_data_updater",
            "task_ceip_consolidator",
            "task_usb_ceip",
        ],
    },
    BuiltinOptInPreset {
        id: "laptop",
        name: "Portátil",
        description: "Equilibrio seguro para portátil: extensiones visibles, sin Bing/comentarios, exclusión de drivers y DNS limpio.",
        tweaks: &[
            "explorer_show_extensions",
            "privacy_advertising_id",
            "privacy_feedback_siuf",
            "wu_exclude_drivers",
            "wu_no_auto_reboot",
            "dns_negative_cache_off",
            "delivery_opt_lan",
            "svc_maps_broker",
            "svc_retail_demo",
        ],
    },
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportedProfile {
    pub version: u32,
    pub name: String,
    pub description: String,
    pub tweaks: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct BuiltinOptInPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub tweaks: &'static [&'static str],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileApplySummary {
    pub applied: usize,
    pub skipped: usize,
    pub failed: Vec<(String, String)>,
    pub requires_relogon: bool,
}

/// Comprueba si un `id` existe en cualquiera de las cuatro tablas autorizadas del catálogo.
#[must_use]
pub fn is_known_tweak_id(id: &str) -> bool {
    find_registry_tweak(id).is_some()
        || find_service_tweak(id).is_some()
        || find_task_tweak(id).is_some()
        || find_command_tweak(id).is_some()
}

pub fn validate_exported_profile(profile: &ExportedProfile) -> CoreResult<()> {
    if profile.version != PROFILE_SCHEMA_VERSION {
        return Err(CoreError::Validation(format!(
            "Versión de perfil no soportada: {}",
            profile.version
        )));
    }
    if profile.name.trim().is_empty() {
        return Err(CoreError::Validation(
            "El nombre del perfil no puede estar vacío.".to_string(),
        ));
    }
    if profile.tweaks.is_empty() {
        return Err(CoreError::Validation(
            "El perfil no contiene ningún ajuste.".to_string(),
        ));
    }
    for id in &profile.tweaks {
        if !is_known_tweak_id(id) {
            return Err(CoreError::trust_msg(format!(
                "El perfil contiene un ajuste fuera de la lista autorizada: {id}"
            )));
        }
    }
    Ok(())
}

/// Construye un `ExportedProfile` a partir de un preset predefinido (`gaming`, `privacy`, `laptop`).
pub fn build_builtin_preset(id: &str) -> CoreResult<ExportedProfile> {
    let key = id.trim().to_ascii_lowercase();
    let preset = BUILTIN_OPTIN_PRESETS
        .iter()
        .find(|p| p.id == key)
        .ok_or_else(|| CoreError::Validation(format!("Preset desconocido: {id}")))?;
    let profile = ExportedProfile {
        version: PROFILE_SCHEMA_VERSION,
        name: preset.name.to_string(),
        description: preset.description.to_string(),
        tweaks: preset.tweaks.iter().map(|t| (*t).to_string()).collect(),
    };
    validate_exported_profile(&profile)?;
    Ok(profile)
}

/// Exporta los ajustes opt-in actualmente activos a un archivo JSON validado.
pub fn export_current_opt_in_to_file(path: &Path, name: &str) -> CoreResult<ExportedProfile> {
    let applied_ids: Vec<String> = OptimizationEngine::list_optional_tweaks_live()
        .into_iter()
        .filter(|t| t.is_active)
        .map(|t| t.id.to_string())
        .collect();
    if applied_ids.is_empty() {
        return Err(CoreError::Validation(
            "No hay ajustes opt-in activos para exportar.".to_string(),
        ));
    }
    let profile = ExportedProfile {
        version: PROFILE_SCHEMA_VERSION,
        name: name.trim().to_string(),
        description: "Perfil exportado desde OtterSwiss".to_string(),
        tweaks: applied_ids,
    };
    validate_exported_profile(&profile)?;
    let json = serde_json::to_string_pretty(&profile)
        .map_err(|e| CoreError::Validation(format!("No se pudo serializar el perfil JSON: {e}")))?;
    std::fs::write(path, json).map_err(CoreError::sys("No se pudo guardar el perfil JSON: "))?;
    Ok(profile)
}

pub fn load_profile_from_file(path: &Path) -> CoreResult<ExportedProfile> {
    let file = File::open(path).map_err(CoreError::sys("No se pudo leer el perfil JSON: "))?;
    let meta = file
        .metadata()
        .map_err(CoreError::sys("No se pudo inspeccionar el perfil JSON: "))?;
    if meta.len() > MAX_PROFILE_BYTES {
        return Err(CoreError::Validation(format!(
            "El archivo de perfil supera el máximo permitido ({MAX_PROFILE_BYTES} bytes)."
        )));
    }
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(CoreError::sys("No se pudo leer el perfil JSON: "))?;
    if buf.len() as u64 > MAX_PROFILE_BYTES {
        return Err(CoreError::Validation(format!(
            "El archivo de perfil supera el máximo permitido ({MAX_PROFILE_BYTES} bytes)."
        )));
    }
    let profile: ExportedProfile = serde_json::from_slice(&buf)
        .map_err(|e| CoreError::Validation(format!("Perfil JSON inválido: {e}")))?;
    validate_exported_profile(&profile)?;
    Ok(profile)
}

pub fn apply_exported_profile(profile: &ExportedProfile) -> CoreResult<ProfileApplySummary> {
    validate_exported_profile(profile)?;
    let engine = OptimizationEngine::open_default()?;
    let _ = metrics::record_before(true);
    let mut summary = ProfileApplySummary::default();
    for id in &profile.tweaks {
        match engine.toggle_optional_tweak(id, true) {
            Ok(relogon) => {
                summary.applied += 1;
                summary.requires_relogon |= relogon;
            }
            Err(e) => summary.failed.push((id.clone(), e.to_string())),
        }
    }
    let _ = metrics::record_after();
    Ok(summary)
}

/// Resuelve `--apply <perfil>` aceptando perfiles de hardware (`auto`, `low-end`/`safe`,
/// `mid-range`/`balanced`, `high-end`/`max-gaming`), presets opt-in (`gaming`, `privacy`, `laptop`)
/// o la ruta a un archivo `.json` exportado.
pub fn apply_cli_profile_arg(arg: &str) -> CoreResult<ProfileApplySummary> {
    let normalized = arg.trim().to_ascii_lowercase();
    let hw_profile = match normalized.as_str() {
        "auto" => Some(OptimizationProfile::AutoDetected),
        "low-end" | "lowend" | "safe" => Some(OptimizationProfile::LowEnd),
        "mid-range" | "midrange" | "balanced" => Some(OptimizationProfile::MidRange),
        "high-end" | "highend" | "max-gaming" | "maxgaming" => Some(OptimizationProfile::HighEnd),
        _ => None,
    };
    if let Some(profile) = hw_profile {
        let engine = OptimizationEngine::open_default()?;
        let _ = metrics::record_before(true);
        let report = engine.apply_profile(profile)?;
        let _ = metrics::record_after();
        return Ok(ProfileApplySummary {
            applied: report.applied_count,
            skipped: report.skipped_count,
            failed: report
                .failed_items
                .into_iter()
                .map(|m| ("profile".to_string(), m))
                .collect(),
            requires_relogon: report.requires_relogon,
        });
    }
    if BUILTIN_OPTIN_PRESETS.iter().any(|p| p.id == normalized) {
        let preset = build_builtin_preset(&normalized)?;
        return apply_exported_profile(&preset);
    }
    let path = Path::new(arg);
    if path.exists() {
        let loaded = load_profile_from_file(path)?;
        return apply_exported_profile(&loaded);
    }
    Err(CoreError::Validation(format!(
        "Perfil o ruta JSON no encontrados: {arg}"
    )))
}

#[must_use]
pub fn list_cli_profiles_text() -> String {
    let mut lines = vec![
        "Perfiles base de hardware:".to_string(),
        "  auto         - Perfil detectado automáticamente según hardware".to_string(),
        "  safe         - Gama baja / estabilidad térmica (alias: low-end)".to_string(),
        "  balanced     - Gama media / equilibrado (alias: mid-range)".to_string(),
        "  max-gaming   - Gama alta / máximo rendimiento (alias: high-end)".to_string(),
        String::new(),
        "Perfiles opt-in predefinidos:".to_string(),
    ];
    for p in BUILTIN_OPTIN_PRESETS {
        lines.push(format!(
            "  {:<12} - {} ({} ajustes)",
            p.id,
            p.description,
            p.tweaks.len()
        ));
    }
    lines.push(String::new());
    lines.push(
        "También puedes pasar una ruta a un archivo .json exportado: --apply ruta\\perfil.json"
            .to_string(),
    );
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_presets_only_contain_known_tweaks() {
        for p in BUILTIN_OPTIN_PRESETS {
            let built = build_builtin_preset(p.id).expect("preset válido");
            assert!(validate_exported_profile(&built).is_ok());
        }
    }

    #[test]
    fn validator_rejects_unlisted_tweak_id() {
        let bad = ExportedProfile {
            version: PROFILE_SCHEMA_VERSION,
            name: "Malicioso".to_string(),
            description: "Prueba".to_string(),
            tweaks: vec!["disable_defender".to_string()],
        };
        assert!(validate_exported_profile(&bad).is_err());
    }

    #[test]
    fn validator_rejects_unknown_version() {
        let bad = ExportedProfile {
            version: 99,
            name: "Futuro".to_string(),
            description: "Prueba".to_string(),
            tweaks: vec!["explorer_show_extensions".to_string()],
        };
        assert!(validate_exported_profile(&bad).is_err());
    }
}
