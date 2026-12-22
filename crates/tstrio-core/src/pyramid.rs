//! Pyramid: pair exposed cards that add up to 13 (J=11, Q=12, K=13 alone).

use crate::cards::*;
use serde::{Deserialize, Serialize};

pub const ROWS: usize = 7;

pub fn passes(d: Difficulty) -> u32 {
    match d {
        Difficulty::Easy => 0,
        Difficulty::Medium => 3,
        Difficulty::Hard | Difficulty::Expert | Difficulty::Master | Difficulty::Grandmaster => 2,
        Difficulty::Random => 3,
    }
}
pub fn level_detail(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Unlimited passes · obvious moves work",
        Difficulty::Medium => "3 passes · obvious moves work",
        Difficulty::Hard => "2 passes through the deck · winnable deals",
        Difficulty::Expert => "2 passes · winnable, a long hunt",
        Difficulty::Master => "2 passes · winnable, very few ways through",
        Difficulty::Grandmaster => "2 passes · the toughest winnable deals",
        Difficulty::Random => "3 passes · any shuffle, may not clear · no XP",
    }
}

pub const fn pos_of(r: usize, c: usize) -> usize {
    r * (r + 1) / 2 + c
}
pub fn row_col(pos: usize) -> (usize, usize) {
    let mut r = 0;
    while pos_of(r + 1, 0) <= pos {
        r += 1;
    }
    (r, pos - pos_of(r, 0))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub seed: u32,
    pub difficulty: Difficulty,
    pub max_passes: u32,
    pub pass: u32,
    pub pyr: Vec<Card>,
    pub removed: Vec<bool>,
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    pub found: Vec<Card>,
    pub score: i32,
    pub moves: u32,
    pub used_undo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ref {
    Pyr(usize),
    Waste,
    /// the face-up card on top of the stock (left of the draw button)
    Stock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Draw,
    King(Ref),
    Pair(Ref, Ref),
}

#[derive(Clone, Debug, Default)]
pub struct MoveResult {
    pub removed: Vec<Card>,
    pub score_delta: i32,
    pub recycle: bool,
}

pub fn deal(seed: u32, difficulty: Difficulty) -> State {
    let deck = shuffled_deck(seed);
    let mut stock = deck[28..].to_vec();
    stock.reverse();
    State {
        seed,
        difficulty,
        max_passes: passes(difficulty),
        pass: 1,
        pyr: deck[..28].to_vec(),
        removed: vec![false; 28],
        stock,
        waste: vec![],
        found: vec![],
        score: 0,
        moves: 0,
        used_undo: false,
    }
}

/// Every level is proven winnable before it is dealt.
/// Hard deals need at least this many moves (`solve`'s line).
const HARD_MIN_MOVES: usize = 44;

pub fn new_game(seed: u32, difficulty: Difficulty) -> (State, bool) {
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
    let check = |st: &State| solve(st, 25_000).is_some_and(|line| line.len() >= HARD_MIN_MOVES);
    let (st, _, ok) = find_deal(seed, 40, |s| deal(s, difficulty), Some(&check));
    (st, ok)
}

pub fn is_exposed(st: &State, pos: usize) -> bool {
    if st.removed[pos] {
        return false;
    }
    let (r, c) = row_col(pos);
    if r == ROWS - 1 {
        return true;
    }
    st.removed[pos_of(r + 1, c)] && st.removed[pos_of(r + 1, c + 1)]
}

pub fn card_at(st: &State, r: Ref) -> Option<Card> {
    match r {
        Ref::Pyr(p) => Some(st.pyr[p]),
        Ref::Waste => st.waste.last().copied(),
        Ref::Stock => st.stock.last().copied(),
    }
}

pub fn is_available(st: &State, r: Ref) -> bool {
    match r {
        Ref::Pyr(p) => is_exposed(st, p),
        Ref::Waste => !st.waste.is_empty(),
        Ref::Stock => !st.stock.is_empty(),
    }
}

pub fn can_draw(st: &State) -> bool {
    !st.stock.is_empty() || (!st.waste.is_empty() && (st.max_passes == 0 || st.pass < st.max_passes))
}

pub fn is_legal(st: &State, mv: &Move) -> bool {
    match *mv {
        Move::Draw => can_draw(st),
        Move::King(a) => is_available(st, a) && card_at(st, a).map(rank) == Some(13),
        Move::Pair(a, b) => {
            if !is_available(st, a) || !is_available(st, b) || a == b {
                return false;
            }
            rank(card_at(st, a).unwrap()) + rank(card_at(st, b).unwrap()) == 13
        }
    }
}

fn take(st: &mut State, r: Ref) -> i32 {
    let c = card_at(st, r).unwrap();
    match r {
        Ref::Pyr(p) => st.removed[p] = true,
        Ref::Waste => {
            st.waste.pop();
        }
        Ref::Stock => {
            st.stock.pop();
        }
    }
    st.found.push(c);
    if matches!(r, Ref::Pyr(_)) { 10 } else { 5 }
}

pub fn apply(st: &mut State, mv: &Move) -> MoveResult {
    let mut res = MoveResult::default();
    match *mv {
        Move::Draw => {
            if let Some(c) = st.stock.pop() {
                st.waste.push(c);
            } else {
                let mut s = std::mem::take(&mut st.waste);
                s.reverse();
                st.stock = s;
                st.pass += 1;
                res.recycle = true;
            }
        }
        Move::King(a) => {
            res.removed.push(card_at(st, a).unwrap());
            res.score_delta += take(st, a);
        }
        Move::Pair(a, b) => {
            res.removed.push(card_at(st, a).unwrap());
            res.removed.push(card_at(st, b).unwrap());
            res.score_delta += take(st, a);
            res.score_delta += take(st, b);
        }
    }
    if is_won(st) {
        res.score_delta += 500;
    }
    st.score += res.score_delta;
    st.moves += 1;
    res
}

pub fn is_won(st: &State) -> bool {
    st.removed.iter().all(|&r| r)
}
pub fn remaining(st: &State) -> usize {
    st.removed.iter().filter(|&&r| !r).count()
}

pub fn available_refs(st: &State) -> Vec<Ref> {
    let mut refs: Vec<Ref> = (0..28).filter(|&p| is_exposed(st, p)).map(Ref::Pyr).collect();
    if !st.waste.is_empty() {
        refs.push(Ref::Waste);
    }
    // the stock's top card is face up and can be played too (with the waste as well)
    if !st.stock.is_empty() {
        refs.push(Ref::Stock);
    }
    refs
}

pub fn legal_moves(st: &State) -> Vec<Move> {
    let refs = available_refs(st);
    let r = |x: Ref| rank(card_at(st, x).unwrap());
    let mut out = vec![];
    for &a in &refs {
        if r(a) == 13 {
            out.push(Move::King(a));
        }
    }
    for i in 0..refs.len() {
        for j in i + 1..refs.len() {
            if r(refs[i]) + r(refs[j]) == 13 {
                out.push(Move::Pair(refs[i], refs[j]));
            }
        }
    }
    out
}

pub fn is_stuck(st: &State) -> bool {
    !is_won(st) && legal_moves(st).is_empty() && !can_draw(st)
}

pub fn hint(st: &State) -> Option<Move> {
    if let Some(sol) = solve(st, 6000) {
        if let Some(&m) = sol.first() {
            return Some(m);
        }
    }
    if let Some(&m) = legal_moves(st).first() {
        return Some(m);
    }
    if can_draw(st) { Some(Move::Draw) } else { None }
}

/// A casual player wins this deal: always take a King or a pair when one is
/// showing (the first-looking one), otherwise turn the next card. Daily
/// challenge deals must pass this. (A win here also proves the deal winnable.)
pub fn casual_line(st: &State) -> Option<Vec<Move>> {
    let mut s = st.clone();
    let mut line = vec![];
    for _ in 0..2_000 {
        if is_won(&s) {
            return Some(line);
        }
        let best = legal_moves(&s).into_iter().max_by(|a, b| move_score(a).total_cmp(&move_score(b)));
        let m = match best {
            Some(m) => m,
            None if can_draw(&s) => Move::Draw,
            None => return None,
        };
        apply(&mut s, &m);
        line.push(m);
    }
    is_won(&s).then_some(line)
}

pub fn casual_win(st: &State) -> bool {
    casual_line(st).is_some()
}

/// Casual players trying this deal, one after another (any King or pair at random, else draw)
/// and whether each clears the pyramid. Seeded from the deal, so it is the same every time.
fn casual_players(st: &State) -> impl Iterator<Item = bool> + '_ {
    let mut r = crate::cards::Mulberry32::new(st.seed ^ 0x9e37_79b9);
    std::iter::repeat_with(move || {
        let mut s = st.clone();
        for _ in 0..2_000 {
            if is_won(&s) {
                return true;
            }
            let ms = legal_moves(&s);
            let m = if !ms.is_empty() {
                ms[(r.next_f64() * ms.len() as f64) as usize % ms.len()]
            } else if can_draw(&s) {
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

/// An Easy, Medium or daily deal: taking the obvious moves wins, in whatever
/// order they are taken. (A win proves the deal winnable.)
pub fn forgiving(st: &State) -> bool {
    let losses = if st.difficulty == Difficulty::Easy { 0 } else { 8 };
    casual_win(st) && crate::cards::forgiving(casual_players(st), losses)
}

fn move_score(m: &Move) -> f64 {
    let (base, a, b) = match *m {
        Move::King(a) => (3.0, Some(a), None),
        Move::Pair(a, b) => (2.0, Some(a), Some(b)),
        Move::Draw => (2.0, None, None),
    };
    let mut s: f64 = base;
    if let Some(Ref::Pyr(p)) = a {
        s += 2.0 - row_col(p).0 as f64 * 0.1;
    }
    if let Some(Ref::Pyr(p)) = b {
        s += 2.0 - row_col(p).0 as f64 * 0.1;
    }
    s
}

pub fn solve(state: &State, budget: u32) -> Option<Vec<Move>> {
    struct Ctx {
        st: State,
        seen: crate::solver::seen::Seen,
        /// bit per deck card (its place in the deal), to name a position in one number
        place: [u8; 52],
        nodes: u32,
        budget: u32,
        path: Vec<Move>,
    }
    fn dfs(cx: &mut Ctx, depth: u32) -> bool {
        if is_won(&cx.st) {
            return true;
        }
        cx.nodes += 1;
        if cx.nodes > cx.budget || depth > 600 {
            return false;
        }
        let mut mask = 0u32;
        for p in 0..28 {
            if cx.st.removed[p] {
                mask |= 1 << p;
            }
        }
        // the waste's cards in order: they always keep their deck order, so a set will do
        let waste = cx.st.waste.iter().fold(0u32, |w, &c| w | 1 << cx.place[c as usize]);
        let pass = if cx.st.max_passes > 0 { cx.st.pass.min(3) } else { 0 };
        let key = mask as u64 | (waste as u64) << 28 | (cx.st.stock.len() as u64) << 52 | (pass as u64) << 57 | 1 << 63;
        if !cx.seen.insert(key) {
            return false;
        }
        let mut moves = legal_moves(&cx.st);
        moves.sort_by(|x, y| move_score(y).partial_cmp(&move_score(x)).unwrap());
        if can_draw(&cx.st) {
            moves.push(Move::Draw);
        }
        for m in moves {
            let was = (cx.st.pass, cx.st.score, cx.st.moves);
            let res = apply(&mut cx.st, &m);
            cx.path.push(m);
            if dfs(cx, depth + 1) {
                return true;
            }
            cx.path.pop();
            let back = |st: &mut State, r: Ref| {
                let c = st.found.pop().unwrap();
                match r {
                    Ref::Pyr(p) => st.removed[p] = false,
                    Ref::Waste => st.waste.push(c),
                    Ref::Stock => st.stock.push(c),
                }
            };
            match m {
                Move::Draw if res.recycle => {
                    cx.st.waste = std::mem::take(&mut cx.st.stock);
                    cx.st.waste.reverse();
                }
                Move::Draw => {
                    let c = cx.st.waste.pop().unwrap();
                    cx.st.stock.push(c);
                }
                Move::King(a) => back(&mut cx.st, a),
                Move::Pair(a, b) => {
                    back(&mut cx.st, b);
                    back(&mut cx.st, a);
                }
            }
            (cx.st.pass, cx.st.score, cx.st.moves) = was;
            if cx.nodes > cx.budget {
                return false;
            }
        }
        false
    }
    let mut place = [0u8; 52];
    for (i, &c) in state.waste.iter().chain(state.stock.iter().rev()).enumerate() {
        place[c as usize] = i as u8;
    }
    let mut cx = Ctx { st: state.clone(), place, seen: Default::default(), nodes: 0, budget, path: vec![] };
    if dfs(&mut cx, 0) { Some(cx.path) } else { None }
}

#[cfg(test)]
mod pile_tests {
    use super::*;

    fn find(st: &State, rank_wanted: u8) -> Option<usize> {
        st.stock.iter().position(|&c| rank(c) == rank_wanted)
    }

    #[test]
    fn stock_top_is_playable_and_pairs_with_waste() {
        let mut st = deal(7, Difficulty::Easy);
        // put a 6 on the waste and a 7 on top of the stock
        let six = find(&st, 6).unwrap();
        let c6 = st.stock.remove(six);
        st.waste.push(c6);
        let seven = find(&st, 7).unwrap();
        let c7 = st.stock.remove(seven);
        st.stock.push(c7);
        assert!(is_available(&st, Ref::Stock));
        let mv = Move::Pair(Ref::Stock, Ref::Waste);
        assert!(is_legal(&st, &mv));
        assert!(legal_moves(&st).contains(&mv) || legal_moves(&st).contains(&Move::Pair(Ref::Waste, Ref::Stock)));
        let n = st.stock.len();
        apply(&mut st, &mv);
        assert_eq!(st.stock.len(), n - 1);
        assert!(st.waste.is_empty());
        assert_eq!(st.found.len(), 2);
    }

    #[test]
    fn king_on_stock_clears_alone() {
        let mut st = deal(11, Difficulty::Easy);
        let k = find(&st, 13).unwrap();
        let ck = st.stock.remove(k);
        st.stock.push(ck);
        assert!(is_legal(&st, &Move::King(Ref::Stock)));
        apply(&mut st, &Move::King(Ref::Stock));
        assert_eq!(st.found, vec![ck]);
    }
}
