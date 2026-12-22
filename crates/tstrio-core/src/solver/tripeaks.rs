//! TriPeaks, solved exactly. A position is which board cards are gone, how many
//! stock cards are left and the rank on the waste (the suit never matters), so
//! every reachable position fits in one small number and the whole game can be
//! searched to the end: the answer is a win or a proof that there is none.

use super::{Aim, Found};
use super::seen::Seen;
use crate::cards::rank;
use crate::tripeaks::{slots, Move, State};

const ALL: u32 = (1 << 28) - 1;

#[derive(Clone, Copy)]
struct Pos {
    gone: u32,
    stock: u8,
    waste: u8,
    streak: u8,
    best: u8,
    score: i32,
}

struct Frame {
    pos: Pos,
    /// moves still to try: board slots as bits, bit 28 = draw
    todo: u32,
    mv: u8,
}

pub struct Engine {
    ranks: [u8; 28],
    covers: [u32; 28],
    stock: Vec<u8>,
    wrap: bool,
    aim: Aim,
    /// moves already made in the game when the search starts
    moves0: u32,
    gone0: u32,
    stock0: u8,
    tips: u32,
    stack: Vec<Frame>,
    pub seen: Seen,
    /// the streak matters to the goal, so it is part of the position
    streaky: bool,
    /// the line that cleared the most cards, for deals that can't be won
    pub far: (u32, Vec<Move>),
}

const DRAW: u8 = 28;

impl Engine {
    pub fn new(st: &State, aim: Aim) -> Engine {
        let mut covers = [0u32; 28];
        let mut ranks = [0u8; 28];
        let mut tips = 0;
        for (i, s) in slots().iter().enumerate() {
            ranks[i] = rank(st.cards[i]);
            for &c in &s.children {
                covers[i] |= 1 << c;
            }
            if s.row == 0 {
                tips |= 1 << i;
            }
        }
        let mut e = Engine {
            ranks,
            covers,
            stock: st.stock.iter().map(|&c| rank(c)).collect(),
            wrap: st.wrap,
            aim,
            moves0: 0,
            gone0: 0,
            stock0: 0,
            tips,
            stack: vec![],
            seen: Seen::new(),
            streaky: aim.streak > 0 || aim.score > 0,
            far: (0, vec![]),
        };
        e.start(st);
        e
    }

    /// Begins again from another position of the same deal, keeping the
    /// positions already proven lost.
    pub fn start(&mut self, st: &State) {
        self.stock = st.stock.iter().map(|&c| rank(c)).collect();
        self.moves0 = st.moves;
        self.gone0 = 0;
        for (i, &r) in st.removed.iter().enumerate() {
            if r {
                self.gone0 |= 1 << i;
            }
        }
        self.stock0 = st.stock.len() as u8;
        let p = Pos { gone: self.gone0, stock: self.stock0, waste: st.waste.last().map_or(0, |&c| rank(c)), streak: st.streak.min(200) as u8, best: st.best_streak.min(200) as u8, score: st.score };
        self.far = (self.gone0.count_ones(), vec![]);
        self.stack.clear();
        if self.seen.insert(self.key(&p)) {
            let todo = self.moves(&p);
            self.stack.push(Frame { pos: p, todo, mv: 255 });
        }
    }

    #[inline]
    fn key(&self, p: &Pos) -> u64 {
        let mut k = p.gone as u64 | (p.stock as u64) << 28 | (p.waste as u64) << 33 | 1 << 63;
        if self.streaky {
            let top = if self.aim.score > 0 { 28 } else { self.aim.streak };
            k |= (p.streak.min(top) as u64) << 37 | (p.best.min(top) as u64) << 45;
        }
        k
    }

    #[inline]
    fn moves(&self, p: &Pos) -> u32 {
        let mut m = 0;
        let mut left = !p.gone & ALL;
        while left != 0 {
            let i = left.trailing_zeros() as usize;
            left &= left - 1;
            if self.covers[i] & !p.gone == 0 {
                let d = self.ranks[i].abs_diff(p.waste);
                if d == 1 || (self.wrap && d == 12) {
                    m |= 1 << i;
                }
            }
        }
        if p.stock > 0 {
            m |= 1 << DRAW;
        }
        m
    }

    fn moves_used(&self, p: &Pos) -> u32 {
        self.moves0 + (p.gone.count_ones() - self.gone0.count_ones()) + (self.stock0 - p.stock) as u32
    }

    fn done(&self, p: &Pos) -> bool {
        let a = &self.aim;
        if a.max_moves.is_some_and(|m| self.moves_used(p) > m) {
            return false;
        }
        if a.win {
            return p.gone == ALL;
        }
        if a.score > 0 {
            return p.gone == ALL || p.score >= a.score;
        }
        if a.streak > 0 {
            return p.best >= a.streak;
        }
        if a.peaks > 0 {
            return (p.gone & self.tips).count_ones() >= a.peaks as u32;
        }
        if a.cards > 0 {
            return p.gone.count_ones() >= a.cards as u32;
        }
        p.gone == ALL
    }

    /// Searches up to `nodes` more positions.
    pub fn run(&mut self, nodes: &mut u32) -> Found<Move> {
        if self.stack.last().is_some_and(|f| self.done(&f.pos)) {
            return Found::Win(self.path());
        }
        while *nodes > 0 {
            let Some(f) = self.stack.last_mut() else { return Found::Never };
            if f.todo == 0 {
                self.stack.pop();
                continue;
            }
            // board cards first, the ones nearest the peaks (low bits) before the rest
            let i = f.todo.trailing_zeros() as u8;
            f.todo &= f.todo - 1;
            let mut p = f.pos;
            if i == DRAW {
                p.stock -= 1;
                p.waste = self.stock[p.stock as usize];
                p.streak = 0;
            } else {
                p.gone |= 1 << i;
                p.waste = self.ranks[i as usize];
                p.streak = p.streak.saturating_add(1);
                p.best = p.best.max(p.streak);
                p.score += 50 * p.streak as i32;
                if self.tips >> i & 1 == 1 {
                    p.score += if p.gone & self.tips == self.tips { 1500 } else { 500 };
                }
            }
            *nodes -= 1;
            if self.done(&p) {
                self.stack.push(Frame { pos: p, todo: 0, mv: i });
                return Found::Win(self.path());
            }
            if self.aim.max_moves.is_some_and(|m| self.moves_used(&p) >= m) || !self.seen.insert(self.key(&p)) {
                continue;
            }
            let todo = self.moves(&p);
            self.stack.push(Frame { pos: p, todo, mv: i });
            if p.gone.count_ones() > self.far.0 {
                self.far = (p.gone.count_ones(), self.path());
            }
        }
        Found::Searching
    }

    fn path(&self) -> Vec<Move> {
        self.stack.iter().filter(|f| f.mv != 255).map(|f| if f.mv == DRAW { Move::Draw } else { Move::Play(f.mv as usize) }).collect()
    }
}
