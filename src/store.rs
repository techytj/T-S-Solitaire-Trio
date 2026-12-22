//! Saves progress (settings, stats, achievements, daily crowns, the game in
//! progress) as JSON in the user's data folder.

use tstrio_core::progress::Progress;
use tstrio_core::Game;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Goes up when daily deals are picked differently: a saved daily from before is
/// checked against today's deal.
pub const DEAL_V: u32 = 1;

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
    /// every move so far (see tstrio_core::record), empty in saves before 2.5
    #[serde(default)]
    pub moves: String,
    /// how daily deals were picked when this was dealt (see DEAL_V)
    #[serde(default)]
    pub deal_v: u32,
    #[serde(default)]
    pub round: u32,
    #[serde(default)]
    pub carry: i32,
    /// Pyramid / TriPeaks: boards in the set (0 in older saves = 1)
    #[serde(default)]
    pub boards: u8,
    #[serde(default)]
    pub hints: u32,
    /// the Solver showed moves in this deal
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

#[cfg(not(target_arch = "wasm32"))]
fn file(slot: usize) -> PathBuf {
    data_dir().join(name_of(slot) + ".json")
}

/// Up to this many people can play on one device, each with their own progress.
pub const PLAYERS: usize = 3;

/// Player 1 keeps the name progress had before there were players.
fn name_of(slot: usize) -> String {
    if slot == 0 { "progress".into() } else { format!("progress-{}", slot + 1) }
}

/// Who played last.
pub fn last_player() -> usize {
    let n = read_text("player").and_then(|t| t.trim().parse::<usize>().ok()).unwrap_or(1);
    let slot = n.clamp(1, PLAYERS) - 1;
    if exists(slot) { slot } else { 0 }
}

pub fn remember_player(slot: usize) {
    write_text("player", &(slot + 1).to_string());
}

pub fn exists(slot: usize) -> bool {
    read_text(&name_of(slot)).is_some()
}

#[cfg(not(target_arch = "wasm32"))]
fn read_text(name: &str) -> Option<String> {
    std::fs::read_to_string(data_dir().join(format!("{name}.json"))).ok()
}

/// Written beside it, then swapped in, so a crash never leaves a half-written file.
#[cfg(not(target_arch = "wasm32"))]
fn write_text(name: &str, text: &str) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join(format!("{name}.json.tmp"));
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join(format!("{name}.json")));
    }
}

/// Erases a player's progress for good.
#[cfg(not(target_arch = "wasm32"))]
pub fn remove(slot: usize) {
    let _ = std::fs::remove_file(file(slot));
}

// Web: progress lives in the browser's storage for this site
#[cfg(target_arch = "wasm32")]
fn read_text(name: &str) -> Option<String> {
    crate::web::storage_get(&format!("tstrio.{name}")).filter(|t| !t.is_empty())
}

#[cfg(target_arch = "wasm32")]
fn write_text(name: &str, text: &str) {
    crate::web::storage_set(&format!("tstrio.{name}"), text);
}

#[cfg(target_arch = "wasm32")]
pub fn remove(slot: usize) {
    // (an empty entry counts as none)
    write_text(&name_of(slot), "");
}

pub fn load(slot: usize) -> Progress {
    let raw = read_text(&name_of(slot));
    let Some(mut p) = raw.as_deref().and_then(|s| serde_json::from_str::<Progress>(s).ok()) else {
        return Progress { system: tstrio_core::progress::SYSTEM, ..Default::default() };
    };
    if p.system < tstrio_core::progress::SYSTEM {
        // one-time reset to the new achievements and levels; keep a copy first
        keep_backup(slot, raw.as_deref().unwrap_or_default());
        p.reset_if_old();
        save(slot, &p);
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

fn keep_backup(slot: usize, raw: &str) {
    let name = name_of(slot) + "-before-reset";
    if read_text(&name).is_none() {
        write_text(&name, raw);
    }
}

pub fn save(slot: usize, p: &Progress) {
    if let Ok(s) = serde_json::to_string(p) {
        write_text(&name_of(slot), &s);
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
