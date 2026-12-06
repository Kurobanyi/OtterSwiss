//! Punto de entrada del reproductor retro de audio OtterSwiss (`otterswiss-audio.exe`) con ventana Dioxus 0.7 propia.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use dioxus::prelude::LaunchBuilder;
use otter_swiss::core::cli::AUDIO_EXTENSIONS;
use otter_swiss::ui::document::audio_document_head;
use otter_swiss::ui::i18n::{Lang, strings};
use otter_swiss::ui::theme::Theme;
use otter_swiss::ui::views::audio_player::{AudioLaunchContext, AudioPlayerView};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
};

fn validate_audio_arg(raw: &OsStr, is_en: bool) -> Result<PathBuf, String> {
    let txt = strings(is_en).multimedia;
    let lossy = raw.to_string_lossy();
    if lossy.is_empty() || lossy.contains("://") || lossy.starts_with('-') {
        return Err(txt.err_invalid_audio_path.into());
    }
    let abs = std::path::absolute(Path::new(raw)).map_err(|e| e.to_string())?;
    if !abs.exists() {
        return Err((txt.err_audio_not_found)(&abs.display()));
    }
    if abs.is_dir() {
        return Ok(abs);
    }
    let ext = abs
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        Ok(abs)
    } else {
        Err((txt.err_unsupported_audio_ext)(&ext))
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

    let (initial_file, arg_error) = match std::env::args_os().nth(1) {
        Some(raw) => match validate_audio_arg(&raw, is_en) {
            Ok(p) => (Some(p), None),
            Err(e) => (None, Some(e)),
        },
        None => (None, None),
    };

    let theme = Theme::load_persisted();
    let window_icon = icon_from_memory(include_bytes!("../../assets/brand/logo.png")).ok();

    let window = WindowBuilder::new()
        .with_title(txt.audio_window_title)
        .with_decorations(false)
        .with_window_icon(window_icon)
        .with_inner_size(LogicalSize::new(540.0, 226.0))
        .with_min_inner_size(LogicalSize::new(520.0, 220.0))
        .with_resizable(true);

    let config = Config::new()
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_data_directory(std::env::temp_dir().join("otterswiss-audio-webview"))
        .with_background_color(theme.background_rgba())
        .with_custom_head(audio_document_head())
        .with_window(window);

    LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(AudioLaunchContext {
            initial_file,
            arg_error,
        })
        .launch(AudioPlayerView);
}
