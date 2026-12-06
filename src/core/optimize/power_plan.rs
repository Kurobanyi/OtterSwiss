use serde::{Deserialize, Serialize};
use std::ptr;
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::System::Power::{
    PowerDeleteScheme, PowerDuplicateScheme, PowerGetActiveScheme, PowerReadFriendlyName,
    PowerSetActiveScheme,
};
use windows::core::GUID;

use crate::core::error::{CoreError, CoreResult};
use crate::core::optimize::backup::PowerSnapshot;
use crate::core::platform::elevation;
use crate::core::platform::guid::{format_guid, parse_guid_strict};
use crate::core::platform::json_file::{read_backup, write_backup};
use crate::core::platform::memory::LocalMem;
use crate::core::security::data_dir::ensure_admin_only_data_dir;

const QUICK_POWER_BACKUP_FILE: &str = "quick_power_backup.json";
const MAX_QUICK_POWER_BACKUP_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerPlanChoice {
    Balanced,
    HighPerformance,
    UltimatePerformance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QuickPowerBackup {
    snapshot: PowerSnapshot,
    choice: PowerPlanChoice,
}

/// Plan rápido activo actualmente según el GUID de Windows o el respaldo guardado.
#[must_use]
pub fn current_power_plan() -> Option<PowerPlanChoice> {
    let guid = get_active_scheme_guid().ok()?;
    let active = format_guid(&guid);
    if active.eq_ignore_ascii_case(GUID_BALANCED) {
        return Some(PowerPlanChoice::Balanced);
    }
    if active.eq_ignore_ascii_case(GUID_HIGH_PERFORMANCE) {
        return Some(PowerPlanChoice::HighPerformance);
    }
    if active.eq_ignore_ascii_case(GUID_ULTIMATE_PERFORMANCE) {
        return Some(PowerPlanChoice::UltimatePerformance);
    }
    if let Ok(Some(saved)) = load_quick_backup()
        && active.eq_ignore_ascii_case(&saved.snapshot.active_after_apply_guid)
    {
        return Some(saved.choice);
    }
    None
}

#[must_use]
pub fn has_quick_power_backup() -> bool {
    load_quick_backup().ok().flatten().is_some()
}

/// Activa un plan de energía estándar (o duplica Máximo Rendimiento si está oculto), guardando respaldo previo.
pub fn apply_quick_power_plan(choice: PowerPlanChoice) -> CoreResult<()> {
    elevation::require_elevated("Cambiar el plan de energía de Windows")?;
    let target_guid = match choice {
        PowerPlanChoice::Balanced => GUID_BALANCED,
        PowerPlanChoice::HighPerformance => GUID_HIGH_PERFORMANCE,
        PowerPlanChoice::UltimatePerformance => GUID_ULTIMATE_PERFORMANCE,
    };

    let existing_backup = load_quick_backup()?;
    let known_created: Vec<String> = existing_backup
        .as_ref()
        .and_then(|b| b.snapshot.created_scheme_guid.clone())
        .into_iter()
        .collect();

    let report =
        capture_and_prepare_power_scheme(target_guid, Some(GUID_HIGH_PERFORMANCE), &known_created)?;

    let previous_guid = existing_backup
        .as_ref()
        .map(|b| b.snapshot.previous_scheme_guid.clone())
        .unwrap_or_else(|| report.snapshot.previous_scheme_guid.clone());

    let snapshot = PowerSnapshot {
        previous_scheme_guid: previous_guid,
        created_scheme_guid: report.snapshot.created_scheme_guid.clone(),
        active_after_apply_guid: report.snapshot.active_after_apply_guid,
    };

    let backup = QuickPowerBackup {
        snapshot: snapshot.clone(),
        choice,
    };
    let path = ensure_admin_only_data_dir()?.join(QUICK_POWER_BACKUP_FILE);
    write_backup(&path, &backup)?;

    if let Err(err) = activate_prepared_power_scheme(&snapshot) {
        if let Some(created) = snapshot.created_scheme_guid.as_deref() {
            discard_unused_scheme(created);
        }
        return Err(err);
    }
    Ok(())
}

/// Revierte el plan de energía rápido al plan original guardado antes de cambiarlo.
pub fn restore_quick_power_plan() -> CoreResult<()> {
    elevation::require_elevated("Restaurar el plan de energía previo")?;
    let Some(saved) = load_quick_backup()? else {
        return Ok(());
    };
    let _ = restore_power_snapshot(&saved.snapshot, true)?;
    let path = ensure_admin_only_data_dir()?.join(QUICK_POWER_BACKUP_FILE);
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn load_quick_backup() -> CoreResult<Option<QuickPowerBackup>> {
    let path = ensure_admin_only_data_dir()?.join(QUICK_POWER_BACKUP_FILE);
    read_backup(
        &path,
        MAX_QUICK_POWER_BACKUP_BYTES,
        "no se puede restaurar el plan de energía previo con él",
    )
}

/// GUIDs integrados estándar de Windows.
pub const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const GUID_HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const GUID_ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

const BUILTIN_SCHEMES: &[&str] = &[
    GUID_BALANCED,
    GUID_HIGH_PERFORMANCE,
    GUID_ULTIMATE_PERFORMANCE,
    "a1841308-3541-4fab-bc81-f71556f20b4a", // Ahorro de energía
];

const BALANCED_GUID_STRUCT: GUID = GUID {
    data1: 0x381b4222,
    data2: 0xf694,
    data3: 0x41f0,
    data4: [0x96, 0x85, 0xff, 0x5b, 0xb2, 0x60, 0xdf, 0x2e],
};

#[derive(Debug, Clone)]
pub struct PowerApplyReport {
    /// `true` si ya había un plan creado por OtterSwiss activo: no se cambió nada.
    pub already_managed: bool,
    pub snapshot: PowerSnapshot,
    pub used_fallback_scheme: bool,
    pub active_scheme_guid: String,
}

pub fn get_active_scheme_guid() -> CoreResult<GUID> {
    let mut guid_ptr: *mut GUID = ptr::null_mut();
    // SAFETY: el GUID devuelto pasa a LocalMem.
    let err: WIN32_ERROR = unsafe { PowerGetActiveScheme(None, &mut guid_ptr) };
    if err.0 != 0 || guid_ptr.is_null() {
        return Err(CoreError::power_msg(format!(
            "PowerGetActiveScheme falló (código {})",
            err.0
        )));
    }
    let _guard = LocalMem::new(guid_ptr as _);
    // SAFETY: la API devolvió un GUID válido (comprobado arriba que no es nulo).
    Ok(unsafe { *guid_ptr })
}

fn scheme_exists(guid: &GUID) -> bool {
    let mut buf_size = 0u32;
    // SAFETY: el GUID es válido y el búfer tiene la longitud que se informa.
    let err = unsafe { PowerReadFriendlyName(None, Some(guid), None, None, None, &mut buf_size) };
    err.0 == 0 && buf_size > 0
}

/// Prepara el snapshot de energía antes de activar el esquema destino.
/// Si el esquema activo ya fue creado por OtterSwiss (`known_created_guids`), evita duplicar de nuevo.
pub fn capture_and_prepare_power_scheme(
    target_template_guid: &str,
    fallback_template_guid: Option<&str>,
    known_created_guids: &[String],
) -> CoreResult<PowerApplyReport> {
    let current = get_active_scheme_guid()?;
    let current_str = format_guid(&current);

    let (base_guid, used_fallback) = {
        let primary = parse_guid_strict(target_template_guid)?;
        if scheme_exists(&primary) {
            (primary, false)
        } else if let Some(fb) = fallback_template_guid {
            let fb_guid = parse_guid_strict(fb)?;
            if scheme_exists(&fb_guid) {
                (fb_guid, true)
            } else {
                return Err(CoreError::power_msg(
                    "Ni el plan de energía objetivo ni el alternativo están disponibles",
                ));
            }
        } else {
            return Err(CoreError::power_msg(format!(
                "Plan de energía '{}' no disponible",
                target_template_guid
            )));
        }
    };

    if known_created_guids
        .iter()
        .any(|g| g.eq_ignore_ascii_case(&current_str))
    {
        return Ok(PowerApplyReport {
            already_managed: true,
            snapshot: PowerSnapshot {
                previous_scheme_guid: current_str.clone(),
                created_scheme_guid: None,
                active_after_apply_guid: current_str.clone(),
            },
            used_fallback_scheme: used_fallback,
            active_scheme_guid: current_str,
        });
    }

    let mut dup_ptr: *mut GUID = ptr::null_mut();
    // SAFETY: el GUID de origen es de un plan existente; el GUID nuevo pasa a LocalMem.
    let dup_err = unsafe { PowerDuplicateScheme(None, &base_guid, &mut dup_ptr) };
    if dup_err.0 != 0 || dup_ptr.is_null() {
        return Err(CoreError::power_msg(format!(
            "PowerDuplicateScheme falló (código {})",
            dup_err.0
        )));
    }
    let _dup_guard = LocalMem::new(dup_ptr as _);
    // SAFETY: la API devolvió un GUID válido (comprobado arriba que no es nulo).
    let new_guid = unsafe { *dup_ptr };
    let new_guid_str = format_guid(&new_guid);

    Ok(PowerApplyReport {
        already_managed: false,
        snapshot: PowerSnapshot {
            previous_scheme_guid: current_str,
            created_scheme_guid: Some(new_guid_str.clone()),
            active_after_apply_guid: new_guid_str.clone(),
        },
        used_fallback_scheme: used_fallback,
        active_scheme_guid: new_guid_str,
    })
}

/// Activa el esquema preparado tras persistir el snapshot en `backup.json`.
/// Si `PowerSetActiveScheme` falla, limpia inmediatamente el esquema duplicado para no dejar huérfanos.
pub fn activate_prepared_power_scheme(snap: &PowerSnapshot) -> CoreResult<String> {
    let target = parse_guid_strict(&snap.active_after_apply_guid)?;
    // SAFETY: el GUID es de un plan existente (validado antes).
    let set_err = unsafe { PowerSetActiveScheme(None, Some(&target)) };
    if set_err.0 != 0 {
        if let Some(ref created) = snap.created_scheme_guid
            && let Ok(cg) = parse_guid_strict(created)
        {
            // SAFETY: el GUID es de un plan que creó OtterSwiss y no está activo.
            unsafe {
                let _ = PowerDeleteScheme(None, &cg);
            }
        }
        return Err(CoreError::power_msg(format!(
            "PowerSetActiveScheme falló (código {})",
            set_err.0
        )));
    }

    let verified = get_active_scheme_guid()?;
    let verified_str = format_guid(&verified);
    if !verified_str.eq_ignore_ascii_case(&snap.active_after_apply_guid) {
        return Err(CoreError::power_msg(format!(
            "El esquema activo tras aplicar ({}) no coincide con el esperado ({})",
            verified_str, snap.active_after_apply_guid
        )));
    }

    Ok(verified_str)
}

/// Revierte el plan de energía. Si el esquema anterior ya no existe, cae a Equilibrado
/// y procede igual con la eliminación del esquema creado por OtterSwiss.
///
/// Si el usuario eligió otro plan después de optimizar y `force` es `false`, no se le cambia el plan
/// (se devuelve `Ok(false)`); el esquema creado por OtterSwiss se borra igual si ya no está activo.
pub fn restore_power_snapshot(snap: &PowerSnapshot, force: bool) -> CoreResult<bool> {
    let prev_guid = parse_guid_strict(&snap.previous_scheme_guid)?;
    let active_now = get_active_scheme_guid().map(|g| format_guid(&g)).ok();
    let user_changed = active_now
        .as_deref()
        .is_some_and(|a| !a.eq_ignore_ascii_case(&snap.active_after_apply_guid));

    if user_changed && !force {
        let created_is_active = match (&snap.created_scheme_guid, &active_now) {
            (Some(c), Some(a)) => c.eq_ignore_ascii_case(a),
            _ => false,
        };
        if !created_is_active {
            delete_created_scheme(snap)?;
        }
        return Ok(false);
    }

    let restore_target = if scheme_exists(&prev_guid) {
        prev_guid
    } else {
        BALANCED_GUID_STRUCT
    };

    // SAFETY: el GUID es de un plan existente (validado antes).
    let set_err = unsafe { PowerSetActiveScheme(None, Some(&restore_target)) };
    if set_err.0 != 0 {
        return Err(CoreError::power_msg(format!(
            "No se pudo restaurar el plan de energía previo/Equilibrado (código {})",
            set_err.0
        )));
    }

    delete_created_scheme(snap)?;
    Ok(true)
}

/// Borra un esquema que OtterSwiss duplicó pero no llegó a usar (nunca un esquema integrado).
pub fn discard_unused_scheme(guid_str: &str) {
    if BUILTIN_SCHEMES
        .iter()
        .any(|b| b.eq_ignore_ascii_case(guid_str))
    {
        return;
    }
    if let Ok(g) = parse_guid_strict(guid_str) {
        // SAFETY: el GUID es de un plan que creó OtterSwiss y no está activo.
        unsafe {
            let _ = PowerDeleteScheme(None, &g);
        }
    }
}

fn delete_created_scheme(snap: &PowerSnapshot) -> CoreResult<()> {
    if let Some(ref created_str) = snap.created_scheme_guid {
        if BUILTIN_SCHEMES
            .iter()
            .any(|b| b.eq_ignore_ascii_case(created_str))
        {
            return Err(CoreError::Validation(format!(
                "Intento bloqueado de borrar esquema integrado de Windows: '{}'",
                created_str
            )));
        }

        let created_guid = parse_guid_strict(created_str)?;
        if scheme_exists(&created_guid) {
            // SAFETY: el GUID es de un plan que creó OtterSwiss y no está activo.
            let del_err = unsafe { PowerDeleteScheme(None, &created_guid) };
            if del_err.0 != 0 {
                return Err(CoreError::power_msg(format!(
                    "No se pudo eliminar el esquema temporal '{}' (código {})",
                    created_str, del_err.0
                )));
            }
        }
    }

    Ok(())
}
