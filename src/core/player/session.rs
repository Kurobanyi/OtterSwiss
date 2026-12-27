//! Estado local de sesión del reproductor: catálogo de pistas (`track-list` de `mpv`),
//! validación de subtítulos externos e historial local de reanudación (`player_history.json`).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const MAX_HISTORY_ENTRIES: usize = 100;
const MIN_RESUME_SECS: f64 = 10.0;
const MAX_RESUME_RATIO: f64 = 0.95;
const MAX_HISTORY_BYTES: usize = 256 * 1024;
const SUPPORTED_SUB_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrack {
    pub id: i64,
    pub label: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackCatalog {
    pub audio: Vec<MediaTrack>,
    pub subs: Vec<MediaTrack>,
    pub current_aid: String,
    pub current_sid: String,
}

#[derive(Debug, Deserialize)]
struct RawMpvTrack {
    id: Option<i64>,
    #[serde(rename = "type")]
    kind: Option<String>,
    title: Option<String>,
    lang: Option<String>,
    codec: Option<String>,
    selected: Option<bool>,
}

/// Parsea el JSON de la propiedad `track-list` de `mpv` en listas legibles de audio y subtítulos.
#[must_use]
pub fn parse_mpv_tracks(track_list_json: &str) -> TrackCatalog {
    let Ok(raw_list) = serde_json::from_str::<Vec<RawMpvTrack>>(track_list_json) else {
        return TrackCatalog::default();
    };

    let mut catalog = TrackCatalog {
        current_aid: "auto".to_string(),
        current_sid: "no".to_string(),
        ..TrackCatalog::default()
    };

    for track in raw_list {
        let Some(id) = track.id.filter(|&v| v > 0) else {
            continue;
        };
        let Some(kind) = track.kind.as_deref() else {
            continue;
        };
        let selected = track.selected.unwrap_or(false);
        let label = format_track_label(
            id,
            kind,
            track.lang.as_deref(),
            track.title.as_deref(),
            track.codec.as_deref(),
        );
        let item = MediaTrack {
            id,
            label,
            selected,
        };
        match kind {
            "audio" => {
                if selected {
                    catalog.current_aid = id.to_string();
                }
                catalog.audio.push(item);
            }
            "sub" => {
                if selected {
                    catalog.current_sid = id.to_string();
                }
                catalog.subs.push(item);
            }
            _ => {}
        }
    }

    catalog
}

fn format_track_label(
    id: i64,
    kind: &str,
    lang: Option<&str>,
    title: Option<&str>,
    codec: Option<&str>,
) -> String {
    let clean_lang = lang.map(str::trim).filter(|s| !s.is_empty());
    let clean_title = title.map(str::trim).filter(|s| !s.is_empty());
    let clean_codec = codec.map(str::trim).filter(|s| !s.is_empty());

    let prefix = if kind == "audio" { "A" } else { "S" };
    match (clean_lang, clean_title, clean_codec) {
        (Some(l), Some(t), _) => format!("{prefix}{id} · {l} — {t}"),
        (Some(l), None, Some(c)) => format!("{prefix}{id} · {l} ({c})"),
        (Some(l), None, None) => format!("{prefix}{id} · {l}"),
        (None, Some(t), _) => format!("{prefix}{id} · {t}"),
        (None, None, Some(c)) => format!("{prefix}{id} ({c})"),
        (None, None, None) => format!("{prefix}{id}"),
    }
}

/// Comprueba si la ruta corresponde a un archivo de subtítulos admitido por el reproductor.
#[must_use]
pub fn is_supported_subtitle_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| SUPPORTED_SUB_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackEntry {
    pub path: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub updated_epoch: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerHistory {
    pub entries: Vec<PlaybackEntry>,
}

fn normalize_history_key(path: &Path) -> String {
    path.to_string_lossy().trim().to_ascii_lowercase()
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Registra o elimina la posición de reanudación de `path` en memoria (ignora <10 s o >=95 % completado).
pub fn record_playback_position_in(
    history: &mut PlayerHistory,
    path: &Path,
    position_secs: f64,
    duration_secs: f64,
    updated_epoch: u64,
) {
    let key = normalize_history_key(path);
    if key.is_empty() {
        return;
    }
    history
        .entries
        .retain(|item| item.path.to_ascii_lowercase() != key);

    if !position_secs.is_finite() || position_secs < MIN_RESUME_SECS {
        return;
    }
    if duration_secs.is_finite()
        && duration_secs > 0.0
        && position_secs >= duration_secs * MAX_RESUME_RATIO
    {
        return;
    }

    history.entries.push(PlaybackEntry {
        path: path.to_string_lossy().into_owned(),
        position_secs,
        duration_secs: if duration_secs.is_finite() && duration_secs > 0.0 {
            duration_secs
        } else {
            0.0
        },
        updated_epoch,
    });
    history
        .entries
        .sort_by_key(|item| std::cmp::Reverse(item.updated_epoch));
    history.entries.truncate(MAX_HISTORY_ENTRIES);
}

/// Busca una posición válida para reanudar `path`.
#[must_use]
pub fn lookup_resume_position_in(history: &PlayerHistory, path: &Path) -> Option<f64> {
    let key = normalize_history_key(path);
    history
        .entries
        .iter()
        .find(|item| item.path.to_ascii_lowercase() == key)
        .map(|item| item.position_secs)
        .filter(|&secs| secs.is_finite() && secs >= MIN_RESUME_SECS)
}

/// Ruta del historial local (`%LOCALAPPDATA%\OtterSwiss\player_history.json`).
#[must_use]
pub fn player_history_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("OtterSwiss").join("player_history.json"))
}

pub fn load_player_history() -> PlayerHistory {
    let Some(path) = player_history_path() else {
        return PlayerHistory::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return PlayerHistory::default();
    };
    if bytes.len() > MAX_HISTORY_BYTES {
        return PlayerHistory::default();
    }
    serde_json::from_slice::<PlayerHistory>(&bytes).unwrap_or_default()
}

pub fn save_player_history(history: &PlayerHistory) {
    let Some(path) = player_history_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec_pretty(history) {
        let _ = fs::write(&path, json);
    }
}

pub fn lookup_saved_position(path: &Path) -> Option<f64> {
    let history = load_player_history();
    lookup_resume_position_in(&history, path)
}

pub fn save_video_position(path: &Path, position_secs: f64, duration_secs: f64) {
    let mut history = load_player_history();
    record_playback_position_in(
        &mut history,
        path,
        position_secs,
        duration_secs,
        now_unix_secs(),
    );
    save_player_history(&history);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_pistas_audio_y_subtitulos_mpv() {
        let json = r#"[
            {"id":1,"type":"video","codec":"h264","selected":true},
            {"id":1,"type":"audio","lang":"jpn","title":"Original","selected":false},
            {"id":2,"type":"audio","lang":"spa","title":"Latino","selected":true},
            {"id":1,"type":"sub","lang":"spa","title":"Forzados","selected":false},
            {"id":2,"type":"sub","lang":"eng","codec":"ass","selected":true}
        ]"#;
        let cat = parse_mpv_tracks(json);
        assert_eq!(cat.audio.len(), 2);
        assert_eq!(cat.subs.len(), 2);
        assert_eq!(cat.current_aid, "2");
        assert_eq!(cat.current_sid, "2");
        assert_eq!(cat.audio[1].label, "A2 · spa — Latino");
        assert_eq!(cat.subs[1].label, "S2 · eng (ass)");
    }

    #[test]
    fn ignora_json_invalido_en_track_list() {
        let cat = parse_mpv_tracks("no-es-json");
        assert!(cat.audio.is_empty());
        assert!(cat.subs.is_empty());
    }

    #[test]
    fn valida_extensiones_de_subtitulos() {
        assert!(is_supported_subtitle_path(Path::new("movie.srt")));
        assert!(is_supported_subtitle_path(Path::new("anime.ASS")));
        assert!(is_supported_subtitle_path(Path::new("subs.vtt")));
        assert!(!is_supported_subtitle_path(Path::new("script.exe")));
        assert!(!is_supported_subtitle_path(Path::new("video.mkv")));
    }

    #[test]
    fn historial_guarda_reanudacion_y_limpia_al_terminar() {
        let mut hist = PlayerHistory::default();
        let clip = Path::new(r"C:\Videos\Episodio01.mkv");

        // Menos de 10 s no se guarda.
        record_playback_position_in(&mut hist, clip, 6.5, 1200.0, 100);
        assert_eq!(lookup_resume_position_in(&hist, clip), None);

        // Posición intermedia se guarda y se consulta sin sensibilidad a mayúsculas.
        record_playback_position_in(&mut hist, clip, 425.0, 1200.0, 200);
        assert_eq!(
            lookup_resume_position_in(&hist, Path::new(r"c:\videos\episodio01.mkv")),
            Some(425.0)
        );

        // Al llegar al >=95 % se limpia automáticamente.
        record_playback_position_in(&mut hist, clip, 1150.0, 1200.0, 300);
        assert_eq!(lookup_resume_position_in(&hist, clip), None);
    }

    #[test]
    fn historial_respeta_limite_de_entradas() {
        let mut hist = PlayerHistory::default();
        for idx in 0..(MAX_HISTORY_ENTRIES + 15) {
            let p = PathBuf::from(format!(r"C:\Videos\v{idx}.mkv"));
            record_playback_position_in(&mut hist, &p, 45.0, 600.0, idx as u64);
        }
        assert_eq!(hist.entries.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(
            hist.entries.first().map(|e| e.updated_epoch),
            Some((MAX_HISTORY_ENTRIES + 14) as u64)
        );
    }
}
