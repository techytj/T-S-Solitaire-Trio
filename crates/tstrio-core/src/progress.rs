//! Settings, statistics, daily challenges and achievements. Pure data; the app saves it.

use crate::cards::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ---------- dates ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

impl Date {
    pub fn key(self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
    pub fn parse(k: &str) -> Option<Date> {
        let mut it = k.split('-');
        let y = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let d = it.next()?.parse().ok()?;
        Some(Date { y, m, d })
    }
    /// Days since 1970-01-01 (proleptic Gregorian).
    pub fn days(self) -> i64 {
        let y = if self.m <= 2 { self.y - 1 } else { self.y } as i64;
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = (self.m as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + self.d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }
    pub fn from_days(z: i64) -> Date {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32;
        Date { y, m, d }
    }
    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.days() + n)
    }
    /// 0 = Sunday.
    pub fn weekday(self) -> u32 {
        (self.days() + 4).rem_euclid(7) as u32
    }
    pub fn days_in_month(self) -> u32 {
        let first_next = if self.m == 12 { Date { y: self.y + 1, m: 1, d: 1 } } else { Date { y: self.y, m: self.m + 1, d: 1 } };
        (first_next.days() - Date { d: 1, ..self }.days()) as u32
    }
    pub fn month_name(self) -> &'static str {
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][(self.m - 1) as usize]
    }
}

// ---------- data ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sound: bool,
    pub volume: f32,
    pub back: String,
    pub felt: String,
    pub auto_complete: bool,
    pub reduce_motion: bool,
    pub difficulty: BTreeMap<GameKind, Difficulty>,
    /// Pyramid / TriPeaks: boards per game (1, 2 or 3), as in the APK.
    pub boards: BTreeMap<GameKind, u8>,
    /// TriPeaks: King and Ace connect in free play (never at Grandmaster).
    pub t_wrap: bool,
    /// Pyramid: Kings clear themselves as soon as they are free.
    /// no longer used (Kings are cleared by tapping them); kept so older saves still load
    pub auto_kings: bool,
    /// Klondike: cards per draw (1 or 3) for free play.
    pub k_draw: u8,
    /// Klondike: Standard, Las Vegas or Cumulative Vegas scoring.
    pub k_scoring: crate::klondike::Scoring,
    /// Klondike: Compact layout (tighter columns and fans) instead of Classic.
    pub k_compact: bool,
    /// Klondike: stock and waste on the right (foundations on the left).
    pub k_right: bool,
    /// Klondike: the solver shows the next move all the time.
    pub k_solver: bool,
    /// cards with much larger numbers and suits (easier to read)
    pub easy_read: bool,
    /// games whose "How to play" has been offered or opened
    pub help_seen: std::collections::BTreeSet<GameKind>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: true,
            volume: 0.8,
            back: "midnight".into(),
            felt: "emerald".into(),
            auto_complete: true,
            reduce_motion: false,
            auto_kings: true,
            k_draw: 1,
            k_scoring: crate::klondike::Scoring::Standard,
            k_compact: false,
            k_right: false,
            k_solver: false,
            easy_read: false,
            help_seen: Default::default(),
            difficulty: GameKind::ALL.iter().map(|&g| (g, Difficulty::Easy)).collect(),
            boards: BTreeMap::new(),
            t_wrap: true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub played: u32,
    pub won: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub best_time: Option<u32>,
    pub best_score: i32,
    pub total_time: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DailyRecord {
    pub score: i32,
    pub seconds: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub settings: Settings,
    pub stats: BTreeMap<GameKind, Stats>,
    /// achievement id -> unix seconds when unlocked
    pub achievements: BTreeMap<String, u64>,
    /// date key -> game -> record
    pub daily: BTreeMap<String, BTreeMap<GameKind, DailyRecord>>,
    /// Where versions up to 2.6.1 kept their one game in progress (moved on loading).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved: Option<serde_json::Value>,
    /// JSON of the free-play game in progress in each game, so each can be resumed.
    pub saved_games: BTreeMap<GameKind, serde_json::Value>,
    /// JSON of the daily challenge or event stage in progress, kept apart from
    /// the free-play game so neither one ends the other.
    /// (versions up to 2.6.4 had this one place for all three games; moved on loading)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_obj: Option<serde_json::Value>,
    /// Objective id -> JSON of every daily challenge and event stage in progress. Each one
    /// keeps its own, so starting one never ends another.
    /// (versions up to 2.6.6 kept one per game, under the game's name; moved on loading)
    pub saved_goals: BTreeMap<String, serde_json::Value>,
    /// Player experience points (the level is worked out from this).
    pub xp: u64,
    /// Experience earned in each game (each game has its own level).
    pub game_xp: BTreeMap<GameKind, u64>,
    /// date key -> challenge slot (0 Klondike, 1 Pyramid, 2 TriPeaks) -> record
    pub challenges: BTreeMap<String, BTreeMap<u8, DailyRecord>>,
    /// date key -> event stages completed (0..=3)
    pub events: BTreeMap<String, u8>,
    pub event_trophies: u32,
    /// Cumulative Vegas: money carried from game to game.
    pub vegas_bank: i64,
    /// date key -> game levels (Klondike, Pyramid, TriPeaks) that day's challenges
    /// and event were built for, fixed when the first of them is started.
    pub day_levels: BTreeMap<String, [u32; 3]>,
    /// The player's name (empty = "Player 1", "Player 2" ...).
    pub name: String,
    /// What has been won without the Solver, counted by kind: "k:hard", "k:vegas",
    /// "t:set3", "felt:ocean" ... (see `note_win`), for the victories.
    pub marks: BTreeMap<String, u32>,
    /// Version of the achievement and level rules this file was made with.
    pub system: u32,
}

/// Achievements and levels were rebuilt on the APK rules in system 3.
pub const SYSTEM: u32 = 3;

impl Progress {
    /// Starts achievements and levels again under the current rules. Stats,
    /// challenge and event history, settings and the saved game are kept.
    /// Returns true when anything was reset.
    pub fn reset_if_old(&mut self) -> bool {
        if self.system >= SYSTEM {
            return false;
        }
        self.achievements.clear();
        self.xp = 0;
        self.game_xp.clear();
        self.system = SYSTEM;
        true
    }
}

impl Progress {
    pub fn stats(&self, g: GameKind) -> Stats {
        self.stats.get(&g).cloned().unwrap_or_default()
    }
    fn stats_mut(&mut self, g: GameKind) -> &mut Stats {
        self.stats.entry(g).or_default()
    }
    pub fn difficulty(&self, g: GameKind) -> Difficulty {
        self.settings.difficulty.get(&g).copied().unwrap_or(Difficulty::Easy)
    }
    /// Pyramid / TriPeaks: boards in a set (1, 2 or 3); Klondike is always 1.
    pub fn boards(&self, g: GameKind) -> u8 {
        if g == GameKind::Klondike { 1 } else { self.settings.boards.get(&g).copied().unwrap_or(1).clamp(1, 3) }
    }
    pub fn record_start(&mut self, g: GameKind) {
        self.stats_mut(g).played += 1;
    }
    /// Takes back `record_start`, for a board that is started over.
    pub fn forget_start(&mut self, g: GameKind) {
        let s = self.stats_mut(g);
        s.played = s.played.saturating_sub(1);
    }
    pub fn record_result(&mut self, g: GameKind, won: bool, seconds: u32, score: i32) {
        let s = self.stats_mut(g);
        s.total_time += seconds as u64;
        if won {
            s.won += 1;
            s.streak += 1;
            s.best_streak = s.best_streak.max(s.streak);
            s.best_time = Some(s.best_time.map_or(seconds, |b| b.min(seconds)));
            s.best_score = s.best_score.max(score);
        } else {
            s.streak = 0;
        }
    }
    pub fn daily_done(&self, key: &str, g: GameKind) -> bool {
        self.daily.get(key).is_some_and(|d| d.contains_key(&g))
    }
    pub fn mark_daily(&mut self, key: &str, g: GameKind, rec: DailyRecord) {
        self.daily.entry(key.to_string()).or_default().entry(g).or_insert(rec);
    }
    pub fn crown_count(&self) -> usize {
        self.daily.values().map(|d| d.len()).sum::<usize>() + self.challenges.values().map(|d| d.len()).sum::<usize>()
    }
    fn played_daily_on(&self, key: &str) -> bool {
        self.daily.get(key).is_some_and(|x| !x.is_empty()) || self.challenges.get(key).is_some_and(|x| !x.is_empty())
    }
    pub fn daily_streak(&self, today: Date) -> u32 {
        let mut d = today;
        if !self.played_daily_on(&d.key()) {
            d = d.add_days(-1);
        }
        let mut n = 0;
        while self.played_daily_on(&d.key()) {
            n += 1;
            d = d.add_days(-1);
        }
        n
    }
}

// ---------- daily challenges ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Win,
    Time(u32),
    NoUndo,
    Score(i32),
    Streak(u32),
    Peaks(u32),
}

fn goals(g: GameKind) -> &'static [(Goal, &'static str)] {
    match g {
        GameKind::Klondike => &[
            (Goal::Win, "Solve the deal"),
            (Goal::Time(480), "Solve the deal within 8 minutes"),
            (Goal::NoUndo, "Solve the deal without using Undo"),
            (Goal::Score(500), "Solve the deal with 500+ points"),
        ],
        GameKind::Pyramid => &[
            (Goal::Win, "Clear the pyramid"),
            (Goal::Time(300), "Clear the pyramid within 5 minutes"),
            (Goal::NoUndo, "Clear the pyramid without using Undo"),
        ],
        GameKind::Tripeaks => &[
            (Goal::Win, "Clear all three peaks"),
            (Goal::Streak(7), "Make a streak of 7 cards"),
            (Goal::Peaks(2), "Clear at least 2 peaks"),
            (Goal::Time(240), "Clear the board within 4 minutes"),
        ],
    }
}

#[derive(Clone, Debug)]
pub struct Daily {
    pub key: String,
    pub game: GameKind,
    pub seed: u32,
    pub goal: Goal,
    pub goal_text: &'static str,
    pub difficulty: Difficulty,
}

/// The challenge for a date key: same seed, goal and level as the website.
pub fn daily_for(key: &str, game: GameKind) -> Daily {
    let seed = hash_string(&format!("daily:{}:{}", game.key(), key));
    let mut rnd = Mulberry32::new(seed);
    let gs = goals(game);
    let (goal, text) = gs[(rnd.next_f64() * gs.len() as f64).floor() as usize];
    let dow = Date::parse(key).map(|d| d.weekday()).unwrap_or(0);
    let mut difficulty = if dow <= 2 { Difficulty::Easy } else { Difficulty::Medium };
    if game == GameKind::Pyramid && (dow == 5 || dow == 6) {
        difficulty = Difficulty::Hard;
    }
    Daily { key: key.to_string(), game, seed, goal, goal_text: text, difficulty }
}

/// What a finished game looked like, for goals and achievements.
#[derive(Clone, Debug)]
pub struct Finish {
    pub game: GameKind,
    pub won: bool,
    pub seconds: u32,
    pub final_score: i32,
    pub moves: u32,
    pub difficulty: Difficulty,
    pub used_undo: bool,
    pub pyramid_pass: u32,
    pub best_streak: u32,
    pub peaks_cleared: u32,
    pub stock_left: usize,
    pub score_before_bonus: i32,
    /// skill feats seen during the game (skill achievements)
    pub feats: crate::feats::Feats,
    /// the daily challenge this game completed, if any
    pub challenge: Option<crate::season::Tier>,
    /// board number (Pyramid / TriPeaks rounds), 1 for the first
    pub round: u32,
    /// Klondike Draw 3
    pub draw3: bool,
    /// Klondike scoring, and times the waste was turned over
    pub scoring: crate::klondike::Scoring,
    pub recycles: u32,
    /// Pyramid / TriPeaks: boards in this set
    pub boards: u8,
    /// the Solver was on: the win counts, but not towards feats and modes
    pub helped: bool,
    /// hints asked for on this board
    pub hints: u32,
    /// cards cleared so far (foundations / removed), for Card Challenges
    pub cleared: Vec<crate::cards::Card>,
}

pub fn goal_met(goal: Goal, f: &Finish) -> bool {
    match goal {
        Goal::Win => f.won,
        Goal::Time(limit) => f.won && f.seconds <= limit,
        Goal::NoUndo => f.won && !f.used_undo,
        Goal::Score(min) => f.won && f.final_score >= min,
        Goal::Streak(min) => f.best_streak >= min,
        Goal::Peaks(min) => f.peaks_cleared >= min,
    }
}

// ---------- achievements ----------
//
// Rebuilt on the APK's achievements: count achievements (win 10 / 100 games, clear 10 / 100
// boards), skill feats from one game (J-Q-K back to back, no column over 7 cards, 5 waste
// cards before a draw, 3 stock-only removals, the top three waste cards, 14 in a row, the
// peak tips last), challenge counts by difficulty and by game, Expert challenges under
// 5 minutes, events played / completed (and National Solitaire Day), monthly badges and
// levels. Each has points (like the APK's gamerscore); none gives XP.

pub struct Achievement {
    pub id: &'static str,
    /// the game it belongs to; None = Challenges, Events or Global
    pub game: Option<GameKind>,
    pub name: &'static str,
    pub desc: &'static str,
    pub points: u32,
    test: fn(&Progress, Option<&Finish>, Date) -> bool,
}

/// The game's letter in ids and marks.
fn letter(g: GameKind) -> &'static str {
    match g {
        Klondike => "k",
        Pyramid => "p",
        Tripeaks => "t",
    }
}
fn level_key(g: GameKind, d: Difficulty) -> String {
    format!("{}:{}", letter(g), d.label().to_lowercase())
}
/// Levels of a game (Easy to Grandmaster) won at least once.
fn levels_won(p: &Progress, g: GameKind) -> u32 {
    Difficulty::RATED.iter().filter(|&&d| p.mark(&level_key(g, d)) > 0).count() as u32
}
fn at_level(p: &Progress, g: GameKind, d: Difficulty) -> bool {
    p.mark(&level_key(g, d)) > 0
}
/// Different marks starting with `prefix`.
fn kinds(p: &Progress, prefix: &str) -> u32 {
    p.marks.keys().filter(|k| k.starts_with(prefix)).count() as u32
}
fn best_streak(p: &Progress, g: GameKind) -> u32 {
    p.stats(g).best_streak
}
/// The latest days on which each game was won are all today.
fn all_games_today(p: &Progress, today: Date) -> bool {
    let day = today.days() as u32;
    GameKind::ALL.iter().all(|&g| p.mark(&format!("last:{}", letter(g))) == day)
}
fn hours(p: &Progress) -> u32 {
    (p.stats.values().map(|s| s.total_time).sum::<u64>() / 3600) as u32
}
/// Longest run of days in a row with a daily challenge completed.
fn day_run(p: &Progress) -> u32 {
    let mut days: Vec<i64> = p.challenges.iter().filter(|(_, d)| !d.is_empty()).filter_map(|(k, _)| Date::parse(k)).map(|d| d.days() as i64).collect();
    days.sort_unstable();
    let (mut best, mut run, mut last) = (0, 0, i64::MIN);
    for d in days {
        run = if d == last + 1 { run + 1 } else { 1 };
        best = best.max(run);
        last = d;
    }
    best
}
/// Easy and Medium challenges completed (experts are never given Easy ones).
fn gentle(p: &Progress) -> u32 {
    p.challenges_by_tier(crate::season::Tier::Easy) + p.challenges_by_tier(crate::season::Tier::Medium)
}
fn others_done(p: &Progress) -> u32 {
    ACHIEVEMENTS.iter().filter(|a| a.id != "g_all" && p.achievements.contains_key(a.id)).count() as u32
}

impl Progress {
    pub fn mark(&self, key: &str) -> u32 {
        self.marks.get(key).copied().unwrap_or(0)
    }
    /// Remembers what kind of board was just cleared (not when the Solver was on).
    pub fn note_win(&mut self, f: &Finish, today: Date) {
        if !f.won || f.helped {
            return;
        }
        let g = letter(f.game);
        let mut keys = vec![level_key(f.game, f.difficulty), format!("felt:{}", self.settings.felt), format!("back:{}", self.settings.back)];
        if f.game == Klondike {
            keys.push(if f.draw3 { "k:draw3" } else { "k:draw1" }.into());
            keys.push(format!("k:{:?}", f.scoring).to_lowercase());
        } else if f.boards > 1 && f.round >= f.boards as u32 {
            keys.push(format!("{g}:set{}", f.boards));
        }
        if !f.used_undo && f.hints == 0 {
            keys.push(format!("pure:{g}"));
        }
        for k in keys {
            *self.marks.entry(k).or_default() += 1;
        }
        self.marks.insert(format!("last:{g}"), today.days() as u32);
    }
}

fn won(p: &Progress, g: GameKind) -> u32 {
    p.stats(g).won
}
fn fin(f: Option<&Finish>, g: GameKind) -> Option<&Finish> {
    f.filter(|f| f.game == g)
}
fn expert_fast(f: Option<&Finish>, g: GameKind) -> bool {
    fin(f, g).is_some_and(|f| f.challenge.is_some_and(|t| t >= crate::season::Tier::Expert) && f.seconds < 300)
}

/// Achievement groups, as in the APK (one per game, then Challenges, Events, Global).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwardCat {
    Game(GameKind),
    Challenges,
    Events,
    Global,
}

impl Achievement {
    pub fn category(&self) -> AwardCat {
        match self.game {
            Some(g) => AwardCat::Game(g),
            None if self.id.starts_with("c_") => AwardCat::Challenges,
            None if self.id.starts_with("e_") => AwardCat::Events,
            None => AwardCat::Global,
        }
    }

    pub fn points(&self) -> u32 {
        self.points
    }

    /// The description once earned, in the past tense ("Win 10 games" -> "Won 10 games").
    pub fn earned_desc(&self) -> String {
        const VERBS: [(&str, &str); 10] = [("Win ", "Won "), ("Clear ", "Cleared "), ("Complete ", "Completed "), ("Earn ", "Earned "), ("Reach ", "Reached "), ("Remove ", "Removed "), ("Play ", "Played "), ("Take ", "Took "), ("Use ", "Used "), ("Finish ", "Finished ")];
        for (a, b) in VERBS {
            if let Some(rest) = self.desc.strip_prefix(a) {
                return format!("{b}{rest}");
            }
        }
        self.desc.to_string()
    }

    /// Progress toward a counting achievement: (have, need). None for one-game feats.
    pub fn progress(&self, p: &Progress, _today: Date) -> Option<(u32, u32)> {
        use crate::season::Tier;
        let (have, need) = match self.id {
            "k_win10" => (won(p, Klondike), 10),
            "k_win100" => (won(p, Klondike), 100),
            "p_win10" => (won(p, Pyramid), 10),
            "p_win100" => (won(p, Pyramid), 100),
            "t_win10" => (won(p, Tripeaks), 10),
            "t_win100" => (won(p, Tripeaks), 100),
            "c_easy50" => (gentle(p), 50),
            "c_hard25" => (p.challenges_by_tier(Tier::Hard), 25),
            "c_med50" => (p.challenges_by_tier(Tier::Medium), 50),
            "c_exp50" => (p.challenges_by_tier(Tier::Expert), 50),
            "c_100" => (p.challenges_total(), 100),
            "c_k10" => (p.challenges_for_game(Klondike), 10),
            "c_p10" => (p.challenges_for_game(Pyramid), 10),
            "c_t10" => (p.challenges_for_game(Tripeaks), 10),
            "e_play10" => (p.events_played(), 10),
            "e_10" => (p.event_trophies, 10),
            "g_lv10" => (p.best_level(), 10),
            "g_lv25" => (p.best_level(), 25),
            "k_levels" => (levels_won(p, Klondike), 6),
            "p_levels" => (levels_won(p, Pyramid), 6),
            "t_levels" => (levels_won(p, Tripeaks), 6),
            "k_draw3x10" => (p.mark("k:draw3"), 10),
            "k_bank" => (p.vegas_bank.max(0) as u32, 500),
            "k_streak3" => (best_streak(p, Klondike), 3),
            "p_streak5" => (best_streak(p, Pyramid), 5),
            "t_streak5" => (best_streak(p, Tripeaks), 5),
            "c_week" => (day_run(p), 7),
            "c_days10" => (p.perfect_days_total(), 10),
            "g_trio" => (GameKind::ALL.iter().filter(|&&g| won(p, g) > 0).count() as u32, 3),
            "g_pure" => (kinds(p, "pure:"), 3),
            "g_felts" => (kinds(p, "felt:"), 5),
            "g_backs" => (kinds(p, "back:"), 5),
            "g_hours" => (hours(p), 10),
            "g_all3lv10" => (GameKind::ALL.iter().filter(|&&g| p.game_level(g).level >= 10).count() as u32, 3),
            "g_all" => (others_done(p), ACHIEVEMENTS.len() as u32 - 1),
            _ => return None,
        };
        Some((have.min(need), need))
    }
}

impl Progress {
    /// Daily challenges completed at this tier (Expert also counts Grandmaster).
    pub fn challenges_by_tier(&self, tier: crate::season::Tier) -> u32 {
        use crate::season::Tier;
        self.done_challenges().filter(|o| matches!(o.kind, crate::season::ObjKind::Challenge(t) if (if t == Tier::Grandmaster { Tier::Expert } else { t }) == tier)).count() as u32
    }
    /// Daily challenges completed in one game.
    pub fn challenges_for_game(&self, g: GameKind) -> u32 {
        self.done_challenges().filter(|o| o.game == g).count() as u32
    }
    pub fn challenges_total(&self) -> u32 {
        self.challenges.values().map(|d| d.len() as u32).sum()
    }
    fn done_challenges(&self) -> impl Iterator<Item = crate::season::Objective> + '_ {
        self.challenges.iter().flat_map(|(date, done)| {
            let day = self.challenges(date);
            done.keys().filter_map(move |&slot| day.get(slot as usize).cloned()).collect::<Vec<_>>()
        })
    }
    /// Days with all three daily challenges completed.
    pub fn perfect_days_total(&self) -> u32 {
        self.challenges.values().filter(|d| d.len() >= crate::season::CHALLENGES_PER_DAY).count() as u32
    }
    /// Days on which at least one event stage was finished.
    pub fn events_played(&self) -> u32 {
        self.events.values().filter(|&&s| s >= 1).count() as u32
    }
}

use GameKind::*;
pub static ACHIEVEMENTS: &[Achievement] = &[
    // Klondike
    Achievement { id: "k_win10", game: Some(Klondike), name: "Klondike Regular", desc: "Win 10 Klondike games", points: 15, test: |p, _, _| won(p, Klondike) >= 10 },
    Achievement { id: "k_win100", game: Some(Klondike), name: "Klondike Master", desc: "Win 100 Klondike games", points: 50, test: |p, _, _| won(p, Klondike) >= 100 },
    Achievement { id: "k_royal", game: Some(Klondike), name: "Royal Procession", desc: "Play the Jack, Queen and King of one suit to the foundation with no moves in between", points: 30, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.feats.royal) },
    Achievement { id: "k_seven", game: Some(Klondike), name: "Short Stacks", desc: "Win a game in which you never had more than 7 cards in a column", points: 30, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.feats.max_column <= 7) },
    Achievement { id: "k_waste5", game: Some(Klondike), name: "Deep Dig", desc: "Use 5 or more cards from the waste pile before making another draw", points: 25, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.feats.best_waste_run >= 5) },
    Achievement { id: "k_draw3", game: Some(Klondike), name: "Three Card Trick", desc: "Win a game of Klondike Draw 3", points: 20, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.draw3) },
    Achievement { id: "k_hard", game: Some(Klondike), name: "High Roller", desc: "Win a Klondike game on Hard or harder", points: 25, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.difficulty.at_least(Difficulty::Hard)) },
    Achievement { id: "k_medium", game: Some(Klondike), name: "Warming Up", desc: "Win a Klondike game on Medium", points: 15, test: |p, _, _| at_level(p, Klondike, Difficulty::Medium) },
    Achievement { id: "k_expert", game: Some(Klondike), name: "Expert Hand", desc: "Win a Klondike game on Expert", points: 30, test: |p, _, _| at_level(p, Klondike, Difficulty::Expert) },
    Achievement { id: "k_master", game: Some(Klondike), name: "Master Builder", desc: "Win a Klondike game on Master", points: 40, test: |p, _, _| at_level(p, Klondike, Difficulty::Master) },
    Achievement { id: "k_grandmaster", game: Some(Klondike), name: "Grandmaster of Klondike", desc: "Win a Klondike game on Grandmaster", points: 50, test: |p, _, _| at_level(p, Klondike, Difficulty::Grandmaster) },
    Achievement { id: "k_levels", game: Some(Klondike), name: "Every Rung", desc: "Win a Klondike game on every level from Easy to Grandmaster", points: 60, test: |p, _, _| levels_won(p, Klondike) >= 6 },
    Achievement { id: "k_noundo", game: Some(Klondike), name: "No Regrets", desc: "Win a Klondike game without using Undo", points: 25, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && !f.used_undo) },
    Achievement { id: "k_fast", game: Some(Klondike), name: "Quick Hands", desc: "Win a Klondike game in 4 minutes or less", points: 25, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.seconds <= 240) },
    Achievement { id: "k_moves", game: Some(Klondike), name: "Straight Home", desc: "Win a Klondike game in 120 moves or fewer", points: 30, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.moves <= 120) },
    Achievement { id: "k_onepass", game: Some(Klondike), name: "Once Is Enough", desc: "Win a Klondike game without turning the waste pile over", points: 40, test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.recycles == 0) },
    Achievement { id: "k_draw3x10", game: Some(Klondike), name: "Triple Threat", desc: "Win 10 games of Klondike Draw 3", points: 35, test: |p, _, _| p.mark("k:draw3") >= 10 },
    Achievement { id: "k_vegas", game: Some(Klondike), name: "Beat the House", desc: "Win a Klondike game with Las Vegas scoring", points: 35, test: |p, _, _| p.mark("k:vegas") >= 1 },
    Achievement { id: "k_cumul", game: Some(Klondike), name: "On a Roll", desc: "Win a Klondike game with Cumulative scoring", points: 30, test: |p, _, _| p.mark("k:cumulative") >= 1 },
    Achievement { id: "k_bank", game: Some(Klondike), name: "High Society", desc: "Reach a Vegas bank of $500 with Cumulative scoring", points: 50, test: |p, _, _| p.vegas_bank >= 500 },
    Achievement { id: "k_streak3", game: Some(Klondike), name: "Hot Streak", desc: "Win 3 Klondike games in a row", points: 25, test: |p, _, _| best_streak(p, Klondike) >= 3 },
    // Pyramid
    Achievement { id: "p_win10", game: Some(Pyramid), name: "Cornerstone", desc: "Clear 10 Pyramid boards", points: 15, test: |p, _, _| won(p, Pyramid) >= 10 },
    Achievement { id: "p_win100", game: Some(Pyramid), name: "Pharaoh", desc: "Clear 100 Pyramid boards", points: 50, test: |p, _, _| won(p, Pyramid) >= 100 },
    Achievement { id: "p_stock", game: Some(Pyramid), name: "Off the Deck", desc: "Remove at least 3 cards in a row using only the stock pile", points: 30, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.feats.best_stock_run >= 3) },
    Achievement { id: "p_waste3", game: Some(Pyramid), name: "Top Three", desc: "Remove cards from the pyramid using the top three cards of the waste pile", points: 30, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.feats.best_waste_top_run >= 3) },
    Achievement { id: "p_hard", game: Some(Pyramid), name: "Tomb Raider", desc: "Clear a Pyramid board on Hard or harder", points: 25, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.difficulty.at_least(Difficulty::Hard)) },
    Achievement { id: "p_three", game: Some(Pyramid), name: "Dynasty", desc: "Clear 3 Pyramid boards in one game", points: 25, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.round >= 3) },
    Achievement { id: "p_fast", game: Some(Pyramid), name: "Sandstorm", desc: "Clear a Pyramid board in 2 minutes or less", points: 20, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.seconds <= 120) },
    Achievement { id: "p_medium", game: Some(Pyramid), name: "Second Step", desc: "Clear a Pyramid board on Medium", points: 15, test: |p, _, _| at_level(p, Pyramid, Difficulty::Medium) },
    Achievement { id: "p_expert", game: Some(Pyramid), name: "Tomb Expert", desc: "Clear a Pyramid board on Expert", points: 30, test: |p, _, _| at_level(p, Pyramid, Difficulty::Expert) },
    Achievement { id: "p_master", game: Some(Pyramid), name: "Master Mason", desc: "Clear a Pyramid board on Master", points: 40, test: |p, _, _| at_level(p, Pyramid, Difficulty::Master) },
    Achievement { id: "p_grandmaster", game: Some(Pyramid), name: "Grandmaster of Giza", desc: "Clear a Pyramid board on Grandmaster", points: 50, test: |p, _, _| at_level(p, Pyramid, Difficulty::Grandmaster) },
    Achievement { id: "p_levels", game: Some(Pyramid), name: "Whole Dynasty", desc: "Clear a Pyramid board on every level from Easy to Grandmaster", points: 60, test: |p, _, _| levels_won(p, Pyramid) >= 6 },
    Achievement { id: "p_noundo", game: Some(Pyramid), name: "Set in Stone", desc: "Clear a Pyramid board without using Undo", points: 20, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && !f.used_undo) },
    Achievement { id: "p_streak5", game: Some(Pyramid), name: "Unbroken Line", desc: "Clear 5 Pyramid boards in a row", points: 30, test: |p, _, _| best_streak(p, Pyramid) >= 5 },
    Achievement { id: "p_set2", game: Some(Pyramid), name: "Twin Tombs", desc: "Clear a full game of 2 Pyramid boards", points: 20, test: |p, _, _| p.mark("p:set2") >= 1 },
    Achievement { id: "p_onepass", game: Some(Pyramid), name: "One Way Through", desc: "Clear a Pyramid board on your first pass through the deck", points: 35, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.pyramid_pass <= 1) },
    // TriPeaks
    Achievement { id: "t_win10", game: Some(Tripeaks), name: "Base Camp", desc: "Clear 10 TriPeaks boards", points: 15, test: |p, _, _| won(p, Tripeaks) >= 10 },
    Achievement { id: "t_win100", game: Some(Tripeaks), name: "Summit Seeker", desc: "Clear 100 TriPeaks boards", points: 50, test: |p, _, _| won(p, Tripeaks) >= 100 },
    Achievement { id: "t_14", game: Some(Tripeaks), name: "Avalanche", desc: "Take 14 cards off the board in a row without using the stock pile", points: 30, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.best_streak >= 14) },
    Achievement { id: "t_tips", game: Some(Tripeaks), name: "Summit Finale", desc: "Clear a board where your last three cards are the single cards at the top of each peak", points: 30, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.feats.tips_last()) },
    Achievement { id: "t_hard", game: Some(Tripeaks), name: "Sheer Face", desc: "Clear a TriPeaks board on Hard or harder", points: 25, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.difficulty.at_least(Difficulty::Hard)) },
    Achievement { id: "t_three", game: Some(Tripeaks), name: "Range Runner", desc: "Clear 3 TriPeaks boards in one game", points: 25, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.round >= 3) },
    Achievement { id: "t_fast", game: Some(Tripeaks), name: "Rockslide", desc: "Clear a TriPeaks board in 90 seconds or less", points: 20, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.seconds <= 90) },
    Achievement { id: "t_medium", game: Some(Tripeaks), name: "Foothills", desc: "Clear a TriPeaks board on Medium", points: 15, test: |p, _, _| at_level(p, Tripeaks, Difficulty::Medium) },
    Achievement { id: "t_expert", game: Some(Tripeaks), name: "Expert Climber", desc: "Clear a TriPeaks board on Expert", points: 30, test: |p, _, _| at_level(p, Tripeaks, Difficulty::Expert) },
    Achievement { id: "t_master", game: Some(Tripeaks), name: "Master of the Range", desc: "Clear a TriPeaks board on Master", points: 40, test: |p, _, _| at_level(p, Tripeaks, Difficulty::Master) },
    Achievement { id: "t_grandmaster", game: Some(Tripeaks), name: "Grandmaster Summit", desc: "Clear a TriPeaks board on Grandmaster", points: 50, test: |p, _, _| at_level(p, Tripeaks, Difficulty::Grandmaster) },
    Achievement { id: "t_levels", game: Some(Tripeaks), name: "Every Altitude", desc: "Clear a TriPeaks board on every level from Easy to Grandmaster", points: 60, test: |p, _, _| levels_won(p, Tripeaks) >= 6 },
    Achievement { id: "t_noundo", game: Some(Tripeaks), name: "Sure Footed", desc: "Clear a TriPeaks board without using Undo", points: 20, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && !f.used_undo) },
    Achievement { id: "t_streak5", game: Some(Tripeaks), name: "Ridge Run", desc: "Clear 5 TriPeaks boards in a row", points: 30, test: |p, _, _| best_streak(p, Tripeaks) >= 5 },
    Achievement { id: "t_set2", game: Some(Tripeaks), name: "Double Header", desc: "Clear a full game of 2 TriPeaks boards", points: 20, test: |p, _, _| p.mark("t:set2") >= 1 },
    Achievement { id: "t_stock", game: Some(Tripeaks), name: "Light Pack", desc: "Clear a TriPeaks board with 10 or more cards left in the stock", points: 35, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.stock_left >= 10) },
    Achievement { id: "t_20", game: Some(Tripeaks), name: "Snowball", desc: "Take 20 cards off the board in a row without using the stock pile", points: 50, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.best_streak >= 20) },
    // Daily challenges
    Achievement { id: "c_first", game: None, name: "First Challenge", desc: "Complete a daily challenge", points: 10, test: |p, _, _| p.challenges_total() >= 1 },
    Achievement { id: "c_day", game: None, name: "Perfect Day", desc: "Complete all three daily challenges in one day", points: 20, test: |p, _, _| p.challenges.values().any(|d| d.len() >= crate::season::CHALLENGES_PER_DAY) },
    Achievement { id: "c_easy50", game: None, name: "Easy Going", desc: "Complete 50 Easy or Medium challenges", points: 25, test: |p, _, _| gentle(p) >= 50 },
    Achievement { id: "c_med50", game: None, name: "Middle Ground", desc: "Complete 50 Medium challenges", points: 30, test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Medium) >= 50 },
    Achievement { id: "c_exp50", game: None, name: "Expert Mind", desc: "Complete 50 Expert challenges", points: 50, test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Expert) >= 50 },
    Achievement { id: "c_100", game: None, name: "Challenge Centurion", desc: "Complete 100 daily challenges", points: 40, test: |p, _, _| p.challenges_total() >= 100 },
    Achievement { id: "c_k10", game: None, name: "Klondike Challenger", desc: "Complete 10 Klondike challenges", points: 15, test: |p, _, _| p.challenges_for_game(Klondike) >= 10 },
    Achievement { id: "c_p10", game: None, name: "Pyramid Challenger", desc: "Complete 10 Pyramid challenges", points: 15, test: |p, _, _| p.challenges_for_game(Pyramid) >= 10 },
    Achievement { id: "c_t10", game: None, name: "TriPeaks Challenger", desc: "Complete 10 TriPeaks challenges", points: 15, test: |p, _, _| p.challenges_for_game(Tripeaks) >= 10 },
    Achievement { id: "c_kfast", game: None, name: "Klondike Blitz", desc: "Complete an Expert Klondike challenge in under 5 minutes", points: 25, test: |_, f, _| expert_fast(f, Klondike) },
    Achievement { id: "c_pfast", game: None, name: "Pyramid Blitz", desc: "Complete an Expert Pyramid challenge in under 5 minutes", points: 25, test: |_, f, _| expert_fast(f, Pyramid) },
    Achievement { id: "c_tfast", game: None, name: "TriPeaks Blitz", desc: "Complete an Expert TriPeaks challenge in under 5 minutes", points: 25, test: |_, f, _| expert_fast(f, Tripeaks) },
    Achievement { id: "c_gold", game: None, name: "Golden Month", desc: "Earn a gold monthly badge", points: 40, test: |p, _, _| p.any_gold_month() },
    Achievement { id: "c_hard25", game: None, name: "Hard Won", desc: "Complete 25 Hard challenges", points: 35, test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Hard) >= 25 },
    Achievement { id: "c_week", game: None, name: "Seven Days", desc: "Complete a daily challenge 7 days in a row", points: 30, test: |p, _, _| day_run(p) >= 7 },
    Achievement { id: "c_days10", game: None, name: "Ten Perfect Days", desc: "Complete all three daily challenges on 10 days", points: 40, test: |p, _, _| p.perfect_days_total() >= 10 },
    // Events
    Achievement { id: "e_first", game: None, name: "Event Finisher", desc: "Complete every stage of a daily event", points: 15, test: |p, _, _| p.event_trophies >= 1 },
    Achievement { id: "e_play10", game: None, name: "Regular", desc: "Play in 10 daily events", points: 20, test: |p, _, _| p.events_played() >= 10 },
    Achievement { id: "e_10", game: None, name: "Event Legend", desc: "Complete 10 daily events", points: 30, test: |p, _, _| p.event_trophies >= 10 },
    Achievement { id: "e_nsd", game: None, name: "Solitaire Day", desc: "Complete the daily event on National Solitaire Day (May 22)", points: 25, test: |p, _, _| p.events.iter().any(|(k, &s)| k.ends_with("-05-22") && s >= 3) },
    Achievement { id: "e_stage", game: None, name: "Opening Act", desc: "Complete the first stage of a daily event", points: 10, test: |p, _, _| p.events_played() >= 1 },
    // Global
    Achievement { id: "g_lv10", game: None, name: "Rising Star", desc: "Reach level 10 in any game", points: 20, test: |p, _, _| p.best_level() >= 10 },
    Achievement { id: "g_lv25", game: None, name: "Card Royalty", desc: "Reach level 25 in any game", points: 40, test: |p, _, _| p.best_level() >= 25 },
    Achievement { id: "g_trio", game: None, name: "The Trio", desc: "Win at all three games", points: 15, test: |p, _, _| GameKind::ALL.iter().all(|&g| won(p, g) > 0) },
    Achievement { id: "g_trioday", game: None, name: "Hat Trick", desc: "Win at all three games on the same day", points: 25, test: |p, _, d| all_games_today(p, d) },
    Achievement { id: "g_pure", game: None, name: "Pure Skill", desc: "Win at each game with no Undo, no hints and no Solver", points: 50, test: |p, _, _| kinds(p, "pure:") >= 3 },
    Achievement { id: "g_random", game: None, name: "Luck of the Draw", desc: "Win a Random deal in any game", points: 25, test: |p, _, _| GameKind::ALL.iter().any(|&g| at_level(p, g, Difficulty::Random)) },
    Achievement { id: "g_felts", game: None, name: "Table Hopper", desc: "Win on 5 different table colours", points: 20, test: |p, _, _| kinds(p, "felt:") >= 5 },
    Achievement { id: "g_backs", game: None, name: "Dressed to Win", desc: "Win with 5 different card backs", points: 20, test: |p, _, _| kinds(p, "back:") >= 5 },
    Achievement { id: "g_hours", game: None, name: "Card Table Regular", desc: "Play for 10 hours in all", points: 30, test: |p, _, _| hours(p) >= 10 },
    Achievement { id: "g_all3lv10", game: None, name: "Well Rounded", desc: "Reach level 10 in all three games", points: 50, test: |p, _, _| GameKind::ALL.iter().all(|&g| p.game_level(g).level >= 10) },
    Achievement { id: "g_all", game: None, name: "Trio Complete", desc: "Earn every other victory", points: 150, test: |p, _, _| others_done(p) >= ACHIEVEMENTS.len() as u32 - 1 },
];

pub fn check_achievements(p: &mut Progress, f: Option<&Finish>, today: Date, now_secs: u64) -> Vec<&'static Achievement> {
    if let Some(f) = f {
        p.note_win(f, today);
    }
    // feats of one game only count without the Solver
    let f = f.filter(|f| !f.helped);
    let mut out = vec![];
    // ("Trio Complete" is last, so it sees the others)
    for a in ACHIEVEMENTS {
        if !p.achievements.contains_key(a.id) && (a.test)(p, f, today) {
            p.achievements.insert(a.id.to_string(), now_secs);
            out.push(a);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates() {
        let d = Date { y: 2026, m: 12, d: 6 };
        assert_eq!(d.weekday(), 0); // Sunday
        assert_eq!(Date::from_days(d.days()), d);
        assert_eq!(d.add_days(-6).key(), "2026-11-30");
        assert_eq!(Date { y: 2024, m: 2, d: 1 }.days_in_month(), 29);
        assert_eq!(ACHIEVEMENTS.len(), 86);
    }

    fn board(game: GameKind) -> Finish {
        Finish {
            game,
            won: true,
            seconds: 80,
            final_score: 900,
            moves: 100,
            difficulty: Difficulty::Easy,
            used_undo: false,
            pyramid_pass: 1,
            best_streak: 21,
            peaks_cleared: 3,
            stock_left: 12,
            score_before_bonus: 700,
            feats: Default::default(),
            challenge: None,
            round: 1,
            draw3: false,
            scoring: Default::default(),
            recycles: 0,
            boards: 1,
            helped: false,
            hints: 0,
            cleared: vec![],
        }
    }

    #[test]
    fn a_new_player_has_no_victories_and_ids_are_unique() {
        let mut p = Progress::default();
        let today = Date { y: 2026, m: 12, d: 6 };
        assert!(check_achievements(&mut p, None, today, 1).is_empty());
        let ids: std::collections::BTreeSet<_> = ACHIEVEMENTS.iter().map(|a| a.id).collect();
        assert_eq!(ids.len(), ACHIEVEMENTS.len());
        assert_eq!(ACHIEVEMENTS.last().unwrap().id, "g_all");
    }

    #[test]
    fn the_solver_earns_no_feats_or_modes() {
        let mut p = Progress::default();
        let today = Date { y: 2026, m: 12, d: 6 };
        let f = Finish { helped: true, difficulty: Difficulty::Grandmaster, ..board(GameKind::Klondike) };
        assert!(check_achievements(&mut p, Some(&f), today, 1).is_empty());
        assert!(p.marks.is_empty());
    }

    /// Someone who plays every part of the game earns every victory.
    #[test]
    fn every_victory_can_be_earned() {
        use crate::klondike::Scoring;
        use crate::season::Tier;
        let today = Date { y: 2026, m: 12, d: 6 };
        let mut p = Progress { vegas_bank: 600, event_trophies: 10, ..Default::default() };
        let mut feats = crate::feats::Feats::default();
        (feats.royal, feats.max_column, feats.best_waste_run, feats.best_waste_top_run, feats.best_stock_run) = (true, 7, 5, 3, 3);
        for g in GameKind::ALL {
            let s = p.stats.entry(g).or_default();
            (s.won, s.best_streak, s.total_time) = (100, 5, 20_000);
            p.game_xp.insert(g, 100_000_000);
            for (i, d) in Difficulty::ALL.into_iter().enumerate() {
                p.settings.felt = format!("f{i}");
                p.settings.back = format!("b{i}");
                let boards = if g == GameKind::Klondike { 1 } else { 1 + (i % 3) as u8 };
                for n in 0..10 {
                    let scoring = [Scoring::Standard, Scoring::Vegas, Scoring::Cumulative][n % 3];
                    let challenge = Some(Tier::Expert);
                    let f = Finish { difficulty: d, boards, round: boards as u32, draw3: n % 2 == 0, scoring, challenge, feats: feats.clone(), ..board(g) };
                    check_achievements(&mut p, Some(&f), today, 1);
                }
            }
        }
        let rec = DailyRecord { score: 1, seconds: 1 };
        for i in 0..400 {
            let key = Date { y: 2026, m: 1, d: 1 }.add_days(i).key();
            p.challenges.insert(key.clone(), (0..3).map(|s| (s, rec.clone())).collect());
            p.events.insert(key, 3);
        }
        check_achievements(&mut p, None, today, 1);
        let left: Vec<_> = ACHIEVEMENTS.iter().map(|a| a.id).filter(|id| !p.achievements.contains_key(*id)).collect();
        println!("left: {left:?}");
        // the peak tips are tracked move by move (see feats)
        assert!(left.iter().all(|id| ["t_tips", "g_all"].contains(id)), "can't be earned: {left:?}");
        p.achievements.insert("t_tips".into(), 1);
        assert_eq!(check_achievements(&mut p, None, today, 1).len(), 1);
    }
}
