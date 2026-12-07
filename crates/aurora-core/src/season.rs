//! Player and per-game levels and XP, the three daily challenges (one per game,
//! each at a random tier from Easy to Expert, at most one Expert a day), the
//! daily event (three stages, one per game) and monthly badges.

use crate::cards::*;
use crate::progress::{DailyRecord, Date, Finish, Progress};
use serde::{Deserialize, Serialize};

// ---------- player level ----------

pub struct LevelInfo {
    pub level: u32,
    /// XP earned inside the current level
    pub into: u64,
    /// XP the current level needs in total
    pub need: u64,
    pub title: &'static str,
}

/// XP needed to go from `level` to `level + 1`.
pub fn level_need(level: u32) -> u64 {
    (300 + 150 * (level as u64 - 1)).min(3000)
}

pub fn level_title(level: u32) -> &'static str {
    match level {
        0..=4 => "Novice",
        5..=9 => "Apprentice",
        10..=19 => "Card Shark",
        20..=34 => "Expert",
        35..=49 => "Master",
        _ => "Grandmaster",
    }
}

pub fn level_of(xp: u64) -> LevelInfo {
    let mut level = 1;
    let mut left = xp;
    while left >= level_need(level) {
        left -= level_need(level);
        level += 1;
    }
    LevelInfo { level, into: left, need: level_need(level), title: level_title(level) }
}

/// XP for winning a regular game.
pub fn win_xp(game: GameKind, d: Difficulty, final_score: i32) -> u64 {
    let base = match game {
        GameKind::Klondike => 120.0,
        _ => 90.0,
    };
    let mult = match d {
        Difficulty::Easy => 1.0,
        Difficulty::Medium => 1.5,
        Difficulty::Hard => 2.0,
    };
    (base * mult) as u64 + (final_score.max(0) as u64 / 50).min(150)
}

pub const ACHIEVEMENT_XP: u64 = 50;
pub const EVENT_BONUS_XP: u64 = 300;

// ---------- challenge tiers and targets ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tier {
    Easy,
    Medium,
    Hard,
    Expert,
    Grandmaster,
}

impl Tier {
    pub const ALL: [Tier; 5] = [Tier::Easy, Tier::Medium, Tier::Hard, Tier::Expert, Tier::Grandmaster];
    pub fn label(self) -> &'static str {
        match self {
            Tier::Easy => "Easy",
            Tier::Medium => "Medium",
            Tier::Hard => "Hard",
            Tier::Expert => "Expert",
            Tier::Grandmaster => "Grandmaster",
        }
    }
    pub fn index(self) -> u8 {
        self as u8
    }
    pub fn from_index(i: u8) -> Tier {
        Tier::ALL[(i as usize).min(4)]
    }
    pub fn xp(self) -> u64 {
        [100, 150, 250, 400, 600][self as usize]
    }
    /// Badge colour for the tier.
    pub fn color(self) -> &'static str {
        ["#3fcf8e", "#4aa8ff", "#a77bff", "#ff9b3d", "#ff5470"][self as usize]
    }
    /// Deal rules used for the tier. Daily play is meant to be fun, so every
    /// tier deals on the friendliest rules (Draw 1, most passes, wrap-around),
    /// and `Game::new_winnable` only hands out deals a casual player wins.
    /// The tier changes the goal and the XP, not the cards.
    pub fn rules(self) -> Difficulty {
        Difficulty::Easy
    }
}

/// What a challenge asks for. Every field that is set must be met.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Target {
    pub win: bool,
    pub time: Option<u32>,
    pub no_undo: bool,
    pub min_score: Option<i32>,
    pub max_moves: Option<u32>,
    pub streak: Option<u32>,
    pub peaks: Option<u32>,
}

impl Target {
    /// True when the target can only be judged at the end of the game.
    pub fn needs_finish(&self) -> bool {
        self.win || self.time.is_some() || self.no_undo || self.min_score.is_some() || self.max_moves.is_some()
    }
    pub fn met(&self, f: &Finish) -> bool {
        let ended_ok = !self.needs_finish() || f.won;
        ended_ok
            && self.time.is_none_or(|t| f.seconds <= t)
            && (!self.no_undo || !f.used_undo)
            && self.min_score.is_none_or(|s| f.final_score >= s)
            && self.max_moves.is_none_or(|m| f.moves <= m)
            && self.streak.is_none_or(|s| f.best_streak >= s)
            && self.peaks.is_none_or(|p| f.peaks_cleared >= p)
    }
}

const fn t() -> Target {
    Target { win: false, time: None, no_undo: false, min_score: None, max_moves: None, streak: None, peaks: None }
}
const WIN: Target = Target { win: true, ..t() };

fn templates(g: GameKind, tier: Tier) -> Vec<(Target, &'static str)> {
    use GameKind::*;
    use Tier::*;
    match (g, tier) {
        (Klondike, Easy) => vec![(WIN, "Solve the deal")],
        (Klondike, Medium) => vec![(WIN, "Solve the deal"), (Target { min_score: Some(400), ..WIN }, "Solve the deal with 400+ points")],
        (Klondike, Hard) => vec![(Target { time: Some(900), ..WIN }, "Solve the deal within 15 minutes"), (Target { min_score: Some(400), ..WIN }, "Solve the deal with 400+ points")],
        (Klondike, Expert) => vec![(Target { time: Some(720), ..WIN }, "Solve the deal within 12 minutes"), (Target { no_undo: true, ..WIN }, "Solve the deal without using Undo")],
        (Klondike, Grandmaster) => vec![(Target { time: Some(300), no_undo: true, ..WIN }, "Solve within 5 minutes without Undo"), (Target { max_moves: Some(140), no_undo: true, ..WIN }, "Solve in 140 moves or fewer without Undo")],
        (Pyramid, Easy) => vec![(WIN, "Clear the pyramid")],
        (Pyramid, Medium) => vec![(WIN, "Clear the pyramid"), (Target { time: Some(900), ..WIN }, "Clear the pyramid within 15 minutes")],
        (Pyramid, Hard) => vec![(Target { time: Some(600), ..WIN }, "Clear the pyramid within 10 minutes"), (Target { no_undo: true, ..WIN }, "Clear the pyramid without using Undo")],
        (Pyramid, Expert) => vec![(Target { time: Some(420), ..WIN }, "Clear the pyramid within 7 minutes"), (Target { no_undo: true, ..WIN }, "Clear the pyramid without using Undo")],
        (Pyramid, Grandmaster) => vec![(Target { time: Some(180), no_undo: true, ..WIN }, "Clear within 3 minutes without Undo")],
        (Tripeaks, Easy) => vec![(WIN, "Clear all three peaks"), (Target { streak: Some(5), ..t() }, "Make a streak of 5 cards")],
        (Tripeaks, Medium) => vec![(WIN, "Clear all three peaks"), (Target { streak: Some(6), ..t() }, "Make a streak of 6 cards")],
        (Tripeaks, Hard) => vec![(Target { time: Some(480), ..WIN }, "Clear the board within 8 minutes"), (Target { peaks: Some(2), ..t() }, "Clear 2 of the 3 peaks")],
        (Tripeaks, Expert) => vec![(Target { time: Some(360), ..WIN }, "Clear the board within 6 minutes"), (Target { no_undo: true, ..WIN }, "Clear the board without using Undo")],
        (Tripeaks, Grandmaster) => vec![(Target { time: Some(150), no_undo: true, ..WIN }, "Clear within 2½ minutes without Undo")],
    }
}

// ---------- objectives (challenges and event stages) ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjKind {
    Challenge(Tier),
    /// stage 0, 1 or 2 of the daily event
    Event(u8),
}

#[derive(Clone, Debug)]
pub struct Objective {
    pub date: String,
    pub kind: ObjKind,
    pub game: GameKind,
    pub seed: u32,
    pub difficulty: Difficulty,
    pub target: Target,
    pub text: &'static str,
    pub xp: u64,
}

impl Objective {
    /// A stable id, saved with a game in progress: "c:2026-12-06:4" or "e:2026-12-06:1".
    pub fn id(&self) -> String {
        match self.kind {
            ObjKind::Challenge(_) => format!("c:{}:{}", self.date, self.slot()),
            ObjKind::Event(s) => format!("e:{}:{}", self.date, s),
        }
    }
    /// A challenge's place in the day's list (its game: 0 Klondike, 1 Pyramid, 2 TriPeaks).
    pub fn slot(&self) -> u8 {
        GameKind::ALL.iter().position(|&g| g == self.game).unwrap_or(0) as u8
    }
    pub fn from_id(id: &str) -> Option<Objective> {
        let mut it = id.splitn(3, ':');
        let (k, date, n) = (it.next()?, it.next()?, it.next()?.parse::<u8>().ok()?);
        Date::parse(date)?;
        match k {
            "c" => challenges_for(date).into_iter().nth(n as usize),
            "e" => event_for(date).stages.into_iter().nth(n as usize),
            _ => None,
        }
    }
    pub fn title(&self) -> String {
        match self.kind {
            ObjKind::Challenge(t) => format!("{} challenge", t.label()),
            ObjKind::Event(s) => format!("Event · stage {}", s + 1),
        }
    }
}

fn pick<'a>(rnd: &mut Mulberry32, v: &'a [(Target, &'static str)]) -> &'a (Target, &'static str) {
    &v[(rnd.next_f64() * v.len() as f64).floor() as usize % v.len()]
}

/// Daily challenges per day: one for each game.
pub const CHALLENGES_PER_DAY: usize = 3;

/// Tiers a daily challenge can have: never above Expert.
pub const DAILY_TIERS: [Tier; 4] = [Tier::Easy, Tier::Medium, Tier::Hard, Tier::Expert];

/// Most Medium challenges in one day.
pub const MAX_MEDIUM_PER_DAY: usize = 2;

/// The day's tiers, one per game: picked at random from the date, Easy to Expert.
/// A day with an Expert challenge has only one, and the other two are Easy;
/// otherwise at most two are Medium (a third Medium becomes Easy or Hard).
fn daily_tiers(rnd: &mut Mulberry32) -> Vec<Tier> {
    let mut roll = |n: usize| (rnd.next_f64() * n as f64) as usize % n;
    let mut tiers: Vec<Tier> = (0..CHALLENGES_PER_DAY).map(|_| DAILY_TIERS[roll(DAILY_TIERS.len())]).collect();
    if let Some(e) = tiers.iter().position(|&t| t == Tier::Expert) {
        for (i, t) in tiers.iter_mut().enumerate() {
            if i != e {
                *t = Tier::Easy;
            }
        }
    } else {
        while tiers.iter().filter(|&&t| t == Tier::Medium).count() > MAX_MEDIUM_PER_DAY {
            let mediums: Vec<usize> = (0..tiers.len()).filter(|&i| tiers[i] == Tier::Medium).collect();
            let i = mediums[roll(mediums.len())];
            tiers[i] = if roll(2) == 0 { Tier::Easy } else { Tier::Hard };
        }
    }
    tiers
}

/// The day's challenges: one per game (Klondike, Pyramid, TriPeaks, in that order),
/// at the tiers from `daily_tiers`.
pub fn challenges_for(date: &str) -> Vec<Objective> {
    let mut rnd = Mulberry32::new(hash_string(&format!("challenges:{date}")));
    let tiers = daily_tiers(&mut rnd);
    GameKind::ALL
        .iter()
        .zip(tiers)
        .map(|(&game, tier)| {
            let (target, text) = *pick(&mut rnd, &templates(game, tier));
            Objective {
                date: date.to_string(),
                kind: ObjKind::Challenge(tier),
                game,
                seed: hash_string(&format!("challenge:{date}:{}:{}", game.key(), tier.index())),
                difficulty: tier.rules(),
                target,
                text,
                xp: tier.xp(),
            }
        })
        .collect()
}

pub struct DailyEvent {
    pub date: String,
    pub name: &'static str,
    pub blurb: &'static str,
    pub stages: Vec<Objective>,
}

const EVENTS: [(&str, &str); 12] = [
    ("Northern Lights", "Three deals under a shimmering sky."),
    ("Golden Hour", "Play through the warm evening light."),
    ("Midnight Express", "All aboard for three quick stops."),
    ("Royal Court", "Kings and queens request your presence."),
    ("Summit Sprint", "Climb from the valley to the peak."),
    ("Desert Caravan", "Cross the dunes one deal at a time."),
    ("Harbor Lights", "Steer three deals safely home."),
    ("Crystal Caves", "Find the path through glittering halls."),
    ("Autumn Market", "A stroll through three busy stalls."),
    ("Star Gazer", "Connect three bright constellations."),
    ("Ocean Breeze", "Ride the tide through three games."),
    ("Lantern Festival", "Light three lanterns before nightfall."),
];

/// Today's event: three stages (one per game) that unlock in order.
pub fn event_for(date: &str) -> DailyEvent {
    let mut rnd = Mulberry32::new(hash_string(&format!("event:{date}")));
    let (name, blurb) = EVENTS[(rnd.next_f64() * EVENTS.len() as f64) as usize % EVENTS.len()];
    let mut games = GameKind::ALL.to_vec();
    for i in (1..3).rev() {
        let j = (rnd.next_f64() * (i + 1) as f64) as usize % (i + 1);
        games.swap(i, j);
    }
    let tiers = [Tier::Easy, Tier::Medium, Tier::Hard];
    let stages = games
        .into_iter()
        .enumerate()
        .map(|(i, game)| {
            let tier = tiers[i];
            let (target, text) = *pick(&mut rnd, &templates(game, tier));
            Objective {
                date: date.to_string(),
                kind: ObjKind::Event(i as u8),
                game,
                seed: hash_string(&format!("event:{date}:{i}")),
                difficulty: tier.rules(),
                target,
                text,
                xp: [150, 250, 400][i],
            }
        })
        .collect();
    DailyEvent { date: date.to_string(), name, blurb, stages }
}

// ---------- monthly badges ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Badge {
    Bronze,
    Silver,
    Gold,
}
impl Badge {
    pub fn label(self) -> &'static str {
        match self {
            Badge::Bronze => "Bronze",
            Badge::Silver => "Silver",
            Badge::Gold => "Gold",
        }
    }
}

/// Days needed in a month for each badge: bronze 10, silver 20, gold every day.
pub fn badge_needs(y: i32, m: u32) -> [u32; 3] {
    [10, 20, Date { y, m, d: 1 }.days_in_month()]
}

// ---------- progress helpers ----------

impl Progress {
    pub fn level(&self) -> LevelInfo {
        level_of(self.xp)
    }
    /// One game's own level, from the XP earned playing it.
    pub fn game_level(&self, k: GameKind) -> LevelInfo {
        level_of(self.game_xp.get(&k).copied().unwrap_or(0))
    }
    /// Adds XP to one game's level; returns (level before, level after).
    pub fn add_game_xp(&mut self, k: GameKind, n: u64) -> (u32, u32) {
        let before = self.game_level(k).level;
        *self.game_xp.entry(k).or_insert(0) += n;
        (before, self.game_level(k).level)
    }
    /// Adds XP; returns (level before, level after).
    pub fn add_xp(&mut self, n: u64) -> (u32, u32) {
        let before = self.level().level;
        self.xp += n;
        (before, self.level().level)
    }
    /// `slot` is [`Objective::slot`] (one challenge per game a day).
    pub fn challenge_done(&self, date: &str, slot: u8) -> bool {
        self.challenges.get(date).is_some_and(|d| d.contains_key(&slot))
    }
    pub fn mark_challenge(&mut self, date: &str, slot: u8, rec: DailyRecord) {
        self.challenges.entry(date.to_string()).or_default().entry(slot).or_insert(rec);
    }
    pub fn challenges_done_on(&self, date: &str) -> usize {
        self.challenges.get(date).map_or(0, |d| d.len())
    }
    /// How many event stages are finished for a date (they unlock in order).
    pub fn event_stage(&self, date: &str) -> u8 {
        self.events.get(date).copied().unwrap_or(0)
    }
    /// Marks a stage done; returns true when this finished the whole event.
    pub fn mark_event_stage(&mut self, date: &str, stage: u8) -> bool {
        let cur = self.event_stage(date);
        if stage != cur || cur >= 3 {
            return false;
        }
        self.events.insert(date.to_string(), cur + 1);
        if cur + 1 == 3 {
            self.event_trophies += 1;
            return true;
        }
        false
    }
    /// Days in a month on which all of the day's challenges were completed.
    pub fn perfect_days(&self, y: i32, m: u32) -> u32 {
        let prefix = format!("{y:04}-{m:02}-");
        self.challenges.iter().filter(|(k, v)| k.starts_with(&prefix) && v.len() >= CHALLENGES_PER_DAY).count() as u32
    }
    pub fn month_badge(&self, y: i32, m: u32) -> Option<Badge> {
        let n = self.perfect_days(y, m);
        let need = badge_needs(y, m);
        if n >= need[2] {
            Some(Badge::Gold)
        } else if n >= need[1] {
            Some(Badge::Silver)
        } else if n >= need[0] {
            Some(Badge::Bronze)
        } else {
            None
        }
    }
    pub fn any_gold_month(&self) -> bool {
        let mut months: Vec<(i32, u32)> = self.challenges.keys().filter_map(|k| Date::parse(k)).map(|d| (d.y, d.m)).collect();
        months.dedup();
        months.into_iter().any(|(y, m)| self.month_badge(y, m) == Some(Badge::Gold))
    }
}

#[cfg(test)]
mod daily_tier_tests {
    use super::*;

    #[test]
    fn never_above_expert_and_at_most_one_expert_a_day() {
        let (mut days_with_expert, mut days) = (0, 0);
        for y in 2025..2029 {
            for m in 1..=12 {
                for d in 1..=28 {
                    let date = format!("{y:04}-{m:02}-{d:02}");
                    let cs = challenges_for(&date);
                    assert_eq!(cs.len(), CHALLENGES_PER_DAY);
                    let tiers: Vec<Tier> = cs.iter().map(|c| match c.kind {
                        ObjKind::Challenge(t) => t,
                        _ => panic!("not a challenge"),
                    }).collect();
                    assert!(!tiers.contains(&Tier::Grandmaster), "{date}: {tiers:?}");
                    let experts = tiers.iter().filter(|&&t| t == Tier::Expert).count();
                    assert!(experts <= 1, "{date}: {tiers:?}");
                    if experts == 1 {
                        assert_eq!(tiers.iter().filter(|&&t| t == Tier::Easy).count(), 2, "{date}: {tiers:?}");
                    }
                    let mediums = tiers.iter().filter(|&&t| t == Tier::Medium).count();
                    assert!(mediums <= MAX_MEDIUM_PER_DAY, "{date}: {tiers:?}");
                    days += 1;
                    days_with_expert += (experts == 1) as u32;
                }
            }
        }
        // Expert still shows up regularly
        assert!(days_with_expert > days / 4, "{days_with_expert} of {days}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Finish;

    #[test]
    fn levels() {
        assert_eq!(level_of(0).level, 1);
        assert_eq!(level_of(299).level, 1);
        assert_eq!(level_of(300).level, 2);
        assert_eq!(level_of(300 + 450).level, 3);
        assert_eq!(level_title(50), "Grandmaster");
    }

    #[test]
    fn daily_sets() {
        for k in 0..60 {
            let d = Date { y: 2026, m: 11, d: 1 }.add_days(k).key();
            let c = challenges_for(&d);
            assert_eq!(c.len(), CHALLENGES_PER_DAY);
            for (i, g) in GameKind::ALL.iter().enumerate() {
                assert_eq!(c[i].game, *g, "{d}: one challenge per game, in order");
            }
            for o in &c {
                assert_eq!(Objective::from_id(&o.id()).unwrap().seed, o.seed);
            }
            let e = event_for(&d);
            assert_eq!(e.stages.len(), 3);
            let mut gs: Vec<_> = e.stages.iter().map(|s| s.game).collect();
            gs.sort_by_key(|g| g.key());
            gs.dedup();
            assert_eq!(gs.len(), 3);
        }
        assert_eq!(challenges_for("2026-12-06")[0].id(), "c:2026-12-06:0");
    }

    #[test]
    fn targets() {
        let f = Finish {
            game: GameKind::Tripeaks,
            won: false,
            seconds: 50,
            final_score: 0,
            moves: 10,
            difficulty: Difficulty::Easy,
            used_undo: false,
            pyramid_pass: 0,
            best_streak: 7,
            peaks_cleared: 0,
            stock_left: 0,
            score_before_bonus: 0,
            feats: Default::default(),
        };
        assert!(Target { streak: Some(7), ..t() }.met(&f));
        assert!(!WIN.met(&f));
        assert!(!Target { time: Some(60), ..WIN }.met(&f));
    }

    #[test]
    fn events_and_badges() {
        let mut p = Progress::default();
        assert!(!p.mark_event_stage("2026-12-06", 1));
        assert!(!p.mark_event_stage("2026-12-06", 0));
        assert!(!p.mark_event_stage("2026-12-06", 1));
        assert!(p.mark_event_stage("2026-12-06", 2));
        assert_eq!(p.event_trophies, 1);
        for d in 1..=10 {
            for slot in 0..CHALLENGES_PER_DAY as u8 {
                p.mark_challenge(&format!("2026-12-{d:02}"), slot, DailyRecord { score: 1, seconds: 1 });
            }
        }
        assert_eq!(p.month_badge(2026, 12), Some(Badge::Bronze));
    }
}
