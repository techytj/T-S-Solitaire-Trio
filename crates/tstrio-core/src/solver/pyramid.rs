//! Pyramid, solved exactly. A position is which pyramid and deck cards are gone,
//! how far through the deck the player is and which trip it is: at most 59 bits.
//! Two rules keep the search small without ever missing a win:
//! - a free King is taken at once (it can never be needed later);
//! - a position is dropped as soon as some pyramid card has no partner left that
//!   isn't buried under it or on top of it.

use super::{Aim, Found};
use super::seen::Seen;
use crate::cards::{rank, Card};
use crate::pyramid::{row_col, pos_of, Move, Ref, State, ROWS};

const ALL: u32 = (1 << 28) - 1;

#[derive(Clone, Copy)]
struct Pos {
    /// pyramid cards gone
    pyr: u32,
    /// deck cards gone (in drawing order)
    deck: u32,
    /// deck cards before this place are on the waste, the rest are stock
    at: u8,
    pass: u8,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Start,
    Draw,
    King(u8),
    Pair(u8, u8),
}

struct Frame {
    pos: Pos,
    step: Step,
    next: u32,
    end: u32,
}

/// Where a card lies: 0..28 the pyramid, then the waste top and stock top.
const WASTE: u8 = 28;
const STOCK: u8 = 29;

pub struct Engine {
    pyr: [u8; 28],
    /// ranks of the deck cards in drawing order, and the cards themselves
    deck: Vec<u8>,
    order: Vec<Card>,
    covers: [u32; 28],
    /// pyramid places that can never pair with this one (above or below it)
    blocked: [u32; 28],
    /// pyramid places by rank
    of_rank: [u32; 14],
    deck_of_rank: [u32; 14],
    max_passes: u8,
    aim: Aim,
    /// deck cards of the goal's rank that were gone before this deck was read
    before: u32,
    stack: Vec<Frame>,
    todo: Vec<(Step, i16)>,
    pub seen: Seen,
    /// the line that cleared the most pyramid cards, for deals that can't be won
    pub far: (u32, Vec<Move>),
}

impl Engine {
    /// `base` is the earliest position known of the deal (its deck holds every card
    /// a later one can), so positions of one deal share their keys.
    pub fn new(base: &State, st: &State, aim: Aim) -> Engine {
        let mut covers = [0u32; 28];
        let mut below = [0u32; 28];
        for p in (0..28).rev() {
            let (r, c) = row_col(p);
            if r + 1 < ROWS {
                let (a, b) = (pos_of(r + 1, c), pos_of(r + 1, c + 1));
                covers[p] = 1 << a | 1 << b;
                below[p] = covers[p] | below[a] | below[b];
            }
        }
        let mut blocked = below;
        for p in 0..28 {
            for (q, b) in below.iter().enumerate() {
                if b >> p & 1 == 1 {
                    blocked[p] |= 1 << q;
                }
            }
        }
        let mut e = Engine {
            pyr: [0; 28],
            deck: vec![],
            order: base.waste.iter().chain(base.stock.iter().rev()).copied().collect(),
            covers,
            blocked,
            of_rank: [0; 14],
            deck_of_rank: [0; 14],
            max_passes: st.max_passes as u8,
            aim,
            before: base.found.iter().filter(|c| rank(**c) == aim.rank && !base.pyr.contains(c)).count() as u32,
            stack: vec![],
            todo: vec![],
            seen: Seen::new(),
            far: (0, vec![]),
        };
        for (i, &c) in st.pyr.iter().enumerate() {
            e.pyr[i] = rank(c);
            e.of_rank[rank(c) as usize] |= 1 << i;
        }
        e.deck = e.order.iter().map(|&c| rank(c)).collect();
        for (i, &c) in e.deck.iter().enumerate() {
            e.deck_of_rank[c as usize] |= 1 << i;
        }
        e.start(st);
        e
    }

    /// Begins again from another position of the same deal.
    pub fn start(&mut self, st: &State) {
        let mut pyr = 0;
        for (i, &r) in st.removed.iter().enumerate() {
            if r {
                pyr |= 1 << i;
            }
        }
        let place = |c: Card| self.order.iter().position(|&o| o == c);
        let (mut deck, mut at) = ((1u32 << self.deck.len()) - 1, 0u8);
        for &c in st.waste.iter().chain(st.stock.iter()) {
            if let Some(i) = place(c) {
                deck &= !(1 << i);
            }
        }
        if let Some(i) = st.waste.last().and_then(|&c| place(c)) {
            at = i as u8 + 1;
        }
        self.stack.clear();
        self.todo.clear();
        let p = self.norm(Pos { pyr, deck, at, pass: st.pass as u8 });
        self.far = (pyr.count_ones(), vec![]);
        if self.seen.insert(self.key(&p)) {
            self.push(p, Step::Start);
        }
    }

    /// Moves the marker past gone cards, so equal positions look equal.
    #[inline]
    fn norm(&self, mut p: Pos) -> Pos {
        let left = !p.deck & ((1u32 << self.deck.len()) - 1);
        let ahead = left >> p.at << p.at;
        p.at = if ahead == 0 { self.deck.len() as u8 } else { ahead.trailing_zeros() as u8 };
        p
    }

    #[inline]
    fn key(&self, p: &Pos) -> u64 {
        let pass = if self.max_passes == 0 { 0 } else { p.pass.min(7) as u64 };
        p.pyr as u64 | (p.deck as u64) << 28 | (p.at as u64) << 52 | pass << 57 | 1 << 63
    }

    #[inline]
    fn stock_top(&self, p: &Pos) -> Option<u8> {
        ((p.at as usize) < self.deck.len()).then_some(p.at)
    }
    #[inline]
    fn waste_top(&self, p: &Pos) -> Option<u8> {
        let under = !p.deck & ((1u32 << p.at) - 1);
        (under != 0).then(|| 31 - under.leading_zeros() as u8)
    }

    /// False when some pyramid card can never be paired again.
    fn alive(&self, p: &Pos) -> bool {
        let mut left = !p.pyr & ALL;
        while left != 0 {
            let i = left.trailing_zeros() as usize;
            left &= left - 1;
            let r = self.pyr[i] as usize;
            if r == 13 {
                continue;
            }
            let want = 13 - r;
            if self.deck_of_rank[want] & !p.deck == 0 && self.of_rank[want] & !p.pyr & !self.blocked[i] == 0 {
                return false;
            }
        }
        true
    }

    fn push(&mut self, p: Pos, step: Step) {
        let from = self.todo.len();
        self.expand(&p);
        // worst first: frames take moves from the end
        self.todo[from..].sort_by_key(|&(_, s)| s);
        self.stack.push(Frame { pos: p, step, next: self.todo.len() as u32, end: from as u32 });
    }

    fn expand(&mut self, p: &Pos) {
        // every free card: (where, rank)
        let mut free = [(0u8, 0u8); 12];
        let mut n = 0;
        let mut left = !p.pyr & ALL;
        while left != 0 {
            let i = left.trailing_zeros() as usize;
            left &= left - 1;
            if self.covers[i] & !p.pyr == 0 {
                free[n] = (i as u8, self.pyr[i]);
                n += 1;
            }
        }
        let waste = self.waste_top(p);
        let stock = self.stock_top(p);
        if let Some(w) = waste {
            free[n] = (WASTE, self.deck[w as usize]);
            n += 1;
        }
        if let Some(s) = stock {
            free[n] = (STOCK, self.deck[s as usize]);
            n += 1;
        }
        if let Some(&(at, _)) = free[..n].iter().find(|f| f.1 == 13) {
            self.todo.push((Step::King(at), 0));
            return;
        }
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (free[i], free[j]);
                if a.1 + b.1 == 13 {
                    let on = |x: u8| if x < WASTE { 20 - row_col(x as usize).0 as i16 } else { 0 };
                    self.todo.push((Step::Pair(a.0, b.0), 10 + on(a.0) + on(b.0)));
                }
            }
        }
        if stock.is_some() || (waste.is_some() && (self.max_passes == 0 || p.pass < self.max_passes)) {
            self.todo.push((Step::Draw, 0));
        }
    }

    fn take(&self, p: &mut Pos, at: u8, waste: Option<u8>) {
        match at {
            WASTE => p.deck |= 1 << waste.unwrap(),
            STOCK => p.deck |= 1 << p.at,
            i => p.pyr |= 1 << i,
        }
    }

    fn apply(&self, p: &Pos, s: Step) -> Pos {
        let mut n = *p;
        let waste = self.waste_top(p);
        match s {
            Step::Start => {}
            Step::Draw => {
                if (p.at as usize) < self.deck.len() {
                    n.at += 1;
                } else {
                    n.at = 0;
                    n.pass = n.pass.saturating_add(1);
                }
            }
            Step::King(a) => self.take(&mut n, a, waste),
            Step::Pair(a, b) => {
                self.take(&mut n, a, waste);
                self.take(&mut n, b, waste);
            }
        }
        self.norm(n)
    }

    fn clearing(&self) -> bool {
        self.aim.win || (self.aim.cards == 0 && self.aim.score == 0)
    }

    fn done(&self, p: &Pos) -> bool {
        if self.clearing() {
            return p.pyr == ALL;
        }
        if self.aim.score > 0 {
            // 10 a pyramid card, 5 a deck card, whatever the order
            let deck = p.deck.count_ones() + 24 - self.deck.len() as u32;
            return p.pyr == ALL || (p.pyr.count_ones() * 10 + deck * 5) as i32 >= self.aim.score;
        }
        // cards of one rank cleared from anywhere
        let r = self.aim.rank as usize;
        let n = (self.of_rank[r] & p.pyr).count_ones() + (self.deck_of_rank[r] & p.deck).count_ones();
        n + self.before >= self.aim.cards as u32
    }

    pub fn run(&mut self, nodes: &mut u32) -> Found<Move> {
        if self.stack.last().is_some_and(|f| self.done(&f.pos)) {
            return Found::Win(self.path());
        }
        let clearing = self.clearing();
        while *nodes > 0 {
            let Some(f) = self.stack.last_mut() else { return Found::Never };
            if f.next == f.end {
                self.todo.truncate(f.end as usize);
                self.stack.pop();
                continue;
            }
            f.next -= 1;
            let step = self.todo[f.next as usize].0;
            let pos = f.pos;
            self.todo.truncate(f.next as usize);
            let p = self.apply(&pos, step);
            *nodes -= 1;
            if self.done(&p) {
                let end = self.todo.len() as u32;
                self.stack.push(Frame { pos: p, step, next: end, end });
                return Found::Win(self.path());
            }
            if !self.seen.insert(self.key(&p)) || (clearing && !self.alive(&p)) {
                continue;
            }
            self.push(p, step);
            if p.pyr.count_ones() > self.far.0 {
                self.far = (p.pyr.count_ones(), self.path());
            }
        }
        Found::Searching
    }

    fn path(&self) -> Vec<Move> {
        let at = |x: u8| match x {
            WASTE => Ref::Waste,
            STOCK => Ref::Stock,
            i => Ref::Pyr(i as usize),
        };
        self.stack
            .iter()
            .filter_map(|f| match f.step {
                Step::Start => None,
                Step::Draw => Some(Move::Draw),
                Step::King(a) => Some(Move::King(at(a))),
                Step::Pair(a, b) => Some(Move::Pair(at(a), at(b))),
            })
            .collect()
    }
}
