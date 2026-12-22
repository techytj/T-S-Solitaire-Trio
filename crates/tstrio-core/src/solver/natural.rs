//! Makes a winning Klondike line play the way a person would. The search takes the
//! first win it finds, which may draw past a card that could simply be played. Here
//! a draw gives way to playing the waste card or turning up a hidden card, but only
//! when the game is proven to be still won afterwards.
//!
//! Every swap uses up a deck card or a hidden card, so it can't go round in circles.

use super::{quick, Aim, Found};
use crate::klondike::{self, From, To};
use crate::{Game, Move};

/// Useful moves that a draw would pass over, best first.
pub fn passed_over(g: &Game) -> Vec<Move> {
    let Game::Klondike(st) = g else { return vec![] };
    let mut v = vec![];
    let tabs = |from: From, v: &mut Vec<Move>| {
        for to in std::iter::once(To::Found).chain((0..7).map(To::Tab)) {
            let m = klondike::Move::Move { from, to };
            if klondike::is_legal(st, &m) {
                v.push(Move::K(m));
            }
        }
    };
    // turning up a hidden card
    for (i, col) in st.tableau.iter().enumerate() {
        if let Some(idx) = col.iter().position(|&c| st.up[c as usize]).filter(|&n| n > 0) {
            tabs(From::Tab { i, idx }, &mut v);
        }
    }
    if !st.waste.is_empty() {
        tabs(From::Waste, &mut v);
    }
    v
}

/// Follows what still can be followed of `line`: the moves up to the win, if it wins.
fn replay(at: &Game, line: &[Move]) -> Option<Vec<Move>> {
    let (mut g, mut out) = (at.clone(), vec![]);
    for &m in line {
        if g.is_won() {
            break;
        }
        if g.is_legal(&m) {
            g.apply(&m);
            out.push(m);
        }
    }
    g.is_won().then_some(out)
}

/// `line` wins from `at`. When it starts with a draw that passes over a useful move,
/// a line that starts with that move instead, if one is found within `nodes` positions.
pub fn natural(first: &Game, at: &Game, line: &[Move], nodes: u32) -> Option<Vec<Move>> {
    if !matches!(line.first(), Some(Move::K(klondike::Move::Draw))) {
        return None;
    }
    let next: Vec<(Move, Game)> = passed_over(at)
        .into_iter()
        .map(|m| {
            let mut g = at.clone();
            g.apply(&m);
            (m, g)
        })
        .collect();
    let with = |m: Move, rest: Vec<Move>| Some(std::iter::once(m).chain(rest).collect());
    // the same line, with that move made early
    for (m, g) in &next {
        if let Some(rest) = replay(g, line) {
            return with(*m, rest);
        }
    }
    for (m, g) in &next {
        if let Found::Win(rest) = quick(first, g, Aim::WIN, nodes) {
            return with(*m, rest);
        }
    }
    None
}
