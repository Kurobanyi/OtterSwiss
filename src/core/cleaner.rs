use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use windows::Win32::UI::Shell::{
    FOLDERID_InternetCache, FOLDERID_LocalAppData, FOLDERID_Windows, SHERB_NOCONFIRMATION,
    SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW,
};
use windows::core::PCWSTR;

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::folders::{known_folder, system32_dir};
use crate::core::platform::safe_fs::{
    canonical_dos_path, delete_verified_empty_dir_under, delete_verified_file_under,
    is_safe_non_root_dir,
};
use crate::core::platform::services::is_service_stopped;
use crate::core::progress::{StepProgress, report_step};

pub const WEEKLY_CLEANUP_TASK_NAME: &str = r"\OtterSwiss\WeeklySafeCleanup";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Cachés de shaders de DirectX y de los drivers de GPU: se regeneran solas al abrir juegos y apps (CLN-08).
const SHADER_CACHE_DIRS: [(&str, &str); 6] = [
    ("Caché de shaders de DirectX", "D3DSCache"),
    ("Caché de shaders NVIDIA (DX)", r"NVIDIA\DXCache"),
    ("Caché de shaders NVIDIA (GL)", r"NVIDIA\GLCache"),
    ("Caché de shaders AMD (DX)", r"AMD\DxCache"),
    ("Caché de shaders AMD (DXC)", r"AMD\DxcCache"),
    ("Caché de shaders AMD (Vulkan)", r"AMD\VkCache"),
];

#[derive(Debug, Clone, Default)]
pub struct CategoryCleanResult {
    pub category: String,
    pub bytes_freed: u64,
    pub files_removed: usize,
    pub skipped_recent_or_locked: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CleanProgress {
    pub current_step: usize,
    pub total_steps: usize,
    pub current_category: String,
    pub percent: u8,
    pub bytes_freed_so_far: u64,
    pub files_removed_so_far: usize,
}

impl StepProgress for CleanProgress {
    fn set_step(&mut self, step: usize, total: usize, label: &str, percent: u8) {
        self.current_step = step;
        self.total_steps = total;
        self.current_category = label.to_string();
        // El 100 % se marca al terminar, después del último paso.
        self.percent = percent.min(99);
    }
}

pub fn clean_temp_directory(
    category_name: &str,
    dir: &Path,
    min_age: Duration,
    cancel: &AtomicBool,
    progress: Option<&Arc<Mutex<CleanProgress>>>,
) -> CategoryCleanResult {
    clean_temp_directory_with_depth(category_name, dir, min_age, 3, cancel, progress)
}

fn clean_temp_directory_with_depth(
    category_name: &str,
    dir: &Path,
    min_age: Duration,
    min_components: usize,
    cancel: &AtomicBool,
    progress: Option<&Arc<Mutex<CleanProgress>>>,
) -> CategoryCleanResult {
    let mut result = CategoryCleanResult {
        category: category_name.to_string(),
        bytes_freed: 0,
        files_removed: 0,
        skipped_recent_or_locked: 0,
        error: None,
    };

    if !dir.exists() {
        return result;
    }

    if !is_safe_non_root_dir(dir, min_components) {
        result.error = Some(format!(
            "Directorio '{}' rechazado: no cumple comprobación no-raíz segura",
            dir.display()
        ));
        return result;
    }

    let root_canon = match canonical_dos_path(dir) {
        Ok(c) => c,
        Err(e) => {
            result.error = Some(format!("No se pudo canonizar '{}': {}", dir.display(), e));
            return result;
        }
    };

    let now = SystemTime::now();
    let mut stack: Vec<(PathBuf, usize)> = vec![(dir.to_path_buf(), 0)];

    while let Some((current_dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if depth > 16 {
            continue;
        }

        let entries = match std::fs::read_dir(&current_dir) {
            Ok(e) => e,
            Err(_) => {
                result.skipped_recent_or_locked += 1;
                continue;
            }
        };

        let mut subdirs = Vec::new();

        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let entry_path = entry.path();
            let file_name = entry.file_name();
            let file_name_lossy = file_name.to_string_lossy();

            if file_name_lossy.eq_ignore_ascii_case("Content.Outlook") {
                result.skipped_recent_or_locked += 1;
                continue;
            }

            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => {
                    result.skipped_recent_or_locked += 1;
                    continue;
                }
            };

            if meta.is_dir() {
                subdirs.push(entry_path);
            } else {
                let file_len = meta.len();
                if !min_age.is_zero() {
                    let modified = meta.modified().unwrap_or(now);
                    let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
                    if age < min_age {
                        result.skipped_recent_or_locked += 1;
                        continue;
                    }
                }

                match delete_verified_file_under(&entry_path, Some(&root_canon)) {
                    Ok(()) => {
                        result.bytes_freed += file_len;
                        result.files_removed += 1;
                        if let Some(p_arc) = progress
                            && let Ok(mut p) = p_arc.lock()
                        {
                            p.bytes_freed_so_far += file_len;
                            p.files_removed_so_far += 1;
                        }
                    }
                    Err(_) => {
                        result.skipped_recent_or_locked += 1;
                    }
                }
            }
        }

        for subdir in subdirs {
            if depth < 16 {
                stack.push((subdir.clone(), depth + 1));
            }
            let _ = delete_verified_empty_dir_under(&subdir, Some(&root_canon));
        }
    }

    result
}

pub fn clean_recycle_bin() -> CategoryCleanResult {
    let mut result = CategoryCleanResult {
        category: "Papelera de reciclaje".into(),
        bytes_freed: 0,
        files_removed: 0,
        skipped_recent_or_locked: 0,
        error: None,
    };

    let mut rb_info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };

    let query = |info: &mut SHQUERYRBINFO| -> Option<(u64, usize)> {
        // SAFETY: la estructura de salida es local y tiene `cbSize` puesto.
        unsafe { SHQueryRecycleBinW(PCWSTR::null(), info) }
            .ok()
            .map(|()| (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as usize))
    };

    let Some((bytes_before, items_before)) = query(&mut rb_info) else {
        result.error = Some("No se pudo consultar la papelera".into());
        return result;
    };
    // Si la papelera ya está vacía, SHEmptyRecycleBinW devuelve E_UNEXPECTED (0x8000FFFF)
    if items_before == 0 && bytes_before == 0 {
        return result;
    }

    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    // SAFETY: sin ventana ni ruta: vacía la Papelera de todas las unidades, sin confirmación ni sonido.
    let hr = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags) };
    if hr.is_err() {
        result.error = Some(format!("Error vaciando papelera: {:?}", hr));
    }

    // Lo liberado es lo que de verdad desapareció, no lo que había antes de intentar.
    let (bytes_after, items_after) = query(&mut rb_info).unwrap_or((bytes_before, items_before));
    result.bytes_freed = bytes_before.saturating_sub(bytes_after);
    result.files_removed = items_before.saturating_sub(items_after);
    result
}

pub fn run_full_cleanup(
    min_age_hours: u64,
    clean_recycle: bool,
    cancel: &AtomicBool,
) -> Vec<CategoryCleanResult> {
    run_full_cleanup_with_progress(min_age_hours, clean_recycle, cancel, None)
}

pub fn run_full_cleanup_with_progress(
    min_age_hours: u64,
    clean_recycle: bool,
    cancel: &AtomicBool,
    progress: Option<&Arc<Mutex<CleanProgress>>>,
) -> Vec<CategoryCleanResult> {
    let mut results = Vec::new();
    let mut skipped_notes: Vec<CategoryCleanResult> = Vec::new();
    let min_age = Duration::from_secs(min_age_hours.saturating_mul(3600));

    // (nombre, ruta, profundidad mínima segura)
    let mut targets: Vec<(&'static str, PathBuf, usize)> = Vec::new();
    if let Some(local_app_data) = known_folder(&FOLDERID_LocalAppData) {
        targets.push(("Temporales de Usuario", local_app_data.join("Temp"), 3));
    }
    if let Some(win_dir) = known_folder(&FOLDERID_Windows) {
        targets.push(("Temporales de Windows", win_dir.join("Temp"), 2));
        // Prefetch no se toca: Windows lo mantiene solo y vaciarlo hace más lentos los próximos arranques.
        // La caché de Windows Update solo se limpia con el servicio y BITS detenidos, para no romper una
        // actualización en curso.
        let wu_idle = is_service_stopped("wuauserv").unwrap_or(false)
            && is_service_stopped("BITS").unwrap_or(false);
        if wu_idle {
            targets.push((
                "Descargas de Windows Update",
                win_dir.join("SoftwareDistribution").join("Download"),
                3,
            ));
        } else {
            skipped_notes.push(CategoryCleanResult {
                category: "Descargas de Windows Update".into(),
                bytes_freed: 0,
                files_removed: 0,
                skipped_recent_or_locked: 0,
                error: Some(
                    "Omitido: Windows Update está activo; se limpiará cuando esté detenido".into(),
                ),
            });
        }
    }
    if let Some(inet_cache) = known_folder(&FOLDERID_InternetCache) {
        targets.push(("Caché de Internet", inet_cache, 3));
    }
    if let Some(local_app_data) = known_folder(&FOLDERID_LocalAppData) {
        for (name, rel) in SHADER_CACHE_DIRS {
            let dir = local_app_data.join(rel);
            if dir.is_dir() {
                targets.push((name, dir, 3));
            }
        }
    }

    let total_steps = targets.len() + usize::from(clean_recycle);
    let update_step = |step: usize, label: &str| report_step(progress, step, total_steps, label);

    for (idx, (cat_name, path, min_comp)) in targets.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return results;
        }
        update_step(idx, cat_name);
        results.push(clean_temp_directory_with_depth(
            cat_name, &path, min_age, min_comp, cancel, progress,
        ));
    }

    if clean_recycle && !cancel.load(Ordering::Relaxed) {
        update_step(total_steps.saturating_sub(1), "Papelera de reciclaje");
        let rb_res = clean_recycle_bin();
        if let Some(p_arc) = progress
            && let Ok(mut p) = p_arc.lock()
        {
            p.bytes_freed_so_far += rb_res.bytes_freed;
            p.files_removed_so_far += rb_res.files_removed;
        }
        results.push(rb_res);
    }

    results.extend(skipped_notes);

    if let Some(p_arc) = progress
        && let Ok(mut p) = p_arc.lock()
    {
        p.current_step = total_steps;
        p.total_steps = total_steps.max(1);
        p.current_category = "Limpieza completada".into();
        p.percent = 100;
    }

    results
}

/// Limpieza de componentes de Windows (`DISM /Online /Cleanup-Image /StartComponentCleanup`): quita versiones
/// reemplazadas del almacén WinSxS. No usa `/ResetBase`, así que las actualizaciones instaladas se pueden
/// seguir desinstalando (CLN-09).
pub fn run_component_cleanup(cancel: &AtomicBool) -> CoreResult<()> {
    elevation::require_elevated("Limpiar componentes de Windows (DISM)")?;
    let dism = system32_dir()
        .ok_or_else(|| CoreError::system_tool_msg("No se pudo localizar System32"))?
        .join("Dism.exe");
    let mut child = Command::new(dism)
        .args([
            "/Online",
            "/Cleanup-Image",
            "/StartComponentCleanup",
            "/Quiet",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| CoreError::system_tool_msg(format!("No se pudo ejecutar DISM: {e}")))?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CoreError::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(CoreError::system_tool_msg(format!(
                    "DISM terminó con código {}",
                    status.code().unwrap_or(-1)
                )));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => {
                return Err(CoreError::system_tool_msg(format!(
                    "No se pudo esperar a DISM: {e}"
                )));
            }
        }
    }
}

/// Indica si la tarea programada semanal de limpieza segura (> 24 h, sin Papelera) existe.
#[must_use]
pub fn is_weekly_cleanup_scheduled() -> bool {
    let Some(schtasks) = system32_dir().map(|d| d.join("schtasks.exe")) else {
        return false;
    };
    Command::new(schtasks)
        .args(["/Query", "/TN", WEEKLY_CLEANUP_TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Crea o elimina la tarea semanal (domingos 03:00) que ejecuta `otter_swiss.exe --weekly-clean`.
pub fn set_weekly_cleanup_schedule(activate: bool) -> CoreResult<()> {
    elevation::require_elevated("Programar limpieza semanal automática")?;
    let schtasks = system32_dir()
        .ok_or_else(|| CoreError::system_tool_msg("No se pudo localizar System32"))?
        .join("schtasks.exe");

    let out = if activate {
        let exe = std::env::current_exe().map_err(CoreError::sys(
            "No se pudo obtener la ruta del ejecutable: ",
        ))?;
        let tr_cmd = format!("\"{}\" {}", exe.display(), crate::core::cli::WEEKLY_CLEAN);
        Command::new(&schtasks)
            .args([
                "/Create",
                "/F",
                "/SC",
                "WEEKLY",
                "/D",
                "SUN",
                "/ST",
                "03:00",
                "/TN",
                WEEKLY_CLEANUP_TASK_NAME,
                "/TR",
                &tr_cmd,
                "/RL",
                "LIMITED",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(CoreError::sys("No se pudo ejecutar schtasks /Create: "))?
    } else {
        Command::new(&schtasks)
            .args(["/Delete", "/F", "/TN", WEEKLY_CLEANUP_TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(CoreError::sys("No se pudo ejecutar schtasks /Delete: "))?
    };

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::system_tool_msg(format!(
            "Error al actualizar la tarea programada semanal: {stderr}"
        )));
    }
    Ok(())
}
