//! Primitivas compartidas para enumerar y consultar `\\.\PhysicalDriveN`: constantes,
//! apertura con acceso configurable y lectura de modelo y tipo de bus.
//!
//! Lo usan `specs::storage`, `sensors::storage` y `smart`.

use windows::Win32::Foundation::GetLastError;
use windows::Win32::Storage::FileSystem::{
    BusTypeNvme, BusTypeRAID, BusTypeSata, BusTypeScsi, BusTypeUsb, BusTypeVirtual, CreateFileW,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DISK_GEOMETRY_EX, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_PROPERTY_QUERY, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
};
use windows::core::PCWSTR;

use crate::core::platform::handles::SafeHandle;
use crate::core::platform::memory::AlignedBuf;
use crate::core::platform::wide::to_wide_null;

/// Número máximo de índices `\\.\PhysicalDriveN` que se sondean.
pub(crate) const MAX_PHYSICAL_DRIVES: u32 = 16;

#[derive(Debug, Clone)]
pub struct PhysicalDriveInfo {
    pub drive_index: u32,
    pub model: String,
    pub bus_type: String,
    pub is_nvme: bool,
    pub is_ssd: bool,
    pub size_bytes: u64,
}

/// Enumera los discos físicos del sistema.
pub fn enumerate_physical_drives() -> Vec<PhysicalDriveInfo> {
    let mut result = Vec::new();
    for idx in 0..MAX_PHYSICAL_DRIVES {
        if let Some(info) = query_physical_drive(idx) {
            result.push(info);
        }
    }
    result
}

/// Abre `\\.\PhysicalDrive{index}` con el acceso indicado. Devuelve `Ok(None)` si no existe
/// o `Err(win32_code)` si falló por otra causa (p. ej. `ERROR_ACCESS_DENIED = 5`).
pub(crate) fn open_drive_with_access(
    index: u32,
    desired_access: u32,
) -> Result<Option<SafeHandle>, u32> {
    let path = format!(r"\\.\PhysicalDrive{}", index);
    let wide = to_wide_null(&path);

    // SAFETY: `wide` termina en NUL y se abre el dispositivo físico solo con los flags indicados.
    let res = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            desired_access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    };

    match res {
        Ok(raw) => Ok(SafeHandle::new(raw)),
        Err(_) => {
            // SAFETY: se consulta inmediatamente tras el fallo de `CreateFileW` en este hilo.
            let code = unsafe { GetLastError() }.0;
            if code == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND.0
                || code == windows::Win32::Foundation::ERROR_PATH_NOT_FOUND.0
            {
                Ok(None)
            } else {
                Err(code)
            }
        }
    }
}

/// Abre `\\.\PhysicalDrive{index}` con el acceso especificado (p. ej. `0` para solo metadatos).
pub(crate) fn open_physical_drive(index: u32, desired_access: u32) -> Option<SafeHandle> {
    open_drive_with_access(index, desired_access).ok().flatten()
}

pub(crate) fn drive_model(vendor: &str, product: &str) -> Option<String> {
    let v = vendor.trim();
    let p = product.trim();
    match (v.is_empty(), p.is_empty()) {
        (false, false) => {
            if p.to_lowercase().starts_with(&v.to_lowercase()) {
                Some(p.to_string())
            } else {
                Some(format!("{v} {p}"))
            }
        }
        (false, true) => Some(v.to_string()),
        (true, false) => Some(p.to_string()),
        (true, true) => None,
    }
}

pub(crate) fn bus_label(bus_type: i32) -> &'static str {
    if bus_type == BusTypeNvme.0 {
        "NVMe"
    } else if bus_type == BusTypeSata.0 {
        "SATA"
    } else if bus_type == BusTypeUsb.0 {
        "USB"
    } else if bus_type == BusTypeScsi.0 {
        "SCSI"
    } else if bus_type == BusTypeRAID.0 {
        "RAID"
    } else if bus_type == BusTypeVirtual.0 {
        "Virt"
    } else {
        "Disco"
    }
}

fn query_physical_drive(drive_index: u32) -> Option<PhysicalDriveInfo> {
    let handle = open_physical_drive(drive_index, 0)?;

    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };

    let mut out_buf = AlignedBuf::zeroed(1024);
    let mut returned: u32 = 0;

    // SAFETY: el handle es válido, `query` es `STORAGE_PROPERTY_QUERY` y `out_buf` está alineado a 8 bytes.
    let ok = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const _),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(out_buf.as_mut_ptr() as *mut _),
            out_buf.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .is_ok();

    if !ok || (returned as usize) < std::mem::size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return None;
    }

    // SAFETY: `out_buf` está alineado a 8 y `returned >= size_of::<STORAGE_DEVICE_DESCRIPTOR>()`.
    let desc = unsafe { &*(out_buf.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
    let used = &out_buf[..returned as usize];

    let vendor = read_c_string_at(used, desc.VendorIdOffset as usize);
    let product = read_c_string_at(used, desc.ProductIdOffset as usize);
    let model =
        drive_model(&vendor, &product).unwrap_or_else(|| format!("Unidad física {drive_index}"));
    let is_nvme = desc.BusType == BusTypeNvme;
    let bus_type = bus_label(desc.BusType.0).to_string();
    let is_ssd = is_nvme || !has_seek_penalty(&handle);
    let size_bytes = query_drive_capacity(&handle);

    Some(PhysicalDriveInfo {
        drive_index,
        model,
        bus_type,
        is_nvme,
        is_ssd,
        size_bytes,
    })
}

fn has_seek_penalty(handle: &SafeHandle) -> bool {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut returned: u32 = 0;
    // SAFETY: handle válido y estructuras del tamaño correcto.
    let ok = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const _),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(&mut desc as *mut _ as *mut _),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .is_ok();
    if ok && returned as usize >= std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() {
        desc.IncursSeekPenalty
    } else {
        false
    }
}

fn query_drive_capacity(handle: &SafeHandle) -> u64 {
    let mut buf = AlignedBuf::zeroed(256);
    let mut returned: u32 = 0;
    // SAFETY: el handle es válido y `buf` tiene tamaño suficiente para `DISK_GEOMETRY_EX` alineado a 8.
    let ok = unsafe {
        DeviceIoControl(
            handle.raw(),
            IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
            None,
            0,
            Some(buf.as_mut_ptr() as *mut _),
            buf.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .is_ok();

    if ok && (returned as usize) >= std::mem::size_of::<DISK_GEOMETRY_EX>() {
        // SAFETY: `buf` está alineado a 8 y `returned >= size_of::<DISK_GEOMETRY_EX>()`.
        let geom = unsafe { &*(buf.as_ptr() as *const DISK_GEOMETRY_EX) };
        geom.DiskSize.max(0) as u64
    } else {
        0
    }
}

fn read_c_string_at(buf: &[u8], offset: usize) -> String {
    if offset == 0 || offset >= buf.len() {
        return String::new();
    }
    let slice = &buf[offset..];
    let len = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..len]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modelo_sin_repetir_fabricante() {
        assert_eq!(
            drive_model("Samsung", "Samsung SSD 980").as_deref(),
            Some("Samsung SSD 980")
        );
        assert_eq!(
            drive_model("Crucial", "CT1000P3").as_deref(),
            Some("Crucial CT1000P3")
        );
        assert_eq!(drive_model("", ""), None);
        assert_eq!(bus_label(BusTypeNvme.0), "NVMe");
        assert_eq!(bus_label(BusTypeRAID.0), "RAID");
    }
}
