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
            difficulty: GameKind::ALL.iter().map(|&g| (g, Difficulty::Easy)).collect(),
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
    /// skill feats seen during the game (skill awards)
    pub feats: crate::feats::Feats,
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

pub struct Achievement {
    pub id: &'static str,
    /// None = daily / collection achievements
    pub game: Option<GameKind>,
    pub name: &'static str,
    pub desc: &'static str,
    test: fn(&Progress, Option<&Finish>, Date) -> bool,
}

fn won(p: &Progress, g: GameKind) -> u32 {
    p.stats(g).won
}
fn fin(f: Option<&Finish>, g: GameKind) -> Option<&Finish> {
    f.filter(|f| f.game == g)
}

/// Award groups, as in the APK's Awards screen (one tab per game, then Challenges,
/// Events and Global).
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
            None if self.id.starts_with("d_") || self.id.starts_with("c_") => AwardCat::Challenges,
            None if self.id.starts_with("e_") => AwardCat::Events,
            None => AwardCat::Global,
        }
    }

    /// Award points (the APK shows a points value on every award).
    pub fn points(&self) -> u32 {
        let id = self.id;
        match id {
            "d_first" | "k_first" | "p_first" | "t_first" => 5,
            "l_25" | "g_100" | "d_gold" | "k_100" | "p_100" | "t_100" => 50,
            "e_10" | "c_exp10" => 40,
            "k_hard" | "p_hard" | "t_hard" | "t_s15" | "k_royal" | "p_stock" | "t_tips" | "d_week" | "c_med25" => 30,
            "k_50" | "p_50" | "t_50" | "d_30" => 25,
            "k_medium" | "p_medium" | "t_s10" | "t_spare" | "d_trio" | "e_first" | "g_all" => 15,
            "k_10" | "p_10" | "t_10" => 10,
            _ => 20,
        }
    }

    /// The description once earned, in the past tense ("Win 10 games" -> "Won 10 games").
    pub fn earned_desc(&self) -> String {
        const VERBS: [(&str, &str); 9] = [("Win ", "Won "), ("Clear ", "Cleared "), ("Score ", "Scored "), ("Complete ", "Completed "), ("Earn ", "Earned "), ("Reach ", "Reached "), ("Finish ", "Finished "), ("Remove ", "Removed "), ("Play ", "Played ")];
        for (a, b) in VERBS {
            if let Some(rest) = self.desc.strip_prefix(a) {
                return format!("{b}{rest}");
            }
        }
        self.desc.to_string()
    }

    /// Progress toward a counting award: (have, need). None for one-game feats.
    pub fn progress(&self, p: &Progress, today: Date) -> Option<(u32, u32)> {
        let wins = |g| won(p, g);
        let all: u32 = GameKind::ALL.iter().map(|&g| won(p, g)).sum();
        let (have, need) = match self.id {
            "k_10" => (wins(Klondike), 10),
            "k_50" => (wins(Klondike), 50),
            "k_100" => (wins(Klondike), 100),
            "k_streak" => (p.stats(Klondike).best_streak, 3),
            "p_10" => (wins(Pyramid), 10),
            "p_50" => (wins(Pyramid), 50),
            "p_100" => (wins(Pyramid), 100),
            "p_streak" => (p.stats(Pyramid).best_streak, 3),
            "t_10" => (wins(Tripeaks), 10),
            "t_50" => (wins(Tripeaks), 50),
            "t_100" => (wins(Tripeaks), 100),
            "d_week" => (p.daily_streak(today), 7),
            "d_30" => (p.crown_count() as u32, 30),
            "c_easy25" => (p.challenges_by_tier(crate::season::Tier::Easy), 25),
            "c_med25" => (p.challenges_by_tier(crate::season::Tier::Medium), 25),
            "c_exp10" => (p.challenges_by_tier(crate::season::Tier::Expert), 10),
            "e_10" => (p.event_trophies, 10),
            "e_play10" => (p.events_played(), 10),
            "g_all" => (GameKind::ALL.iter().filter(|&&g| won(p, g) > 0).count() as u32, 3),
            "l_10" => (p.level().level, 10),
            "l_25" => (p.level().level, 25),
            "g_100" => (all, 100),
            _ => return None,
        };
        Some((have.min(need), need))
    }
}

impl Progress {
    /// Daily challenges completed at this tier (Expert also counts Grandmaster).
    pub fn challenges_by_tier(&self, tier: crate::season::Tier) -> u32 {
        use crate::season::{ObjKind, Tier};
        let mut n = 0;
        for (date, done) in &self.challenges {
            let day = crate::season::challenges_for(date);
            for &slot in done.keys() {
                if let Some(ObjKind::Challenge(t)) = day.get(slot as usize).map(|c| c.kind) {
                    let t = if t == Tier::Grandmaster { Tier::Expert } else { t };
                    if t == tier {
                        n += 1;
                    }
                }
            }
        }
        n
    }
    /// Days on which at least one event stage was finished.
    pub fn events_played(&self) -> u32 {
        self.events.values().filter(|&&s| s >= 1).count() as u32
    }
}

use GameKind::*;
pub static ACHIEVEMENTS: &[Achievement] = &[
    Achievement { id: "k_first", game: Some(Klondike), name: "First Light", desc: "Win a game of Klondike", test: |p, _, _| won(p, Klondike) >= 1 },
    Achievement { id: "k_10", game: Some(Klondike), name: "Seasoned Dealer", desc: "Win 10 games of Klondike", test: |p, _, _| won(p, Klondike) >= 10 },
    Achievement { id: "k_50", game: Some(Klondike), name: "Klondike Legend", desc: "Win 50 games of Klondike", test: |p, _, _| won(p, Klondike) >= 50 },
    Achievement { id: "k_fast", game: Some(Klondike), name: "Quick Hands", desc: "Win Klondike in under 3 minutes", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.seconds < 180) },
    Achievement { id: "k_lean", game: Some(Klondike), name: "Economist", desc: "Win Klondike in 120 moves or fewer", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.moves <= 120) },
    Achievement { id: "k_medium", game: Some(Klondike), name: "Triple Draw", desc: "Win Klondike on Medium", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.difficulty != Difficulty::Easy) },
    Achievement { id: "k_hard", game: Some(Klondike), name: "High Roller", desc: "Win Klondike on Hard", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && f.difficulty == Difficulty::Hard) },
    Achievement { id: "k_noundo", game: Some(Klondike), name: "No Regrets", desc: "Win Klondike without Undo", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.won && !f.used_undo) },
    Achievement { id: "k_streak", game: Some(Klondike), name: "On a Roll", desc: "Win 3 Klondike games in a row", test: |p, _, _| p.stats(Klondike).streak >= 3 },
    Achievement { id: "k_score", game: Some(Klondike), name: "Big Stack", desc: "Score 1,000 points in Klondike", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.final_score >= 1000) },
    Achievement { id: "p_first", game: Some(Pyramid), name: "Cornerstone", desc: "Clear a pyramid", test: |p, _, _| won(p, Pyramid) >= 1 },
    Achievement { id: "p_10", game: Some(Pyramid), name: "Architect", desc: "Clear 10 pyramids", test: |p, _, _| won(p, Pyramid) >= 10 },
    Achievement { id: "p_50", game: Some(Pyramid), name: "Pharaoh", desc: "Clear 50 pyramids", test: |p, _, _| won(p, Pyramid) >= 50 },
    Achievement { id: "p_fast", game: Some(Pyramid), name: "Sandstorm", desc: "Clear a pyramid in under 2 minutes", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.seconds < 120) },
    Achievement { id: "p_onepass", game: Some(Pyramid), name: "Single Pass", desc: "Clear a pyramid without recycling the deck", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.pyramid_pass == 1) },
    Achievement { id: "p_medium", game: Some(Pyramid), name: "Sun Temple", desc: "Clear a pyramid on Medium or Hard", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.difficulty != Difficulty::Easy) },
    Achievement { id: "p_hard", game: Some(Pyramid), name: "Tomb Raider", desc: "Clear a pyramid on Hard", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && f.difficulty == Difficulty::Hard) },
    Achievement { id: "p_noundo", game: Some(Pyramid), name: "Set in Stone", desc: "Clear a pyramid without Undo", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.won && !f.used_undo) },
    Achievement { id: "p_streak", game: Some(Pyramid), name: "Dynasty", desc: "Clear 3 pyramids in a row", test: |p, _, _| p.stats(Pyramid).streak >= 3 },
    Achievement { id: "p_score", game: Some(Pyramid), name: "Treasure Hoard", desc: "Score 900 points in Pyramid", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.final_score >= 900) },
    Achievement { id: "t_first", game: Some(Tripeaks), name: "Base Camp", desc: "Clear all three peaks", test: |p, _, _| won(p, Tripeaks) >= 1 },
    Achievement { id: "t_10", game: Some(Tripeaks), name: "Mountaineer", desc: "Win 10 games of TriPeaks", test: |p, _, _| won(p, Tripeaks) >= 10 },
    Achievement { id: "t_50", game: Some(Tripeaks), name: "Summit Seeker", desc: "Win 50 games of TriPeaks", test: |p, _, _| won(p, Tripeaks) >= 50 },
    Achievement { id: "t_s10", game: Some(Tripeaks), name: "Chain Reaction", desc: "Make a streak of 10 cards", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.best_streak >= 10) },
    Achievement { id: "t_s15", game: Some(Tripeaks), name: "Avalanche", desc: "Make a streak of 15 cards", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.best_streak >= 15) },
    Achievement { id: "t_spare", game: Some(Tripeaks), name: "Spare Change", desc: "Win with 5 or more cards left in the deck", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.stock_left >= 5) },
    Achievement { id: "t_fast", game: Some(Tripeaks), name: "Rockslide", desc: "Win TriPeaks in under 90 seconds", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.seconds < 90) },
    Achievement { id: "t_hard", game: Some(Tripeaks), name: "Sheer Face", desc: "Win TriPeaks on Hard", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.difficulty == Difficulty::Hard) },
    Achievement { id: "t_noundo", game: Some(Tripeaks), name: "Free Solo", desc: "Win TriPeaks without Undo", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && !f.used_undo) },
    Achievement { id: "t_score", game: Some(Tripeaks), name: "Gold Rush", desc: "Score 8,000 points in TriPeaks", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.final_score >= 8000) },
    Achievement { id: "k_100", game: Some(Klondike), name: "Klondike Master", desc: "Win 100 games of Klondike", test: |p, _, _| won(p, Klondike) >= 100 },
    Achievement { id: "k_royal", game: Some(Klondike), name: "Royal Procession", desc: "Play the Jack, Queen and King of one suit to a foundation back to back", test: |_, f, _| fin(f, Klondike).is_some_and(|f| f.feats.royal) },
    Achievement { id: "p_100", game: Some(Pyramid), name: "Eternal Pyramid", desc: "Clear 100 pyramids", test: |p, _, _| won(p, Pyramid) >= 100 },
    Achievement { id: "p_stock", game: Some(Pyramid), name: "Off the Deck", desc: "Remove 3 cards in a row using only the stock and waste", test: |_, f, _| fin(f, Pyramid).is_some_and(|f| f.feats.best_stock_run >= 3) },
    Achievement { id: "t_100", game: Some(Tripeaks), name: "Peak Bagger", desc: "Clear 100 TriPeaks boards", test: |p, _, _| won(p, Tripeaks) >= 100 },
    Achievement { id: "t_tips", game: Some(Tripeaks), name: "Summit Finale", desc: "Clear a board with the three peak tips as your last three cards", test: |_, f, _| fin(f, Tripeaks).is_some_and(|f| f.won && f.feats.tips_last()) },
    Achievement { id: "c_easy25", game: None, name: "Easy Does It", desc: "Complete 25 Easy challenges", test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Easy) >= 25 },
    Achievement { id: "c_med25", game: None, name: "Middle Ground", desc: "Complete 25 Medium challenges", test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Medium) >= 25 },
    Achievement { id: "c_exp10", game: None, name: "Expert Mind", desc: "Complete 10 Expert challenges", test: |p, _, _| p.challenges_by_tier(crate::season::Tier::Expert) >= 10 },
    Achievement { id: "e_play10", game: None, name: "Regular", desc: "Play in 10 daily events", test: |p, _, _| p.events_played() >= 10 },
    Achievement { id: "d_first", game: None, name: "Daily Ritual", desc: "Complete a daily challenge", test: |p, _, _| p.crown_count() >= 1 },
    Achievement { id: "d_trio", game: None, name: "Perfect Day", desc: "Complete all three challenges in one day", test: |p, _, _| p.challenges.values().any(|d| d.len() >= crate::season::CHALLENGES_PER_DAY) || p.daily.values().any(|d| d.len() >= 3) },
    Achievement { id: "d_week", game: None, name: "Devoted", desc: "Complete challenges 7 days in a row", test: |p, _, today| p.daily_streak(today) >= 7 },
    Achievement { id: "d_30", game: None, name: "Crown Collector", desc: "Earn 30 crowns", test: |p, _, _| p.crown_count() >= 30 },
    Achievement { id: "g_all", game: None, name: "Triple Threat", desc: "Win each of the three games", test: |p, _, _| GameKind::ALL.iter().all(|&g| won(p, g) > 0) },
    Achievement { id: "d_gm", game: None, name: "Expert Solver", desc: "Complete an Expert challenge", test: |p, _, _| {
        p.challenges.iter().any(|(date, done)| {
            let day = crate::season::challenges_for(date);
            done.keys().any(|&slot| day.get(slot as usize).is_some_and(|c| matches!(c.kind, crate::season::ObjKind::Challenge(t) if t >= crate::season::Tier::Expert)))
        })
    } },
    Achievement { id: "d_gold", game: None, name: "Golden Month", desc: "Earn a gold monthly badge", test: |p, _, _| p.any_gold_month() },
    Achievement { id: "e_first", game: None, name: "Event Champion", desc: "Finish a daily event", test: |p, _, _| p.event_trophies >= 1 },
    Achievement { id: "e_10", game: None, name: "Event Legend", desc: "Finish 10 daily events", test: |p, _, _| p.event_trophies >= 10 },
    Achievement { id: "l_10", game: None, name: "Rising Star", desc: "Reach player level 10", test: |p, _, _| p.level().level >= 10 },
    Achievement { id: "l_25", game: None, name: "Card Royalty", desc: "Reach player level 25", test: |p, _, _| p.level().level >= 25 },
    Achievement { id: "g_100", game: None, name: "Centurion", desc: "Win 100 games in total", test: |p, _, _| GameKind::ALL.iter().map(|&g| won(p, g)).sum::<u32>() >= 100 },
];

/// Unlocks anything newly earned and returns it.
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
        assert_eq!(ACHIEVEMENTS.len(), 52);
    }
}
