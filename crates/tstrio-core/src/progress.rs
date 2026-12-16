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
    /// the frame-rate counter (Settings, or Ctrl+Shift+F)
    pub show_fps: bool,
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
            show_fps: false,
            difficulty: GameKind::ALL.iter().map(|&g| (g, Difficulty::Easy)).collect(),
            boards: BTreeMap::new(),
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
    /// JSON of the game in progress, so it can be resumed.
    pub saved: Option<serde_json::Value>,
    /// JSON of the daily challenge or event stage in progress, kept apart from
    /// the free-play game so neither one ends the other.
    pub saved_obj: Option<serde_json::Value>,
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
            "c_easy50" => (p.challenges_by_tier(Tier::Easy), 50),
            "c_med50" => (p.challenges_by_tier(Tier::Medium), 50),
            "c_exp50" => (p.challenges_by_tier(Tier::Expert), 50),
            "c_100" => (p.challenges_total(), 100),
            "c_k10" => (p.challenges_for_game(Klondike), 10),
            "c_p10" => (p.challenges_for_game(Pyramid), 10),
            "c_t10" => (p.challenges_for_game(Tripeaks), 10),
            "e_play10" => (p.events_played(), 10),
            "e_10" => (p.event_trophies, 10),
            "g_lv10" => (p.level().level, 10),
            "g_lv25" => (p.level().level, 25),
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
    // Pyramid
    Achievement { id: "p_win10", game: Some(Pyramid), name: "Cornerstone", desc: "Clear 10 Pyramid boards", points: 15, test: |p, _, _| won(p, Pyramid) >= 10 },
    Achievement { id: "p_win100", game: Some(Pyramid), name: "Pharaoh", desc: "Clear 100 Pyramid boards", points: 50, test: |p, _, _| won(p, Pyramid) >= 100 },
    Achievement { id: "p_stock", game: Some(Pyramid), name: "Off the Deck", desc: "Remove at least 3 cards in a row using only the stock pile", points: 30, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.feats.best_stock_run >= 3) },
    Achievement { id: "p_waste3", game: Some(Pyramid), name: "Top Three", desc: "Remove cards from the pyramid using the top three cards of the waste pile", points: 30, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.feats.best_waste_top_run >= 3) },
    Achievement { id: "p_hard", game: Some(Pyramid), name: "Tomb Raider", desc: "Clear a Pyramid board on Hard or harder", points: 25, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.difficulty.at_least(Difficulty::Hard)) },
    Achievement { id: "p_three", game: Some(Pyramid), name: "Dynasty", desc: "Clear 3 Pyramid boards in one game", points: 25, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.round >= 3) },
    Achievement { id: "p_fast", game: Some(Pyramid), name: "Sandstorm", desc: "Clear a Pyramid board in 2 minutes or less", points: 20, test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.seconds <= 120) },
    // TriPeaks
    Achievement { id: "t_win10", game: Some(Tripeaks), name: "Base Camp", desc: "Clear 10 TriPeaks boards", points: 15, test: |p, _, _| won(p, Tripeaks) >= 10 },
    Achievement { id: "t_win100", game: Some(Tripeaks), name: "Summit Seeker", desc: "Clear 100 TriPeaks boards", points: 50, test: |p, _, _| won(p, Tripeaks) >= 100 },
    Achievement { id: "t_14", game: Some(Tripeaks), name: "Avalanche", desc: "Take 14 cards off the board in a row without using the stock pile", points: 30, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.best_streak >= 14) },
    Achievement { id: "t_tips", game: Some(Tripeaks), name: "Summit Finale", desc: "Clear a board where your last three cards are the single cards at the top of each peak", points: 30, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.feats.tips_last()) },
    Achievement { id: "t_hard", game: Some(Tripeaks), name: "Sheer Face", desc: "Clear a TriPeaks board on Hard or harder", points: 25, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.difficulty.at_least(Difficulty::Hard)) },
    Achievement { id: "t_three", game: Some(Tripeaks), name: "Range Runner", desc: "Clear 3 TriPeaks boards in one game", points: 25, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.round >= 3) },
    Achievement { id: "t_fast", game: Some(Tripeaks), name: "Rockslide", desc: "Clear a TriPeaks board in 90 seconds or less", points: 20, test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.seconds <= 90) },
    // Daily challenges
    Achievement { id: "c_first", game: None, name: "First Challenge", desc: "Complete a daily challenge", points: 10, test: |p, _, _| p.challenges_total() >= 1 },
    Achievement { id: "c_day", game: None, name: "Perfect Day", desc: "Complete all three daily challenges in one day", points: 20, test: |p, _, _| p.challenges.values().any(|d| d.len() >= crate::season::CHALLENGES_PER_DAY) },
    Achievement { id: "c_easy50", game: None, name: "Easy Going", desc: "Complete 50 Easy challenges", points: 25, test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Easy) >= 50 },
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
    // Events
    Achievement { id: "e_first", game: None, name: "Event Finisher", desc: "Complete every stage of a daily event", points: 15, test: |p, _, _| p.event_trophies >= 1 },
    Achievement { id: "e_play10", game: None, name: "Regular", desc: "Play in 10 daily events", points: 20, test: |p, _, _| p.events_played() >= 10 },
    Achievement { id: "e_10", game: None, name: "Event Legend", desc: "Complete 10 daily events", points: 30, test: |p, _, _| p.event_trophies >= 10 },
    Achievement { id: "e_nsd", game: None, name: "Solitaire Day", desc: "Complete the daily event on National Solitaire Day (May 22)", points: 25, test: |p, _, _| p.events.iter().any(|(k, &s)| k.ends_with("-05-22") && s >= 3) },
    // Global
    Achievement { id: "g_lv10", game: None, name: "Rising Star", desc: "Reach level 10 in any game", points: 20, test: |p, _, _| p.level().level >= 10 },
    Achievement { id: "g_lv25", game: None, name: "Card Royalty", desc: "Reach level 25 in any game", points: 40, test: |p, _, _| p.level().level >= 25 },
];

pub fn check_achievements(p: &mut Progress, f: Option<&Finish>, today: Date, now_secs: u64) -> Vec<&'static Achievement> {
    let mut out = vec![];
    for a in ACHIEVEMENTS {
        if p.achievements.contains_key(a.id) {
            continue;
        }
        if (a.test)(p, f, today) {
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
        assert_eq!(ACHIEVEMENTS.len(), 40);
    }
}
