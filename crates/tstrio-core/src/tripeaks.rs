//! TriPeaks: play exposed cards one rank above or below the waste card; build streaks.

use crate::cards::*;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// King and Ace may connect at this level (the player can switch it off); never at Grandmaster.
pub fn can_wrap(d: Difficulty) -> bool {
    d != Difficulty::Grandmaster
}
/// Solver positions a Hard deal must survive before it counts as tough enough.
pub const HARD_MIN_NODES: u32 = 300;

pub fn level_detail(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Obvious moves work",
        Difficulty::Medium => "Obvious moves work, a little less forgiving",
        Difficulty::Hard => "Winnable, tougher deals",
        Difficulty::Expert => "Winnable, a long hunt",
        Difficulty::Master => "Very few ways through",
        Difficulty::Grandmaster => "No wrap-around · the toughest winnable deals",
        Difficulty::Random => "Any shuffle · no XP",
    }
}

#[derive(Clone, Debug)]
pub struct Slot {
    /// 0 = peak tips, 3 = bottom (face-up) row.
    pub row: u8,
    /// Horizontal position in card widths.
    pub x: f32,
    /// Slots in the next row that cover this one.
    pub children: Vec<usize>,
}

pub fn slots() -> &'static [Slot] {
    static S: OnceLock<Vec<Slot>> = OnceLock::new();
    S.get_or_init(|| {
        let mut s: Vec<Slot> = vec![];
        for x in [1.5, 4.5, 7.5] {
            s.push(Slot { row: 0, x, children: vec![] });
        }
        for x in [1.0, 2.0, 4.0, 5.0, 7.0, 8.0] {
            s.push(Slot { row: 1, x, children: vec![] });
        }
        for i in 0..9 {
            s.push(Slot { row: 2, x: 0.5 + i as f32, children: vec![] });
        }
        for i in 0..10 {
            s.push(Slot { row: 3, x: i as f32, children: vec![] });
        }
        for i in 0..s.len() {
            let kids: Vec<usize> = (0..s.len()).filter(|&j| s[j].row == s[i].row + 1 && (s[j].x - s[i].x).abs() == 0.5).collect();
            s[i].children = kids;
        }
        s
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub seed: u32,
    pub difficulty: Difficulty,
    pub wrap: bool,
    pub cards: Vec<Card>,
    pub removed: Vec<bool>,
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    pub streak: u32,
    pub best_streak: u32,
    pub peaks_cleared: u32,
    pub score: i32,
    pub moves: u32,
    pub used_undo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Draw,
    Play(usize),
}

#[derive(Clone, Debug, Default)]
pub struct MoveResult {
    pub score_delta: i32,
    pub peak: bool,
}

/// A deal with wrap-around wherever the level allows it.
pub fn deal(seed: u32, difficulty: Difficulty) -> State {
    deal_with(seed, difficulty, true)
}

pub fn deal_with(seed: u32, difficulty: Difficulty, wrap: bool) -> State {
    let deck = shuffled_deck(seed);
    let mut stock = deck[28..].to_vec();
    stock.reverse();
    let waste = vec![stock.pop().unwrap()];
    State {
        seed,
        difficulty,
        wrap: wrap && can_wrap(difficulty),
        cards: deck[..28].to_vec(),
        removed: vec![false; 28],
        stock,
        waste,
        streak: 0,
        best_streak: 0,
        peaks_cleared: 0,
        score: 0,
        moves: 0,
        used_undo: false,
    }
}

/// Hard deals need at least this many moves (`solve`'s line).
const HARD_MIN_MOVES: usize = 50;

pub fn new_game(seed: u32, difficulty: Difficulty) -> (State, bool) {
    new_game_with(seed, difficulty, true)
}

/// A free-play deal, proven winnable under the wrap-around choice it is played with.
pub fn new_game_with(seed: u32, difficulty: Difficulty, wrap: bool) -> (State, bool) {
    let deal = |s: u32, d: Difficulty| deal_with(s, d, wrap);
    if difficulty == Difficulty::Random {
        return (deal(seed, difficulty), true);
    }
    if matches!(difficulty, Difficulty::Easy | Difficulty::Medium) {
        let (st, _, ok) = find_deal(seed, FORGIVING_TRIES, |s| deal(s, difficulty), Some(&forgiving));
        return (st, ok);
    }
    if let Some((min, budget)) = difficulty.tough() {
        let check = |st: &State| solve(st, min).is_none() && solve(st, budget).is_some();
        let (st, _, ok) = find_deal(seed, 30, |s| deal(s, difficulty), Some(&check));
        return (st, ok);
    }
    // every level is proven winnable; Hard also skips deals the solver cracks at once
    let check = |st: &State| {
        if solve(st, HARD_MIN_NODES).is_some() {
            return false;
        }
        solve(st, 40_000).is_some_and(|line| line.len() >= HARD_MIN_MOVES)
    };
    let (st, _, ok) = find_deal(seed, 40, |s| deal(s, difficulty), Some(&check));
    (st, ok)
}

pub fn is_exposed(st: &State, pos: usize) -> bool {
    !st.removed[pos] && slots()[pos].children.iter().all(|&c| st.removed[c])
}

pub fn fits(st: &State, card: Card) -> bool {
    let Some(&w) = st.waste.last() else { return false };
    let d = (rank(card) as i32 - rank(w) as i32).abs();
    d == 1 || (st.wrap && d == 12)
}

pub fn is_legal(st: &State, mv: &Move) -> bool {
    match *mv {
        Move::Draw => !st.stock.is_empty(),
        Move::Play(p) => is_exposed(st, p) && fits(st, st.cards[p]),
    }
}

pub fn apply(st: &mut State, mv: &Move) -> MoveResult {
    let mut res = MoveResult::default();
    match *mv {
        Move::Draw => {
            if let Some(c) = st.stock.pop() {
                st.waste.push(c);
            }
            st.streak = 0;
        }
        Move::Play(p) => {
            st.removed[p] = true;
            st.waste.push(st.cards[p]);
            st.streak += 1;
            st.best_streak = st.best_streak.max(st.streak);
            res.score_delta += 50 * st.streak as i32;
            if slots()[p].row == 0 {
                st.peaks_cleared += 1;
                res.peak = true;
                res.score_delta += if st.peaks_cleared == 3 { 1500 } else { 500 };
            }
            if is_won(st) {
                res.score_delta += st.stock.len() as i32 * 100;
            }
        }
    }
    st.score += res.score_delta;
    st.moves += 1;
    res
}

pub fn is_won(st: &State) -> bool {
    st.removed.iter().all(|&r| r)
}
pub fn playable(st: &State) -> Vec<usize> {
    (0..28).filter(|&i| is_legal(st, &Move::Play(i))).collect()
}
pub fn is_stuck(st: &State) -> bool {
    !is_won(st) && st.stock.is_empty() && playable(st).is_empty()
}

pub fn hint(st: &State) -> Option<Move> {
    if let Some(sol) = solve(st, 8000) {
        if let Some(&m) = sol.first() {
            return Some(m);
        }
    }
    if let Some(&p) = playable(st).first() {
        return Some(Move::Play(p));
    }
    if st.stock.is_empty() { None } else { Some(Move::Draw) }
}

/// A casual player wins this deal: play any card that fits (lowest row first,
/// to open up the peaks), otherwise turn the next card. Daily challenge deals
/// must pass this. (A win here also proves the deal winnable.)
pub fn casual_line(st: &State) -> Option<Vec<Move>> {
    let mut s = st.clone();
    let mut line = vec![];
    for _ in 0..200 {
        if is_won(&s) {
            return Some(line);
        }
        let m = if let Some(&p) = playable(&s).last() {
            Move::Play(p)
        } else if !s.stock.is_empty() {
            Move::Draw
        } else {
            return None;
        };
        apply(&mut s, &m);
        line.push(m);
    }
    is_won(&s).then_some(line)
}

pub fn casual_win(st: &State) -> bool {
    casual_line(st).is_some()
}

/// Casual players trying this deal, one after another (any fitting card at random, else draw)
/// and whether each clears the board. Seeded from the deal, so it is the same every time.
fn casual_players(st: &State) -> impl Iterator<Item = bool> + '_ {
    let mut r = crate::cards::Mulberry32::new(st.seed ^ 0x9e37_79b9);
    std::iter::repeat_with(move || {
        let mut s = st.clone();
        for _ in 0..300 {
            if is_won(&s) {
                return true;
            }
            let ps = playable(&s);
            let m = if !ps.is_empty() {
                Move::Play(ps[(r.next_f64() * ps.len() as f64) as usize % ps.len()])
            } else if !s.stock.is_empty() {
                Move::Draw
            } else {
                return false;
            };
            apply(&mut s, &m);
        }
        is_won(&s)
    })
}

/// The share of casual players who win this deal.
pub fn random_win_share(st: &State, players: u32) -> f64 {
    crate::cards::win_share(casual_players(st), players)
}

/// Longest streak any daily TriPeaks goal asks for.
pub const RELAXED_STREAK: u32 = 6;

/// A relaxed deal for daily play: the casual line wins with a streak of at
/// least `RELAXED_STREAK` along the way, and it is `forgiving`.
pub fn relaxed(st: &State) -> bool {
    let Some(line) = casual_line(st) else { return false };
    let mut s = st.clone();
    for m in &line {
        apply(&mut s, m);
    }
    s.best_streak >= RELAXED_STREAK && forgiving(st)
}
/// An Easy, Medium or daily deal: taking the obvious moves wins, in whatever
/// order they are taken. (A win proves the deal winnable.)
pub fn forgiving(st: &State) -> bool {
    let losses = if st.difficulty == Difficulty::Easy { 5 } else { 8 };
    casual_win(st) && crate::cards::forgiving(casual_players(st), losses)
}

pub fn solve(state: &State, budget: u32) -> Option<Vec<Move>> {
    struct Ctx {
        st: State,
        seen: crate::solver::seen::Seen,
        nodes: u32,
        budget: u32,
        path: Vec<Move>,
    }
    fn dfs(cx: &mut Ctx) -> bool {
        if is_won(&cx.st) {
            return true;
        }
        cx.nodes += 1;
        if cx.nodes > cx.budget {
            return false;
        }
        let mut mask = 0u32;
        for p in 0..28 {
            if cx.st.removed[p] {
                mask |= 1 << p;
            }
        }
        if !cx.seen.insert(mask as u64 | (cx.st.stock.len() as u64) << 28 | (cx.st.waste.last().map_or(63, |&c| c) as u64) << 33 | 1 << 63) {
            return false;
        }
        let mut pl = playable(&cx.st);
        pl.sort_by_key(|&p| slots()[p].row);
        let mut moves: Vec<Move> = pl.into_iter().map(Move::Play).collect();
        if !cx.st.stock.is_empty() {
            moves.push(Move::Draw);
        }
        for mv in moves {
            let was = (cx.st.streak, cx.st.best_streak, cx.st.peaks_cleared, cx.st.score, cx.st.moves);
            apply(&mut cx.st, &mv);
            cx.path.push(mv);
            if dfs(cx) {
                return true;
            }
            cx.path.pop();
            let c = cx.st.waste.pop().unwrap();
            match mv {
                Move::Draw => cx.st.stock.push(c),
                Move::Play(p) => cx.st.removed[p] = false,
            }
            (cx.st.streak, cx.st.best_streak, cx.st.peaks_cleared, cx.st.score, cx.st.moves) = was;
            if cx.nodes > cx.budget {
                return false;
            }
        }
        false
    }
    let mut cx = Ctx { st: state.clone(), seen: Default::default(), nodes: 0, budget, path: vec![] };
    if dfs(&mut cx) { Some(cx.path) } else { None }
}
