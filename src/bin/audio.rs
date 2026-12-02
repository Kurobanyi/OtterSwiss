//! Punto de entrada del reproductor retro de audio OtterSwiss (`otterswiss-audio.exe`) con ventana Dioxus 0.7 propia.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use dioxus::prelude::LaunchBuilder;
use otter_swiss::core::cli::AUDIO_EXTENSIONS;
use otter_swiss::ui::document::audio_document_head;
use otter_swiss::ui::theme::Theme;
use otter_swiss::ui::views::audio_player::{AudioLaunchContext, AudioPlayerView};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
};

fn validate_audio_path(raw: &OsStr) -> Option<PathBuf> {
    let lossy = raw.to_string_lossy();
    if lossy.is_empty() || lossy.contains("://") || lossy.starts_with('-') {
        return None;
    }
    let Ok(abs) = std::path::absolute(Path::new(raw)) else {
        return None;
    };
    if !abs.is_file() && !abs.is_dir() {
        return None;
    }
    if abs.is_dir() {
        return Some(abs);
    }
    let ext = abs
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        Some(abs)
    } else {
        None
    }
}

fn main() {
    // SAFETY: restringe la búsqueda de DLLs del proceso a rutas seguras del sistema y del directorio de la app.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }

    let initial_file = std::env::args_os()
        .nth(1)
        .and_then(|a| validate_audio_path(&a));

    let theme = Theme::load_persisted();
    let window_icon = icon_from_memory(include_bytes!("../../assets/brand/logo.png")).ok();

    let window = WindowBuilder::new()
        .with_title("OtterSwiss Audio")
        .with_decorations(false)
        .with_window_icon(window_icon)
        .with_inner_size(LogicalSize::new(490.0, 240.0))
        .with_min_inner_size(LogicalSize::new(450.0, 210.0))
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
        .with_context(AudioLaunchContext { initial_file })
        .launch(AudioPlayerView);
}
