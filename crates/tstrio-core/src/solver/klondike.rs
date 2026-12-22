//! Klondike search. A position packs into 40 bytes and trips through the deck are
//! worked out in one step ("play the 4th card of the deck, 3 draws away"), so the
//! search only ever branches on real decisions. It knows every kind of move,
//! including splitting a run and bringing a card back from a foundation.
//!
//! Dropped moves never lose a win:
//! - a card no other card could still need goes home at once;
//! - a run is split only when the card under the split goes straight home;
//! - a run leaves an empty column behind only while some King could use one.
//!
//! Klondike is too big to search to the end every time, so it goes in rounds: a
//! few short tries that each favour different moves, then one long one. If any
//! round runs out of positions, the deal is proven lost.

use super::seen::{mix, Seen};
use super::{Aim, Found};
use crate::cards::{rank, suit, Card};
use crate::klondike::{self, From, Move, State, To};

// A column packs into a u32: base rank (4 bits), length (4), base is red (1),
// one bit per face-up card for which suit of its colour (13), cards face down (3),
// column number + 1 while it has face-down cards (3).
const LEN: u32 = 4;
const RED: u32 = 8;
const SUITS: u32 = 9;
const HID: u32 = 22;
const COL: u32 = 25;
const RUN: u32 = (1 << HID) - 1;

#[inline]
fn len(c: u32) -> u32 {
    c >> LEN & 15
}
#[inline]
fn hid(c: u32) -> u32 {
    c >> HID & 7
}
#[inline]
fn base(c: u32) -> u32 {
    c & 15
}
#[inline]
fn red_at(c: u32, j: u32) -> bool {
    (c >> RED ^ j) & 1 == 1
}
/// The rank and suit of face-up card `j` (0 = the base of the run).
#[inline]
fn card_at(c: u32, j: u32) -> (u32, usize) {
    let b = c >> (SUITS + j) & 1;
    let s = if red_at(c, j) { 1 + b } else { b * 3 };
    (base(c) - j, s as usize)
}
#[inline]
fn suit_bit(s: usize) -> u32 {
    (s >= 2) as u32
}
#[inline]
fn red(s: usize) -> bool {
    s == 1 || s == 2
}
#[inline]
fn single(r: u32, s: usize) -> u32 {
    r | 1 << LEN | (red(s) as u32) << RED | suit_bit(s) << SUITS
}
/// Puts run `b` on the end of run `a` (both without the hidden-card bits).
#[inline]
fn join(a: u32, b: u32) -> u32 {
    if len(a) == 0 {
        return a & !RUN | b & RUN;
    }
    a + (len(b) << LEN) | (b & RUN) >> SUITS << (SUITS + len(a))
}
/// The last `n` cards of a run.
#[inline]
fn tail(c: u32, n: u32) -> u32 {
    let k = len(c) - n;
    (base(c) - k) | n << LEN | (red_at(c, k) as u32) << RED | ((c & RUN) >> (SUITS + k)) << SUITS
}
#[inline]
fn cut(c: u32, n: u32) -> u32 {
    let k = len(c) - n;
    if k == 0 {
        return c & !RUN;
    }
    (c & !(0xf0 | RUN >> SUITS << SUITS)) | k << LEN | (c & RUN) >> SUITS << SUITS & ((1 << (SUITS + k)) - 1)
}

#[derive(Clone, Copy)]
struct Pos {
    col: [u32; 7],
    home: [u8; 4],
    /// deck cards gone, in drawing order
    gone: u32,
    /// deck cards before this place are on the waste
    at: u8,
    trips: u8,
    moves: u16,
    score: i16,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Start,
    DeckHome { draws: u8 },
    DeckCol { draws: u8, to: u8 },
    ColHome { from: u8 },
    ColCol { from: u8, n: u8, to: u8 },
    HomeCol { s: u8, to: u8 },
}

struct Frame {
    pos: Pos,
    step: Step,
    next: u32,
    end: u32,
}

pub struct Engine {
    /// each column's face-down cards at the base position, bottom first
    down: [[u8; 6]; 7],
    deck: Vec<Card>,
    draw: u32,
    /// trips through the deck allowed (0 = any number)
    max_trips: u8,
    vegas: bool,
    aim: Aim,
    root: Pos,
    stack: Vec<Frame>,
    todo: Vec<(Step, i32)>,
    pub seen: Seen,
    round: u32,
    left: u32,
    cap: u32,
    rnd: u64,
    best: Option<(u16, Vec<Move>)>,
    base: State,
    /// the line that sent the most cards home, for deals that can't be won
    pub far: (u32, Vec<Move>),
    /// positions still to spend looking for a shorter line once there is one
    polish: u32,
}

/// Positions per short round, and how many rounds before the long one.
const SHORT: [u32; 24] = [
    3_000, 3_000, 3_000, 6_000, 6_000, 6_000, 12_000, 12_000, 12_000, 25_000, 25_000, 25_000, 50_000, 50_000, 50_000, 100_000, 100_000, 100_000, 200_000, 200_000, 200_000, 300_000, 300_000, 300_000,
];

impl Engine {
    pub fn new(st: &State, aim: Aim, cap: u32) -> Engine {
        let mut e = Engine {
            down: [[0; 6]; 7],
            deck: st.waste.iter().chain(st.stock.iter().rev()).copied().collect(),
            draw: st.draw_count.max(1) as u32,
            max_trips: klondike::max_passes(st).unwrap_or(0) as u8,
            vegas: st.scoring.is_vegas(),
            aim,
            root: Pos { col: [0; 7], home: [0; 4], gone: 0, at: 0, trips: 0, moves: 0, score: 0 },
            stack: vec![],
            todo: vec![],
            seen: Seen::new(),
            round: 0,
            left: 0,
            cap,
            rnd: 0x9e37_79b9_7f4a_7c15 ^ st.seed as u64,
            best: None,
            base: st.clone(),
            far: (0, vec![]),
            polish: 0,
        };
        let mut p = e.root;
        for (i, pile) in st.tableau.iter().enumerate() {
            let mut c = 0u32;
            let mut h = 0;
            for &card in pile {
                if st.up[card as usize] {
                    let one = single(rank(card) as u32, suit(card));
                    c = if len(c) == 0 { c | one } else { join(c, one) };
                } else {
                    e.down[i][h] = card;
                    h += 1;
                }
            }
            if h > 0 {
                c |= (h as u32) << HID | (i as u32 + 1) << COL;
            }
            p.col[i] = c;
        }
        for (i, f) in st.foundations.iter().enumerate() {
            p.home[i] = f.len() as u8;
        }
        p.at = st.waste.len() as u8;
        p.trips = st.recycles.min(200) as u8;
        p.moves = st.moves.min(30_000) as u16;
        p.score = st.score.clamp(-30_000, 30_000) as i16;
        e.root = p;
        e.far.0 = p.home.iter().map(|&h| h as u32).sum();
        e.begin();
        e
    }

    fn begin(&mut self) {
        self.stack.clear();
        self.todo.clear();
        self.seen.clear();
        self.left = SHORT.get(self.round as usize).copied().unwrap_or(self.cap);
        let p = self.root;
        self.seen.insert(self.key(&p));
        self.push(p, Step::Start);
    }

    /// Bits of the deck still in play.
    #[inline]
    fn deck_left(&self, p: &Pos) -> u32 {
        !p.gone & ((1u32 << self.deck.len()) - 1)
    }

    #[inline]
    fn key(&self, p: &Pos) -> u64 {
        // columns are interchangeable, so sort them
        let mut c = p.col;
        for i in 1..7 {
            let mut j = i;
            while j > 0 && c[j - 1] > c[j] {
                c.swap(j - 1, j);
                j -= 1;
            }
        }
        // where the player is in the deck only matters as far as it changes which
        // cards can be reached
        let left = self.deck_left(p);
        let waste = (left & ((1u32 << p.at) - 1)).count_ones();
        let at = if self.max_trips > 0 {
            waste | (p.trips.min(7) as u32) << 5
        } else if waste % self.draw == 0 || waste == left.count_ones() {
            0
        } else {
            waste
        };
        let mut h = p.gone as u64 | (at as u64) << 24;
        h = mix(h ^ (c[0] as u64) << 32);
        h = mix(h ^ (c[1] as u64 | (c[2] as u64) << 32));
        h = mix(h ^ (c[3] as u64 | (c[4] as u64) << 32));
        mix(h ^ (c[5] as u64 | (c[6] as u64) << 32))
    }

    /// Nothing could still need this card on the table.
    #[inline]
    fn safe(p: &Pos, r: u32, s: usize) -> bool {
        r <= 2 || {
            let (a, b) = if red(s) { (0, 3) } else { (1, 2) };
            p.home[a].min(p.home[b]) as u32 + 1 >= r
        }
    }

    fn push(&mut self, p: Pos, step: Step) {
        let from = self.todo.len();
        self.expand(&p, from);
        if self.round > 0 {
            // each round leans towards different moves
            let amp = if self.round as usize >= SHORT.len() { 0 } else { [80, 25, 50][self.round as usize % 3] };
            if amp > 0 {
                for t in &mut self.todo[from..] {
                    self.rnd ^= self.rnd << 13;
                    self.rnd ^= self.rnd >> 7;
                    self.rnd ^= self.rnd << 17;
                    t.1 += (self.rnd % amp) as i32;
                }
            }
        }
        self.todo[from..].sort_by_key(|t| t.1);
        self.stack.push(Frame { pos: p, step, next: self.todo.len() as u32, end: from as u32 });
    }

    /// Lists the moves from a position onto `todo`, whose first `floor` entries belong
    /// to earlier positions.
    fn expand(&mut self, p: &Pos, floor: usize) {
        // 1. cards that can go home without a second thought
        let mut ends = [(0u32, 0usize); 7];
        for i in 0..7 {
            let c = p.col[i];
            if len(c) == 0 {
                continue;
            }
            let (r, s) = card_at(c, len(c) - 1);
            ends[i] = (r, s);
            if p.home[s] as u32 + 1 == r && Self::safe(p, r, s) {
                self.todo.push((Step::ColHome { from: i as u8 }, 0));
                return;
            }
        }
        let empty = (0..7).find(|&i| p.col[i] & (RUN | 7 << HID) == 0);
        // is there a King that could still move to an empty column?
        let left = self.deck_left(p);
        let king_wants = {
            let mut w = false;
            for i in 0..7 {
                let h = hid(p.col[i]) as usize;
                w |= h > 0 && base(p.col[i]) == 13;
                w |= self.down[(p.col[i] >> COL & 7).max(1) as usize - 1][..h].iter().any(|&c| rank(c) == 13);
            }
            let mut l = left;
            while l != 0 && !w {
                w = rank(self.deck[l.trailing_zeros() as usize]) == 13;
                l &= l - 1;
            }
            w
        };

        // 2. the deck: every card reachable from here, and the draws it takes
        let total = left.count_ones();
        let start = (left & ((1u32 << p.at) - 1)).count_ones();
        let recycle = self.max_trips == 0 || p.trips + 1 < self.max_trips;
        let mut reach = [(0u8, 0u8); 48];
        let mut n = 0;
        let mut seen = 0u32;
        let (mut k, mut draws) = (start, 0u8);
        let mut second = false;
        loop {
            if k > 0 && seen >> k & 1 == 0 {
                seen |= 1 << k;
                reach[n] = (k as u8, draws);
                n += 1;
            }
            if k < total {
                k = (k + self.draw).min(total);
                draws += 1;
            } else if !second && recycle && total > 0 {
                second = true;
                k = 0;
                draws += 1;
            } else {
                break;
            }
        }
        // deck places by order among the cards left
        let mut place = [0u8; 25];
        let mut l = left;
        let mut i = 1;
        while l != 0 {
            place[i] = l.trailing_zeros() as u8;
            l &= l - 1;
            i += 1;
        }
        // with unlimited single draws every deck card is always in reach, so a safe one goes home now
        let free_deck = self.draw == 1 && self.max_trips == 0;
        for &(k, draws) in &reach[..n] {
            let c = self.deck[place[k as usize] as usize];
            let (r, s) = (rank(c) as u32, suit(c));
            let far = (draws as i32).min(24);
            if p.home[s] as u32 + 1 == r {
                if Self::safe(p, r, s) && (free_deck || (self.draw == 1 && draws == 0)) {
                    self.todo.truncate(floor);
                    self.todo.push((Step::DeckHome { draws }, 0));
                    return;
                }
                self.todo.push((Step::DeckHome { draws }, 70 - far));
            }
            for t in 0..7 {
                if len(p.col[t]) == 0 {
                    continue;
                }
                if ends[t].0 == r + 1 && red(ends[t].1) != red(s) {
                    // a landing spot for a column that hides cards is worth more
                    let opens = (0..7).any(|i| i != t && hid(p.col[i]) > 0 && base(p.col[i]) + 1 == r && red_at(p.col[i], 0) != red(s));
                    self.todo.push((Step::DeckCol { draws, to: t as u8 }, 45 - far + if opens { 40 } else { 0 }));
                }
            }
            if let (13, Some(t)) = (r, empty) {
                self.todo.push((Step::DeckCol { draws, to: t as u8 }, 50 - far));
            }
        }

        // 3. the table
        for i in 0..7 {
            let c = p.col[i];
            let l = len(c);
            if l == 0 {
                continue;
            }
            let (er, es) = ends[i];
            if p.home[es] as u32 + 1 == er {
                self.todo.push((Step::ColHome { from: i as u8 }, if l == 1 && hid(c) > 0 { 95 } else { 60 }));
            }
            for n in 1..=l {
                let k = l - n;
                let r = base(c) - k;
                let rd = red_at(c, k);
                if n == l {
                    if hid(c) == 0 && !king_wants {
                        continue;
                    }
                    if r == 13 {
                        if let (Some(t), true) = (empty, hid(c) > 0) {
                            self.todo.push((Step::ColCol { from: i as u8, n: n as u8, to: t as u8 }, 85));
                        }
                        continue;
                    }
                } else {
                    // a split only helps when the card it frees goes home
                    let (br, bs) = card_at(c, k - 1);
                    if p.home[bs] as u32 + 1 != br {
                        continue;
                    }
                }
                for t in 0..7 {
                    if t != i && len(p.col[t]) > 0 && ends[t].0 == r + 1 && red(ends[t].1) != rd {
                        let w = if n < l {
                            55
                        } else if hid(c) > 0 {
                            90 + hid(c) as i32
                        } else {
                            48
                        };
                        self.todo.push((Step::ColCol { from: i as u8, n: n as u8, to: t as u8 }, w));
                    }
                }
            }
        }

        // 4. back from a foundation, as a landing spot
        for s in 0..4 {
            let r = p.home[s] as u32;
            if r < 3 || Self::safe(p, r, s) {
                continue;
            }
            for t in 0..7 {
                if len(p.col[t]) > 0 && ends[t].0 == r + 1 && red(ends[t].1) != red(s) {
                    self.todo.push((Step::HomeCol { s: s as u8, to: t as u8 }, 4));
                }
            }
        }
    }

    /// Takes `n` cards off a column and turns the next one up. Returns points for a flip.
    #[inline]
    fn lift(&self, col: &mut u32, n: u32) -> i16 {
        let c = cut(*col, n);
        if len(c) == 0 && hid(c) > 0 {
            let id = (c >> COL & 7) - 1;
            let h = hid(c) - 1;
            let card = self.down[id as usize][h as usize];
            let keep = if h > 0 { h << HID | (id + 1) << COL } else { 0 };
            *col = keep | single(rank(card) as u32, suit(card));
            return if self.vegas { 0 } else { 5 };
        }
        *col = c;
        0
    }

    fn apply(&self, p: &Pos, step: Step) -> Pos {
        let mut q = *p;
        q.moves += 1;
        let mut pts = 0i16;
        let from_deck = |q: &mut Pos, draws: u8| -> Card {
            let left = self.deck_left(q);
            let total = left.count_ones();
            let mut k = (left & ((1u32 << q.at) - 1)).count_ones();
            for _ in 0..draws {
                if k < total {
                    k = (k + self.draw).min(total);
                } else {
                    k = 0;
                    q.trips = q.trips.saturating_add(1);
                    if !self.vegas {
                        q.score = (q.score - if self.draw == 1 { 100 } else { 20 }).max(0);
                    }
                }
            }
            q.moves += draws as u16;
            let mut l = left;
            for _ in 1..k {
                l &= l - 1;
            }
            let i = l.trailing_zeros();
            q.gone |= 1 << i;
            q.at = i as u8;
            self.deck[i as usize]
        };
        match step {
            Step::Start => q.moves -= 1,
            Step::DeckHome { draws } => {
                let c = from_deck(&mut q, draws);
                q.home[suit(c)] += 1;
                pts = if self.vegas { 5 } else { 10 };
            }
            Step::DeckCol { draws, to } => {
                let c = from_deck(&mut q, draws);
                q.col[to as usize] = join(q.col[to as usize], single(rank(c) as u32, suit(c)));
                pts = if self.vegas { 0 } else { 5 };
            }
            Step::ColHome { from } => {
                let c = q.col[from as usize];
                let (_, s) = card_at(c, len(c) - 1);
                q.home[s] += 1;
                pts = if self.vegas { 5 } else { 10 } + self.lift(&mut q.col[from as usize], 1);
            }
            Step::ColCol { from, n, to } => {
                let run = tail(q.col[from as usize], n as u32);
                pts = self.lift(&mut q.col[from as usize], n as u32);
                q.col[to as usize] = join(q.col[to as usize], run);
            }
            Step::HomeCol { s, to } => {
                let r = q.home[s as usize] as u32;
                q.home[s as usize] -= 1;
                q.col[to as usize] = join(q.col[to as usize], single(r, s as usize));
                pts = if self.vegas { -5 } else { -15 };
            }
        }
        q.score = if self.vegas { q.score + pts } else { (q.score + pts).max(0) };
        q
    }

    fn done(&self, p: &Pos) -> bool {
        let a = &self.aim;
        if a.max_moves.is_some_and(|m| p.moves as u32 > m) {
            return false;
        }
        let won = p.home == [13; 4];
        if a.win {
            return won;
        }
        if a.score > 0 {
            return p.score as i32 >= a.score;
        }
        if a.cards > 0 {
            let all = |s: usize| p.home[s] >= a.rank;
            return match a.suit {
                Some(s) => all(s as usize),
                None => (0..4).filter(|&s| all(s)).count() >= a.cards as usize,
            };
        }
        won
    }

    pub fn run(&mut self, nodes: &mut u32) -> Found<Move> {
        if self.stack.len() == 1 && self.done(&self.root) {
            return Found::Win(vec![]);
        }
        while *nodes > 0 {
            if self.best.is_some() {
                if self.polish == 0 {
                    return Found::Win(self.best.take().unwrap().1);
                }
                self.polish -= 1;
            }
            if self.left == 0 {
                if self.round as usize >= SHORT.len() {
                    return match self.best.take() {
                        Some(b) => Found::Win(b.1),
                        None => Found::GaveUp,
                    };
                }
                self.round += 1;
                self.begin();
                continue;
            }
            let Some(f) = self.stack.last_mut() else {
                // every position seen: nothing (more) to find. A goal with a move
                // limit or a score depends on the way there, so it proves nothing.
                return match self.best.take() {
                    Some(b) => Found::Win(b.1),
                    None if self.aim.max_moves.is_some() || self.aim.score > 0 => Found::GaveUp,
                    None => Found::Never,
                };
            };
            if f.next == f.end {
                self.todo.truncate(f.end as usize);
                self.stack.pop();
                continue;
            }
            f.next -= 1;
            let step = self.todo[f.next as usize].0;
            self.todo.truncate(f.next as usize);
            let pos = f.pos;
            let p = self.apply(&pos, step);
            *nodes -= 1;
            self.left -= 1;
            // no better than the line already found, or past the goal's limit
            let limit = self.best.as_ref().map_or(u32::MAX, |b| b.0 as u32 - 1).min(self.aim.max_moves.unwrap_or(u32::MAX));
            let home = p.home.iter().map(|&h| h as u32).sum::<u32>();
            let to_go = if self.aim.win {
                52 - home
            } else if self.aim.score > 0 && !self.vegas {
                // points still to be had: 10 a card sent home, 5 a card turned up, 5 a
                // deck card played to a column; no move earns more than 15
                let hidden: u32 = p.col.iter().map(|&c| hid(c)).sum();
                let need = self.aim.score - p.score as i32;
                if need > ((52 - home) * 10 + hidden * 5 + self.deck_left(&p).count_ones() * 5) as i32 {
                    continue;
                }
                (need.max(0) as u32).div_ceil(15)
            } else {
                0
            };
            if p.moves as u32 + to_go > limit {
                continue;
            }
            if self.done(&p) {
                let end = self.todo.len() as u32;
                self.stack.push(Frame { pos: p, step, next: end, end });
                let line = self.path();
                if self.best.is_none() {
                    self.polish = self.aim.polish;
                }
                self.best = Some((p.moves, line));
                // look again from a fresh start with other preferences
                self.round = (self.round + 1).min(SHORT.len() as u32);
                self.begin();
                continue;
            }
            if !self.seen.insert(self.key(&p)) {
                continue;
            }
            self.push(p, step);
            let home = p.home.iter().map(|&h| h as u32).sum();
            if home > self.far.0 {
                self.far = (home, self.path());
            }
        }
        Found::Searching
    }

    /// The line as real moves, checked by playing it.
    fn path(&self) -> Vec<Move> {
        let mut st = self.base.clone();
        let mut out = vec![];
        let mut play = |st: &mut State, m: Move| {
            debug_assert!(klondike::is_legal(st, &m), "{m:?}");
            klondike::apply(st, &m);
            out.push(m);
        };
        for f in &self.stack {
            let tab = |st: &State, i: u8, n: u8| From::Tab { i: i as usize, idx: st.tableau[i as usize].len() - n as usize };
            match f.step {
                Step::Start => {}
                Step::DeckHome { draws } => {
                    for _ in 0..draws {
                        play(&mut st, Move::Draw);
                    }
                    play(&mut st, Move::Move { from: From::Waste, to: To::Found });
                }
                Step::DeckCol { draws, to } => {
                    for _ in 0..draws {
                        play(&mut st, Move::Draw);
                    }
                    play(&mut st, Move::Move { from: From::Waste, to: To::Tab(to as usize) });
                }
                Step::ColHome { from } => {
                    let from = tab(&st, from, 1);
                    play(&mut st, Move::Move { from, to: To::Found });
                }
                Step::ColCol { from, n, to } => {
                    let from = tab(&st, from, n);
                    play(&mut st, Move::Move { from, to: To::Tab(to as usize) });
                }
                Step::HomeCol { s, to } => play(&mut st, Move::Move { from: From::Found { i: s as usize }, to: To::Tab(to as usize) }),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runs_pack_and_split() {
        // K♠ Q♥ J♣ 10♦
        let mut c = single(13, 0);
        for (r, s) in [(12, 1), (11, 3), (10, 2)] {
            c = join(c, single(r, s));
        }
        assert_eq!((0..4).map(|j| card_at(c, j)).collect::<Vec<_>>(), [(13, 0), (12, 1), (11, 3), (10, 2)]);
        let t = tail(c, 2);
        assert_eq!((card_at(t, 0), card_at(t, 1), len(t)), ((11, 3), (10, 2), 2));
        assert_eq!(join(cut(c, 2), t), c);
        assert_eq!(cut(c, 4), 0);
    }
}
