//! Carga dinámica segura de `libmpv-2.dll` vía Win32 (`LoadLibraryExW` + `GetProcAddress`), sin requerir SDK ni
//! `.lib` en tiempo de compilación.

use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::rc::Rc;

use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
    LoadLibraryExW,
};
use windows::core::{PCSTR, PCWSTR};

const MPV_EVENT_NONE: c_int = 0;
const MPV_EVENT_SHUTDOWN: c_int = 1;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_EVENT_IDLE: c_int = 11;
const MPV_EVENT_CLIENT_MESSAGE: c_int = 16;
const MPV_END_FILE_REASON_ERROR: c_int = 4;

type FnMpvCreate = unsafe extern "C" fn() -> *mut c_void;
type FnMpvInitialize = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnMpvTerminateDestroy = unsafe extern "C" fn(*mut c_void);
type FnMpvSetOptionString =
    unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type FnMpvSetPropertyString =
    unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type FnMpvGetPropertyString = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;
type FnMpvFree = unsafe extern "C" fn(*mut c_void);
type FnMpvCommand = unsafe extern "C" fn(*mut c_void, *mut *const c_char) -> c_int;
type FnMpvWaitEvent = unsafe extern "C" fn(*mut c_void, f64) -> *mut RawMpvEvent;
type FnMpvErrorString = unsafe extern "C" fn(c_int) -> *const c_char;

#[repr(C)]
struct RawMpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawMpvEventEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct RawMpvClientMessage {
    num_args: c_int,
    args: *const *const c_char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpvEvent {
    None,
    Shutdown,
    EndFile(Option<String>),
    FileLoaded,
    Idle,
    ClientMessage(Vec<String>),
    Other(i32),
}

struct MpvVtable {
    module: HMODULE,
    create: FnMpvCreate,
    initialize: FnMpvInitialize,
    terminate_destroy: FnMpvTerminateDestroy,
    set_option_string: FnMpvSetOptionString,
    set_property_string: FnMpvSetPropertyString,
    get_property_string: FnMpvGetPropertyString,
    free: FnMpvFree,
    command: FnMpvCommand,
    wait_event: FnMpvWaitEvent,
    error_string: FnMpvErrorString,
}

impl Drop for MpvVtable {
    fn drop(&mut self) {
        // SAFETY: `module` fue devuelto por `LoadLibraryExW` y se libera una sola vez en `Drop`.
        unsafe {
            let _ = FreeLibrary(self.module);
        }
    }
}

#[derive(Clone)]
pub struct MpvLibrary {
    api: Rc<MpvVtable>,
}

impl MpvLibrary {
    /// Carga `libmpv-2.dll` buscando de forma segura en la carpeta del ejecutable.
    pub fn load_from_app_dir() -> Result<Self, String> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));

        let dll_path = match exe_dir {
            Some(dir) => dir.join("libmpv-2.dll"),
            None => Path::new("libmpv-2.dll").to_path_buf(),
        };

        if !dll_path.is_file() {
            return Err(format!(
                "No se encontró libmpv-2.dll en: {}",
                dll_path.display()
            ));
        }

        let wide: Vec<u16> = OsStr::new(&dll_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let flags = LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS;

        // SAFETY: `wide` termina en NUL y apunta a la ruta verificada de `libmpv-2.dll`.
        let module = unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, flags) }
            .map_err(|e| format!("No se pudo cargar libmpv-2.dll: {e}"))?;

        let vtable = build_vtable(module)?;
        Ok(Self {
            api: Rc::new(vtable),
        })
    }

    pub fn create_with_options(&self, options: &[(&str, &str)]) -> Result<MpvHandle, String> {
        // SAFETY: función C sin estado previo de `libmpv-2.dll`.
        let ctx = unsafe { (self.api.create)() };
        if ctx.is_null() {
            return Err("mpv_create devolvió un puntero nulo".into());
        }

        let handle = MpvHandle {
            ctx,
            api: Rc::clone(&self.api),
        };

        for (key, val) in options {
            handle.set_option_string(key, val)?;
        }

        // SAFETY: `handle.ctx` es un contexto válido recién creado y configurado.
        let status = unsafe { (self.api.initialize)(handle.ctx) };
        if status < 0 {
            return Err(handle.format_error(status));
        }

        Ok(handle)
    }
}

pub struct MpvHandle {
    ctx: *mut c_void,
    api: Rc<MpvVtable>,
}

impl Drop for MpvHandle {
    fn drop(&mut self) {
        if !self.ctx.is_null() {
            // SAFETY: `self.ctx` pertenece exclusivamente a este `MpvHandle` y se destruye una vez.
            unsafe {
                (self.api.terminate_destroy)(self.ctx);
            }
            self.ctx = std::ptr::null_mut();
        }
    }
}

impl MpvHandle {
    fn set_option_string(&self, name: &str, value: &str) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|_| "Nombre de opción inválido".to_string())?;
        let c_val = CString::new(value).map_err(|_| "Valor de opción inválido".to_string())?;
        // SAFETY: `self.ctx` es válido y las cadenas están terminadas en NUL.
        let status =
            unsafe { (self.api.set_option_string)(self.ctx, c_name.as_ptr(), c_val.as_ptr()) };
        if status < 0 {
            Err(self.format_error(status))
        } else {
            Ok(())
        }
    }

    pub fn set_property_string(&self, name: &str, value: &str) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|_| "Nombre de propiedad inválido".to_string())?;
        let c_val = CString::new(value).map_err(|_| "Valor de propiedad inválido".to_string())?;
        // SAFETY: `self.ctx` está inicializado y los punteros son cadenas C válidas.
        let status =
            unsafe { (self.api.set_property_string)(self.ctx, c_name.as_ptr(), c_val.as_ptr()) };
        if status < 0 {
            Err(self.format_error(status))
        } else {
            Ok(())
        }
    }

    pub fn get_property_string(&self, name: &str) -> Option<String> {
        let c_name = CString::new(name).ok()?;
        // SAFETY: `self.ctx` está inicializado y `c_name` termina en NUL.
        let raw = unsafe { (self.api.get_property_string)(self.ctx, c_name.as_ptr()) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: `mpv_get_property_string` devuelve una cadena C válida terminada en NUL.
        let result = unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `raw` fue asignado por libmpv y debe liberarse con `mpv_free`.
        unsafe { (self.api.free)(raw.cast()) };
        Some(result)
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let c_args: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "El argumento de comando contiene bytes NUL".to_string())?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());

        // SAFETY: `ptrs` termina en puntero nulo y todos los `CString` viven durante la llamada.
        let status = unsafe { (self.api.command)(self.ctx, ptrs.as_mut_ptr()) };
        if status < 0 {
            Err(self.format_error(status))
        } else {
            Ok(())
        }
    }

    pub fn wait_event(&self, timeout_secs: f64) -> MpvEvent {
        // SAFETY: `self.ctx` es válido y el puntero devuelto es propiedad interna de libmpv hasta la siguiente espera.
        let ev_ptr = unsafe { (self.api.wait_event)(self.ctx, timeout_secs) };
        if ev_ptr.is_null() {
            return MpvEvent::None;
        }

        // SAFETY: `ev_ptr` apunta a una estructura `mpv_event` válida devuelta por `mpv_wait_event`.
        let ev = unsafe { &*ev_ptr };
        match ev.event_id {
            MPV_EVENT_NONE => MpvEvent::None,
            MPV_EVENT_SHUTDOWN => MpvEvent::Shutdown,
            MPV_EVENT_END_FILE => MpvEvent::EndFile(self.read_end_file_error(ev.data)),
            MPV_EVENT_FILE_LOADED => MpvEvent::FileLoaded,
            MPV_EVENT_IDLE => MpvEvent::Idle,
            MPV_EVENT_CLIENT_MESSAGE => MpvEvent::ClientMessage(read_client_message(ev.data)),
            other => MpvEvent::Other(other),
        }
    }

    fn read_end_file_error(&self, data: *mut c_void) -> Option<String> {
        if data.is_null() {
            return None;
        }
        // SAFETY: en `MPV_EVENT_END_FILE`, `data` apunta a `mpv_event_end_file`.
        let info = unsafe { &*(data.cast::<RawMpvEventEndFile>()) };
        if info.reason == MPV_END_FILE_REASON_ERROR && info.error < 0 {
            Some(self.format_error(info.error))
        } else {
            None
        }
    }

    fn format_error(&self, code: c_int) -> String {
        // SAFETY: `mpv_error_string` siempre devuelve una cadena estática C válida.
        let ptr = unsafe { (self.api.error_string)(code) };
        if ptr.is_null() {
            format!("Error libmpv ({code})")
        } else {
            // SAFETY: cadena C estática terminada en NUL.
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }
    }
}

fn read_client_message(data: *mut c_void) -> Vec<String> {
    if data.is_null() {
        return Vec::new();
    }
    // SAFETY: en `MPV_EVENT_CLIENT_MESSAGE`, `data` apunta a `mpv_event_client_message`.
    let msg = unsafe { &*(data.cast::<RawMpvClientMessage>()) };
    if msg.args.is_null() || msg.num_args <= 0 {
        return Vec::new();
    }

    let count = (msg.num_args as usize).min(16);
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        // SAFETY: `idx < count <= num_args` dentro del arreglo devuelto por libmpv.
        let arg_ptr = unsafe { *msg.args.add(idx) };
        if !arg_ptr.is_null() {
            // SAFETY: cada entrada no nula de `args` es una cadena C terminada en NUL.
            out.push(
                unsafe { CStr::from_ptr(arg_ptr) }
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    out
}

/// SAFETY: `T` debe coincidir exactamente con la firma ABI C exportada por `symbol`.
unsafe fn load_sym<T>(module: HMODULE, symbol: &[u8]) -> Result<T, String> {
    // SAFETY: `symbol` termina en NUL y `module` es un `HMODULE` cargado válido.
    let addr = unsafe { GetProcAddress(module, PCSTR(symbol.as_ptr())) }.ok_or_else(|| {
        let name = String::from_utf8_lossy(symbol);
        format!("Falta el símbolo {name} en libmpv-2.dll")
    })?;
    // SAFETY: el llamador garantiza que la firma de función `T` coincide con el símbolo exportado.
    Ok(unsafe { std::mem::transmute_copy(&addr) })
}

fn build_vtable(module: HMODULE) -> Result<MpvVtable, String> {
    let loaded = (|| -> Result<MpvVtable, String> {
        // SAFETY: firmas estándar de `mpv/client.h` en `libmpv-2.dll` (x64 ABI).
        unsafe {
            Ok(MpvVtable {
                module,
                create: load_sym(module, b"mpv_create\0")?,
                initialize: load_sym(module, b"mpv_initialize\0")?,
                terminate_destroy: load_sym(module, b"mpv_terminate_destroy\0")?,
                set_option_string: load_sym(module, b"mpv_set_option_string\0")?,
                set_property_string: load_sym(module, b"mpv_set_property_string\0")?,
                get_property_string: load_sym(module, b"mpv_get_property_string\0")?,
                free: load_sym(module, b"mpv_free\0")?,
                command: load_sym(module, b"mpv_command\0")?,
                wait_event: load_sym(module, b"mpv_wait_event\0")?,
                error_string: load_sym(module, b"mpv_error_string\0")?,
            })
        }
    })();

    if loaded.is_err() {
        // SAFETY: si falló la resolución de símbolos, liberamos `module` inmediatamente.
        unsafe {
            let _ = FreeLibrary(module);
        }
    }
    loaded
}
