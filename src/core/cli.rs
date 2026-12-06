//! Línea de comandos de OtterSwiss. Los flags se escriben solo aquí: los usan `main.rs`, el relanzamiento elevado
//! (`elevation`), el menú contextual y la UI. Un flag permitido sin manejador ya no puede quedar suelto
//! (así nació SEC-29).

use std::path::{Path, PathBuf};

pub const ELEVATED: &str = "--elevated";
pub const ROLLBACK: &str = "--rollback";
pub const INSTALL_CONTEXT_MENU: &str = "--install-context-menu";
pub const UNINSTALL_CONTEXT_MENU: &str = "--uninstall-context-menu";
pub const EXTRACT: &str = "--extract";
pub const COMPRESS_ZIP: &str = "--compress-zip";
pub const PLAY: &str = "--play";
pub const PLAY_AUDIO: &str = "--music";
pub const EQ_PANEL: &str = "--eq-panel";
pub const EXTRACT_PANEL: &str = "--extract-panel";
pub const VIEWER_3D: &str = "--viewer3d";
pub const PIPE_ARG: &str = "--pipe";
pub const VIDEO_ARG: &str = "--video";
pub const DURATION_MS_ARG: &str = "--duration-ms";
pub const LIST_PROFILES: &str = "--list-profiles";
pub const APPLY_PROFILE: &str = "--apply";
pub const WEEKLY_CLEAN: &str = "--weekly-clean";

/// Extensiones de video soportadas para redirección automática al reproductor satélite.
pub const VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "mkv", "webm", "avi", "mov", "flv", "wmv", "m4v"];

/// Extensiones de audio soportadas para redirección automática al reproductor retro de sonido.
pub const AUDIO_EXTENSIONS: [&str; 10] = [
    "mp3", "flac", "wav", "aac", "m4a", "ogg", "opus", "wma", "alac", "ape",
];

/// Extensiones de malla 3D soportadas para abrir en el visor WebGL2 independiente.
pub const MESH_EXTENSIONS: [&str; 4] = ["obj", "stl", "glb", "gltf"];

/// Flags que se pueden pedir al relanzar la app como administrador. Cada uno tiene su rama en `CliCommand::parse`.
pub const RELAUNCH_FLAGS: &[&str] = &[
    ELEVATED,
    ROLLBACK,
    INSTALL_CONTEXT_MENU,
    UNINSTALL_CONTEXT_MENU,
    EXTRACT,
    COMPRESS_ZIP,
];

/// Lo que pide la línea de comandos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// Revertir todos los cambios y salir (lo llama el desinstalador).
    Rollback,
    InstallContextMenu,
    UninstallContextMenu,
    /// Extraer el archivo indicado en la mini ventana.
    Extract(PathBuf),
    /// Comprimir la ruta indicada a .zip en la mini ventana.
    CompressZip(PathBuf),
    /// Abrir el video indicado en el reproductor satélite.
    Play(PathBuf),
    /// Abrir la canción o carpeta en el reproductor retro de audio.
    PlayAudio(PathBuf),
    /// Ventana flotante del ecualizador de 10 bandas para el reproductor satélite.
    EqPanel {
        pipe: Option<String>,
    },
    /// Ventana flotante del extractor de audio a FLAC para el reproductor satélite.
    ExtractPanel {
        pipe: Option<String>,
        video: Option<PathBuf>,
        duration_ms: u64,
    },
    /// Ventana independiente del visor 3D WebGL2.
    Viewer3D(Option<PathBuf>),
    /// Lista los perfiles disponibles en consola sin abrir ventana.
    ListProfiles,
    /// Aplica un perfil de hardware, preset opt-in o ruta JSON sin abrir ventana.
    ApplyProfile(String),
    /// Ejecuta la limpieza semanal segura (> 24 h, sin Papelera) lanzada por el Programador de tareas.
    WeeklyClean,
    /// Abrir la ventana principal (también con `--elevated`, que solo marca un relanzamiento).
    Gui,
}

impl CliCommand {
    /// `args` sin el nombre del ejecutable. Las rutas llegan del menú contextual entre comillas.
    pub fn parse(args: &[String]) -> Self {
        let has = |flag: &str| args.iter().any(|a| a == flag);
        let value_after = |flag: &str| -> Option<String> {
            let pos = args.iter().position(|a| a == flag)?;
            args.get(pos + 1)
                .map(|p| p.trim().trim_matches('"').to_string())
        };
        let path_after = |flag: &str| value_after(flag).map(PathBuf::from);

        if has(ROLLBACK) {
            Self::Rollback
        } else if has(LIST_PROFILES) {
            Self::ListProfiles
        } else if let Some(profile) = value_after(APPLY_PROFILE) {
            Self::ApplyProfile(profile)
        } else if has(WEEKLY_CLEAN) {
            Self::WeeklyClean
        } else if has(INSTALL_CONTEXT_MENU) {
            Self::InstallContextMenu
        } else if has(UNINSTALL_CONTEXT_MENU) {
            Self::UninstallContextMenu
        } else if has(EQ_PANEL) {
            Self::EqPanel {
                pipe: value_after(PIPE_ARG),
            }
        } else if has(EXTRACT_PANEL) {
            let duration_ms = value_after(DURATION_MS_ARG)
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            Self::ExtractPanel {
                pipe: value_after(PIPE_ARG),
                video: path_after(VIDEO_ARG),
                duration_ms,
            }
        } else if has(VIEWER_3D) {
            Self::Viewer3D(path_after(VIEWER_3D))
        } else if let Some(src) = path_after(EXTRACT) {
            Self::Extract(src)
        } else if let Some(src) = path_after(COMPRESS_ZIP) {
            Self::CompressZip(src)
        } else if let Some(src) = path_after(PLAY) {
            Self::Play(src)
        } else if let Some(src) = path_after(PLAY_AUDIO) {
            Self::PlayAudio(src)
        } else if let Some(mesh_arg) = args.iter().find(|a| is_mesh_path(a)) {
            Self::Viewer3D(Some(PathBuf::from(mesh_arg.trim().trim_matches('"'))))
        } else if let Some(audio_arg) = args.iter().find(|a| is_audio_path(a)) {
            Self::PlayAudio(PathBuf::from(audio_arg.trim().trim_matches('"')))
        } else if let Some(video_arg) = args.iter().find(|a| is_video_path(a)) {
            Self::Play(PathBuf::from(video_arg.trim().trim_matches('"')))
        } else {
            Self::Gui
        }
    }
}

fn is_video_path(raw: &str) -> bool {
    check_ext(raw, &VIDEO_EXTENSIONS)
}

fn is_mesh_path(raw: &str) -> bool {
    check_ext(raw, &MESH_EXTENSIONS)
}

fn is_audio_path(raw: &str) -> bool {
    let clean = raw.trim().trim_matches('"');
    if clean.starts_with('-') || clean.contains("://") {
        return false;
    }
    let p = Path::new(clean);
    if p.is_dir() {
        return true;
    }
    p.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            AUDIO_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

fn check_ext(raw: &str, valid_exts: &[&str]) -> bool {
    let clean = raw.trim().trim_matches('"');
    if clean.starts_with('-') || clean.contains("://") {
        return false;
    }
    Path::new(clean)
        .extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            valid_exts.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cada_flag_de_relanzamiento_tiene_su_rama() {
        for flag in RELAUNCH_FLAGS {
            let cmd = CliCommand::parse(&args(&[flag, r#""C:\datos\a.zip""#]));
            let esperado = match *flag {
                ELEVATED => CliCommand::Gui,
                ROLLBACK => CliCommand::Rollback,
                INSTALL_CONTEXT_MENU => CliCommand::InstallContextMenu,
                UNINSTALL_CONTEXT_MENU => CliCommand::UninstallContextMenu,
                EXTRACT => CliCommand::Extract(PathBuf::from(r"C:\datos\a.zip")),
                COMPRESS_ZIP => CliCommand::CompressZip(PathBuf::from(r"C:\datos\a.zip")),
                other => panic!("flag sin rama: {other}"),
            };
            assert_eq!(cmd, esperado, "{flag}");
        }
    }

    #[test]
    fn sin_ruta_o_sin_flags_abre_la_ventana() {
        assert_eq!(CliCommand::parse(&args(&[])), CliCommand::Gui);
        assert_eq!(CliCommand::parse(&args(&[EXTRACT])), CliCommand::Gui);
        assert_eq!(
            CliCommand::parse(&args(&["--apply-profile"])),
            CliCommand::Gui
        );
    }

    #[test]
    fn paneles_satelite_parsean_sus_parametros() {
        assert_eq!(
            CliCommand::parse(&args(&[EQ_PANEL, PIPE_ARG, r"\\.\pipe\otterswiss_eq_1"])),
            CliCommand::EqPanel {
                pipe: Some(r"\\.\pipe\otterswiss_eq_1".to_string())
            }
        );
        assert_eq!(
            CliCommand::parse(&args(&[
                EXTRACT_PANEL,
                PIPE_ARG,
                r"\\.\pipe\otterswiss_eq_1",
                VIDEO_ARG,
                r#""C:\video\clip.mkv""#,
                DURATION_MS_ARG,
                "90000",
            ])),
            CliCommand::ExtractPanel {
                pipe: Some(r"\\.\pipe\otterswiss_eq_1".to_string()),
                video: Some(PathBuf::from(r"C:\video\clip.mkv")),
                duration_ms: 90_000,
            }
        );
    }

    #[test]
    fn archivo_de_video_detecta_modo_reproductor() {
        assert_eq!(
            CliCommand::parse(&args(&[r#""C:\videos\test.mp4""#])),
            CliCommand::Play(PathBuf::from(r"C:\videos\test.mp4"))
        );
        assert_eq!(
            CliCommand::parse(&args(&["pelicula.mkv"])),
            CliCommand::Play(PathBuf::from("pelicula.mkv"))
        );
    }

    #[test]
    fn archivo_de_audio_detecta_modo_reproductor_retro() {
        assert_eq!(
            CliCommand::parse(&args(&[r#""C:\musica\track.mp3""#])),
            CliCommand::PlayAudio(PathBuf::from(r"C:\musica\track.mp3"))
        );
        assert_eq!(
            CliCommand::parse(&args(&["album.flac"])),
            CliCommand::PlayAudio(PathBuf::from("album.flac"))
        );
    }
}
