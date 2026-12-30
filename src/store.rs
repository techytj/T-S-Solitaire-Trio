//! Saves progress (settings, stats, achievements, daily crowns, the game in
//! progress) as JSON in the user's data folder.

use tstrio_core::progress::Progress;
use tstrio_core::{Game, GameKind};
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
    match std::fs::read(data_dir().join(format!("{name}.json"))) {
        Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        // there, but unreadable: counts as damaged, not as "never played"
        Err(_) => Some(String::new()),
    }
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

#[cfg(not(target_arch = "wasm32"))]
fn remove_text(name: &str) {
    let _ = std::fs::remove_file(data_dir().join(format!("{name}.json")));
}

/// Moves an entry aside exactly as it is, readable or not.
#[cfg(not(target_arch = "wasm32"))]
fn move_text(from: &str, to: &str) {
    let dir = data_dir();
    let _ = std::fs::rename(dir.join(format!("{from}.json")), dir.join(format!("{to}.json")));
}

/// Erases a player's progress for good, copies included.
pub fn remove(slot: usize) {
    let name = name_of(slot);
    remove_text(&name);
    remove_text(&(name.clone() + LAST_GOOD));
    remove_text(&(name + DAMAGED));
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
fn remove_text(name: &str) {
    // (an empty entry counts as none)
    write_text(name, "");
}

#[cfg(target_arch = "wasm32")]
fn move_text(from: &str, to: &str) {
    if let Some(t) = read_text(from) {
        write_text(to, &t);
        remove_text(from);
    }
}

/// Copy of the progress as it was the last time it loaded properly.
const LAST_GOOD: &str = "-last-good";
/// Progress that couldn't be read, kept as it was found.
const DAMAGED: &str = "-damaged";

fn parse(raw: &str) -> Option<Progress> {
    serde_json::from_str(raw).ok()
}

/// A player's progress. If it's damaged it is set aside, never written over, and
/// the last good copy takes its place.
pub fn load(slot: usize) -> Progress {
    let fresh = || Progress { system: tstrio_core::progress::SYSTEM, ..Default::default() };
    let name = name_of(slot);
    let good = name.clone() + LAST_GOOD;
    let Some(mut raw) = read_text(&name) else { return fresh() };
    let mut p = match parse(&raw) {
        Some(p) => {
            if read_text(&good).as_deref() != Some(raw.as_str()) {
                write_text(&good, &raw);
            }
            p
        }
        None => {
            move_text(&name, &(name.clone() + DAMAGED));
            let copy = read_text(&good).and_then(|t| parse(&t).map(|p| (t, p)));
            let Some((t, p)) = copy else {
                let p = fresh();
                save(slot, &p);
                return p;
            };
            write_text(&name, &t);
            raw = t;
            p
        }
    };
    if p.system < tstrio_core::progress::SYSTEM {
        // one-time reset to the new achievements and levels; keep a copy first
        keep_backup(slot, &raw);
        p.reset_if_old();
        save(slot, &p);
    }
    // the card back once called "aurora" is now "trio"
    if p.settings.back == "aurora" {
        p.settings.back = "trio".into();
    }
    // older saves had one place for the game in progress, whichever it was: move it to its own
    if let Some(v) = p.saved.take() {
        if let Ok(s) = serde_json::from_value::<Saved>(v.clone()) {
            if s.daily.is_none() {
                p.saved_games.entry(s.game.kind()).or_insert(v);
            } else {
                p.saved_goals.entry(s.daily.unwrap_or_default()).or_insert(v);
            }
        }
    }
    // the same for the one daily challenge or event stage
    if let Some(v) = p.saved_obj.take() {
        if let Some(id) = serde_json::from_value::<Saved>(v.clone()).ok().and_then(|s| s.daily) {
            p.saved_goals.entry(id).or_insert(v);
        }
    }
    // (up to 2.6.6: one for each game, under the game's name)
    for k in GameKind::ALL {
        let name = serde_json::to_value(k).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        if let Some(v) = p.saved_goals.remove(&name) {
            if let Some(id) = serde_json::from_value::<Saved>(v.clone()).ok().and_then(|s| s.daily) {
                p.saved_goals.entry(id).or_insert(v);
            }
        }
    }
    // (one that can't be read couldn't be continued either)
    p.saved_games.retain(|_, v| serde_json::from_value::<Saved>(v.clone()).is_ok());
    p.saved_goals.retain(|_, v| serde_json::from_value::<Saved>(v.clone()).is_ok());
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

/// The free-play game in progress in game `k` (each game keeps its own).
pub fn saved_game(p: &Progress, k: GameKind) -> Option<Saved> {
    p.saved_games.get(&k).cloned().and_then(|v| serde_json::from_value(v).ok())
}

pub fn set_saved(p: &mut Progress, k: GameKind, s: Option<&Saved>) {
    match s.and_then(|s| serde_json::to_value(s).ok()) {
        Some(v) => p.saved_games.insert(k, v),
        None => p.saved_games.remove(&k),
    };
}

/// The daily challenge or event stage `id` in progress (each one is kept apart from
/// the others and from free play).
pub fn saved_goal(p: &Progress, id: &str) -> Option<Saved> {
    p.saved_goals.get(id).cloned().and_then(|v| serde_json::from_value(v).ok())
}

pub fn set_saved_goal(p: &mut Progress, id: &str, s: Option<&Saved>) {
    match s.and_then(|s| serde_json::to_value(s).ok()) {
        Some(v) => p.saved_goals.insert(id.to_string(), v),
        None => p.saved_goals.remove(id),
    };
    // far more than anyone keeps going at once: the oldest days make way first
    while p.saved_goals.len() > GOALS {
        let Some(old) = p.saved_goals.keys().filter(|k| *k != id).min_by_key(|k| k.split(':').nth(1).unwrap_or("").to_string()).cloned() else { break };
        p.saved_goals.remove(&old);
    }
}
const GOALS: usize = 60;

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, as they'd share the TSTRIO_DATA_DIR setting.
    #[test]
    fn damaged_progress_is_kept_and_the_last_good_copy_used() {
        let dir = std::env::temp_dir().join(format!("tstrio-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::env::set_var("TSTRIO_DATA_DIR", &dir);
        let path = |n: &str| dir.join(format!("{n}.json"));
        let named = |n: &str| Progress { name: n.into(), ..load(2) };

        // never played: nothing is written
        assert!(!exists(1));
        load(1);
        assert!(!exists(1) && !path("progress-2-damaged").exists());

        // a good save is copied when it loads
        save(0, &named("Ann"));
        assert_eq!(load(0).name, "Ann");
        assert!(path("progress-last-good").exists());

        // cut short, emptied, or not even text: the copy takes over, the damaged file is kept
        for bad in [&b"{\"name\":\"An"[..], b"", b"\0\0\xff\xfe"] {
            std::fs::write(path("progress"), bad).unwrap();
            assert!(exists(0));
            assert_eq!(load(0).name, "Ann");
            assert_eq!(std::fs::read(path("progress-damaged")).unwrap(), bad);
            assert_eq!(load(0).name, "Ann", "put back for the next start");
        }

        // no good copy: a fresh start, with the damaged file still kept
        std::fs::write(path("progress-2"), "oops").unwrap();
        assert_eq!(load(1).name, "");
        assert_eq!(std::fs::read(path("progress-2-damaged")).unwrap(), b"oops");

        // erasing a player erases the copies too
        remove(0);
        assert!(!exists(0) && !path("progress-last-good").exists() && !path("progress-damaged").exists());

        // the one game in progress of an older version goes to its own game's place
        let (game, _) = Game::new(GameKind::Pyramid, 7, tstrio_core::Difficulty::Easy);
        let old = serde_json::json!({ "game": game, "elapsed": 12.0, "daily": null, "started": true });
        save(0, &Progress { saved: Some(old), ..named("Ann") });
        let p = load(0);
        assert!(p.saved.is_none() && saved_game(&p, GameKind::Klondike).is_none());
        assert!(saved_game(&p, GameKind::Pyramid).is_some_and(|s| s.started && s.elapsed == 12.0));
        // and so does the one daily challenge or event stage
        let (game, _) = Game::new(GameKind::Klondike, 7, tstrio_core::Difficulty::Easy);
        let old = serde_json::json!({ "game": game, "elapsed": 5.0, "daily": "c:2026-12-29:0", "started": true });
        save(0, &Progress { saved_obj: Some(old), ..named("Ann") });
        let p = load(0);
        assert!(p.saved_obj.is_none() && p.saved_games.is_empty() && p.saved_goals.len() == 1);
        assert!(saved_goal(&p, "c:2026-12-29:0").is_some_and(|s| s.elapsed == 5.0 && s.daily.is_some()));
        // 2.6.5 and 2.6.6 kept one in each game: now each challenge has its own place
        let goal = |id: &str, secs: f64| serde_json::json!({ "game": game, "elapsed": secs, "daily": id, "started": true });
        let mut raw = serde_json::to_value(named("Ann")).unwrap();
        raw["saved_goals"] = serde_json::json!({ "klondike": goal("c:2026-12-29:0", 5.0), "tripeaks": goal("e:2026-12-29:2", 6.0) });
        write_text("progress", &raw.to_string());
        let mut p = load(0);
        assert!(p.name == "Ann" && p.saved_goals.len() == 2);
        assert!(saved_goal(&p, "c:2026-12-29:0").is_some_and(|s| s.elapsed == 5.0) && saved_goal(&p, "e:2026-12-29:2").is_some_and(|s| s.elapsed == 6.0));
        // the same game's daily and event, and another day's, side by side
        let mut s = saved_goal(&p, "c:2026-12-29:0").unwrap();
        for id in ["e:2026-12-29:0", "c:2026-12-28:0"] {
            s.daily = Some(id.into());
            set_saved_goal(&mut p, id, Some(&s));
        }
        assert_eq!(p.saved_goals.len(), 4);
        // players share nothing
        save(1, &named("Bob"));
        save(0, &p);
        assert!(load(1).saved_goals.is_empty() && load(0).saved_goals.len() == 4);

        std::env::remove_var("TSTRIO_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
