//! Operaciones sobre servicios de Windows por el SCM: abrir, enumerar, consultar, cambiar el inicio, detener y arrancar.

use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    ERROR_DEPENDENT_SERVICES_RUNNING, ERROR_MORE_DATA, ERROR_SERVICE_ALREADY_RUNNING,
    ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SERVICE_NOT_ACTIVE,
};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, ControlService, ENUM_SERVICE_STATUS_PROCESSW,
    ENUM_SERVICE_TYPE, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW,
    QueryServiceConfig2W, QueryServiceConfigW, QueryServiceStatusEx, SC_ENUM_PROCESS_INFO,
    SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO, SERVICE_AUTO_START,
    SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONFIG_DESCRIPTION, SERVICE_CONTROL_STOP,
    SERVICE_DELAYED_AUTO_START_INFO, SERVICE_DESCRIPTIONW, SERVICE_ERROR, SERVICE_NO_CHANGE,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_START_TYPE,
    SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP_PENDING,
    SERVICE_STOPPED, SERVICE_WIN32, StartServiceW,
};
use windows::core::PCWSTR;

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::handles::ScHandle;
use crate::core::platform::memory::AlignedBuf;
use crate::core::platform::wide::to_wide_null;

#[derive(Debug, Clone)]
pub(crate) struct ServiceEnumEntry {
    pub name: String,
    pub display_name: String,
}

#[derive(Debug, Clone)]
pub(crate) struct ServiceStartDetails {
    pub start_type: u32,
    pub delayed_auto: bool,
    pub binary_path: String,
}

/// Enumeración de solo lectura de servicios Win32 registrados en el SCM local.
pub(crate) fn enum_win32_services() -> CoreResult<Vec<ServiceEnumEntry>> {
    // SAFETY: sin nombre de equipo ni base: consulta de solo lectura sobre el SCM local.
    let scm_raw = unsafe {
        OpenSCManagerW(
            PCWSTR::null(),
            PCWSTR::null(),
            SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
        )
    }
    .map_err(|e| CoreError::Service {
        service: "*".to_string(),
        message: format!("OpenSCManagerW(ENUM) falló: {e}"),
        source: Some(Box::new(e)),
    })?;
    let scm = ScHandle::new(scm_raw)
        .ok_or_else(|| CoreError::service_msg("*".to_string(), "Handle SCM nulo"))?;

    let mut needed = 0u32;
    let mut returned = 0u32;
    let mut resume = 0u32;
    // SAFETY: primera pasada con búfer vacío para obtener `needed`.
    let _ = unsafe {
        EnumServicesStatusExW(
            scm.raw(),
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            None,
            &mut needed,
            &mut returned,
            Some(&mut resume),
            PCWSTR::null(),
        )
    };

    if needed == 0 {
        return Ok(Vec::new());
    }

    let mut buf = AlignedBuf::zeroed(needed as usize + 4096);
    for _ in 0..3 {
        let mut bytes_needed = 0u32;
        returned = 0;
        resume = 0;
        // SAFETY: `buf` está alineado a 8 y `EnumServicesStatusExW` escribe estructuras alineadas dentro del slice.
        let res = unsafe {
            EnumServicesStatusExW(
                scm.raw(),
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(&mut *buf),
                &mut bytes_needed,
                &mut returned,
                Some(&mut resume),
                PCWSTR::null(),
            )
        };
        match res {
            Ok(()) => break,
            Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => {
                let next_len = (bytes_needed as usize).max(buf.len() * 2);
                buf = AlignedBuf::zeroed(next_len);
            }
            Err(e) => {
                return Err(CoreError::Service {
                    service: "*".to_string(),
                    message: format!("EnumServicesStatusExW falló: {e}"),
                    source: Some(Box::new(e)),
                });
            }
        }
    }

    let count = returned as usize;
    let elem_size = std::mem::size_of::<ENUM_SERVICE_STATUS_PROCESSW>();
    if count.saturating_mul(elem_size) > buf.len() {
        return Err(CoreError::service_msg(
            "*".to_string(),
            "Búfer insuficiente para la lista de servicios",
        ));
    }

    // SAFETY: `buf` está alineado a 8 (>= align_of::<ENUM_SERVICE_STATUS_PROCESSW>()) y `count * elem_size <= buf.len()`.
    let entries = unsafe {
        std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count)
    };
    let mut out = Vec::with_capacity(count);
    for item in entries {
        // SAFETY: los punteros provienen del mismo búfer devuelto por `EnumServicesStatusExW` y terminan en NUL.
        let name = unsafe { from_wide_ptr(item.lpServiceName.0) };
        // SAFETY: mismo contrato que `lpServiceName`.
        let display_name = unsafe { from_wide_ptr(item.lpDisplayName.0) };
        if !name.is_empty() {
            out.push(ServiceEnumEntry { name, display_name });
        }
    }
    Ok(out)
}

/// CL-08: abre un servicio por nombre sin pasar por la tabla. `Ok(None)` si no existe. Solo para lecturas o para
/// `open_allowed_service`, que valida antes.
pub(crate) fn open_service(service_name: &str, access: u32) -> CoreResult<Option<ScHandle>> {
    // SAFETY: sin nombre de equipo ni base: el SCM local; el handle pasa a ScHandle.
    let scm_raw = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
        .map_err(|e| CoreError::Service {
            service: service_name.to_string(),
            message: format!("OpenSCManagerW falló: {}", e),
            source: Some(Box::new(e)),
        })?;
    let scm = ScHandle::new(scm_raw)
        .ok_or_else(|| CoreError::service_msg(service_name.to_string(), "Handle SCM nulo"))?;

    let svc_w = to_wide_null(service_name);
    // SAFETY: el SCM es válido y el nombre termina en NUL; el handle pasa a ScHandle.
    match unsafe { OpenServiceW(scm.raw(), PCWSTR(svc_w.as_ptr()), access) } {
        Ok(raw) => Ok(ScHandle::new(raw)),
        Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Ok(None),
        Err(e) => Err(CoreError::Service {
            service: service_name.to_string(),
            message: format!("OpenServiceW falló: {}", e),
            source: Some(Box::new(e)),
        }),
    }
}

pub(crate) fn query_service_start_details(
    service_name: &str,
    svc: &ScHandle,
) -> CoreResult<ServiceStartDetails> {
    let mut needed = 0u32;
    // SAFETY: el handle del servicio es válido y el búfer tiene la longitud que se informa.
    let _ = unsafe { QueryServiceConfigW(svc.raw(), None, 0, &mut needed) };
    if needed == 0 {
        return Err(CoreError::service_msg(
            service_name.to_string(),
            "QueryServiceConfigW devolvió tamaño 0",
        ));
    }

    let mut buf = AlignedBuf::zeroed(needed as usize);
    // SAFETY: el handle del servicio es válido y el búfer tiene la longitud que se informa.
    unsafe {
        QueryServiceConfigW(
            svc.raw(),
            Some(buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW),
            needed,
            &mut needed,
        )
    }
    .map_err(|e| CoreError::Service {
        service: service_name.to_string(),
        message: format!("QueryServiceConfigW falló: {}", e),
        source: Some(Box::new(e)),
    })?;

    // SAFETY: el búfer es un AlignedBuf (alineado a 8) y se comprobó que la API escribió al menos el tamaño de la estructura.
    let cfg = unsafe { &*(buf.as_ptr() as *const QUERY_SERVICE_CONFIGW) };
    let start_type = cfg.dwStartType.0;
    let binary_path = if cfg.lpBinaryPathName.is_null() {
        String::new()
    } else {
        // SAFETY: `lpBinaryPathName` apunta a cadena NUL dentro de `buf` mientras `buf` siga vivo.
        unsafe { from_wide_ptr(cfg.lpBinaryPathName.0) }
    };

    let mut delayed_auto = false;
    if start_type == SERVICE_AUTO_START.0 {
        let mut delayed_info = SERVICE_DELAYED_AUTO_START_INFO::default();
        let mut bytes_out = 0u32;
        // SAFETY: el handle del servicio es válido y el búfer tiene la longitud que se informa.
        let ok = unsafe {
            QueryServiceConfig2W(
                svc.raw(),
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                Some(std::slice::from_raw_parts_mut(
                    &mut delayed_info as *mut _ as *mut u8,
                    std::mem::size_of::<SERVICE_DELAYED_AUTO_START_INFO>(),
                )),
                &mut bytes_out,
            )
        }
        .map_err(|e| CoreError::SystemTool {
            message: format!(
                "No se pudo leer el inicio retrasado de '{}': {}",
                service_name, e
            ),
            source: Some(Box::new(e)),
        });
        // Sin este dato, restaurar dejaría «Automático» donde había «Automático (inicio retrasado)».
        ok?;
        delayed_auto = delayed_info.fDelayedAutostart.as_bool();
    }

    Ok(ServiceStartDetails {
        start_type,
        delayed_auto,
        binary_path,
    })
}

pub(crate) fn query_service_start_config(
    service_name: &str,
    svc: &ScHandle,
) -> CoreResult<(u32, bool)> {
    let details = query_service_start_details(service_name, svc)?;
    Ok((details.start_type, details.delayed_auto))
}

pub(crate) fn query_service_description(svc: &ScHandle) -> Option<String> {
    let mut needed = 0u32;
    // SAFETY: consulta de tamaño para descripción de servicio.
    let _ =
        unsafe { QueryServiceConfig2W(svc.raw(), SERVICE_CONFIG_DESCRIPTION, None, &mut needed) };
    if needed < std::mem::size_of::<SERVICE_DESCRIPTIONW>() as u32 {
        return None;
    }
    let mut buf = AlignedBuf::zeroed(needed as usize);
    // SAFETY: `buf` está alineado a 8 y tiene `needed` bytes.
    unsafe {
        QueryServiceConfig2W(
            svc.raw(),
            SERVICE_CONFIG_DESCRIPTION,
            Some(&mut *buf),
            &mut needed,
        )
    }
    .ok()?;
    // SAFETY: `buf` contiene un `SERVICE_DESCRIPTIONW` al inicio.
    let desc = unsafe { &*(buf.as_ptr() as *const SERVICE_DESCRIPTIONW) };
    if desc.lpDescription.is_null() {
        return None;
    }
    // SAFETY: `lpDescription` apunta a cadena NUL dentro de `buf`.
    let text = unsafe { from_wide_ptr(desc.lpDescription.0) };
    (!text.is_empty()).then_some(text)
}

/// Consulta de solo lectura: `true` si el servicio existe y está detenido (o no existe). No modifica nada,
/// así que no exige estar en la tabla de servicios que OtterSwiss cambia.
pub fn is_service_stopped(service_name: &str) -> CoreResult<bool> {
    let svc = open_service(service_name, SERVICE_QUERY_STATUS)?;
    let Some(svc) = svc else {
        return Ok(true);
    };
    Ok(query_service_current_state(service_name, &svc)? == SERVICE_STOPPED.0)
}

pub(crate) fn query_service_current_state(service_name: &str, svc: &ScHandle) -> CoreResult<u32> {
    let mut ssp = SERVICE_STATUS_PROCESS::default();
    let mut bytes_needed = 0u32;
    // SAFETY: el handle del servicio es válido y el búfer tiene el tamaño de SERVICE_STATUS_PROCESS.
    unsafe {
        QueryServiceStatusEx(
            svc.raw(),
            SC_STATUS_PROCESS_INFO,
            Some(std::slice::from_raw_parts_mut(
                &mut ssp as *mut _ as *mut u8,
                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
            )),
            &mut bytes_needed,
        )
    }
    .map_err(|e| CoreError::Service {
        service: service_name.to_string(),
        message: format!("QueryServiceStatusEx falló: {}", e),
        source: Some(Box::new(e)),
    })?;

    Ok(ssp.dwCurrentState.0)
}

/// Valida tipos de inicio de servicio permitidos (2 = AUTO, 3 = DEMAND, 4 = DISABLED).
pub fn is_valid_service_start_type(start_type: u32) -> bool {
    matches!(start_type, 2..=4)
}

pub(crate) fn set_service_start_type(
    service_name: &str,
    svc: &ScHandle,
    start_type: u32,
    delayed_auto: bool,
) -> CoreResult<()> {
    if !is_valid_service_start_type(start_type) {
        return Err(CoreError::Validation(format!(
            "StartType inválido ({}) para servicio '{}'",
            start_type, service_name
        )));
    }

    // SAFETY: el handle del servicio es válido; solo se cambia el tipo de inicio (el resto, SERVICE_NO_CHANGE).
    unsafe {
        ChangeServiceConfigW(
            svc.raw(),
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            SERVICE_START_TYPE(start_type),
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
    }
    .map_err(|e| CoreError::Service {
        service: service_name.to_string(),
        message: format!("ChangeServiceConfigW({}) falló: {}", start_type, e),
        source: Some(Box::new(e)),
    })?;

    if start_type == SERVICE_AUTO_START.0 {
        let delayed_info = SERVICE_DELAYED_AUTO_START_INFO {
            fDelayedAutostart: delayed_auto.into(),
        };
        // SAFETY: el handle del servicio es válido y la estructura vive durante la llamada.
        unsafe {
            ChangeServiceConfig2W(
                svc.raw(),
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                Some(&delayed_info as *const _ as *const _),
            )
        }
        .map_err(|e| CoreError::Service {
            service: service_name.to_string(),
            message: format!("ChangeServiceConfig2W(DELAYED_AUTO_START) falló: {}", e),
            source: Some(Box::new(e)),
        })?;
    }

    Ok(())
}

pub(crate) fn stop_service_and_wait(
    service_name: &str,
    svc: &ScHandle,
    timeout: Duration,
) -> CoreResult<()> {
    let current = query_service_current_state(service_name, svc)?;
    if current == SERVICE_STOPPED.0 {
        return Ok(());
    }

    if current != SERVICE_STOP_PENDING.0 {
        let mut status = SERVICE_STATUS::default();
        // SAFETY: el handle del servicio es válido y el estado de salida es una variable local.
        if let Err(e) = unsafe { ControlService(svc.raw(), SERVICE_CONTROL_STOP, &mut status) } {
            if e.code() == ERROR_SERVICE_NOT_ACTIVE.to_hresult() {
                return Ok(());
            }
            if e.code() == ERROR_DEPENDENT_SERVICES_RUNNING.to_hresult() {
                return Err(CoreError::service_msg(
                    service_name.to_string(),
                    "No se pudo detener porque tiene servicios dependientes activos",
                ));
            }
            return Err(CoreError::Service {
                service: service_name.to_string(),
                message: format!("ControlService(STOP) falló: {}", e),
                source: Some(Box::new(e)),
            });
        }
    }

    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if query_service_current_state(service_name, svc)? == SERVICE_STOPPED.0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    Err(CoreError::service_msg(
        service_name.to_string(),
        "Tiempo de espera agotado deteniendo el servicio",
    ))
}

pub(crate) fn start_service_and_wait(
    service_name: &str,
    svc: &ScHandle,
    timeout: Duration,
) -> CoreResult<()> {
    let current = query_service_current_state(service_name, svc)?;
    if current == SERVICE_RUNNING.0 {
        return Ok(());
    }

    if current != SERVICE_START_PENDING.0
        // SAFETY: el handle del servicio es válido; sin argumentos.
        && let Err(e) = unsafe { StartServiceW(svc.raw(), None) }
    {
        if e.code() == ERROR_SERVICE_ALREADY_RUNNING.to_hresult() {
            return Ok(());
        }
        return Err(CoreError::Service {
            service: service_name.to_string(),
            message: format!("StartServiceW falló: {}", e),
            source: Some(Box::new(e)),
        });
    }

    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if query_service_current_state(service_name, svc)? == SERVICE_RUNNING.0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    Err(CoreError::service_msg(
        service_name.to_string(),
        "Tiempo de espera agotado iniciando el servicio",
    ))
}

/// SAFETY: `ptr` debe ser nulo o apuntar a una cadena UTF-16 terminada en NUL dentro de un búfer válido.
unsafe fn from_wide_ptr(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    // SAFETY: el llamador garantiza que la cadena termina en NUL dentro del búfer asignado.
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` es el número exacto de `u16` válidos antes del terminador NUL.
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf16_lossy(slice)
}
