//! Detección de deriva (drift): detecta si Windows Update u otra herramienta revirtió
//! ajustes registrados en `backup.json` y permite reaplicarlos con un clic.

use windows::Win32::System::Services::SERVICE_QUERY_CONFIG;

use crate::core::error::CoreResult;
use crate::core::optimize::backup::{BackupManager, OptimizationBackup};
use crate::core::optimize::engine::OptimizationEngine;
use crate::core::optimize::extra_tweaks::query_task_enabled;
use crate::core::optimize::tweaks_catalog::{REGISTRY_TWEAKS, SERVICE_TWEAKS, TASK_TWEAKS};
use crate::core::platform::registry::{RegLocation, read_raw_value};
use crate::core::platform::services::{open_service, query_service_start_config};
use crate::core::security::data_dir::ensure_admin_only_data_dir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftItem {
    pub tweak_id: &'static str,
    pub label: &'static str,
    pub kind_badge: &'static str,
    pub detail: String,
}

/// Comprueba los ajustes respaldados en `backup.json` contra el estado vivo del sistema.
pub fn detect_drift_default() -> CoreResult<Vec<DriftItem>> {
    let dir = ensure_admin_only_data_dir()?;
    let mgr = BackupManager::new(&dir);
    let (Some(backup), _) = mgr.load_tolerant()? else {
        return Ok(Vec::new());
    };
    Ok(detect_drift_from_backup(&backup))
}

/// Versión pura sobre un `OptimizationBackup` ya cargado.
#[must_use]
pub fn detect_drift_from_backup(backup: &OptimizationBackup) -> Vec<DriftItem> {
    let mut items = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    for snap in &backup.registry {
        let Some(spec) = REGISTRY_TWEAKS.iter().find(|t| {
            t.hive == snap.hive
                && t.subkey.eq_ignore_ascii_case(&snap.subkey)
                && t.value_name.eq_ignore_ascii_case(&snap.value_name)
        }) else {
            continue;
        };
        let current_matches = read_raw_value(
            RegLocation::native(snap.hive),
            &snap.subkey,
            &snap.value_name,
        )
        .ok()
        .flatten()
        .is_some_and(|raw| raw.bytes.as_ref() == snap.applied_bytes.as_slice());

        if !current_matches && seen_ids.insert(spec.id) {
            items.push(DriftItem {
                tweak_id: spec.id,
                label: spec.label,
                kind_badge: spec.hive.as_str(),
                detail: format!("{}\\{}", snap.subkey, snap.value_name),
            });
        }
    }

    for snap in &backup.services {
        let Some(spec) = SERVICE_TWEAKS
            .iter()
            .find(|s| s.service_name.eq_ignore_ascii_case(&snap.service_name))
        else {
            continue;
        };
        let Ok(Some(svc)) = open_service(&snap.service_name, SERVICE_QUERY_CONFIG) else {
            continue;
        };
        if let Ok((current_start, _)) = query_service_start_config(&snap.service_name, &svc)
            && current_start != snap.applied_start_type
            && seen_ids.insert(spec.id)
        {
            items.push(DriftItem {
                tweak_id: spec.id,
                label: spec.label,
                kind_badge: "Servicio",
                detail: snap.service_name.clone(),
            });
        }
    }

    for snap in &backup.tasks {
        let Some(spec) = TASK_TWEAKS
            .iter()
            .find(|t| t.task_path.eq_ignore_ascii_case(&snap.task_path))
        else {
            continue;
        };
        if let Some(current_enabled) = query_task_enabled(&snap.task_path)
            && current_enabled != snap.applied_enabled
            && seen_ids.insert(spec.id)
        {
            items.push(DriftItem {
                tweak_id: spec.id,
                label: spec.label,
                kind_badge: "Tarea",
                detail: snap.task_path.clone(),
            });
        }
    }

    items
}

/// Reaplica un único ajuste con drift usando el motor oficial (respetando elevación y whitelist).
pub fn reapply_drift_item(engine: &OptimizationEngine, tweak_id: &str) -> CoreResult<bool> {
    engine.reapply_tweak_by_id(tweak_id)
}

/// Reaplica todos los ajustes con drift detectados y devuelve cuántos se reaplicaron.
pub fn reapply_all_drift(opt: &OptimizationEngine, items: &[DriftItem]) -> CoreResult<usize> {
    let mut count = 0usize;
    for item in items {
        if opt.reapply_tweak_by_id(item.tweak_id).is_ok() {
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respaldo_vacio_no_reporta_drift() {
        let empty = OptimizationBackup::new("Test");
        assert!(detect_drift_from_backup(&empty).is_empty());
    }
}
