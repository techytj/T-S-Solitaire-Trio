//! The Solver: finds a line to a goal from any position of any game, or proves
//! there is none, in slices small enough to run between two frames.
//!
//! (Deals are still picked by each game's own `solve`: the difficulty levels and
//! the daily deals are measured on it, so it has to keep behaving the same.)

pub mod klondike;
pub mod natural;
pub mod plan;
pub mod pyramid;
pub mod seen;
pub mod tripeaks;

pub use plan::{Plan, Planner};

use crate::season::Target;
use crate::{Game, GameKind, Move};

/// What a search is after. With every field empty it is a win.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    /// finish the board (otherwise reaching one of the others is enough)
    pub win: bool,
    pub max_moves: Option<u32>,
    pub score: i32,
    pub streak: u8,
    pub peaks: u8,
    /// clear this many cards of `rank` (0 = any), of one suit if set
    pub cards: u8,
    pub rank: u8,
    pub suit: Option<u8>,
    /// Klondike: positions to spend making a line shorter once there is one
    pub polish: u32,
}

impl Aim {
    pub const WIN: Aim = Aim { win: true, max_moves: None, score: 0, streak: 0, peaks: 0, cards: 0, rank: 0, suit: None, polish: 0 };
}

#[derive(Clone, Debug, PartialEq)]
pub enum Found<M> {
    /// out of time for now: call again
    Searching,
    Win(Vec<M>),
    /// proven: no line exists
    Never,
    /// gave up without an answer
    GaveUp,
}

impl Aim {
    /// The goal of a daily challenge or event stage as something to search for.
    /// (Its clock can't be searched for: the Solver only finds the moves.)
    pub fn of(t: &Target, kind: GameKind) -> Aim {
        if t.needs_finish() {
            // (a move limit makes the search look for short lines)
            return Aim { max_moves: t.max_moves, polish: if t.max_moves.is_some() { 200_000 } else { 0 }, ..Aim::WIN };
        }
        let mut a = Aim { max_moves: t.max_moves, ..Aim::default() };
        if let Some(s) = t.reach_score {
            a.score = s;
        } else if let Some(s) = t.streak {
            a.streak = s as u8;
        } else if let Some(p) = t.peaks {
            a.peaks = p as u8;
        } else if let Some(c) = t.cards {
            (a.cards, a.rank, a.suit) = (c.count, c.rank, c.suit);
        } else {
            a.win = true;
        }
        // Pyramid scores can be read off the cards; there a move limit is never set
        debug_assert!(kind != GameKind::Pyramid || a.max_moves.is_none());
        a
    }
    /// How a line gets there matters, not just where it ends: a search that runs
    /// dry then proves nothing, and lost positions can't be shared.
    fn by_path(&self, kind: GameKind) -> bool {
        match kind {
            GameKind::Klondike => self.max_moves.is_some() || self.score > 0,
            GameKind::Pyramid => false,
            GameKind::Tripeaks => self.score > 0,
        }
    }
}

/// One game's search behind a common face.
pub enum Engine {
    K(Box<klondike::Engine>),
    P(Box<pyramid::Engine>),
    T(Box<tripeaks::Engine>),
}

impl Engine {
    /// `first` is the earliest known position of the same deal.
    pub fn new(first: &Game, at: &Game, aim: Aim, cap: u32) -> Engine {
        match (first, at) {
            (_, Game::Klondike(s)) => Engine::K(Box::new(klondike::Engine::new(s, aim, cap))),
            (Game::Pyramid(b), Game::Pyramid(s)) => Engine::P(Box::new(pyramid::Engine::new(b, s, aim))),
            (_, Game::Pyramid(s)) => Engine::P(Box::new(pyramid::Engine::new(s, s, aim))),
            (_, Game::Tripeaks(s)) => Engine::T(Box::new(tripeaks::Engine::new(s, aim))),
        }
    }
    /// Searches up to `nodes` more positions, counting them off.
    pub fn run(&mut self, nodes: &mut u32) -> Found<Move> {
        fn lift<M>(f: Found<M>, g: impl Fn(M) -> Move) -> Found<Move> {
            match f {
                Found::Win(l) => Found::Win(l.into_iter().map(g).collect()),
                Found::Searching => Found::Searching,
                Found::Never => Found::Never,
                Found::GaveUp => Found::GaveUp,
            }
        }
        match self {
            Engine::K(e) => lift(e.run(nodes), Move::K),
            Engine::P(e) => lift(e.run(nodes), Move::P),
            Engine::T(e) => lift(e.run(nodes), Move::T),
        }
    }
    /// The furthest line seen so far.
    fn far(&self) -> Vec<Move> {
        match self {
            Engine::K(e) => e.far.1.iter().map(|&m| Move::K(m)).collect(),
            Engine::P(e) => e.far.1.iter().map(|&m| Move::P(m)).collect(),
            Engine::T(e) => e.far.1.iter().map(|&m| Move::T(m)).collect(),
        }
    }
}

/// A quick look at one position, for Hint: a line, or a proof there is none.
pub fn quick(first: &Game, at: &Game, aim: Aim, nodes: u32) -> Found<Move> {
    let mut left = nodes;
    match Engine::new(first, at, aim, nodes).run(&mut left) {
        Found::Searching => Found::GaveUp,
        f => f,
    }
}
