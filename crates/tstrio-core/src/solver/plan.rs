//! From a game and everything played so far to a plan: the line to follow from
//! here or, when this position is lost, the latest earlier position that isn't.
//!
//! Winning chances only ever shrink as a game goes on (whatever can be reached
//! later could be reached earlier), so the lost positions are always the most
//! recent ones and there is one last good position to find.

use super::{Aim, Engine, Found};
use crate::{Game, GameKind, Move};

#[derive(Clone, Debug)]
pub enum Plan {
    /// Go to position `at` (the last one = no rewind) and follow `line`.
    Go {
        at: usize,
        line: Vec<Move>,
        /// every position after `at` is proven lost (not just unsolved)
        exact: bool,
        /// the line reaches the challenge's goal; false = only a win was found
        goal: bool,
    },
    /// No way to win was found even from the first position.
    Lost {
        /// it is proven that this deal can't be won
        proven: bool,
        /// the furthest line found from the current position
        far: Vec<Move>,
    },
}

/// How much to search, in positions.
#[derive(Clone, Copy, Debug)]
pub struct Effort {
    /// for the position on the table (Pyramid and TriPeaks: the whole walk back)
    pub here: u32,
    /// the same for Klondike, which rarely gains from looking longer
    pub here_k: u32,
    /// for each earlier position while stepping back (Klondike)
    pub back: u32,
    /// for the first position of the deal
    pub start: u32,
    /// Klondike: once this much is spent in all, the best rescue so far will do
    pub total: u32,
    /// Klondike: for making a line shorter once there is one
    pub polish: u32,
}

impl Effort {
    /// About a second or two on a thread of its own.
    pub const FULL: Effort = Effort { here: 12_000_000, here_k: 3_000_000, back: 1_000_000, start: 12_000_000, total: 14_000_000, polish: 120_000 };
    /// For browsers and tablets: less memory and less waiting.
    pub const LIGHT: Effort = Effort { here: 3_000_000, here_k: 1_200_000, back: 400_000, start: 4_000_000, total: 4_000_000, polish: 40_000 };
}

enum Stage {
    /// is the position on the table good?
    Here,
    /// Pyramid, TriPeaks: one step back at a time, sharing what is proven lost
    Walk { at: usize },
    /// Klondike: leap back 1, 2, 4 ... to any good position
    Leap { at: usize, step: usize },
    /// close in between a good position and a later one that failed
    Narrow { lo: usize, hi: usize, line: Vec<Move> },
    /// one good look at the position right after the one found
    Confirm { lo: usize, line: Vec<Move> },
    /// the first position, with everything
    Start,
}

pub struct Planner {
    /// every position from the deal to now
    games: Vec<Game>,
    kind: GameKind,
    goal: Aim,
    aim: Aim,
    effort: Effort,
    stage: Stage,
    engine: Option<Engine>,
    left: u32,
    spent: u32,
    far: Vec<Move>,
    /// a position known to be good already, and its line
    known: Option<(usize, Vec<Move>)>,
    /// `proven[i]`: position i is proven lost
    proven: Vec<bool>,
}

impl Planner {
    /// `games` holds every position from the deal (first) to now (last). `known` is
    /// an earlier plan that still holds: a position and the line from it.
    pub fn new(games: Vec<Game>, aim: Aim, effort: Effort, known: Option<(usize, Vec<Move>)>) -> Planner {
        let kind = games.last().expect("a position to plan from").kind();
        let n = games.len();
        let effort = if kind == GameKind::Klondike { Effort { here: effort.here_k, ..effort } } else { effort };
        let known = known.filter(|(i, line)| *i < n && holds(&games[*i], line));
        Planner { games, kind, goal: aim, aim, effort, stage: Stage::Here, engine: None, left: effort.here, spent: 0, far: vec![], known, proven: vec![false; n] }
    }

    fn last(&self) -> usize {
        self.games.len() - 1
    }

    fn open(&mut self, at: usize, cap: u32) {
        let aim = Aim { polish: self.aim.polish.max(self.effort.polish), ..self.aim };
        self.engine = Some(Engine::new(&self.games[0], &self.games[at], aim, cap));
        self.left = cap;
    }

    /// Runs the open search on `nodes` positions at most.
    fn search(&mut self, nodes: &mut u32) -> Found<Move> {
        let Some(e) = &mut self.engine else { return Found::GaveUp };
        let mut n = self.left.min(*nodes);
        let had = n;
        let f = e.run(&mut n);
        self.left -= had - n;
        *nodes -= had - n;
        self.spent = self.spent.saturating_add(had - n);
        match f {
            Found::Searching if self.left == 0 => Found::GaveUp,
            f => f,
        }
    }

    fn go(&self, at: usize, line: Vec<Move>) -> Option<Plan> {
        let exact = self.proven[at + 1..].iter().any(|&p| p) && self.proven.get(at + 1) == Some(&true) || at == self.last();
        Some(Plan::Go { at, line, exact, goal: self.aim == self.goal })
    }

    /// Works on the plan for about `nodes` positions; None = not done yet.
    pub fn step(&mut self, mut nodes: u32) -> Option<Plan> {
        while nodes > 0 {
            match &mut self.stage {
                Stage::Here => {
                    let at = self.last();
                    if self.engine.is_none() {
                        self.open(at, self.effort.here);
                    }
                    match self.search(&mut nodes) {
                        Found::Searching => return None,
                        Found::Win(line) => return self.go(at, line),
                        f => {
                            if self.far.is_empty() {
                                self.far = self.engine.as_ref().map(|e| e.far()).unwrap_or_default();
                            }
                            let never = f == Found::Never;
                            self.proven[at] |= never;
                            if at == 0 {
                                self.stage = Stage::Start;
                            } else if self.kind != GameKind::Klondike && never && !self.aim.by_path(self.kind) {
                                self.stage = Stage::Walk { at: at - 1 };
                                self.reopen(at - 1);
                                continue;
                            } else if let Some((i, line)) = self.known.take() {
                                self.stage = Stage::Narrow { lo: i, hi: at, line };
                            } else {
                                self.stage = Stage::Leap { at: at - 1, step: 1 };
                            }
                            self.engine = None;
                        }
                    }
                }
                Stage::Walk { at } => {
                    let at = *at;
                    match self.search(&mut nodes) {
                        Found::Searching => return None,
                        Found::Win(line) => return self.go(at, line),
                        Found::Never => {
                            self.proven[at] = true;
                            if at == 0 {
                                return self.lost();
                            }
                            self.stage = Stage::Walk { at: at - 1 };
                            self.reopen(at - 1);
                        }
                        Found::GaveUp => {
                            // too many positions to remember: leap instead
                            self.engine = None;
                            self.stage = if at == 0 { Stage::Start } else { Stage::Leap { at: at - 1, step: 1 } };
                        }
                    }
                }
                Stage::Leap { at, step } => {
                    let (at, step) = (*at, *step);
                    if self.engine.is_none() {
                        self.open(at, self.effort.back);
                    }
                    match self.search(&mut nodes) {
                        Found::Searching => return None,
                        Found::Win(line) => {
                            self.engine = None;
                            self.stage = Stage::Narrow { lo: at, hi: (at + step).min(self.last()), line };
                        }
                        f => {
                            self.engine = None;
                            self.proven[at] |= f == Found::Never;
                            self.stage = if at == 0 { Stage::Start } else { Stage::Leap { at: at.saturating_sub(step * 2), step: step * 2 } };
                        }
                    }
                }
                Stage::Narrow { lo, hi, line } => {
                    if *hi - *lo <= 1 {
                        let (lo, line) = (*lo, std::mem::take(line));
                        self.engine = None;
                        self.stage = Stage::Confirm { lo, line };
                        continue;
                    }
                    let mid = (*lo + *hi) / 2;
                    if self.engine.is_none() {
                        self.open(mid, self.effort.back);
                    }
                    let f = self.search(&mut nodes);
                    let Stage::Narrow { lo, hi, line } = &mut self.stage else { unreachable!() };
                    match f {
                        Found::Searching => return None,
                        Found::Win(l) => (*lo, *line) = (mid, l),
                        f => {
                            *hi = mid;
                            self.proven[mid] |= f == Found::Never;
                        }
                    }
                    self.engine = None;
                }
                Stage::Confirm { lo, line } => {
                    let next = *lo + 1;
                    if self.spent > self.effort.total || self.proven[next] || next == self.games.len() - 1 {
                        let (lo, line) = (*lo, std::mem::take(line));
                        return self.go(lo, line);
                    }
                    if self.engine.is_none() {
                        self.open(next, self.effort.here);
                    }
                    let f = self.search(&mut nodes);
                    let Stage::Confirm { lo, line } = &mut self.stage else { unreachable!() };
                    match f {
                        Found::Searching => return None,
                        Found::Win(l) => {
                            // it was good after all: try the one after it too
                            (*lo, *line) = (next, l);
                            self.engine = None;
                        }
                        f => {
                            let (lo, line) = (*lo, std::mem::take(line));
                            self.proven[next] |= f == Found::Never;
                            return self.go(lo, line);
                        }
                    }
                }
                Stage::Start => {
                    if self.proven[0] {
                        return self.lost();
                    }
                    if self.engine.is_none() {
                        self.open(0, self.effort.start);
                    }
                    match self.search(&mut nodes) {
                        Found::Searching => return None,
                        Found::Win(line) => {
                            // only the first position could be solved: close in from there
                            self.engine = None;
                            self.stage = Stage::Confirm { lo: 0, line };
                            if self.last() == 0 {
                                let Stage::Confirm { line, .. } = &mut self.stage else { unreachable!() };
                                let line = std::mem::take(line);
                                return self.go(0, line);
                            }
                        }
                        f => {
                            self.proven[0] |= f == Found::Never;
                            // every rated deal was proven winnable by the search that picked
                            // it, so that search always has an answer
                            if f == Found::GaveUp && self.aim.win && self.aim.max_moves.is_none() {
                                if let Some(line) = self.games[0].solve(400_000).filter(|l| !l.is_empty()) {
                                    return self.go(0, line);
                                }
                            }
                            return self.lost();
                        }
                    }
                }
            }
        }
        None
    }

    /// The next position back, keeping everything already proven lost.
    fn reopen(&mut self, at: usize) {
        match (&mut self.engine, &self.games[at]) {
            (Some(Engine::P(e)), Game::Pyramid(s)) => e.start(s),
            (Some(Engine::T(e)), Game::Tripeaks(s)) => e.start(s),
            _ => self.engine = None,
        }
        // (what's left of the budget carries over: it also bounds the memory used)
    }

    /// The goal can't be reached from anywhere: settle for a win, then give up.
    fn lost(&mut self) -> Option<Plan> {
        if self.aim != Aim::WIN {
            self.aim = Aim::WIN;
            self.stage = Stage::Here;
            self.engine = None;
            self.proven.fill(false);
            return self.step(1);
        }
        Some(Plan::Lost { proven: self.proven[0], far: std::mem::take(&mut self.far) })
    }

    /// Runs to the end (tests, worker threads).
    pub fn finish(mut self) -> Plan {
        loop {
            if let Some(p) = self.step(1 << 20) {
                return p;
            }
        }
    }
}

/// Every move of the line can be played from `g`.
fn holds(g: &Game, line: &[Move]) -> bool {
    let mut g = g.clone();
    !line.is_empty()
        && line.iter().all(|m| {
            let ok = g.is_legal(m);
            if ok {
                g.apply(m);
            }
            ok
        })
}
