//! T&S Solitaire Trio game engine: Klondike, Pyramid and TriPeaks rules, solvers,
//! scoring, daily challenges and achievements. No I/O, no rendering.

pub mod cards;
pub mod feats;
pub mod klondike;
pub mod progress;
pub mod pyramid;
pub mod record;
pub mod season;
pub mod solver;
pub mod tripeaks;

pub use cards::{Card, Difficulty, GameKind};
use serde::{Deserialize, Serialize};

/// A game in progress, any of the three.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Game {
    Klondike(klondike::State),
    Pyramid(pyramid::State),
    Tripeaks(tripeaks::State),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    K(klondike::Move),
    P(pyramid::Move),
    T(tripeaks::Move),
}

/// What a move did, for animation, sound and scoring feedback.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub score_delta: i32,
    pub flipped: Vec<Card>,
    pub removed: Vec<Card>,
    pub recycle: bool,
    pub peak: bool,
}

impl Game {
    /// Deals a game. Easy/Medium (and every Pyramid level) are solver-verified.
    pub fn new(kind: GameKind, seed: u32, difficulty: Difficulty) -> (Game, bool) {
        match kind {
            GameKind::Klondike => {
                let (s, ok) = klondike::new_game(seed, difficulty);
                (Game::Klondike(s), ok)
            }
            GameKind::Pyramid => {
                let (s, ok) = pyramid::new_game(seed, difficulty);
                (Game::Pyramid(s), ok)
            }
            GameKind::Tripeaks => {
                let (s, ok) = tripeaks::new_game(seed, difficulty);
                (Game::Tripeaks(s), ok)
            }
        }
    }
    /// Deals a game whose deal the solver has proven winnable, whatever the level
    /// (used for daily challenges and events).
    /// A free-play deal; Klondike uses the player's draw count and scoring.
    pub fn new_with(kind: GameKind, seed: u32, difficulty: Difficulty, k: klondike::Options) -> (Game, bool) {
        match kind {
            GameKind::Klondike => {
                let (s, ok) = klondike::new_game_with(seed, difficulty, k);
                (Game::Klondike(s), ok)
            }
            _ => Game::new(kind, seed, difficulty),
        }
    }
    ///
    /// Daily deals must also be relaxed: a casual player, who just takes the
    /// obvious move each turn, has to win them (`casual_win`, which also proves
    /// them winnable), and in Pyramid and TriPeaks most random casual players
    /// must win too (`relaxed`). Only if none turns up does it settle for a solver-proven deal.
    /// A player's first games of each kind: a relaxed deal on Easy rules (as
    /// for daily play), keeping the player's Klondike draw count and scoring.
    pub fn new_starter(kind: GameKind, seed: u32, k: klondike::Options) -> (Game, bool) {
        match kind {
            GameKind::Klondike => {
                let (s, _, ok) = cards::find_deal(seed, 40, |x| klondike::deal_with(x, Difficulty::Easy, k), Some(&klondike::casual_win));
                if ok {
                    (Game::Klondike(s), true)
                } else {
                    Game::new_with(kind, seed, Difficulty::Easy, k)
                }
            }
            _ => Game::new_winnable(kind, seed, Difficulty::Easy),
        }
    }

    pub fn new_winnable(kind: GameKind, seed: u32, difficulty: Difficulty) -> (Game, bool) {
        fn pick<S>(seed: u32, make: impl Fn(u32) -> S, casual: impl Fn(&S) -> bool, solved: impl Fn(&S) -> bool) -> (S, bool) {
            let (s, _, ok) = cards::find_deal(seed, 40, &make, Some(&casual));
            if ok {
                return (s, true);
            }
            let (s, _, ok) = cards::find_deal(seed, 40, &make, Some(&solved));
            (s, ok)
        }
        match kind {
            GameKind::Klondike => {
                let (s, ok) = pick(seed, |x| klondike::deal(x, difficulty), klondike::casual_win, |st| klondike::solve(st, 40_000).is_some());
                (Game::Klondike(s), ok)
            }
            GameKind::Pyramid => {
                let (s, ok) = pick(seed, |x| pyramid::deal(x, difficulty), pyramid::relaxed, |st| pyramid::solve(st, 25_000).is_some());
                (Game::Pyramid(s), ok)
            }
            GameKind::Tripeaks => {
                let (s, ok) = pick(seed, |x| tripeaks::deal(x, difficulty), tripeaks::relaxed, |st| tripeaks::solve(st, 40_000).is_some());
                (Game::Tripeaks(s), ok)
            }
        }
    }
    /// The deal for a daily challenge or event stage. These are played without the
    /// Solver or hints, so the deal itself must be fair: under its level's rules the
    /// goal is proven reachable, in the moves allowed, and in the time allowed at an
    /// unhurried pace. Deals that can't be proven are passed over, never dealt.
    pub fn new_for_goal(kind: GameKind, seed: u32, difficulty: Difficulty, target: &season::Target) -> (Game, bool) {
        for i in 0..1_000u32 {
            let (g, ok) = Game::new_winnable(kind, seed.wrapping_add(i.wrapping_mul(104_729)), difficulty);
            if ok && g.goal_line(target).is_some() {
                return (g, true);
            }
        }
        Game::new_winnable(kind, seed, difficulty)
    }
    /// A line from here that reaches a challenge's goal within its limits.
    pub fn goal_line(&self, target: &season::Target) -> Option<Vec<Move>> {
        /// seconds a move for someone who has to think
        const PACE: u32 = 2;
        let aim = solver::Aim { polish: if target.time.is_some() { 60_000 } else { 0 }, ..solver::Aim::of(target, self.kind()) };
        let fits = |l: &Vec<Move>| {
            let n = l.len() as u32 * target.boards.unwrap_or(1).max(1) as u32;
            target.time.is_none_or(|t| n * PACE <= t) && target.max_moves.is_none_or(|m| n <= m)
        };
        if let solver::Found::Win(l) = solver::quick(self, self, aim, 600_000) {
            return Some(l).filter(fits);
        }
        // the obvious-move player's line proves a win too
        if aim.win { self.solve(40_000).filter(fits) } else { None }
    }
    pub fn kind(&self) -> GameKind {
        match self {
            Game::Klondike(_) => GameKind::Klondike,
            Game::Pyramid(_) => GameKind::Pyramid,
            Game::Tripeaks(_) => GameKind::Tripeaks,
        }
    }
    pub fn seed(&self) -> u32 {
        match self {
            Game::Klondike(s) => s.seed,
            Game::Pyramid(s) => s.seed,
            Game::Tripeaks(s) => s.seed,
        }
    }
    pub fn difficulty(&self) -> Difficulty {
        match self {
            Game::Klondike(s) => s.difficulty,
            Game::Pyramid(s) => s.difficulty,
            Game::Tripeaks(s) => s.difficulty,
        }
    }
    pub fn score(&self) -> i32 {
        match self {
            Game::Klondike(s) => s.score,
            Game::Pyramid(s) => s.score,
            Game::Tripeaks(s) => s.score,
        }
    }
    pub fn moves(&self) -> u32 {
        match self {
            Game::Klondike(s) => s.moves,
            Game::Pyramid(s) => s.moves,
            Game::Tripeaks(s) => s.moves,
        }
    }
    pub fn used_undo(&self) -> bool {
        match self {
            Game::Klondike(s) => s.used_undo,
            Game::Pyramid(s) => s.used_undo,
            Game::Tripeaks(s) => s.used_undo,
        }
    }
    pub fn set_used_undo(&mut self) {
        match self {
            Game::Klondike(s) => s.used_undo = true,
            Game::Pyramid(s) => s.used_undo = true,
            Game::Tripeaks(s) => s.used_undo = true,
        }
    }
    pub fn is_legal(&self, m: &Move) -> bool {
        match (self, m) {
            (Game::Klondike(s), Move::K(m)) => klondike::is_legal(s, m),
            (Game::Pyramid(s), Move::P(m)) => pyramid::is_legal(s, m),
            (Game::Tripeaks(s), Move::T(m)) => tripeaks::is_legal(s, m),
            _ => false,
        }
    }
    pub fn apply(&mut self, m: &Move) -> Outcome {
        match (self, m) {
            (Game::Klondike(s), Move::K(m)) => {
                let r = klondike::apply(s, m);
                Outcome { score_delta: r.score_delta, flipped: r.flipped, recycle: r.recycle, ..Default::default() }
            }
            (Game::Pyramid(s), Move::P(m)) => {
                let r = pyramid::apply(s, m);
                Outcome { score_delta: r.score_delta, removed: r.removed, recycle: r.recycle, ..Default::default() }
            }
            (Game::Tripeaks(s), Move::T(m)) => {
                let r = tripeaks::apply(s, m);
                Outcome { score_delta: r.score_delta, peak: r.peak, ..Default::default() }
            }
            _ => Outcome::default(),
        }
    }
    /// Cards cleared so far: Klondike foundations, Pyramid removed cards,
    /// TriPeaks cards taken off the board.
    pub fn cleared(&self) -> Vec<Card> {
        match self {
            Game::Klondike(s) => s.foundations.iter().flatten().copied().collect(),
            Game::Pyramid(s) => s.found.clone(),
            Game::Tripeaks(s) => s.cards.iter().zip(&s.removed).filter(|(_, &r)| r).map(|(&c, _)| c).collect(),
        }
    }
    pub fn is_won(&self) -> bool {
        match self {
            Game::Klondike(s) => klondike::is_won(s),
            Game::Pyramid(s) => pyramid::is_won(s),
            Game::Tripeaks(s) => tripeaks::is_won(s),
        }
    }
    /// No more moves. Klondike: no sequence of plays (cycling the stock included)
    /// can turn a card up or add to the foundations.
    pub fn is_stuck(&self) -> bool {
        match self {
            Game::Klondike(s) => klondike::is_stuck(s),
            Game::Pyramid(s) => pyramid::is_stuck(s),
            Game::Tripeaks(s) => tripeaks::is_stuck(s),
        }
    }
    pub fn hint(&self) -> Option<Move> {
        match self {
            Game::Klondike(s) => klondike::hint(s).map(Move::K),
            Game::Pyramid(s) => pyramid::hint(s).map(Move::P),
            Game::Tripeaks(s) => tripeaks::hint(s).map(Move::T),
        }
    }
    /// A winning line: the search's, or else the casual player's (daily deals
    /// always have one, even when the search runs out of budget).
    pub fn solve(&self, budget: u32) -> Option<Vec<Move>> {
        match self {
            Game::Klondike(s) => klondike::solve(s, budget).or_else(|| klondike::casual_line(s)).map(|v| v.into_iter().map(Move::K).collect()),
            Game::Pyramid(s) => pyramid::solve(s, budget).or_else(|| pyramid::casual_line(s)).map(|v| v.into_iter().map(Move::P).collect()),
            Game::Tripeaks(s) => tripeaks::solve(s, budget).or_else(|| tripeaks::casual_line(s)).map(|v| v.into_iter().map(Move::T).collect()),
        }
    }
}

pub fn level_detail(kind: GameKind, d: Difficulty) -> &'static str {
    match kind {
        GameKind::Klondike => klondike::level_detail(d),
        GameKind::Pyramid => pyramid::level_detail(d),
        GameKind::Tripeaks => tripeaks::level_detail(d),
    }
}
