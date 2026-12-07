//! Saves progress (settings, stats, achievements, daily crowns, the game in
//! progress) as JSON in the user's data folder.

use aurora_core::progress::Progress;
use aurora_core::Game;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The game in progress, kept so it can be resumed after closing the app.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saved {
    pub game: Game,
    pub elapsed: f64,
    /// id of the daily challenge or event stage being played
    pub daily: Option<String>,
    pub started: bool,
    #[serde(default)]
    pub initial: Option<Game>,
    #[serde(default)]
    pub round: u32,
    #[serde(default)]
    pub carry: i32,
    /// the solver showed moves in this deal (no rewards)
    #[serde(default)]
    pub solver_used: bool,
    /// skill feats so far (skill awards)
    #[serde(default)]
    pub feats: aurora_core::feats::Feats,
}

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("AURORA_DATA_DIR") {
        return PathBuf::from(p);
    }
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            return PathBuf::from(a).join("Aurora Solitaire");
        }
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("aurora-solitaire");
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".local/share/aurora-solitaire");
    }
    PathBuf::from(".")
}

fn file() -> PathBuf {
    data_dir().join("progress.json")
}

pub fn load() -> Progress {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(p: &Progress) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string(p) {
        // write then rename, so a crash never leaves a half-written file
        let tmp = dir.join("progress.json.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, file());
        }
    }
}

pub fn saved_game(p: &Progress) -> Option<Saved> {
    p.saved.clone().and_then(|v| serde_json::from_value(v).ok())
}

pub fn set_saved(p: &mut Progress, s: Option<&Saved>) {
    p.saved = s.and_then(|s| serde_json::to_value(s).ok());
}
