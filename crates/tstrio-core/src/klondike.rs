//! Klondike: rules, scoring, hints and a depth-first solver that guarantees winnable deals.

use crate::cards::*;
use serde::{Deserialize, Serialize};

pub fn draw_count(d: Difficulty) -> u8 {
    if d == Difficulty::Easy { 1 } else { 3 }
}
/// Draw 3 has no Easy deals (as in the APK): it starts at Medium.
pub fn fit_level(d: Difficulty, draw: u8) -> Difficulty {
    if draw == 3 && d == Difficulty::Easy { Difficulty::Medium } else { d }
}
/// Free-play levels (cards per draw and scoring come from the Klondike options).
pub fn level_detail(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Winnable deals · obvious moves work",
        Difficulty::Medium => "Obvious moves work · no Aces showing at the start",
        Difficulty::Hard => "Winnable deals · tougher to crack",
        Difficulty::Expert => "Winnable · a long hunt for the way through",
        Difficulty::Master => "Winnable · only a few lines lead home",
        Difficulty::Grandmaster => "Winnable · the toughest deals there are",
        Difficulty::Random => "Any shuffle · may not be winnable · no XP",
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub seed: u32,
    pub difficulty: Difficulty,
    pub draw_count: u8,
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    pub foundations: [Vec<Card>; 4],
    pub tableau: [Vec<Card>; 7],
    pub up: Vec<bool>,
    pub score: i32,
    pub moves: u32,
    pub recycles: u32,
    pub used_undo: bool,
    /// Standard, Las Vegas or Cumulative Vegas scoring (Vegas also limits passes).
    #[serde(default)]
    pub scoring: Scoring,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scoring {
    #[default]
    Standard,
    /// Las Vegas: the deal costs 52, each card sent home pays 5.
    Vegas,
    /// Las Vegas with the money carried from game to game.
    Cumulative,
}

impl Scoring {
    pub const ALL: [Scoring; 3] = [Scoring::Standard, Scoring::Vegas, Scoring::Cumulative];
    pub fn is_vegas(self) -> bool {
        self != Scoring::Standard
    }
    pub fn label(self) -> &'static str {
        match self {
            Scoring::Standard => "Standard",
            Scoring::Vegas => "Las Vegas",
            Scoring::Cumulative => "Cumulative Vegas",
        }
    }
}

/// Las Vegas: the price of a deal, and what each card sent to a foundation pays.
pub const VEGAS_ANTE: i32 = 52;
pub const VEGAS_PER_CARD: i32 = 5;

/// The player's Klondike choices for a free-play deal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// 1 or 3 cards per draw
    pub draw: u8,
    pub scoring: Scoring,
}

/// Passes through the stock allowed (None = unlimited): Vegas allows 1 pass
/// when drawing 1 and 3 passes when drawing 3.
pub fn max_passes(st: &State) -> Option<u32> {
    st.scoring.is_vegas().then_some(if st.draw_count == 1 { 1 } else { 3 })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum From {
    Waste,
    Tab { i: usize, idx: usize },
    Found { i: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum To {
    Tab(usize),
    Found,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Draw,
    Move { from: From, to: To },
}

#[derive(Clone, Debug, Default)]
pub struct MoveResult {
    pub flipped: Vec<Card>,
    pub score_delta: i32,
    pub recycle: bool,
    /// the foundation a card was sent to
    pub home: Option<usize>,
}

pub fn deal(seed: u32, difficulty: Difficulty) -> State {
    let deck = shuffled_deck(seed);
    let mut tableau: [Vec<Card>; 7] = Default::default();
    let mut up = vec![false; 52];
    let mut p = 0;
    for c in 0..7 {
        tableau[c] = deck[p..p + c + 1].to_vec();
        p += c + 1;
        up[tableau[c][c] as usize] = true;
    }
    let mut stock = deck[p..].to_vec();
    stock.reverse();
    State {
        seed,
        difficulty,
        draw_count: draw_count(difficulty),
        stock,
        waste: vec![],
        foundations: Default::default(),
        tableau,
        up,
        score: 0,
        moves: 0,
        recycles: 0,
        used_undo: false,
        scoring: Scoring::Standard,
    }
}

/// A deal with the player's draw count and scoring.
pub fn deal_with(seed: u32, difficulty: Difficulty, o: Options) -> State {
    let mut st = deal(seed, difficulty);
    st.draw_count = if o.draw == 3 { 3 } else { 1 };
    st.scoring = o.scoring;
    if o.scoring.is_vegas() {
        st.score = -VEGAS_ANTE;
    }
    st
}

/// Solver positions a Hard deal must survive: one the solver cracks this fast is too easy.
pub const HARD_MIN_NODES: u32 = 1_500;

/// Hard deals need a long winning line (roughly the longest third, measured
/// on this solver), per cards-per-draw.
fn hard_band(draw: u8) -> std::ops::RangeFrom<usize> {
    if draw == 1 { 128.. } else { 117.. }
}

/// A free-play deal with the player's options. Every level is proven winnable
/// first, under the player's own rules (cards per draw, and the Vegas pass limit).
/// Easy and Medium are `forgiving`, and Medium has no Ace showing; Hard is a
/// deal the solver can't crack quickly.
pub fn new_game_with(seed: u32, difficulty: Difficulty, o: Options) -> (State, bool) {
    let difficulty = fit_level(difficulty, o.draw);
    if difficulty == Difficulty::Random {
        // unchecked on purpose: the player chose an unknown deal
        return (deal_with(seed, difficulty, o), true);
    }
    if let Some((min, budget)) = difficulty.tough() {
        let check = |st: &State| solve(st, min).is_none() && solve(st, budget).is_some();
        let (st, _, ok) = find_deal(seed, 30, |s| deal_with(s, difficulty, o), Some(&check));
        return (st, ok);
    }
    // Medium: no Ace is face up on the opening tableau
    let ace_showing = |st: &State| st.tableau.iter().any(|p| p.last().is_some_and(|&c| rank(c) == 1));
    if matches!(difficulty, Difficulty::Easy | Difficulty::Medium) {
        let check = |st: &State| !(difficulty == Difficulty::Medium && ace_showing(st)) && forgiving(st);
        let (st, _, ok) = find_deal(seed, FORGIVING_TRIES, |s| deal_with(s, difficulty, o), Some(&check));
        return (st, ok);
    }
    let check = |st: &State| {
        if solve(st, HARD_MIN_NODES).is_some() {
            return false;
        }
        // the bands were measured with unlimited passes; Vegas lines are shorter, so any winning line counts
        let band = if o.scoring.is_vegas() { 0.. } else { hard_band(o.draw) };
        solve(st, 30_000).is_some_and(|line| band.contains(&line.len()))
    };
    let (st, _, ok) = find_deal(seed, 30, |s| deal_with(s, difficulty, o), Some(&check));
    (st, ok)
}

/// A Standard-scoring deal for this seed (the level's own draw count), proven
/// winnable like every level.
pub fn new_game(seed: u32, difficulty: Difficulty) -> (State, bool) {
    new_game_with(seed, difficulty, Options { draw: draw_count(difficulty), scoring: Scoring::Standard })
}

fn top(v: &[Card]) -> Option<Card> {
    v.last().copied()
}

pub fn can_stack(card: Card, onto: Option<Card>) -> bool {
    match onto {
        None => rank(card) == 13,
        Some(o) => rank(o) == rank(card) + 1 && is_red(o) != is_red(card),
    }
}

pub fn can_found(st: &State, card: Card) -> bool {
    st.foundations[suit(card)].len() + 1 == rank(card) as usize
}

/// Cards picked up when grabbing tableau pile `i` at `idx`, if that is a valid run.
pub fn run_from(st: &State, i: usize, idx: usize) -> Option<&[Card]> {
    let pile = &st.tableau[i];
    if idx >= pile.len() || !st.up[pile[idx] as usize] {
        return None;
    }
    for k in idx..pile.len() - 1 {
        if !can_stack(pile[k + 1], Some(pile[k])) {
            return None;
        }
    }
    Some(&pile[idx..])
}

pub fn pickup(st: &State, from: From) -> Option<Vec<Card>> {
    match from {
        From::Waste => top(&st.waste).map(|c| vec![c]),
        From::Found { i } => top(&st.foundations[i]).map(|c| vec![c]),
        From::Tab { i, idx } => run_from(st, i, idx).map(|r| r.to_vec()),
    }
}

pub fn is_legal(st: &State, mv: &Move) -> bool {
    match *mv {
        Move::Draw => !st.stock.is_empty() || (!st.waste.is_empty() && max_passes(st).map_or(true, |m| st.recycles + 1 < m)),
        Move::Move { from, to } => {
            let Some(cards) = pickup(st, from) else { return false };
            match to {
                To::Found => cards.len() == 1 && !matches!(from, From::Found { .. }) && can_found(st, cards[0]),
                To::Tab(t) => {
                    if let From::Tab { i, .. } = from {
                        if i == t {
                            return false;
                        }
                    }
                    can_stack(cards[0], top(&st.tableau[t]))
                }
            }
        }
    }
}

/// Plays a move (assumed legal) and returns what happened.
pub fn apply(st: &mut State, mv: &Move) -> MoveResult {
    let mut res = MoveResult::default();
    match *mv {
        Move::Draw => {
            if st.stock.is_empty() {
                let mut s = std::mem::take(&mut st.waste);
                s.reverse();
                for &c in &s {
                    st.up[c as usize] = false;
                }
                st.stock = s;
                st.recycles += 1;
                res.recycle = true;
                if !st.scoring.is_vegas() {
                    res.score_delta = if st.draw_count == 1 { -100 } else { -20 };
                }
            } else {
                let n = (st.draw_count as usize).min(st.stock.len());
                for _ in 0..n {
                    let c = st.stock.pop().unwrap();
                    st.up[c as usize] = true;
                    st.waste.push(c);
                }
            }
        }
        Move::Move { from, to } => {
            let cards = pickup(st, from).unwrap_or_default();
            match from {
                From::Waste => {
                    st.waste.pop();
                }
                From::Found { i } => {
                    st.foundations[i].pop();
                }
                From::Tab { i, idx } => st.tableau[i].truncate(idx),
            }
            match to {
                To::Found => {
                    if let Some(&c) = cards.first() {
                        res.home = Some(suit(c));
                        st.foundations[suit(c)].push(c);
                    }
                }
                To::Tab(t) => st.tableau[t].extend_from_slice(&cards),
            }
            let vegas = st.scoring.is_vegas();
            match from {
                _ if vegas && to == To::Found => res.score_delta += VEGAS_PER_CARD,
                From::Found { .. } if vegas => res.score_delta -= VEGAS_PER_CARD,
                _ if vegas => {}
                From::Waste => res.score_delta += if to == To::Found { 10 } else { 5 },
                From::Tab { .. } if to == To::Found => res.score_delta += 10,
                From::Found { .. } => res.score_delta -= 15,
                _ => {}
            }
            if let From::Tab { i, .. } = from {
                if let Some(c) = top(&st.tableau[i]) {
                    if !st.up[c as usize] {
                        st.up[c as usize] = true;
                        res.flipped.push(c);
                        if !st.scoring.is_vegas() {
                            res.score_delta += 5;
                        }
                    }
                }
            }
        }
    }
    // Standard scores never go below 0; Vegas money can
    st.score = if st.scoring.is_vegas() { st.score + res.score_delta } else { (st.score + res.score_delta).max(0) };
    st.moves += 1;
    res
}

pub fn is_won(st: &State) -> bool {
    st.foundations.iter().all(|f| f.len() == 13)
}

pub fn can_auto_complete(st: &State) -> bool {
    !is_won(st) && st.tableau.iter().all(|p| p.iter().all(|&c| st.up[c as usize]))
}

/// Next move for auto-complete: cards to foundations, drawing when needed.
pub fn auto_step(st: &State) -> Option<Move> {
    for i in 0..7 {
        let p = &st.tableau[i];
        if let Some(c) = top(p) {
            if can_found(st, c) {
                return Some(Move::Move { from: From::Tab { i, idx: p.len() - 1 }, to: To::Found });
            }
        }
    }
    if let Some(c) = top(&st.waste) {
        if can_found(st, c) {
            return Some(Move::Move { from: From::Waste, to: To::Found });
        }
    }
    if is_legal(st, &Move::Draw) {
        return Some(Move::Draw);
    }
    None
}

/// Auto-complete may be offered: every card is face up, the deck's included (it has
/// been turned over to the last card), and it would win from here. (Face up alone isn't enough: with
/// three cards a draw or a limit on passes, a needed card can stay out of reach.)
pub fn auto_wins(st: &State) -> bool {
    if !st.stock.is_empty() || !can_auto_complete(st) {
        return false;
    }
    let mut s = st.clone();
    for _ in 0..600 {
        let Some(m) = auto_step(&s) else { break };
        apply(&mut s, &m);
        if is_won(&s) {
            return true;
        }
    }
    false
}

/// Best destination for a click / double-click on a card.
pub fn best_move_for(st: &State, from: From) -> Option<Move> {
    let cards = pickup(st, from)?;
    if cards.len() == 1 && !matches!(from, From::Found { .. }) {
        let m = Move::Move { from, to: To::Found };
        if is_legal(st, &m) {
            return Some(m);
        }
    }
    let mut order: Vec<usize> = (0..7).collect();
    order.sort_by_key(|&a| if st.tableau[a].is_empty() { 1 } else { 0 });
    for i in order {
        if let From::Tab { i: fi, idx } = from {
            if fi == i || (idx == 0 && st.tableau[i].is_empty()) {
                continue;
            }
        }
        let m = Move::Move { from, to: To::Tab(i) };
        if is_legal(st, &m) {
            return Some(m);
        }
    }
    None
}

fn candidate_moves(st: &State, for_solver: bool) -> Vec<Move> {
    let mut out: Vec<(Move, i32)> = Vec::new();
    if let Some(c) = top(&st.waste) {
        if can_found(st, c) {
            out.push((Move::Move { from: From::Waste, to: To::Found }, 9));
        }
    }
    for i in 0..7 {
        let p = &st.tableau[i];
        if let Some(c) = top(p) {
            if can_found(st, c) {
                let w = if p.len() > 1 && !st.up[p[p.len() - 2] as usize] { 10 } else { 8 };
                out.push((Move::Move { from: From::Tab { i, idx: p.len() - 1 }, to: To::Found }, w));
            }
        }
    }
    for i in 0..7 {
        let p = &st.tableau[i];
        if p.is_empty() {
            continue;
        }
        let Some(idx) = p.iter().position(|&c| st.up[c as usize]) else { continue };
        if run_from(st, i, idx).is_none() {
            continue;
        }
        for j in 0..7 {
            if j == i {
                continue;
            }
            let q = &st.tableau[j];
            if !can_stack(p[idx], top(q)) {
                continue;
            }
            if idx == 0 && q.is_empty() {
                continue;
            }
            out.push((Move::Move { from: From::Tab { i, idx }, to: To::Tab(j) }, if idx > 0 { 7 } else { 4 }));
        }
    }
    if let Some(c) = top(&st.waste) {
        for j in 0..7 {
            if can_stack(c, top(&st.tableau[j])) {
                out.push((Move::Move { from: From::Waste, to: To::Tab(j) }, 5));
            }
        }
    }
    if !for_solver {
        for i in 0..7 {
            let p = &st.tableau[i];
            for idx in 1..p.len() {
                if !st.up[p[idx - 1] as usize] || run_from(st, i, idx).is_none() {
                    continue;
                }
                if !can_found(st, p[idx - 1]) {
                    continue;
                }
                for j in 0..7 {
                    if j != i && can_stack(p[idx], top(&st.tableau[j])) {
                        out.push((Move::Move { from: From::Tab { i, idx }, to: To::Tab(j) }, 6));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1)); // stable, like Array.prototype.sort
    out.into_iter().map(|(m, _)| m).collect()
}

pub fn hint(st: &State) -> Option<Move> {
    if let Some(m) = candidate_moves(st, false).into_iter().next() {
        return Some(m);
    }
    if is_legal(st, &Move::Draw) {
        return Some(Move::Draw);
    }
    None
}

/// A casual player wins this deal just by taking the Hint's move each time,
/// with no planning ahead. Part of `forgiving`. (A win here also proves the deal winnable.)
pub fn casual_line(st: &State) -> Option<Vec<Move>> {
    let mut s = st.clone();
    let mut line = vec![];
    let mut idle = 0;
    for _ in 0..1_500 {
        if is_won(&s) {
            return Some(line);
        }
        let m = hint(&s)?;
        if matches!(m, Move::Draw) {
            // a whole trip through the deck with nothing else to do: stuck
            idle += 1;
            if idle > s.stock.len() + s.waste.len() + 2 {
                return None;
            }
        } else {
            idle = 0;
        }
        apply(&mut s, &m);
        line.push(m);
    }
    is_won(&s).then_some(line)
}

pub fn casual_win(st: &State) -> bool {
    casual_line(st).is_some()
}

/// Casual players trying this deal, one after another, and whether each wins.
/// They take any obvious move at random (a card home, a card turned over, a
/// waste card placed) and draw only when there is none. Nobody plans ahead or
/// takes a move back.
fn casual_players(st: &State) -> impl Iterator<Item = bool> + '_ {
    let mut r = crate::cards::Mulberry32::new(st.seed ^ 0x9e37_79b9);
    std::iter::repeat_with(move || {
        let mut s = st.clone();
        let mut idle = 0;
        for _ in 0..600 {
            if is_won(&s) {
                return true;
            }
            let ms = candidate_moves(&s, false);
            let m = if !ms.is_empty() {
                idle = 0;
                ms[(r.next_f64() * ms.len() as f64) as usize % ms.len()]
            } else if is_legal(&s, &Move::Draw) && idle <= s.stock.len() + s.waste.len() + 2 {
                idle += 1;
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
/// order they are taken, so nobody has to pass one up to get home. (A win
/// proves the deal winnable.)
pub fn forgiving(st: &State) -> bool {
    let losses = if st.difficulty == Difficulty::Easy && !st.scoring.is_vegas() { 0 } else { 8 };
    casual_win(st) && crate::cards::forgiving(casual_players(st), losses)
}

fn key_of(st: &State, k: &mut Vec<u8>) {
    // Same information (and equality) as the browser's string key.
    k.clear();
    for p in &st.tableau {
        let hidden = p.iter().take_while(|&&c| !st.up[c as usize]).count();
        k.push(hidden as u8);
        k.extend_from_slice(&p[hidden..]);
        k.push(255);
    }
    for f in &st.foundations {
        k.push(f.len() as u8);
    }
    k.push(254);
    k.extend_from_slice(&st.stock);
    k.push(253);
    k.extend_from_slice(&st.waste);
    if max_passes(st).is_some() {
        // Vegas: the same layout with fewer trips through the deck used is a different (better) spot
        k.push(252);
        k.push(st.recycles.min(250) as u8);
    }
}

/// `key_of` as one number (FNV-1a, then mixed).
fn hash_of(st: &State, k: &mut Vec<u8>) -> u64 {
    key_of(st, k);
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for part in k.chunks(8) {
        let mut w = [0u8; 8];
        w[..part.len()].copy_from_slice(part);
        h = crate::solver::seen::mix(h ^ u64::from_le_bytes(w)).wrapping_add(part.len() as u64);
    }
    h
}

/// Takes back a move just made by `apply` (`drawn` = cards it turned over). The
/// score and counters are the caller's to restore.
fn unapply(st: &mut State, mv: &Move, res: &MoveResult, drawn: usize) {
    match *mv {
        Move::Draw if res.recycle => {
            let mut s = std::mem::take(&mut st.stock);
            s.reverse();
            for &c in &s {
                st.up[c as usize] = true;
            }
            st.waste = s;
        }
        Move::Draw => {
            for _ in 0..drawn {
                let c = st.waste.pop().unwrap();
                st.up[c as usize] = false;
                st.stock.push(c);
            }
        }
        Move::Move { from, to } => {
            for &c in &res.flipped {
                st.up[c as usize] = false;
            }
            let n = drawn;
            let at = |st: &mut State| match to {
                To::Found => {
                    // the card went to its suit's pile: the only one it can have come off
                    let f = res.home.unwrap();
                    vec![st.foundations[f].pop().unwrap()]
                }
                To::Tab(t) => {
                    let k = st.tableau[t].len() - n;
                    st.tableau[t].split_off(k)
                }
            };
            let cards = at(st);
            match from {
                From::Waste => st.waste.extend(cards),
                From::Found { i } => st.foundations[i].extend(cards),
                From::Tab { i, .. } => st.tableau[i].extend(cards),
            }
        }
    }
}

/// Returns a winning move list within `budget` search nodes, or None.
pub fn solve(state: &State, budget: u32) -> Option<Vec<Move>> {
    struct Ctx {
        st: State,
        seen: crate::solver::seen::Seen,
        nodes: u32,
        budget: u32,
        path: Vec<Move>,
        key: Vec<u8>,
    }
    fn safe_auto(st: &State) -> Option<Move> {
        let fl: Vec<usize> = st.foundations.iter().map(|f| f.len()).collect();
        let min_red = fl[1].min(fl[2]);
        let min_black = fl[0].min(fl[3]);
        let safe = |c: Card| rank(c) <= 2 || rank(c) as usize <= (if is_red(c) { min_black } else { min_red }) + 1;
        if let Some(c) = top(&st.waste) {
            if can_found(st, c) && safe(c) {
                return Some(Move::Move { from: From::Waste, to: To::Found });
            }
        }
        for i in 0..7 {
            let p = &st.tableau[i];
            if let Some(c) = top(p) {
                if can_found(st, c) && safe(c) {
                    return Some(Move::Move { from: From::Tab { i, idx: p.len() - 1 }, to: To::Found });
                }
            }
        }
        None
    }
    fn dfs(cx: &mut Ctx, depth: u32) -> bool {
        if is_won(&cx.st) {
            return true;
        }
        cx.nodes += 1;
        if cx.nodes > cx.budget || depth > 400 {
            return false;
        }
        let mut key = std::mem::take(&mut cx.key);
        let fresh = cx.seen.insert(hash_of(&cx.st, &mut key));
        cx.key = key;
        if !fresh {
            return false;
        }
        let auto = safe_auto(&cx.st);
        let mut moves = match auto {
            Some(m) => vec![m],
            None => candidate_moves(&cx.st, true),
        };
        if auto.is_none() && is_legal(&cx.st, &Move::Draw) {
            moves.push(Move::Draw);
        }
        for m in moves {
            let was = (cx.st.score, cx.st.moves, cx.st.recycles);
            // how many cards this move carries or turns over, to put them back
            let n = match m {
                Move::Draw => (cx.st.draw_count as usize).min(cx.st.stock.len()),
                Move::Move { from: From::Tab { i, idx }, .. } => cx.st.tableau[i].len() - idx,
                _ => 1,
            };
            let res = apply(&mut cx.st, &m);
            cx.path.push(m);
            if dfs(cx, depth + 1) {
                return true;
            }
            cx.path.pop();
            unapply(&mut cx.st, &m, &res, n);
            (cx.st.score, cx.st.moves, cx.st.recycles) = was;
            if cx.nodes > cx.budget {
                return false;
            }
        }
        false
    }
    let mut st = state.clone();
    st.score = 0;
    let mut cx = Ctx { st, seen: Default::default(), nodes: 0, budget, path: vec![], key: vec![] };
    if dfs(&mut cx, 0) { Some(cx.path) } else { None }
}

/// Every move that could matter from this position (pointless shuffles left out):
/// draws, waste and tableau cards to the foundations or tableau, and foundation
/// cards back down.
pub(crate) fn all_moves(st: &State) -> Vec<Move> {
    let mut out = vec![];
    let mut push = |m: Move| {
        if is_legal(st, &m) {
            out.push(m);
        }
    };
    if !st.waste.is_empty() {
        push(Move::Move { from: From::Waste, to: To::Found });
        for t in 0..7 {
            push(Move::Move { from: From::Waste, to: To::Tab(t) });
        }
    }
    for i in 0..7 {
        let pile = &st.tableau[i];
        for idx in 0..pile.len() {
            if !st.up[pile[idx] as usize] {
                continue;
            }
            if idx + 1 == pile.len() {
                push(Move::Move { from: From::Tab { i, idx }, to: To::Found });
            }
            for t in 0..7 {
                // a whole pile into an empty column changes nothing
                if t == i || (idx == 0 && st.tableau[t].is_empty()) {
                    continue;
                }
                push(Move::Move { from: From::Tab { i, idx }, to: To::Tab(t) });
            }
        }
    }
    for f in 0..4 {
        if !st.foundations[f].is_empty() {
            for t in 0..7 {
                push(Move::Move { from: From::Found { i: f }, to: To::Tab(t) });
            }
        }
    }
    push(Move::Draw);
    out
}

/// No more moves: no sequence of plays (including cycling the whole stock) can
/// ever turn a card face up or add a card to the foundations. Searches at most
/// `budget` positions; if it runs out first the game is not reported stuck.
pub fn is_stuck_within(state: &State, budget: u32) -> bool {
    if is_won(state) {
        return false;
    }
    let hidden = |s: &State| s.tableau.iter().flatten().filter(|&&c| !s.up[c as usize]).count();
    let found = |s: &State| s.foundations.iter().map(|f| f.len()).sum::<usize>();
    let (h0, f0) = (hidden(state), found(state));
    let mut seen = crate::solver::seen::Seen::new();
    let mut key = vec![];
    let mut stack = vec![state.clone()];
    seen.insert(hash_of(state, &mut key));
    let mut nodes = 0u32;
    while let Some(st) = stack.pop() {
        nodes += 1;
        if nodes > budget {
            return false;
        }
        for m in all_moves(&st) {
            let mut next = st.clone();
            apply(&mut next, &m);
            if hidden(&next) < h0 || found(&next) > f0 {
                return false;
            }
            if seen.insert(hash_of(&next, &mut key)) {
                stack.push(next);
            }
        }
    }
    true
}

pub fn is_stuck(st: &State) -> bool {
    is_stuck_within(st, 3_000)
}

#[cfg(test)]
mod vegas_tests {
    use super::*;
    #[test]
    fn vegas_solutions_respect_the_pass_limit() {
        // every move of a found line (and every hint) must be legal, or the Solver shows nothing
        for draw in [1u8, 3] {
            let o = Options { draw, scoring: Scoring::Vegas };
            let mut found = 0;
            for seed in 1..40u32 {
                let st = deal_with(seed, Difficulty::Easy, o);
                for line in [solve(&st, 40_000), casual_line(&st)].into_iter().flatten() {
                    let mut s = st.clone();
                    for m in &line {
                        assert!(is_legal(&s, m), "draw {draw} seed {seed}: illegal {m:?}");
                        apply(&mut s, m);
                    }
                    assert!(is_won(&s));
                    found += 1;
                }
            }
            assert!(found > 0, "draw {draw}: no Vegas deal solved");
        }
    }
    #[test]
    fn vegas_rules() {
        let o = Options { draw: 1, scoring: Scoring::Vegas };
        let mut st = deal_with(3, Difficulty::Hard, o);
        assert_eq!(st.score, -VEGAS_ANTE);
        assert_eq!(st.draw_count, 1);
        // draw the whole stock: one pass only, so no recycle afterwards
        while !st.stock.is_empty() {
            apply(&mut st, &Move::Draw);
        }
        assert!(!is_legal(&st, &Move::Draw), "Vegas draw 1 allows a single pass");
        let mut s3 = deal_with(3, Difficulty::Hard, Options { draw: 3, scoring: Scoring::Cumulative });
        for _ in 0..2 {
            while !s3.stock.is_empty() {
                apply(&mut s3, &Move::Draw);
            }
            assert!(is_legal(&s3, &Move::Draw));
            apply(&mut s3, &Move::Draw);
        }
        while !s3.stock.is_empty() {
            apply(&mut s3, &Move::Draw);
        }
        assert!(!is_legal(&s3, &Move::Draw), "Vegas draw 3 allows three passes");
        assert_eq!(s3.score, -VEGAS_ANTE, "drawing and recycling cost nothing in Vegas");
    }
}

#[cfg(test)]
mod stuck_tests {
    use super::*;

    fn empty(draw: u8) -> State {
        let mut st = deal(1, if draw == 1 { Difficulty::Easy } else { Difficulty::Medium });
        st.stock.clear();
        st.waste.clear();
        for p in st.tableau.iter_mut() {
            p.clear();
        }
        for f in st.foundations.iter_mut() {
            f.clear();
        }
        st.up = vec![false; 52];
        st
    }
    fn c(rank: u8, suit: usize) -> Card {
        (suit * 13) as u8 + rank - 1
    }

    #[test]
    fn fresh_deals_are_not_stuck() {
        let (st, _) = new_game(7, Difficulty::Easy);
        assert!(!is_stuck(&st), "a winnable deal is never stuck");
    }

    #[test]
    fn dead_position_is_stuck() {
        // Two piles, each a face-down card under a face-up card that can go nowhere,
        // and a stock of cards that fit nowhere either.
        let mut st = empty(1);
        let (a, b) = (c(5, 0), c(9, 1)); // 5♠ and 9♥ face up
        st.tableau[0] = vec![c(2, 3), a];
        st.tableau[1] = vec![c(3, 2), b];
        st.tableau[2] = vec![c(4, 0), c(12, 0)]; // Q♠
        st.tableau[3] = vec![c(4, 3), c(12, 3)]; // Q♣
        st.tableau[4] = vec![c(6, 0), c(7, 0)]; // 7♠
        st.tableau[5] = vec![c(6, 3), c(7, 3)]; // 7♣
        st.tableau[6] = vec![c(8, 0), c(13, 0)]; // K♠
        for p in &st.tableau {
            st.up[*p.last().unwrap() as usize] = true;
        }
        st.stock = vec![c(10, 0), c(10, 3), c(11, 1)];
        // J♥ onto Q♠, 10♠ onto J♥, then 9♥ onto 10♠ turns the 3♦ face up
        assert!(!is_stuck(&st), "a chain of plays reveals a card");
        st.stock = vec![c(10, 0), c(10, 3)];
        assert!(is_stuck(&st), "nothing can move");
    }
}
