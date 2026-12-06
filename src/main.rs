#![windows_subsystem = "windows"]
#![cfg(windows)]

mod startup;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder, icon_from_memory};
use otter_swiss::core::cleaner;
use otter_swiss::core::cli::CliCommand;
use otter_swiss::core::context_menu;
use otter_swiss::core::optimize::profiles;
use otter_swiss::core::rollback::revert_all_changes;
use otter_swiss::ui::App;
use otter_swiss::ui::document::{document_head, player_document_head};
use otter_swiss::ui::i18n::{Lang, strings};
use otter_swiss::ui::theme::Theme;
use otter_swiss::ui::views::eq_panel::EqPanelView;
use otter_swiss::ui::views::extract_panel::ExtractPanelView;
use otter_swiss::ui::views::mini_archive::{MiniArchiveJob, MiniArchiveView};
use otter_swiss::ui::views::viewer3d_panel::Viewer3DPanelView;

enum SatelliteLaunch {
    MiniArchive(MiniArchiveJob),
    EqPanel(CliCommand),
    ExtractPanel(CliCommand),
    Viewer3D(Option<PathBuf>),
}

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let launch = match CliCommand::parse(&args) {
        CliCommand::Rollback => {
            let code = match revert_all_changes() {
                Ok(report) if report.is_complete() => 0,
                Ok(_) => 2,
                Err(_) => 1,
            };
            std::process::exit(code);
        }
        CliCommand::ListProfiles => {
            attach_parent_console();
            let _ = writeln!(std::io::stdout(), "{}", profiles::list_cli_profiles_text());
            return;
        }
        CliCommand::ApplyProfile(target) => {
            attach_parent_console();
            let code = match profiles::apply_cli_profile_arg(&target) {
                Ok(summary) => {
                    let _ = writeln!(
                        std::io::stdout(),
                        "Aplicados: {} | Omitidos: {} | Fallos: {}",
                        summary.applied,
                        summary.skipped,
                        summary.failed.len()
                    );
                    for (id, err) in &summary.failed {
                        let _ = writeln!(std::io::stderr(), "  [Error {id}] {err}");
                    }
                    if summary.failed.is_empty() { 0 } else { 2 }
                }
                Err(e) => {
                    let _ = writeln!(std::io::stderr(), "Error: {e}");
                    1
                }
            };
            std::process::exit(code);
        }
        CliCommand::WeeklyClean => {
            let cancel = AtomicBool::new(false);
            let _ = cleaner::run_full_cleanup_with_progress(24, false, &cancel, None);
            return;
        }
        CliCommand::InstallContextMenu => {
            let _ = context_menu::install();
            return;
        }
        CliCommand::UninstallContextMenu => {
            let _ = context_menu::uninstall();
            return;
        }
        CliCommand::Play(video_path) => {
            delegate_to_binary("otterswiss-player.exe", &video_path);
            return;
        }
        CliCommand::PlayAudio(audio_path) => {
            delegate_to_binary("otterswiss-audio.exe", &audio_path);
            return;
        }
        CliCommand::Extract(src) => {
            Some(SatelliteLaunch::MiniArchive(MiniArchiveJob::extract(src)))
        }
        CliCommand::CompressZip(src) => Some(SatelliteLaunch::MiniArchive(
            MiniArchiveJob::compress_zip(src),
        )),
        cmd @ CliCommand::EqPanel { .. } => Some(SatelliteLaunch::EqPanel(cmd)),
        cmd @ CliCommand::ExtractPanel { .. } => Some(SatelliteLaunch::ExtractPanel(cmd)),
        CliCommand::Viewer3D(path) => Some(SatelliteLaunch::Viewer3D(path)),
        CliCommand::Gui => None,
    };

    let lang = Lang::load_persisted();
    let theme = Theme::load_persisted();
    let en = lang.is_en();
    startup::install_panic_dialog(en);
    if !startup::ensure_webview2(en) {
        std::process::exit(1);
    }

    let window_icon = icon_from_memory(include_bytes!("../assets/brand/logo.png")).ok();
    let base_config = |window: WindowBuilder, data_dir: Option<&str>, use_player_css: bool| {
        let head = if use_player_css {
            player_document_head()
        } else {
            document_head()
        };
        let cfg = Config::new()
            .with_menu(None)
            .with_disable_context_menu(true)
            .with_background_color(theme.background_rgba())
            .with_custom_head(head)
            .with_window(window.with_window_icon(window_icon.clone()));
        match data_dir {
            Some(name) => cfg.with_data_directory(std::env::temp_dir().join(name)),
            None => cfg,
        }
    };

    match launch {
        Some(SatelliteLaunch::MiniArchive(job)) => {
            let window = WindowBuilder::new()
                .with_title(strings(en).shell.window_title_archiver)
                .with_decorations(false)
                .with_inner_size(LogicalSize::new(460.0, 235.0))
                .with_resizable(false);
            dioxus::LaunchBuilder::desktop()
                .with_cfg(base_config(window, None, false))
                .with_context(job)
                .launch(MiniArchiveView);
        }
        Some(SatelliteLaunch::EqPanel(cmd)) => {
            let window = WindowBuilder::new()
                .with_title(strings(en).multimedia.eq_window_title)
                .with_always_on_top(true)
                .with_inner_size(LogicalSize::new(470.0, 275.0))
                .with_resizable(false);
            dioxus::LaunchBuilder::desktop()
                .with_cfg(base_config(window, Some("otterswiss-eq-webview"), true))
                .with_context(cmd)
                .launch(EqPanelView);
        }
        Some(SatelliteLaunch::ExtractPanel(cmd)) => {
            let window = WindowBuilder::new()
                .with_title(strings(en).multimedia.extract_window_title)
                .with_always_on_top(true)
                .with_inner_size(LogicalSize::new(430.0, 235.0))
                .with_resizable(false);
            dioxus::LaunchBuilder::desktop()
                .with_cfg(base_config(
                    window,
                    Some("otterswiss-extract-webview"),
                    true,
                ))
                .with_context(cmd)
                .launch(ExtractPanelView);
        }
        Some(SatelliteLaunch::Viewer3D(path)) => {
            let window = WindowBuilder::new()
                .with_title(strings(en).tools.viewer3d_title)
                .with_decorations(false)
                .with_inner_size(LogicalSize::new(780.0, 560.0))
                .with_min_inner_size(LogicalSize::new(560.0, 420.0))
                .with_resizable(true);
            dioxus::LaunchBuilder::desktop()
                .with_cfg(base_config(
                    window,
                    Some("otterswiss-viewer3d-webview"),
                    false,
                ))
                .with_context(path)
                .launch(Viewer3DPanelView);
        }
        None => {
            let window = WindowBuilder::new()
                .with_title(strings(en).shell.window_title)
                .with_decorations(false)
                .with_inner_size(LogicalSize::new(1180.0, 760.0))
                .with_min_inner_size(LogicalSize::new(960.0, 600.0))
                .with_resizable(true);
            dioxus::LaunchBuilder::desktop()
                .with_cfg(base_config(window, None, false))
                .launch(App);
        }
    }
}

fn delegate_to_binary(bin_name: &str, file_path: &PathBuf) {
    if let Ok(current) = std::env::current_exe()
        && let Some(dir) = current.parent()
    {
        let target_exe = dir.join(bin_name);
        let _ = Command::new(target_exe).arg(file_path).spawn();
    }
}

/// Adjunta la salida estándar a la consola del proceso padre cuando se invoca en modo CLI
/// desde PowerShell o CMD (`windows_subsystem = "windows"`).
fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    // SAFETY: `ATTACH_PARENT_PROCESS` es la constante documentada de Win32 para adjuntar
    // la consola del proceso padre; si no existe consola padre simplemente devuelve 0.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
