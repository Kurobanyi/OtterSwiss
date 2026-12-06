//! Ventana hija Win32 nativa (`WS_CHILD`) incrustada dentro de Dioxus Desktop para alojar el lienzo GPU de `mpv`.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_OWNDC, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos,
    GetWindowRect, HWND_TOP, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WNDCLASSEXW, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
};
use windows::core::PCWSTR;

const CLASS_NAME: &str = "OtterSwissPlayerVideoStage";
static REGISTERED_CLASS: OnceLock<Result<(), String>> = OnceLock::new();

pub struct VideoChildWindow {
    hwnd_raw: isize,
}

impl VideoChildWindow {
    /// Crea la superficie hija Win32 sobre `parent_hwnd` lista para pasarse a `mpv` vía `--wid`.
    pub fn create(
        parent_hwnd: isize,
        phys_w: u32,
        phys_h: u32,
        scale_factor: f64,
        top_css: f64,
        bot_css: f64,
    ) -> Result<Self, String> {
        ensure_window_class()?;
        let parent = HWND(parent_hwnd as *mut core::ffi::c_void);
        let class_w = to_wide_nul(CLASS_NAME);
        let (y, h) = compute_stage_bounds(phys_h, scale_factor, top_css, bot_css);

        // SAFETY: `GetModuleHandleW(None)` obtiene el HINSTANCE del ejecutable actual.
        let hinst: HINSTANCE = unsafe { GetModuleHandleW(None) }
            .map_err(|e| format!("Error obteniendo HINSTANCE: {e}"))?
            .into();

        let wnd_style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
        // SAFETY: `class_w` termina en NUL y `parent` es el HWND válido de la ventana Dioxus.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_w.as_ptr()),
                PCWSTR::null(),
                wnd_style,
                0,
                y,
                phys_w.max(1) as i32,
                h,
                Some(parent),
                None,
                Some(hinst),
                None,
            )
        }
        .map_err(|e| format!("No se pudo crear la ventana de video: {e}"))?;

        let child = Self {
            hwnd_raw: hwnd.0 as isize,
        };
        child.sync_rect(phys_w, phys_h, scale_factor, top_css, bot_css);
        Ok(child)
    }

    pub fn raw_wid(&self) -> isize {
        self.hwnd_raw
    }

    /// Ajusta el tamaño y la posición Z sobre el WebView exactamente entre la barra superior y el dock inferior.
    pub fn sync_rect(
        &self,
        phys_w: u32,
        phys_h: u32,
        scale_factor: f64,
        top_css: f64,
        bot_css: f64,
    ) {
        let hwnd = HWND(self.hwnd_raw as *mut core::ffi::c_void);
        let (y, h) = compute_stage_bounds(phys_h, scale_factor, top_css, bot_css);
        let w = phys_w.max(1) as i32;
        // SAFETY: `hwnd` es la ventana hija viva de este `VideoChildWindow` y `HWND_TOP` la mantiene visible.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                0,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    /// Oculta o muestra la superficie hija (necesario cuando la UI muestra un diálogo modal por encima).
    pub fn set_visible(&self, visible: bool) {
        let hwnd = HWND(self.hwnd_raw as *mut core::ffi::c_void);
        let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        // SAFETY: `hwnd` es la ventana hija viva de este `VideoChildWindow`.
        unsafe {
            let _ = ShowWindow(hwnd, cmd);
        }
    }
}

/// UI-26: devuelve las coordenadas del cursor si está dentro de la ventana `hwnd_raw`.
/// Se usa en el bucle del reproductor porque `VideoChildWindow` (`HWND_TOP`) intercepta los eventos del ratón.
#[must_use]
pub fn cursor_inside_window(hwnd_raw: isize) -> Option<(i32, i32)> {
    if hwnd_raw == 0 {
        return None;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let mut pt = POINT::default();
    let mut rect = RECT::default();
    // SAFETY: `pt` y `rect` son estructuras locales válidas y `hwnd` es el HWND vivo de la ventana principal.
    let ok =
        unsafe { GetCursorPos(&raw mut pt).is_ok() && GetWindowRect(hwnd, &raw mut rect).is_ok() };
    if ok && pt.x >= rect.left && pt.x <= rect.right && pt.y >= rect.top && pt.y <= rect.bottom {
        Some((pt.x, pt.y))
    } else {
        None
    }
}

impl Drop for VideoChildWindow {
    fn drop(&mut self) {
        if self.hwnd_raw != 0 {
            let hwnd = HWND(self.hwnd_raw as *mut core::ffi::c_void);
            // SAFETY: destruye la ventana hija en el hilo propietario al desmontar la vista.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            self.hwnd_raw = 0;
        }
    }
}

fn compute_stage_bounds(phys_h: u32, scale: f64, top_css: f64, bot_css: f64) -> (i32, i32) {
    let s = scale.max(1.0);
    let top_px = (top_css * s).round() as i32;
    let bot_px = (bot_css * s).round() as i32;
    let stage_h = (phys_h as i32 - top_px - bot_px).max(1);
    (top_px, stage_h)
}

fn ensure_window_class() -> Result<(), String> {
    REGISTERED_CLASS
        .get_or_init(|| {
            let class_w = to_wide_nul(CLASS_NAME);
            // SAFETY: `GetModuleHandleW(None)` devuelve el módulo actual del proceso.
            let hinst: HINSTANCE = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("Error HINSTANCE: {e}"))?
                .into();

            let mut wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(video_stage_wndproc),
                hInstance: hinst,
                lpszClassName: PCWSTR(class_w.as_ptr()),
                ..Default::default()
            };
            wc.style = CS_HREDRAW | CS_VREDRAW | CS_OWNDC;

            // SAFETY: `wc` está inicializado con tamaño válido y `class_w` terminado en NUL.
            let atom = unsafe { RegisterClassExW(&wc) };
            if atom == 0 {
                return Err("No se pudo registrar la clase Win32 del lienzo de video".into());
            }
            Ok(())
        })
        .clone()
}

unsafe extern "system" fn video_stage_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: reenvía todos los mensajes al procedimiento estándar de Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
