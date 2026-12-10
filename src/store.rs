//! Saves progress (settings, stats, achievements, daily crowns, the game in
//! progress) as JSON in the user's data folder.

use tstrio_core::progress::Progress;
use tstrio_core::Game;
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
    /// Pyramid / TriPeaks: boards in the set (0 in older saves = 1)
    #[serde(default)]
    pub boards: u8,
    /// the solver showed moves in this deal (no rewards)
    #[serde(default)]
    pub solver_used: bool,
    /// skill feats so far (skill awards)
    #[serde(default)]
    pub feats: tstrio_core::feats::Feats,
}

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("TSTRIO_DATA_DIR") {
        return PathBuf::from(p);
    }
    let (dir, old) = dirs();
    if let Some(old) = old {
        // the save folder had the game's working name before 2.2: move it over once
        if !dir.exists() && old.exists() {
            if let Some(parent) = dir.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::rename(&old, &dir).is_err() {
                let _ = std::fs::create_dir_all(&dir);
                if let Ok(rd) = std::fs::read_dir(&old) {
                    for e in rd.flatten() {
                        let _ = std::fs::copy(e.path(), dir.join(e.file_name()));
                    }
                }
            }
        }
    }
    dir
}

/// This build's save folder, and the folder builds before 2.2 used (kept
/// only so their saves are moved over).
fn dirs() -> (PathBuf, Option<PathBuf>) {
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            return (PathBuf::from(&a).join("tstrio"), Some(PathBuf::from(&a).join("Aurora Solitaire")));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(h) = std::env::var("HOME") {
            return (PathBuf::from(h).join("Library/Application Support/tstrio"), None);
        }
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return (PathBuf::from(&x).join("tstrio"), Some(PathBuf::from(&x).join("aurora-solitaire")));
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        let share = PathBuf::from(h).join(".local/share");
        return (share.join("tstrio"), Some(share.join("aurora-solitaire")));
    }
    (PathBuf::from("."), None)
}

fn file() -> PathBuf {
    data_dir().join("progress.json")
}

pub fn load() -> Progress {
    let raw = std::fs::read_to_string(file()).ok();
    let Some(mut p) = raw.as_deref().and_then(|s| serde_json::from_str::<Progress>(s).ok()) else {
        return Progress { system: tstrio_core::progress::SYSTEM, ..Default::default() };
    };
    if p.system < tstrio_core::progress::SYSTEM {
        // one-time reset to the new achievements and levels; keep a copy first
        let backup = data_dir().join("progress-before-reset.json");
        if !backup.exists() {
            let _ = std::fs::write(&backup, raw.unwrap_or_default());
        }
        p.reset_if_old();
        save(&p);
    }
    // the card back once called "aurora" is now "trio"
    if p.settings.back == "aurora" {
        p.settings.back = "trio".into();
    }
    // older saves kept a daily game in the free-play slot: move it to its own
    if p.saved_obj.is_none() && saved_game(&p).is_some_and(|s| s.daily.is_some()) {
        p.saved_obj = p.saved.take();
    }
    p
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

/// The daily challenge or event stage in progress (its own slot).
pub fn saved_obj(p: &Progress) -> Option<Saved> {
    p.saved_obj.clone().and_then(|v| serde_json::from_value(v).ok())
}

pub fn set_saved_obj(p: &mut Progress, s: Option<&Saved>) {
    p.saved_obj = s.and_then(|s| serde_json::to_value(s).ok());
}
