//! Salud de discos físicos (S.M.A.R.T. ATA y NVMe Health Log `0x02`) en modo solo lectura.
//!
//! Maneja de forma segura discos USB, arreglos RAID, unidades virtuales y falta de privilegios
//! sin fallar ni devolver errores fatales: informa explícitamente cuando los datos no están disponibles.

use std::collections::HashMap;
use std::mem::{offset_of, size_of};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError};
use windows::Win32::Storage::FileSystem::{FILE_GENERIC_READ, FILE_GENERIC_WRITE};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    IDEREGS, IOCTL_STORAGE_PREDICT_FAILURE, IOCTL_STORAGE_QUERY_PROPERTY, NVMeDataTypeLogPage,
    PropertyStandardQuery, ProtocolTypeNvme, SENDCMDINPARAMS, SENDCMDOUTPARAMS,
    SMART_RCV_DRIVE_DATA, STORAGE_PREDICT_FAILURE, STORAGE_PROPERTY_ID, STORAGE_PROPERTY_QUERY,
    STORAGE_PROTOCOL_DATA_DESCRIPTOR, STORAGE_PROTOCOL_SPECIFIC_DATA,
    StorageAdapterProtocolSpecificProperty, StorageDeviceProtocolSpecificProperty,
};

use crate::core::hardware::drives::{
    PhysicalDriveInfo, enumerate_physical_drives, open_drive_with_access, open_physical_drive,
};
use crate::core::platform::handles::SafeHandle;
use crate::core::platform::memory::AlignedBuf;

const NVME_LOG_PAGE_HEALTH_INFO: u32 = 0x02;
const NVME_HEALTH_LOG_BYTES: usize = 512;
const NVME_NAMESPACE_ALL: u32 = 0xFFFF_FFFF;

const ATA_SMART_CMD: u8 = 0xB0;
const ATA_READ_ATTRIBUTES: u8 = 0xD0;
const ATA_READ_THRESHOLDS: u8 = 0xD1;
const ATA_SMART_CYL_LOW: u8 = 0x4F;
const ATA_SMART_CYL_HI: u8 = 0xC2;
const SMART_SECTOR_BYTES: usize = 512;
const SMART_TABLE_MIN_BYTES: usize = 362;
const SMART_ATTR_ENTRY_COUNT: usize = 30;

const ATTR_REALLOCATED_SECTORS: u8 = 0x05;
const ATTR_POWER_ON_HOURS: u8 = 0x09;
const ATTR_POWER_CYCLES: u8 = 0x0C;
const ATTR_TEMPERATURE_AIRFLOW: u8 = 0xBE;
const ATTR_TEMPERATURE_HDA: u8 = 0xC2;
const ATTR_REALLOCATION_EVENTS: u8 = 0xC4;
const ATTR_PENDING_SECTORS: u8 = 0xC5;
const ATTR_UNCORRECTABLE_SECTORS: u8 = 0xC6;
const ATTR_CRC_ERRORS: u8 = 0xC7;

const SATA_REALLOCATED_CRITICAL_RAW: u64 = 50;
const NVME_HIGH_WEAR_PCT: u8 = 80;
const NVME_SPARE_MARGIN_PCT: u8 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmartAvailability {
    Available,
    RequiresAdmin,
    UnsupportedBus,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthVerdict {
    Good,
    Warning,
    Critical,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerdictRule {
    HealthyNvme,
    HealthySata,
    NvmeCriticalWarning(u8),
    NvmeMediaErrors(u128),
    NvmeLowSpare { spare: u8, threshold: u8 },
    NvmeEnduranceReached(u8),
    NvmeHighWear(u8),
    NvmeSpareNearThreshold { spare: u8, threshold: u8 },
    SataPredictFailure,
    SataUncorrectableSectors(u64),
    SataPendingSectors(u64),
    SataReallocatedCritical(u64),
    SataReallocatedWarning(u64),
    SataReallocationEvents(u64),
    SataCrcErrors(u64),
    UnavailableRequiresAdmin,
    UnavailableUnsupportedBus,
    UnavailableNoData,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NvmeHealthMetrics {
    pub critical_warning: u8,
    pub temperature_c: Option<i32>,
    pub available_spare_pct: u8,
    pub spare_threshold_pct: u8,
    pub percentage_used: u8,
    pub data_units_read: u128,
    pub data_units_written: u128,
    pub power_cycles: u128,
    pub power_on_hours: u128,
    pub unsafe_shutdowns: u128,
    pub media_errors: u128,
    pub error_log_entries: u128,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartAttribute {
    pub id: u8,
    pub current: u8,
    pub worst: u8,
    pub threshold: Option<u8>,
    pub raw_value: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SataHealthMetrics {
    pub predict_failure: bool,
    pub reallocated_sectors: Option<u64>,
    pub pending_sectors: Option<u64>,
    pub uncorrectable_sectors: Option<u64>,
    pub reallocation_events: Option<u64>,
    pub crc_errors: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    pub temperature_c: Option<i32>,
    pub attributes: Vec<SmartAttribute>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskHealthReport {
    pub drive_index: u32,
    pub model: String,
    pub bus_type: String,
    pub size_bytes: u64,
    pub is_nvme: bool,
    pub is_ssd: bool,
    pub availability: SmartAvailability,
    pub verdict: HealthVerdict,
    pub rule: VerdictRule,
    pub nvme: Option<NvmeHealthMetrics>,
    pub sata: Option<SataHealthMetrics>,
}

/// Consulta la salud S.M.A.R.T. / NVMe de todos los discos físicos enumerados (solo lectura).
pub fn collect_disks_health() -> Vec<DiskHealthReport> {
    enumerate_physical_drives()
        .into_iter()
        .map(inspect_drive_health)
        .collect()
}

/// Convierte unidades de datos NVMe (1 unidad = 1000 × 512 bytes) a gibibytes aproximados.
pub fn nvme_units_to_gib(units: u128) -> u64 {
    let bytes = units.saturating_mul(512_000);
    (bytes / (1024 * 1024 * 1024)) as u64
}

fn inspect_drive_health(drive: PhysicalDriveInfo) -> DiskHealthReport {
    if matches!(drive.bus_type.as_str(), "USB" | "RAID" | "Virt") {
        if let Some(report) = try_read_supported_health(&drive) {
            return report;
        }
        return unavailable_report(
            drive,
            SmartAvailability::UnsupportedBus,
            VerdictRule::UnavailableUnsupportedBus,
        );
    }

    if let Some(report) = try_read_supported_health(&drive) {
        return report;
    }

    let rw_denied = matches!(
        open_drive_with_access(drive.drive_index, FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0),
        Err(code) if code == ERROR_ACCESS_DENIED.0
    );
    if rw_denied {
        return unavailable_report(
            drive,
            SmartAvailability::RequiresAdmin,
            VerdictRule::UnavailableRequiresAdmin,
        );
    }

    unavailable_report(
        drive,
        SmartAvailability::Unavailable,
        VerdictRule::UnavailableNoData,
    )
}

fn try_read_supported_health(drive: &PhysicalDriveInfo) -> Option<DiskHealthReport> {
    let mut saw_access_denied = false;

    if drive.is_nvme {
        if let Some(metrics) =
            query_nvme_health_for_drive(drive.drive_index, &mut saw_access_denied)
        {
            let (verdict, rule) = evaluate_nvme_verdict(&metrics);
            return Some(DiskHealthReport {
                drive_index: drive.drive_index,
                model: drive.model.clone(),
                bus_type: drive.bus_type.clone(),
                size_bytes: drive.size_bytes,
                is_nvme: drive.is_nvme,
                is_ssd: drive.is_ssd,
                availability: SmartAvailability::Available,
                verdict,
                rule,
                nvme: Some(metrics),
                sata: None,
            });
        }
        if saw_access_denied {
            return Some(unavailable_report(
                drive.clone(),
                SmartAvailability::RequiresAdmin,
                VerdictRule::UnavailableRequiresAdmin,
            ));
        }
        return None;
    }

    if let Some(metrics) = query_sata_health_for_drive(drive.drive_index, &mut saw_access_denied) {
        let (verdict, rule) = evaluate_sata_verdict(&metrics);
        return Some(DiskHealthReport {
            drive_index: drive.drive_index,
            model: drive.model.clone(),
            bus_type: drive.bus_type.clone(),
            size_bytes: drive.size_bytes,
            is_nvme: drive.is_nvme,
            is_ssd: drive.is_ssd,
            availability: SmartAvailability::Available,
            verdict,
            rule,
            nvme: None,
            sata: Some(metrics),
        });
    }

    if saw_access_denied {
        return Some(unavailable_report(
            drive.clone(),
            SmartAvailability::RequiresAdmin,
            VerdictRule::UnavailableRequiresAdmin,
        ));
    }
    None
}

fn query_nvme_health_for_drive(
    drive_index: u32,
    saw_access_denied: &mut bool,
) -> Option<NvmeHealthMetrics> {
    let handle = match open_drive_with_access(drive_index, FILE_GENERIC_READ.0) {
        Ok(Some(h)) => h,
        Ok(None) => return None,
        Err(code) => {
            if code == ERROR_ACCESS_DENIED.0 {
                *saw_access_denied = true;
            }
            open_physical_drive(drive_index, 0)?
        }
    };

    if let Some(log) = query_nvme_log_page(
        &handle,
        StorageDeviceProtocolSpecificProperty,
        0,
        saw_access_denied,
    ) {
        return Some(parse_nvme_health_log(&log));
    }

    if let Some(log) = query_nvme_log_page(
        &handle,
        StorageAdapterProtocolSpecificProperty,
        NVME_NAMESPACE_ALL,
        saw_access_denied,
    ) {
        return Some(parse_nvme_health_log(&log));
    }

    None
}

fn query_nvme_log_page(
    handle: &SafeHandle,
    property_id: STORAGE_PROPERTY_ID,
    subvalue: u32,
    saw_access_denied: &mut bool,
) -> Option<[u8; NVME_HEALTH_LOG_BYTES]> {
    let query_proto_offset = offset_of!(STORAGE_PROPERTY_QUERY, AdditionalParameters);
    let proto_data_size = size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>();
    let descr_data_offset = offset_of!(STORAGE_PROTOCOL_DATA_DESCRIPTOR, ProtocolSpecificData);
    let buf_len = (query_proto_offset + proto_data_size + NVME_HEALTH_LOG_BYTES)
        .max(descr_data_offset + proto_data_size + NVME_HEALTH_LOG_BYTES);

    let mut buf = AlignedBuf::zeroed(buf_len);

    let query_header = STORAGE_PROPERTY_QUERY {
        PropertyId: property_id,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let proto_req = STORAGE_PROTOCOL_SPECIFIC_DATA {
        ProtocolType: ProtocolTypeNvme,
        DataType: NVMeDataTypeLogPage.0 as u32,
        ProtocolDataRequestValue: NVME_LOG_PAGE_HEALTH_INFO,
        ProtocolDataRequestSubValue: subvalue,
        ProtocolDataOffset: proto_data_size as u32,
        ProtocolDataLength: NVME_HEALTH_LOG_BYTES as u32,
        ..Default::default()
    };

    // SAFETY: `buf` tiene tamaño `buf_len`, alineado a 8, y los offsets pertenecen a la cabecera de consulta.
    unsafe {
        std::ptr::write_unaligned(
            buf.as_mut_ptr().cast::<STORAGE_PROPERTY_QUERY>(),
            query_header,
        );
        std::ptr::write_unaligned(
            buf.as_mut_ptr()
                .add(query_proto_offset)
                .cast::<STORAGE_PROTOCOL_SPECIFIC_DATA>(),
            proto_req,
        );
    }

    let mut returned: u32 = 0;
    // SAFETY: `handle` es válido; `buf` sirve como entrada y salida con su longitud exacta.
    let ok = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(buf.as_ptr().cast()),
            buf.len() as u32,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .is_ok();

    if !ok {
        // SAFETY: lectura inmediata del último error Win32 en el hilo actual.
        if unsafe { GetLastError() }.0 == ERROR_ACCESS_DENIED.0 {
            *saw_access_denied = true;
        }
        return None;
    }

    if (returned as usize) < size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>() {
        return None;
    }

    // SAFETY: `returned >= size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>()` y `buf` está alineado a 8.
    let descr = unsafe {
        std::ptr::read_unaligned(buf.as_ptr().cast::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>())
    };
    if descr.Version != size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>() as u32
        || descr.Size < size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>() as u32
    {
        return None;
    }

    let proto = descr.ProtocolSpecificData;
    let log_offset = descr_data_offset + proto.ProtocolDataOffset as usize;
    if proto.ProtocolDataOffset < proto_data_size as u32
        || proto.ProtocolDataLength < NVME_HEALTH_LOG_BYTES as u32
        || log_offset.saturating_add(NVME_HEALTH_LOG_BYTES) > buf.len()
    {
        return None;
    }

    let mut out = [0u8; NVME_HEALTH_LOG_BYTES];
    out.copy_from_slice(&buf[log_offset..log_offset + NVME_HEALTH_LOG_BYTES]);
    Some(out)
}

fn query_sata_health_for_drive(
    drive_index: u32,
    saw_access_denied: &mut bool,
) -> Option<SataHealthMetrics> {
    let rw_handle =
        match open_drive_with_access(drive_index, FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0) {
            Ok(Some(h)) => Some(h),
            Ok(None) => return None,
            Err(code) => {
                if code == ERROR_ACCESS_DENIED.0 {
                    *saw_access_denied = true;
                }
                None
            }
        };

    let ro_handle = if rw_handle.is_none() {
        open_physical_drive(drive_index, 0)
    } else {
        None
    };
    let effective = rw_handle.as_ref().or(ro_handle.as_ref())?;

    let mut predict_failure = false;
    let mut vendor_sector: Option<[u8; SMART_SECTOR_BYTES]> = None;
    if let Some(pred) = query_predict_failure(effective, saw_access_denied) {
        predict_failure = pred.PredictFailure != 0;
        if looks_like_smart_table(&pred.VendorSpecific) {
            vendor_sector = Some(pred.VendorSpecific);
        }
    }

    let attr_sector = rw_handle
        .as_ref()
        .and_then(|h| query_smart_rcv_data(h, drive_index, ATA_READ_ATTRIBUTES, saw_access_denied))
        .or(vendor_sector);

    let thresh_sector = rw_handle
        .as_ref()
        .and_then(|h| query_smart_rcv_data(h, drive_index, ATA_READ_THRESHOLDS, saw_access_denied));

    let raw_attrs = attr_sector?;

    Some(parse_sata_smart_attributes(
        &raw_attrs,
        thresh_sector.as_ref(),
        predict_failure,
    ))
}

fn query_predict_failure(
    handle: &SafeHandle,
    saw_access_denied: &mut bool,
) -> Option<STORAGE_PREDICT_FAILURE> {
    let mut out = STORAGE_PREDICT_FAILURE::default();
    let mut returned: u32 = 0;
    // SAFETY: `handle` es válido y `out` tiene el tamaño exacto de `STORAGE_PREDICT_FAILURE`.
    let ok = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_PREDICT_FAILURE,
            None,
            0,
            Some(&mut out as *mut _ as *mut _),
            size_of::<STORAGE_PREDICT_FAILURE>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .is_ok();

    if !ok {
        // SAFETY: lectura inmediata del código Win32 del último error.
        if unsafe { GetLastError() }.0 == ERROR_ACCESS_DENIED.0 {
            *saw_access_denied = true;
        }
        return None;
    }

    if (returned as usize) < size_of::<u32>() {
        return None;
    }
    Some(out)
}

fn query_smart_rcv_data(
    handle: &SafeHandle,
    drive_index: u32,
    feature: u8,
    saw_access_denied: &mut bool,
) -> Option<[u8; SMART_SECTOR_BYTES]> {
    let in_params = SENDCMDINPARAMS {
        cBufferSize: SMART_SECTOR_BYTES as u32,
        irDriveRegs: IDEREGS {
            bFeaturesReg: feature,
            bSectorCountReg: 1,
            bSectorNumberReg: 1,
            bCylLowReg: ATA_SMART_CYL_LOW,
            bCylHighReg: ATA_SMART_CYL_HI,
            bDriveHeadReg: 0xA0 | (((drive_index & 1) as u8) << 4),
            bCommandReg: ATA_SMART_CMD,
            bReserved: 0,
        },
        bDriveNumber: drive_index as u8,
        bReserved: [0; 3],
        dwReserved: [0; 4],
        bBuffer: [0; 1],
    };

    let in_len = offset_of!(SENDCMDINPARAMS, bBuffer);
    let out_data_offset = offset_of!(SENDCMDOUTPARAMS, bBuffer);
    let mut out_buf = AlignedBuf::zeroed(out_data_offset + SMART_SECTOR_BYTES);
    let mut returned: u32 = 0;

    // SAFETY: `in_params` y `out_buf` respetan los tamaños mínimos exigidos por `SMART_RCV_DRIVE_DATA`.
    let ok = unsafe {
        DeviceIoControl(
            handle.raw(),
            SMART_RCV_DRIVE_DATA,
            Some((&in_params as *const SENDCMDINPARAMS).cast()),
            in_len as u32,
            Some(out_buf.as_mut_ptr().cast()),
            out_buf.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .is_ok();

    if !ok {
        // SAFETY: lectura inmediata del código Win32 del último error.
        if unsafe { GetLastError() }.0 == ERROR_ACCESS_DENIED.0 {
            *saw_access_denied = true;
        }
        return None;
    }

    let min_returned = out_data_offset + SMART_TABLE_MIN_BYTES;
    if (returned as usize) < min_returned {
        return None;
    }

    let copy_len = (returned as usize)
        .saturating_sub(out_data_offset)
        .min(SMART_SECTOR_BYTES);
    let mut sector = [0u8; SMART_SECTOR_BYTES];
    sector[..copy_len].copy_from_slice(&out_buf[out_data_offset..out_data_offset + copy_len]);
    looks_like_smart_table(&sector).then_some(sector)
}

/// Parsea el log NVMe `0x02` (512 bytes) según la especificación NVM Express.
pub fn parse_nvme_health_log(log: &[u8; NVME_HEALTH_LOG_BYTES]) -> NvmeHealthMetrics {
    let kelvin = u16::from_le_bytes([log[1], log[2]]);
    let temperature_c = (kelvin > 100 && kelvin < 500).then_some(i32::from(kelvin) - 273);

    NvmeHealthMetrics {
        critical_warning: log[0],
        temperature_c,
        available_spare_pct: log[3],
        spare_threshold_pct: log[4],
        percentage_used: log[5],
        data_units_read: read_u128_le(log, 32),
        data_units_written: read_u128_le(log, 48),
        power_cycles: read_u128_le(log, 112),
        power_on_hours: read_u128_le(log, 128),
        unsafe_shutdowns: read_u128_le(log, 144),
        media_errors: read_u128_le(log, 160),
        error_log_entries: read_u128_le(log, 176),
    }
}

/// Parsea la tabla de atributos S.M.A.R.T. ATA (offsets `2..362`) y, opcionalmente, los umbrales.
pub fn parse_sata_smart_attributes(
    attr_sector: &[u8; SMART_SECTOR_BYTES],
    thresh_sector: Option<&[u8; SMART_SECTOR_BYTES]>,
    predict_failure: bool,
) -> SataHealthMetrics {
    let thresholds = thresh_sector.map(parse_threshold_map).unwrap_or_default();
    let mut attributes = Vec::new();

    for idx in 0..SMART_ATTR_ENTRY_COUNT {
        let base = 2 + idx * 12;
        let slot = &attr_sector[base..base + 12];
        let id = slot[0];
        if id == 0 {
            continue;
        }
        let raw_value =
            u64::from_le_bytes([slot[5], slot[6], slot[7], slot[8], slot[9], slot[10], 0, 0]);
        attributes.push(SmartAttribute {
            id,
            current: slot[3],
            worst: slot[4],
            threshold: thresholds.get(&id).copied(),
            raw_value,
        });
    }

    let find_raw = |target_id: u8| -> Option<u64> {
        attributes
            .iter()
            .find(|a| a.id == target_id)
            .map(|a| a.raw_value)
    };

    let power_on_hours = find_raw(ATTR_POWER_ON_HOURS).map(|raw| {
        if raw > 876_000 {
            raw & 0xFFFF_FFFF
        } else {
            raw
        }
    });

    let temperature_c = find_raw(ATTR_TEMPERATURE_HDA)
        .or_else(|| find_raw(ATTR_TEMPERATURE_AIRFLOW))
        .and_then(|raw| {
            let low = i32::from((raw & 0xFF) as i8);
            (0..=110).contains(&low).then_some(low)
        });

    SataHealthMetrics {
        predict_failure,
        reallocated_sectors: find_raw(ATTR_REALLOCATED_SECTORS),
        pending_sectors: find_raw(ATTR_PENDING_SECTORS),
        uncorrectable_sectors: find_raw(ATTR_UNCORRECTABLE_SECTORS),
        reallocation_events: find_raw(ATTR_REALLOCATION_EVENTS),
        crc_errors: find_raw(ATTR_CRC_ERRORS),
        power_on_hours,
        power_cycles: find_raw(ATTR_POWER_CYCLES),
        temperature_c,
        attributes,
    }
}

/// Evalúa el veredicto de salud NVMe y explica exactamente qué regla se disparó.
pub fn evaluate_nvme_verdict(m: &NvmeHealthMetrics) -> (HealthVerdict, VerdictRule) {
    if m.critical_warning != 0 {
        return (
            HealthVerdict::Critical,
            VerdictRule::NvmeCriticalWarning(m.critical_warning),
        );
    }
    if m.media_errors > 0 {
        return (
            HealthVerdict::Critical,
            VerdictRule::NvmeMediaErrors(m.media_errors),
        );
    }
    if m.spare_threshold_pct > 0 && m.available_spare_pct < m.spare_threshold_pct {
        return (
            HealthVerdict::Critical,
            VerdictRule::NvmeLowSpare {
                spare: m.available_spare_pct,
                threshold: m.spare_threshold_pct,
            },
        );
    }
    if m.percentage_used >= 100 {
        return (
            HealthVerdict::Critical,
            VerdictRule::NvmeEnduranceReached(m.percentage_used),
        );
    }
    if m.percentage_used >= NVME_HIGH_WEAR_PCT {
        return (
            HealthVerdict::Warning,
            VerdictRule::NvmeHighWear(m.percentage_used),
        );
    }
    if m.spare_threshold_pct > 0
        && m.available_spare_pct <= m.spare_threshold_pct.saturating_add(NVME_SPARE_MARGIN_PCT)
    {
        return (
            HealthVerdict::Warning,
            VerdictRule::NvmeSpareNearThreshold {
                spare: m.available_spare_pct,
                threshold: m.spare_threshold_pct,
            },
        );
    }
    (HealthVerdict::Good, VerdictRule::HealthyNvme)
}

/// Evalúa el veredicto S.M.A.R.T. SATA/ATA y explica qué regla se aplicó.
pub fn evaluate_sata_verdict(m: &SataHealthMetrics) -> (HealthVerdict, VerdictRule) {
    if m.predict_failure {
        return (HealthVerdict::Critical, VerdictRule::SataPredictFailure);
    }
    if let Some(uncorr) = m.uncorrectable_sectors.filter(|&v| v > 0) {
        return (
            HealthVerdict::Critical,
            VerdictRule::SataUncorrectableSectors(uncorr),
        );
    }
    if let Some(pending) = m.pending_sectors.filter(|&v| v > 0) {
        return (
            HealthVerdict::Critical,
            VerdictRule::SataPendingSectors(pending),
        );
    }
    if let Some(attr) = m
        .attributes
        .iter()
        .find(|a| a.id == ATTR_REALLOCATED_SECTORS)
        && attr.raw_value > 0
    {
        let over_threshold = attr.threshold.is_some_and(|t| t > 0 && attr.current <= t);
        if over_threshold || attr.raw_value >= SATA_REALLOCATED_CRITICAL_RAW {
            return (
                HealthVerdict::Critical,
                VerdictRule::SataReallocatedCritical(attr.raw_value),
            );
        }
        return (
            HealthVerdict::Warning,
            VerdictRule::SataReallocatedWarning(attr.raw_value),
        );
    }
    if let Some(events) = m.reallocation_events.filter(|&v| v > 0) {
        return (
            HealthVerdict::Warning,
            VerdictRule::SataReallocationEvents(events),
        );
    }
    if let Some(crc) = m.crc_errors.filter(|&v| v > 0) {
        return (HealthVerdict::Warning, VerdictRule::SataCrcErrors(crc));
    }
    (HealthVerdict::Good, VerdictRule::HealthySata)
}

fn unavailable_report(
    drive: PhysicalDriveInfo,
    availability: SmartAvailability,
    rule: VerdictRule,
) -> DiskHealthReport {
    DiskHealthReport {
        drive_index: drive.drive_index,
        model: drive.model,
        bus_type: drive.bus_type,
        size_bytes: drive.size_bytes,
        is_nvme: drive.is_nvme,
        is_ssd: drive.is_ssd,
        availability,
        verdict: HealthVerdict::Unavailable,
        rule,
        nvme: None,
        sata: None,
    }
}

fn parse_threshold_map(sector: &[u8; SMART_SECTOR_BYTES]) -> HashMap<u8, u8> {
    let mut map = HashMap::new();
    for idx in 0..SMART_ATTR_ENTRY_COUNT {
        let base = 2 + idx * 12;
        let id = sector[base];
        if id != 0 {
            map.insert(id, sector[base + 1]);
        }
    }
    map
}

fn looks_like_smart_table(sector: &[u8; SMART_SECTOR_BYTES]) -> bool {
    (0..SMART_ATTR_ENTRY_COUNT).any(|idx| sector[2 + idx * 12] != 0)
}

fn read_u128_le(buf: &[u8], offset: usize) -> u128 {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&buf[offset..offset + 16]);
    u128::from_le_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_u128_at(buf: &mut [u8], offset: usize, val: u128) {
        buf[offset..offset + 16].copy_from_slice(&val.to_le_bytes());
    }

    fn write_smart_attr(
        sector: &mut [u8; SMART_SECTOR_BYTES],
        slot_idx: usize,
        id: u8,
        current: u8,
        worst: u8,
        raw: u64,
    ) {
        let base = 2 + slot_idx * 12;
        sector[base] = id;
        sector[base + 3] = current;
        sector[base + 4] = worst;
        let raw_le = raw.to_le_bytes();
        sector[base + 5..base + 11].copy_from_slice(&raw_le[..6]);
    }

    fn write_smart_threshold(
        sector: &mut [u8; SMART_SECTOR_BYTES],
        slot_idx: usize,
        id: u8,
        thr: u8,
    ) {
        let base = 2 + slot_idx * 12;
        sector[base] = id;
        sector[base + 1] = thr;
    }

    #[test]
    fn parsea_y_evalua_nvme_health_log() {
        let mut log = [0u8; NVME_HEALTH_LOG_BYTES];
        let kelvin: u16 = 313; // 40 C
        log[1..=2].copy_from_slice(&kelvin.to_le_bytes());
        log[3] = 100;
        log[4] = 10;
        log[5] = 4;
        write_u128_at(&mut log, 112, 220);
        write_u128_at(&mut log, 128, 1450);
        write_u128_at(&mut log, 144, 3);
        write_u128_at(&mut log, 160, 0);

        let parsed = parse_nvme_health_log(&log);
        assert_eq!(parsed.temperature_c, Some(40));
        assert_eq!(parsed.available_spare_pct, 100);
        assert_eq!(parsed.percentage_used, 4);
        assert_eq!(parsed.power_cycles, 220);
        assert_eq!(parsed.power_on_hours, 1450);
        assert_eq!(
            evaluate_nvme_verdict(&parsed),
            (HealthVerdict::Good, VerdictRule::HealthyNvme)
        );

        let mut high_wear = parsed.clone();
        high_wear.percentage_used = 85;
        assert_eq!(
            evaluate_nvme_verdict(&high_wear),
            (HealthVerdict::Warning, VerdictRule::NvmeHighWear(85))
        );

        let mut media_err = parsed;
        media_err.media_errors = 2;
        assert_eq!(
            evaluate_nvme_verdict(&media_err),
            (HealthVerdict::Critical, VerdictRule::NvmeMediaErrors(2))
        );
    }

    #[test]
    fn parsea_y_evalua_sata_smart() {
        let mut attrs = [0u8; SMART_SECTOR_BYTES];
        let mut thresh = [0u8; SMART_SECTOR_BYTES];

        write_smart_attr(&mut attrs, 0, ATTR_REALLOCATED_SECTORS, 100, 100, 0);
        write_smart_attr(&mut attrs, 1, ATTR_POWER_ON_HOURS, 95, 95, 3210);
        write_smart_attr(&mut attrs, 2, ATTR_POWER_CYCLES, 99, 99, 412);
        write_smart_attr(&mut attrs, 3, ATTR_PENDING_SECTORS, 100, 100, 0);
        write_smart_attr(&mut attrs, 4, ATTR_UNCORRECTABLE_SECTORS, 100, 100, 0);
        write_smart_attr(&mut attrs, 5, ATTR_TEMPERATURE_HDA, 66, 55, 34);
        write_smart_threshold(&mut thresh, 0, ATTR_REALLOCATED_SECTORS, 36);

        let healthy = parse_sata_smart_attributes(&attrs, Some(&thresh), false);
        assert_eq!(healthy.power_on_hours, Some(3210));
        assert_eq!(healthy.power_cycles, Some(412));
        assert_eq!(healthy.temperature_c, Some(34));
        assert_eq!(
            evaluate_sata_verdict(&healthy),
            (HealthVerdict::Good, VerdictRule::HealthySata)
        );

        let mut warn = healthy.clone();
        warn.attributes[0].raw_value = 3;
        warn.reallocated_sectors = Some(3);
        assert_eq!(
            evaluate_sata_verdict(&warn),
            (
                HealthVerdict::Warning,
                VerdictRule::SataReallocatedWarning(3)
            )
        );

        let mut crit = healthy;
        crit.pending_sectors = Some(1);
        assert_eq!(
            evaluate_sata_verdict(&crit),
            (HealthVerdict::Critical, VerdictRule::SataPendingSectors(1))
        );
    }
}
