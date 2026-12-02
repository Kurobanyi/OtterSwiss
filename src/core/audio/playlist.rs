//! Gestión de la lista de reproducción retro (ordenación / barajado / persistencia).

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
            None => ("OtterSwiss".to_string(), stem),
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
    /// Añade un archivo o carpeta de audio y devuelve el índice de la primera pista lista para sonar.
    pub fn add_and_select(&mut self, path: &Path) -> Option<usize> {
        if path.is_file() && is_supported_audio(path) {
            if let Some(existing) = self.tracks.iter().position(|t| t.path == path) {
                self.current_idx = Some(existing);
                return Some(existing);
            }
            self.tracks.push(TrackItem::from_path(path));
            let idx = self.tracks.len().saturating_sub(1);
            self.current_idx = Some(idx);
            return Some(idx);
        }

        if path.is_dir() {
            let first_new = self.tracks.len();
            if let Ok(entries) = fs::read_dir(path) {
                let mut paths: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && is_supported_audio(p))
                    .collect();
                paths.sort();
                for p in paths {
                    if !self.tracks.iter().any(|t| t.path == p) {
                        self.tracks.push(TrackItem::from_path(&p));
                    }
                }
            }
            if first_new < self.tracks.len() {
                self.current_idx = Some(first_new);
                return Some(first_new);
            }
        }
        self.current_idx
    }

    pub fn next_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            return None;
        }
        let cur = self.current_idx.unwrap_or(0);
        if self.shuffle {
            let step = if self.tracks.len() > 2 { 3 } else { 1 };
            Some((cur + step) % self.tracks.len())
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
            let step = if self.tracks.len() > 2 { 3 } else { 1 };
            Some((cur + self.tracks.len() - (step % self.tracks.len())) % self.tracks.len())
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
    let mut state = serde_json::from_slice::<PlaylistState>(&bytes).unwrap_or_default();
    state.tracks.retain(|t| t.path.is_file());
    if let Some(cur) = state.current_idx
        && cur >= state.tracks.len()
    {
        state.current_idx = state.tracks.len().checked_sub(1);
    }
    state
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
