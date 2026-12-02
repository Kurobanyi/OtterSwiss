//! Gestión de la lista de reproducción retro (M3U / ordenación / barajado / persistencia).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::cli::AUDIO_EXTENSIONS;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackItem {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub duration_secs: f64,
}

impl TrackItem {
    pub fn from_path(path: &Path) -> Self {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Pista".to_string());

        let (artist, title) = match stem.split_once(" - ") {
            Some((a, t)) => (a.trim().to_string(), t.trim().to_string()),
            None => (String::new(), stem),
        };

        Self {
            path: path.to_path_buf(),
            title,
            artist,
            duration_secs: 0.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistState {
    pub tracks: Vec<TrackItem>,
    pub current_idx: Option<usize>,
    pub shuffle: bool,
    pub repeat: bool,
}

impl PlaylistState {
    pub fn add_path(&mut self, path: &Path) {
        if path.is_file() && is_supported_audio(path) {
            self.tracks.push(TrackItem::from_path(path));
            if self.current_idx.is_none() {
                self.current_idx = Some(0);
            }
        } else if path.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() && is_supported_audio(&p) {
                        self.tracks.push(TrackItem::from_path(&p));
                    }
                }
            }
            if self.current_idx.is_none() && !self.tracks.is_empty() {
                self.current_idx = Some(0);
            }
        }
    }

    pub fn next_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            return None;
        }
        let cur = self.current_idx.unwrap_or(0);
        if self.shuffle {
            let next = (cur + 3) % self.tracks.len();
            Some(next)
        } else if cur + 1 < self.tracks.len() {
            Some(cur + 1)
        } else if self.repeat {
            Some(0)
        } else {
            None
        }
    }

    pub fn prev_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            return None;
        }
        let cur = self.current_idx.unwrap_or(0);
        if self.shuffle {
            let prev = if cur >= 3 {
                cur - 3
            } else {
                self.tracks.len().saturating_sub(1)
            };
            Some(prev)
        } else if cur > 0 {
            Some(cur - 1)
        } else if self.repeat {
            Some(self.tracks.len().saturating_sub(1))
        } else {
            Some(0)
        }
    }

    pub fn remove_at(&mut self, idx: usize) {
        if idx < self.tracks.len() {
            self.tracks.remove(idx);
            if let Some(cur) = self.current_idx
                && cur >= self.tracks.len()
            {
                self.current_idx = self.tracks.len().checked_sub(1);
            }
        }
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current_idx = None;
    }
}

fn is_supported_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|ext| AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn audio_prefs_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("OtterSwiss").join("audio_prefs.json"))
}

pub fn load_playlist_cache() -> PlaylistState {
    let Some(path) = audio_prefs_path() else {
        return PlaylistState::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return PlaylistState::default();
    };
    serde_json::from_slice::<PlaylistState>(&bytes).unwrap_or_default()
}

pub fn save_playlist_cache(state: &PlaylistState) {
    let Some(path) = audio_prefs_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec_pretty(state) {
        let _ = fs::write(&path, json);
    }
}
