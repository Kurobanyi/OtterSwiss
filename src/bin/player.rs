//! Punto de entrada del reproductor satélite OtterSwiss (`otterswiss-player.exe`) con ventana propia Dioxus 0.7.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use dioxus::prelude::LaunchBuilder;
use otter_swiss::core::cli::VIDEO_EXTENSIONS;
use otter_swiss::ui::document::player_document_head;
use otter_swiss::ui::i18n::{Lang, strings};
use otter_swiss::ui::theme::Theme;
use otter_swiss::ui::views::player_shell::{PlayerLaunchContext, PlayerShellView};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::PCWSTR;

fn validate_video_path(raw: &OsStr, is_en: bool) -> Result<PathBuf, String> {
    let txt = strings(is_en).multimedia;
    let lossy = raw.to_string_lossy();
    if lossy.is_empty()
        || lossy.contains("://")
        || lossy.starts_with('-')
        || lossy.to_ascii_lowercase().starts_with("edl:")
    {
        return Err(txt.err_local_video_only.into());
    }

    let abs = std::path::absolute(Path::new(raw)).map_err(|e| e.to_string())?;
    if !abs.is_file() {
        return Err((txt.err_file_not_found)(&abs.display()));
    }

    let ext = abs
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !VIDEO_EXTENSIONS.contains(&ext.as_str()) {
        return Err(txt.err_unsupported_video_ext.into());
    }
    Ok(abs)
}

fn show_error_dialog(message: &str, app_title: &str) {
    let title: Vec<u16> = OsStr::new(app_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let body: Vec<u16> = OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `title` y `body` son cadenas UTF-16 terminadas en NUL válidas durante la llamada modal.
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn main() {
    // SAFETY: restringe la búsqueda de DLLs del proceso a rutas seguras del sistema y del directorio de la app.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }

    let lang = Lang::load_persisted();
    let is_en = lang.is_en();
    let txt = strings(is_en).multimedia;

    let Some(arg): Option<OsString> = std::env::args_os().nth(1) else {
        show_error_dialog(txt.err_open_compatible_video, txt.player_title);
        std::process::exit(1);
    };

    let video_path = match validate_video_path(&arg, is_en) {
        Ok(p) => p,
        Err(e) => {
            show_error_dialog(&e, txt.player_title);
            std::process::exit(1);
        }
    };

    let theme = Theme::load_persisted();
    let window_icon = icon_from_memory(include_bytes!("../../assets/brand/logo.png")).ok();
    let file_title = video_path
        .file_name()
        .map(|n| format!("{} — {}", n.to_string_lossy(), txt.player_title))
        .unwrap_or_else(|| txt.player_title.to_string());

    let window = WindowBuilder::new()
        .with_title(file_title)
        .with_decorations(false)
        .with_window_icon(window_icon)
        .with_inner_size(LogicalSize::new(1120.0, 700.0))
        .with_min_inner_size(LogicalSize::new(820.0, 520.0))
        .with_resizable(true);

    let config = Config::new()
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_data_directory(std::env::temp_dir().join("otterswiss-player-webview"))
        .with_background_color(theme.background_rgba())
        .with_custom_head(player_document_head())
        .with_window(window);

    LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(PlayerLaunchContext { video_path })
        .launch(PlayerShellView);
}
