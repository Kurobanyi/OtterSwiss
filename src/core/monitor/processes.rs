//! Muestreo eficiente de procesos (CPU %, RAM y tasas de disco) sin generar carga apreciable en reposo.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    GetProcessIoCounters, GetProcessTimes, GetSystemTimes, IO_COUNTERS, OpenProcess,
    PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

use crate::core::monitor::ProcessSnapshot;
use crate::core::monitor::protect::is_critical_system_process;

#[derive(Clone)]
struct ProcessPreviousSample {
    cpu_time_100ns: u64,
    disk_io_total_bytes: u64,
}

/// Mantiene la muestra de tiempo previa para calcular el delta de CPU y tasas de disco en cada refresco.
pub struct ProcessCpuCache {
    system_time_100ns: u64,
    timestamp: Instant,
    entries: HashMap<u32, ProcessPreviousSample>,
}

impl Default for ProcessCpuCache {
    fn default() -> Self {
        Self {
            system_time_100ns: read_total_system_time(),
            timestamp: Instant::now(),
            entries: HashMap::new(),
        }
    }
}

/// Toma una fotografía completa de los procesos en ejecución calculando el porcentaje de CPU y tasas de disco.
pub fn collect_processes_snapshot(cache: &mut ProcessCpuCache) -> Vec<ProcessSnapshot> {
    let now = Instant::now();
    let current_sys_time = read_total_system_time();
    let delta_sys_time = current_sys_time.saturating_sub(cache.system_time_100ns);
    let delta_secs = now.duration_since(cache.timestamp).as_secs_f64().max(0.1);

    let raw_entries = enumerate_running_processes();
    let mut new_entries = HashMap::with_capacity(raw_entries.len());
    let mut result = Vec::with_capacity(raw_entries.len());

    for (pid, name) in raw_entries {
        let (proc_time, mem_bytes, disk_total, exe_path) = inspect_process_metrics(pid);

        let cpu_percent = if delta_sys_time > 0 {
            if let Some(prev) = cache.entries.get(&pid) {
                let delta_proc = proc_time.saturating_sub(prev.cpu_time_100ns);
                ((delta_proc as f64 / delta_sys_time as f64) * 100.0).clamp(0.0, 100.0) as f32
            } else {
                0.0
            }
        } else {
            0.0
        };

        let disk_io_rate_bytes_sec = if let Some(prev) = cache.entries.get(&pid) {
            let delta_bytes = disk_total.saturating_sub(prev.disk_io_total_bytes);
            (delta_bytes as f64 / delta_secs) as u64
        } else {
            0
        };

        new_entries.insert(
            pid,
            ProcessPreviousSample {
                cpu_time_100ns: proc_time,
                disk_io_total_bytes: disk_total,
            },
        );

        let is_critical = is_critical_system_process(pid, &name);

        result.push(ProcessSnapshot {
            pid,
            name,
            exe_path,
            cpu_percent,
            memory_working_set_bytes: mem_bytes,
            disk_io_rate_bytes_sec,
            is_critical,
        });
    }

    cache.system_time_100ns = current_sys_time;
    cache.timestamp = now;
    cache.entries = new_entries;

    result.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.memory_working_set_bytes.cmp(&a.memory_working_set_bytes))
    });

    result
}

fn enumerate_running_processes() -> Vec<(u32, String)> {
    // SAFETY: se toma una instantánea ligera de procesos activos con ToolHelp32.
    let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        Ok(handle) => handle,
        Err(_) => return Vec::new(),
    };

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    let mut processes = Vec::with_capacity(256);
    // SAFETY: `snapshot` es válido y `entry` tiene su tamaño inicializado.
    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            // SAFETY: `szExeFile` es un arreglo NUL-terminated devuelto por Process32First/Next.
            let name = unsafe { from_wide_ptr(entry.szExeFile.as_ptr()) };
            if !name.is_empty() {
                processes.push((entry.th32ProcessID, name));
            }
            // SAFETY: llamada iterativa sobre la misma instantánea viva.
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }

    // SAFETY: cierre del descriptor de la instantánea de procesos.
    unsafe {
        let _ = CloseHandle(snapshot);
    };
    processes
}

fn inspect_process_metrics(pid: u32) -> (u64, u64, u64, Option<PathBuf>) {
    if pid <= 4 {
        return (0, 0, 0, None);
    }

    // SAFETY: consulta no invasiva con derechos mínimos de información limitada.
    let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => h,
        Err(_) => return (0, 0, 0, None),
    };

    let cpu_time = read_process_cpu_time(handle);
    let mem_bytes = read_process_memory(handle);
    let disk_bytes = read_process_disk_io(handle);
    let exe_path = read_process_path(handle);

    // SAFETY: liberación del handle abierto para el proceso.
    unsafe {
        let _ = CloseHandle(handle);
    };

    (cpu_time, mem_bytes, disk_bytes, exe_path)
}

fn read_process_cpu_time(handle: HANDLE) -> u64 {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();

    // SAFETY: punteros válidos hacia variables locales para recibir los tiempos de CPU.
    let ok = unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
        .is_ok();
    if ok {
        filetime_to_u64(&kernel).saturating_add(filetime_to_u64(&user))
    } else {
        0
    }
}

fn read_process_memory(handle: HANDLE) -> u64 {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };

    // SAFETY: estructura inicializada con su longitud exacta en bytes.
    let ok = unsafe {
        GetProcessMemoryInfo(
            handle,
            &mut counters as *mut _ as *mut _,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
    }
    .is_ok();

    if ok {
        counters.WorkingSetSize as u64
    } else {
        0
    }
}

fn read_process_disk_io(handle: HANDLE) -> u64 {
    let mut io = IO_COUNTERS::default();
    // SAFETY: `handle` válido y puntero a `IO_COUNTERS` de salida.
    let ok = unsafe { GetProcessIoCounters(handle, &mut io) }.is_ok();
    if ok {
        io.ReadTransferCount.saturating_add(io.WriteTransferCount)
    } else {
        0
    }
}

fn read_process_path(handle: HANDLE) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;

    // SAFETY: búfer de longitud fija 1024 con formato estándar de nombre nativo.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    }
    .is_ok();

    if ok && size > 0 {
        // SAFETY: `buf` contiene `size` caracteres UTF-16 válidos.
        let slice = unsafe { std::slice::from_raw_parts(buf.as_ptr(), size as usize) };
        let path_str = String::from_utf16_lossy(slice);
        Some(PathBuf::from(path_str))
    } else {
        None
    }
}

fn read_total_system_time() -> u64 {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();

    // SAFETY: consulta global de tiempos del kernel y modo usuario del sistema.
    let ok = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok();
    if ok {
        filetime_to_u64(&kernel).saturating_add(filetime_to_u64(&user))
    } else {
        0
    }
}

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

/// SAFETY: `ptr` debe apuntar a una cadena UTF-16 terminada en NUL.
unsafe fn from_wide_ptr(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    // SAFETY: el llamador garantiza que `ptr` es no nulo y apunta a una cadena UTF-16 terminada en NUL.
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        String::from_utf16_lossy(slice)
    }
}
