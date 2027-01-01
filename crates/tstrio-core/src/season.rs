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

/// XP needed to gain each level, from the APK's level requirements table
/// (level 1 -> 2 needs 150, 2 -> 3 needs 800, ...); every level after the table needs 5,250.
pub const LEVEL_XP: [u64; 40] = [
    150, 800, 1200, 1600, 1800, 2000, 2200, 2400, 2600, 2650, 2700, 2750, 2800, 2850, 2900, 2950, 3000, 3050, 3100, 3200, 3300, 3400, 3500, 3600, 3700, 3800, 3900, 4000, 4100, 4200, 4300, 4400, 4500, 4600, 4700, 4800, 4900, 5000, 5100, 5250,
];

/// XP needed to go from `level` to `level + 1`.
pub fn level_need(level: u32) -> u64 {
    LEVEL_XP.get(level.saturating_sub(1) as usize).copied().unwrap_or(5250)
}

/// Level titles as in the APK: a new title every 5 levels up to 95, then the
/// Grandmaster ranks (Bronze from 200, Silver 300, Gold 400, Diamond 500).
pub fn level_title(level: u32) -> &'static str {
    const NAMES: [&str; 20] = [
        "Beginner", "Recruit", "Enthusiast", "Apprentice", "Aficionado", "Specialist", "Graduate", "Talented", "Skilled", "Seasoned", "Expert", "Veteran", "Pro", "Card Shark", "Genius", "Master", "Superstar", "Ace", "Champion", "Legend",
    ];
    match level {
        0..=99 => NAMES[(level / 5).min(19) as usize],
        100..=199 => "Grandmaster",
        200..=299 => "Bronze Grandmaster",
        300..=399 => "Silver Grandmaster",
        400..=499 => "Gold Grandmaster",
        _ => "Diamond Grandmaster",
    }
}

/// A game's level title, with the game name and rank number from level 100
/// ("Klondike Grandmaster", "Klondike Grandmaster 3", "Bronze Grandmaster 2").
pub fn game_level_title(game: GameKind, level: u32) -> String {
    let t = level_title(level);
    if level < 100 {
        return t.to_string();
    }
    let n = (level % 100) / 10;
    let base = if level < 200 { format!("{} {t}", game.name()) } else { t.to_string() };
    if n == 0 { base } else { format!("{base} {n}") }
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

/// XP for a win, from the APK's rewards table (Easy ... Grandmaster):
/// Klondike 300 / 500 / 700 / 1,000 / 2,000 / 3,000 (Draw 3 has no Easy, so it
/// starts at 500); Pyramid and TriPeaks for clearing a set of 1, 2 or 3 boards:
/// 150-1,600, 400-4,000 and 700-6,000. Random deals and losses earn no XP
/// (in the APK those rewards are premium-only).
pub fn win_xp(game: GameKind, d: Difficulty, draw3: bool, boards: u8) -> u64 {
    let Some(i) = d.rank() else { return 0 };
    let i = i as usize;
    match game {
        GameKind::Klondike => {
            let xp = [300, 500, 700, 1_000, 2_000, 3_000][i];
            if draw3 { xp.max(500) } else { xp }
        }
        _ => match boards {
            0 | 1 => [150, 250, 350, 500, 800, 1_600][i],
            2 => [400, 600, 800, 1_200, 2_000, 4_000][i],
            _ => [700, 1_000, 1_500, 2_000, 3_000, 6_000][i],
        },
    }
}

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
    /// XP for completing a challenge, from the APK's challenge rewards
    /// (Easy 300, Medium 500, Hard 1,000, Expert 2,000; Grandmaster 3,000).
    pub fn xp(self) -> u64 {
        [300, 500, 1000, 2000, 3000][self as usize]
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

/// Cards a Card Challenge asks the player to clear (Klondike: send to the
/// foundations; Pyramid: remove; TriPeaks: take off the board). rank 0 = any card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CardGoal {
    pub rank: u8,
    pub suit: Option<u8>,
    pub count: u8,
}

/// What a challenge asks for. Every field that is set must be met. `time` and
/// `max_moves` limit when the goal is reached ("in 5:00 or less", "in no more
/// than 40 moves"); goals that don't need a win complete the moment they are met.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub win: bool,
    pub time: Option<u32>,
    pub no_undo: bool,
    /// score at the end of a won game
    pub min_score: Option<i32>,
    pub max_moves: Option<u32>,
    pub streak: Option<u32>,
    pub peaks: Option<u32>,
    /// Score Challenge: reach this score at any point
    pub reach_score: Option<i32>,
    /// Card Challenge
    pub cards: Option<CardGoal>,
    /// Board Challenge (Pyramid / TriPeaks): clear this many boards in a row
    pub boards: Option<u8>,
}

impl Target {
    /// True when the target can only be judged at the end of the game.
    pub fn needs_finish(&self) -> bool {
        self.win || self.no_undo || self.min_score.is_some() || self.boards.is_some()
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
            && self.reach_score.is_none_or(|s| f.final_score >= s)
            && self.cards.is_none_or(|g| card_count(g, &f.cleared) >= g.count as usize)
            && self.boards.is_none_or(|b| f.round >= b as u32)
    }
    /// What kept a finished game from meeting the target, in plain words
    /// (the first thing missed); None when it was met.
    pub fn shortfall(&self, f: &Finish) -> Option<String> {
        if self.met(f) {
            return None;
        }
        let clock = |s: u32| format!("{}:{:02}", s / 60, s % 60);
        let cards = |n: usize| format!("{n} {}", if n == 1 { "card" } else { "cards" });
        if let Some(s) = self.streak.filter(|&s| f.best_streak < s) {
            return Some(format!("Your longest streak was {}. You needed {s}.", cards(f.best_streak as usize)));
        }
        if let Some(p) = self.peaks.filter(|&p| f.peaks_cleared < p) {
            return Some(format!("You cleared {} of {p} peaks.", f.peaks_cleared));
        }
        if let Some(g) = self.cards.filter(|&g| card_count(g, &f.cleared) < g.count as usize) {
            return Some(format!("You cleared {} of the {} cards needed.", card_count(g, &f.cleared), g.count));
        }
        if let Some(s) = self.reach_score.max(self.min_score).filter(|&s| f.final_score < s) {
            return Some(format!("You scored {}. You needed {s}.", f.final_score));
        }
        if self.no_undo && f.used_undo {
            return Some("Undo was used, and this goal doesn't allow it.".to_string());
        }
        if let Some(t) = self.time.filter(|&t| f.seconds > t) {
            return Some(format!("You took {}. The limit was {}.", clock(f.seconds), clock(t)));
        }
        if let Some(m) = self.max_moves.filter(|&m| f.moves > m) {
            return Some(format!("You made {} moves. The limit was {m}.", f.moves));
        }
        Some("The goal wasn't reached this time.".to_string())
    }
}

/// Cards in `cleared` that a Card Challenge counts.
pub fn card_count(g: CardGoal, cleared: &[Card]) -> usize {
    cleared.iter().filter(|&&c| (g.rank == 0 || rank(c) == g.rank) && g.suit.is_none_or(|s| suit(c) == s as usize)).count()
}

const fn t() -> Target {
    Target { win: false, time: None, no_undo: false, min_score: None, max_moves: None, streak: None, peaks: None, reach_score: None, cards: None, boards: None }
}
const WIN: Target = Target { win: true, ..t() };
const fn score(s: i32) -> Target {
    Target { reach_score: Some(s), ..t() }
}
const fn cards(rank: u8, suit: Option<u8>, count: u8) -> Target {
    Target { cards: Some(CardGoal { rank, suit, count }), ..t() }
}

// The APK's challenge types: Solve (Klondike) / Board (Pyramid, TriPeaks),
// Score and Card challenges, each also in a Timed and a Moves version, plus
// multi-board Board challenges and TriPeaks combo (streak) challenges.
const SOLVE: &str = "Solve Challenge";
const TIMED_SOLVE: &str = "Timed Solve Challenge";
const MOVES_SOLVE: &str = "Moves Solve Challenge";
const SCORE: &str = "Score Challenge";
const TIMED_SCORE: &str = "Timed Score Challenge";
const MOVES_SCORE: &str = "Moves Score Challenge";
const CARD: &str = "Card Challenge";
const TIMED_CARD: &str = "Timed Card Challenge";
const MOVES_CARD: &str = "Moves Card Challenge";
const BOARD: &str = "Board Challenge";
const TIMED_BOARD: &str = "Timed Board Challenge";
const COMBO: &str = "Combo Challenge";

/// (target, goal text, challenge type) choices for a game at a tier.
fn templates(g: GameKind, tier: Tier) -> Vec<(Target, &'static str, &'static str)> {
    use GameKind::*;
    use Tier::*;
    match (g, tier) {
        (Klondike, Easy) => vec![
            (WIN, "Solve the deal", SOLVE),
            (score(250), "Earn a score of 250", SCORE),
            (cards(1, None, 4), "Send all four Aces to the foundations", CARD),
        ],
        (Klondike, Medium) => vec![
            (WIN, "Solve the deal", SOLVE),
            (Target { time: Some(900), ..WIN }, "Solve the deal in 15:00 or less", TIMED_SOLVE),
            (score(400), "Earn a score of 400", SCORE),
            (cards(5, None, 4), "Send all four 5s to the foundations", CARD),
        ],
        (Klondike, Hard) => vec![
            (Target { time: Some(600), ..WIN }, "Solve the deal in 10:00 or less", TIMED_SOLVE),
            (Target { max_moves: Some(170), ..WIN }, "Solve the deal in no more than 170 moves", MOVES_SOLVE),
            (Target { time: Some(480), ..score(500) }, "Earn a score of 500 in 8:00 or less", TIMED_SCORE),
            (cards(13, Some(1), 1), "Send the King of Hearts to its foundation", CARD),
        ],
        (Klondike, Expert) => vec![
            (Target { time: Some(480), ..WIN }, "Solve the deal in 8:00 or less", TIMED_SOLVE),
            (Target { no_undo: true, ..WIN }, "Solve the deal without using Undo", SOLVE),
            (Target { max_moves: Some(130), ..score(600) }, "Earn a score of 600 in no more than 130 moves", MOVES_SCORE),
            (Target { time: Some(420), ..cards(10, None, 4) }, "Send all four 10s home in 7:00 or less", TIMED_CARD),
        ],
        (Klondike, Grandmaster) => vec![
            (Target { time: Some(300), no_undo: true, ..WIN }, "Solve in 5:00 or less without Undo", TIMED_SOLVE),
            (Target { max_moves: Some(140), no_undo: true, ..WIN }, "Solve in no more than 140 moves without Undo", MOVES_SOLVE),
        ],
        (Pyramid, Easy) => vec![
            (WIN, "Clear the pyramid", BOARD),
            (score(150), "Earn a score of 150", SCORE),
            (cards(13, None, 2), "Clear 2 Kings", CARD),
        ],
        (Pyramid, Medium) => vec![
            (Target { time: Some(900), ..WIN }, "Clear the pyramid in 15:00 or less", TIMED_BOARD),
            (score(250), "Earn a score of 250", SCORE),
            (cards(12, None, 2), "Clear 2 Queens", CARD),
        ],
        (Pyramid, Hard) => vec![
            (Target { time: Some(600), ..WIN }, "Clear the pyramid in 10:00 or less", TIMED_BOARD),
            (Target { boards: Some(2), ..WIN }, "Clear 2 boards", BOARD),
            (Target { time: Some(360), ..score(300) }, "Earn a score of 300 in 6:00 or less", TIMED_SCORE),
        ],
        (Pyramid, Expert) => vec![
            (Target { time: Some(420), ..WIN }, "Clear the pyramid in 7:00 or less", TIMED_BOARD),
            (Target { boards: Some(2), no_undo: true, ..WIN }, "Clear 2 boards without using Undo", BOARD),
            (Target { time: Some(300), ..cards(13, None, 4) }, "Clear all four Kings in 5:00 or less", TIMED_CARD),
        ],
        (Pyramid, Grandmaster) => vec![(Target { time: Some(180), no_undo: true, ..WIN }, "Clear in 3:00 or less without Undo", TIMED_BOARD)],
        (Tripeaks, Easy) => vec![
            (WIN, "Clear all three peaks", BOARD),
            (Target { streak: Some(5), ..t() }, "Make a streak of 5 cards", COMBO),
            (score(1_000), "Earn a score of 1,000", SCORE),
        ],
        (Tripeaks, Medium) => vec![
            (WIN, "Clear all three peaks", BOARD),
            (Target { streak: Some(6), ..t() }, "Make a streak of 6 cards", COMBO),
            (score(1_500), "Earn a score of 1,500", SCORE),
            (cards(0, None, 20), "Clear 20 cards from the board", CARD),
        ],
        (Tripeaks, Hard) => vec![
            (Target { time: Some(480), ..WIN }, "Clear the board in 8:00 or less", TIMED_BOARD),
            (Target { peaks: Some(2), ..t() }, "Clear 2 of the 3 peaks", BOARD),
            (Target { boards: Some(2), ..WIN }, "Clear 2 boards", BOARD),
            (Target { time: Some(300), ..score(2_500) }, "Earn a score of 2,500 in 5:00 or less", TIMED_SCORE),
        ],
        (Tripeaks, Expert) => vec![
            (Target { time: Some(360), ..WIN }, "Clear the board in 6:00 or less", TIMED_BOARD),
            (Target { no_undo: true, ..WIN }, "Clear the board without using Undo", BOARD),
            (Target { max_moves: Some(40), ..cards(0, None, 24) }, "Clear 24 cards in no more than 40 moves", MOVES_CARD),
        ],
        (Tripeaks, Grandmaster) => vec![(Target { time: Some(150), no_undo: true, ..WIN }, "Clear in 2:30 or less without Undo", TIMED_BOARD)],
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
    /// the APK challenge type ("Score Challenge", "Timed Card Challenge" ...)
    pub style: &'static str,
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
    /// Rebuilds an objective from its id, for players at these game levels
    /// (Klondike, Pyramid, TriPeaks). `Progress::objective` passes the day's levels.
    pub fn from_id(id: &str, levels: [u32; 3]) -> Option<Objective> {
        let mut it = id.splitn(3, ':');
        let (k, date, n) = (it.next()?, it.next()?, it.next()?.parse::<u8>().ok()?);
        Date::parse(date)?;
        match k {
            "c" => challenges_for(date, levels).into_iter().nth(n as usize),
            "e" => event_for(date, levels).stages.into_iter().nth(n as usize),
            _ => None,
        }
    }
    pub fn title(&self) -> String {
        match self.kind {
            ObjKind::Challenge(t) => format!("{} {}", t.label(), self.style),
            ObjKind::Event(s) => format!("Event · stage {}", s + 1),
        }
    }
}

fn pick<'a>(rnd: &mut Mulberry32, v: &'a [(Target, &'static str, &'static str)]) -> &'a (Target, &'static str, &'static str) {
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

// ---------- level-based difficulty ----------

/// Skill bands by game level: 0 new (1-4), 1 learning (5-14), 2 seasoned (15-29),
/// 3 expert (30+). Each game has its own level, so each game has its own band.
pub fn skill_band(level: u32) -> u8 {
    match level {
        0..=4 => 0,
        5..=14 => 1,
        15..=29 => 2,
        _ => 3,
    }
}

pub const SKILL_BANDS: [&str; 4] = ["New", "Learning", "Seasoned", "Expert"];

/// A daily challenge tier fitted to the player's level in that game: new players
/// top out at Medium, learning players at Hard, seasoned players get the day's
/// roll as is, and experts never get an Easy one.
pub fn challenge_tier(rolled: Tier, level: u32) -> Tier {
    let cap = [Tier::Medium, Tier::Hard, Tier::Expert, Tier::Expert][skill_band(level) as usize];
    let floor = if skill_band(level) == 3 { Tier::Medium } else { Tier::Easy };
    Tier::from_index(rolled.index().min(cap.index()).max(floor.index()))
}

/// An event stage tier (base Easy / Medium / Hard by stage) fitted to the level in
/// that stage's game: a step easier for new players, a step harder for experts.
pub fn event_tier(stage: usize, level: u32) -> Tier {
    let base = stage.min(2) as i32;
    let shift = [-1, 0, 0, 1][skill_band(level) as usize];
    Tier::from_index((base + shift).clamp(0, Tier::Expert.index() as i32) as u8)
}

/// Deal rules for a tier at a level. New and learning players always get the
/// friendliest deal; seasoned players get Medium rules on Hard and Expert goals;
/// experts get Medium rules, and Hard rules on Expert goals. Every daily deal is
/// still checked winnable (`Game::new_winnable`).
pub fn deal_rules(tier: Tier, level: u32) -> Difficulty {
    match (skill_band(level), tier) {
        (0 | 1, _) => Difficulty::Easy,
        (2, Tier::Easy | Tier::Medium) => Difficulty::Easy,
        (2, _) => Difficulty::Medium,
        (_, Tier::Expert | Tier::Grandmaster) => Difficulty::Hard,
        _ => Difficulty::Medium,
    }
}

/// The day's challenges: one per game (Klondike, Pyramid, TriPeaks, in that order),
/// at the tiers from `daily_tiers` fitted to each game's level (`levels`, same order).
pub fn challenges_for(date: &str, levels: [u32; 3]) -> Vec<Objective> {
    let mut rnd = Mulberry32::new(hash_string(&format!("challenges:{date}")));
    let tiers = daily_tiers(&mut rnd);
    GameKind::ALL
        .iter()
        .zip(tiers)
        .enumerate()
        .map(|(gi, (&game, rolled))| {
            let level = levels[gi];
            let tier = challenge_tier(rolled, level);
            let (target, text, style) = *pick(&mut rnd, &templates(game, tier));
            Objective {
                date: date.to_string(),
                kind: ObjKind::Challenge(tier),
                game,
                seed: hash_string(&format!("challenge:{date}:{}:{}", game.key(), tier.index())),
                difficulty: deal_rules(tier, level),
                target,
                text,
                style,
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
/// Each stage's tier and deal follow the player's level in that stage's game.
pub fn event_for(date: &str, levels: [u32; 3]) -> DailyEvent {
    let mut rnd = Mulberry32::new(hash_string(&format!("event:{date}")));
    let (name, blurb) = EVENTS[(rnd.next_f64() * EVENTS.len() as f64) as usize % EVENTS.len()];
    let mut games = GameKind::ALL.to_vec();
    for i in (1..3).rev() {
        let j = (rnd.next_f64() * (i + 1) as f64) as usize % (i + 1);
        games.swap(i, j);
    }
    let stages = games
        .into_iter()
        .enumerate()
        .map(|(i, game)| {
            let level = levels[GameKind::ALL.iter().position(|&g| g == game).unwrap_or(0)];
            let tier = event_tier(i, level);
            let (target, text, style) = *pick(&mut rnd, &templates(game, tier));
            Objective {
                date: date.to_string(),
                kind: ObjKind::Event(i as u8),
                game,
                seed: hash_string(&format!("event:{date}:{i}")),
                difficulty: deal_rules(tier, level),
                target,
                text,
                style,
                xp: tier.xp(),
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
    /// The highest level reached in any one game (two victories ask for it). There is
    /// no overall player level: every game levels on its own.
    pub fn best_level(&self) -> u32 {
        self.game_levels().into_iter().max().unwrap_or(1)
    }
    /// Current level in each game (Klondike, Pyramid, TriPeaks).
    pub fn game_levels(&self) -> [u32; 3] {
        GameKind::ALL.map(|k| self.game_level(k).level)
    }
    /// The levels a day's challenges and event are built for: fixed once the
    /// player starts one of that day's games, otherwise the current levels.
    pub fn day_levels(&self, date: &str) -> [u32; 3] {
        self.day_levels.get(date).copied().unwrap_or_else(|| self.game_levels())
    }
    /// Fixes the day's levels so a level-up mid-day doesn't change its goals.
    pub fn lock_day(&mut self, date: &str) {
        if !self.day_levels.contains_key(date) {
            let l = self.game_levels();
            self.day_levels.insert(date.to_string(), l);
        }
    }
    pub fn challenges(&self, date: &str) -> Vec<Objective> {
        challenges_for(date, self.day_levels(date))
    }
    pub fn event(&self, date: &str) -> DailyEvent {
        event_for(date, self.day_levels(date))
    }
    pub fn objective(&self, id: &str) -> Option<Objective> {
        let date = id.split(':').nth(1)?;
        Objective::from_id(id, self.day_levels(date))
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
                    let cs = challenges_for(&date, [20, 20, 20]);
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
        // the APK's table: 150 XP to level 2, then 800 more to level 3
        assert_eq!(level_of(149).level, 1);
        assert_eq!(level_of(150).level, 2);
        assert_eq!(level_of(150 + 800).level, 3);
        let to41: u64 = LEVEL_XP.iter().sum();
        assert_eq!(level_of(to41).level, 41);
        assert_eq!(level_of(to41 + 5250).level, 42);
        assert_eq!(level_title(1), "Beginner");
        assert_eq!(level_title(5), "Recruit");
        assert_eq!(level_title(95), "Legend");
        assert_eq!(game_level_title(GameKind::Klondike, 100), "Klondike Grandmaster");
        assert_eq!(game_level_title(GameKind::Pyramid, 130), "Pyramid Grandmaster 3");
        assert_eq!(game_level_title(GameKind::Tripeaks, 210), "Bronze Grandmaster 1");
        // a Klondike Easy win (300 XP) is two levels' worth at the start
        assert_eq!(level_of(win_xp(GameKind::Klondike, Difficulty::Easy, false, 1)).level, 2);
        assert_eq!(win_xp(GameKind::Klondike, Difficulty::Easy, true, 1), 500);
        // the APK's rewards table, Easy ... Grandmaster
        let k: Vec<u64> = Difficulty::RATED.iter().map(|&d| win_xp(GameKind::Klondike, d, false, 1)).collect();
        assert_eq!(k, [300, 500, 700, 1_000, 2_000, 3_000]);
        for g in [GameKind::Pyramid, GameKind::Tripeaks] {
            let row = |b| Difficulty::RATED.iter().map(|&d| win_xp(g, d, false, b)).collect::<Vec<u64>>();
            assert_eq!(row(1), [150, 250, 350, 500, 800, 1_600]);
            assert_eq!(row(2), [400, 600, 800, 1_200, 2_000, 4_000]);
            assert_eq!(row(3), [700, 1_000, 1_500, 2_000, 3_000, 6_000]);
        }
        for g in GameKind::ALL {
            assert_eq!(win_xp(g, Difficulty::Random, false, 1), 0, "Random earns no XP");
        }
    }

    #[test]
    fn daily_sets() {
        for k in 0..60 {
            let d = Date { y: 2026, m: 11, d: 1 }.add_days(k).key();
            let c = challenges_for(&d, [1, 1, 1]);
            assert_eq!(c.len(), CHALLENGES_PER_DAY);
            for (i, g) in GameKind::ALL.iter().enumerate() {
                assert_eq!(c[i].game, *g, "{d}: one challenge per game, in order");
            }
            for o in &c {
                assert_eq!(Objective::from_id(&o.id(), [1, 1, 1]).unwrap().seed, o.seed);
            }
            let e = event_for(&d, [1, 1, 1]);
            assert_eq!(e.stages.len(), 3);
            let mut gs: Vec<_> = e.stages.iter().map(|s| s.game).collect();
            gs.sort_by_key(|g| g.key());
            gs.dedup();
            assert_eq!(gs.len(), 3);
        }
        assert_eq!(challenges_for("2026-12-06", [1, 1, 1])[0].id(), "c:2026-12-06:0");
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
            challenge: None,
            round: 1,
            scoring: Default::default(),
            recycles: 0,
            boards: 1,
            helped: false,
            hints: 0,
            draw3: false,
            cleared: vec![],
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

#[cfg(test)]
mod level_difficulty_tests {
    use super::*;

    fn tiers(v: &[Objective]) -> Vec<Tier> {
        v.iter().filter_map(|o| match o.kind {
            ObjKind::Challenge(t) => Some(t),
            ObjKind::Event(_) => None,
        }).collect()
    }

    #[test]
    fn levels_shape_challenges_and_events() {
        let (mut new_max, mut pro_min) = (0u8, 9u8);
        let mut pro_hard_rules = false;
        for d in 1..=28 {
            let date = format!("2026-03-{d:02}");
            for t in tiers(&challenges_for(&date, [1, 1, 1])) {
                new_max = new_max.max(t.index());
            }
            for o in challenges_for(&date, [1, 1, 1]).iter().chain(&event_for(&date, [1, 1, 1]).stages) {
                assert_eq!(o.difficulty, Difficulty::Easy, "new players always get the friendliest deal");
            }
            for o in challenges_for(&date, [40, 40, 40]) {
                let ObjKind::Challenge(t) = o.kind else { unreachable!() };
                pro_min = pro_min.min(t.index());
                pro_hard_rules |= o.difficulty == Difficulty::Hard;
            }
            // event stage tiers step with the level of the stage's game
            let low: Vec<u64> = event_for(&date, [1, 1, 1]).stages.iter().map(|o| o.xp).collect();
            let high: Vec<u64> = event_for(&date, [40, 40, 40]).stages.iter().map(|o| o.xp).collect();
            assert_eq!(low, vec![300, 300, 500]);
            assert_eq!(high, vec![500, 1000, 2000]);
        }
        assert!(new_max <= Tier::Medium.index(), "new players top out at Medium");
        assert!(pro_min >= Tier::Medium.index(), "experts never get Easy");
        assert!(pro_hard_rules, "experts see Hard rules on Expert days");
        assert_eq!(challenge_tier(Tier::Expert, 8), Tier::Hard);
        assert_eq!(challenge_tier(Tier::Expert, 20), Tier::Expert);
    }

    #[test]
    fn day_levels_lock_when_started() {
        let mut p = Progress::default();
        let date = "2026-03-05";
        let before = p.challenges(date);
        p.lock_day(date);
        p.add_game_xp(GameKind::Klondike, 1_000_000);
        let after = p.challenges(date);
        assert_eq!(before.iter().map(|o| o.seed).collect::<Vec<_>>(), after.iter().map(|o| o.seed).collect::<Vec<_>>());
        let id = before[0].id();
        assert_eq!(p.objective(&id).unwrap().seed, before[0].seed);
        // another day uses the new level
        assert!(p.day_levels("2026-03-06")[0] > 30);
    }
}

#[cfg(test)]
mod challenge_type_tests {
    use super::*;

    fn fin(won: bool) -> Finish {
        Finish {
            game: GameKind::Klondike,
            won,
            seconds: 100,
            final_score: 0,
            moves: 50,
            difficulty: Difficulty::Easy,
            used_undo: false,
            pyramid_pass: 0,
            best_streak: 0,
            peaks_cleared: 0,
            stock_left: 0,
            score_before_bonus: 0,
            feats: Default::default(),
            challenge: None,
            round: 1,
            scoring: Default::default(),
            recycles: 0,
            boards: 1,
            helped: false,
            hints: 0,
            draw3: false,
            cleared: vec![],
        }
    }

    #[test]
    fn a_missed_goal_says_what_was_missing() {
        let six = Target { streak: Some(6), ..t() };
        let mut f = fin(true);
        f.best_streak = 4;
        assert_eq!(six.shortfall(&f).unwrap(), "Your longest streak was 4 cards. You needed 6.");
        f.best_streak = 6;
        assert_eq!(six.shortfall(&f), None);
        let quick = Target { time: Some(90), ..WIN };
        assert_eq!(quick.shortfall(&f).unwrap(), "You took 1:40. The limit was 1:30.");
        f.used_undo = true;
        assert!(Target { no_undo: true, ..WIN }.shortfall(&f).unwrap().contains("Undo"));
    }

    #[test]
    fn score_card_and_board_challenges() {
        // Score: met the moment the score is reached, within the time limit
        let s = Target { time: Some(120), ..score(500) };
        assert!(!s.needs_finish());
        assert!(s.met(&Finish { final_score: 520, ..fin(false) }));
        assert!(!s.met(&Finish { final_score: 520, seconds: 200, ..fin(false) }));
        // Card: all four Aces (cards 0, 13, 26, 39 are the Aces)
        let c = cards(1, None, 4);
        assert!(!c.met(&Finish { cleared: vec![0, 13, 26], ..fin(false) }));
        assert!(c.met(&Finish { cleared: vec![0, 13, 26, 39, 5], ..fin(false) }));
        // King of Hearts only
        let kh = cards(13, Some(1), 1);
        assert!(!kh.met(&Finish { cleared: vec![12], ..fin(false) }));
        assert!(kh.met(&Finish { cleared: vec![25], ..fin(false) }));
        // Board: two boards in a row, judged at the end
        let b = Target { boards: Some(2), ..WIN };
        assert!(!b.met(&fin(true)));
        assert!(b.met(&Finish { round: 2, ..fin(true) }));
        // every day's challenges name their APK type
        for d in 1..=28 {
            for o in challenges_for(&format!("2026-05-{d:02}"), [20, 20, 20]) {
                assert!(o.style.ends_with("Challenge"), "{}", o.style);
            }
        }
    }
}
