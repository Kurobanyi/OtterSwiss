//! Enumeración y toggle seguro de servicios de Windows con inicio automático mediante el SCM nativo.

use std::collections::HashSet;
use std::path::Path;

use windows::Win32::System::Services::{
    SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG, SERVICE_DISABLED, SERVICE_QUERY_CONFIG,
};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::services::{
    enum_win32_services, open_service, query_service_description, query_service_start_details,
    set_service_start_type,
};
use crate::core::startup::backup::{StartupBackupRecord, record_original_once};
use crate::core::startup::classify::{
    classify_safety, parse_command_line, resolve_inspection_path,
};
use crate::core::startup::{
    StartupEntry, StartupOrigin, StartupScope, StartupState, inspect_binary_signature,
};

pub(crate) fn enumerate_startup_services(
    backed_up_services: &HashSet<String>,
    system32: Option<&Path>,
) -> CoreResult<Vec<StartupEntry>> {
    let all = enum_win32_services()?;
    let mut out = Vec::new();

    for svc_row in all {
        let Ok(Some(handle)) = open_service(&svc_row.name, SERVICE_QUERY_CONFIG) else {
            continue;
        };
        let Ok(details) = query_service_start_details(&svc_row.name, &handle) else {
            continue;
        };

        let is_auto = details.start_type == SERVICE_AUTO_START.0;
        let is_backed_up = backed_up_services.contains(&svc_row.name.to_ascii_lowercase());
        if !is_auto && !is_backed_up {
            continue;
        }

        let state = if details.start_type == SERVICE_DISABLED.0 {
            StartupState::Disabled
        } else if details.delayed_auto {
            StartupState::DelayedAutoStart
        } else {
            StartupState::Enabled
        };

        let (raw_exe, arguments) = parse_command_line(&details.binary_path);
        let executable_path = resolve_inspection_path(&raw_exe, system32);
        let sig = inspect_binary_signature(executable_path.as_deref());
        let origin = StartupOrigin::WindowsService {
            service_name: svc_row.name.clone(),
            delayed: details.delayed_auto,
        };
        let (safety, safety_reason) = classify_safety(
            &origin,
            executable_path.as_deref(),
            sig.publisher.as_deref(),
            sig.trust,
        );
        let description = query_service_description(&handle);
        let name = if svc_row.display_name.is_empty() {
            svc_row.name.clone()
        } else {
            svc_row.display_name
        };

        out.push(StartupEntry {
            id: service_id(&svc_row.name),
            name,
            command_raw: details.binary_path,
            executable_path,
            arguments,
            publisher: sig.publisher,
            signature_trust: sig.trust,
            origin,
            scope: StartupScope::Machine,
            state,
            safety,
            safety_reason,
            requires_elevation: true,
            description,
        });
    }

    Ok(out)
}

pub(crate) fn toggle_service_entry(service_name: &str, activate: bool) -> CoreResult<StartupState> {
    let svc = open_service(service_name, SERVICE_QUERY_CONFIG | SERVICE_CHANGE_CONFIG)?
        .ok_or_else(|| CoreError::service_msg(service_name.to_string(), "El servicio no existe"))?;

    // Patrón 6 de BUGS.md: leer estado original real antes de respaldar o modificar.
    let current = query_service_start_details(service_name, &svc)?;
    record_original_once(
        StartupScope::Machine,
        StartupBackupRecord::WindowsService {
            key_id: service_id(service_name),
            service_name: service_name.to_string(),
            previous_start_type: current.start_type,
            previous_delayed: current.delayed_auto,
        },
    )?;

    if activate {
        set_service_start_type(
            service_name,
            &svc,
            SERVICE_AUTO_START.0,
            current.delayed_auto,
        )?;
        Ok(if current.delayed_auto {
            StartupState::DelayedAutoStart
        } else {
            StartupState::Enabled
        })
    } else {
        set_service_start_type(service_name, &svc, SERVICE_DISABLED.0, false)?;
        Ok(StartupState::Disabled)
    }
}

fn service_id(service_name: &str) -> String {
    format!("svc:{}", service_name.to_ascii_lowercase())
}
