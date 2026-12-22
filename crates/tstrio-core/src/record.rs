//! The moves of a game as a short text (two characters a move), so a saved game
//! keeps its whole history: Undo and the Solver can go back to any point of it,
//! even after the app was closed.

use crate::{klondike, pyramid, tripeaks, Game, GameKind, Move};

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn code(m: &Move) -> usize {
    match *m {
        Move::K(klondike::Move::Draw) | Move::P(pyramid::Move::Draw) | Move::T(tripeaks::Move::Draw) => 0,
        Move::K(klondike::Move::Move { from, to }) => {
            let f = match from {
                klondike::From::Waste => 0,
                klondike::From::Found { i } => 1 + i,
                klondike::From::Tab { i, idx } => 5 + i * 20 + idx,
            };
            let t = match to {
                klondike::To::Tab(t) => t,
                klondike::To::Found => 7,
            };
            1 + f * 8 + t
        }
        Move::P(pyramid::Move::King(a)) => 1 + spot(a),
        Move::P(pyramid::Move::Pair(a, b)) => 31 + spot(a) * 30 + spot(b),
        Move::T(tripeaks::Move::Play(p)) => 1 + p,
    }
}

fn spot(r: pyramid::Ref) -> usize {
    match r {
        pyramid::Ref::Pyr(i) => i,
        pyramid::Ref::Waste => 28,
        pyramid::Ref::Stock => 29,
    }
}

fn spot_of(n: usize) -> pyramid::Ref {
    match n {
        28 => pyramid::Ref::Waste,
        29 => pyramid::Ref::Stock,
        i => pyramid::Ref::Pyr(i),
    }
}

fn decode(kind: GameKind, n: usize) -> Move {
    match (kind, n) {
        (GameKind::Klondike, 0) => Move::K(klondike::Move::Draw),
        (GameKind::Pyramid, 0) => Move::P(pyramid::Move::Draw),
        (GameKind::Tripeaks, 0) => Move::T(tripeaks::Move::Draw),
        (GameKind::Klondike, n) => {
            let (f, t) = ((n - 1) / 8, (n - 1) % 8);
            let from = match f {
                0 => klondike::From::Waste,
                1..=4 => klondike::From::Found { i: f - 1 },
                f => klondike::From::Tab { i: ((f - 5) / 20).min(6), idx: (f - 5) % 20 },
            };
            Move::K(klondike::Move::Move { from, to: if t == 7 { klondike::To::Found } else { klondike::To::Tab(t) } })
        }
        (GameKind::Pyramid, n) if n <= 30 => Move::P(pyramid::Move::King(spot_of(n - 1))),
        (GameKind::Pyramid, n) => Move::P(pyramid::Move::Pair(spot_of(((n - 31) / 30).min(29)), spot_of((n - 31) % 30))),
        (GameKind::Tripeaks, n) => Move::T(tripeaks::Move::Play((n - 1).min(27))),
    }
}

/// The moves as text.
pub fn write(moves: &[Move]) -> String {
    let mut s = String::with_capacity(moves.len() * 2);
    for m in moves {
        let c = code(m).min(4095);
        s.push(ABC[c / 64] as char);
        s.push(ABC[c % 64] as char);
    }
    s
}

/// Plays a written game again from its first position: every position before `now`
/// and the moves between them. None if the text doesn't lead to `now`.
pub fn replay(first: &Game, text: &str, now: &Game) -> Option<(Vec<Game>, Vec<Move>)> {
    let digit = |b: u8| ABC.iter().position(|&x| x == b);
    let mut g = first.clone();
    let (mut before, mut moves) = (vec![], vec![]);
    let kind = first.kind();
    if text.len() % 2 != 0 {
        return None;
    }
    for pair in text.as_bytes().chunks_exact(2) {
        let m = decode(kind, digit(pair[0])? * 64 + digit(pair[1])?);
        if !g.is_legal(&m) {
            return None;
        }
        before.push(g.clone());
        g.apply(&m);
        moves.push(m);
    }
    same(&g, now).then_some((before, moves))
}

/// The same position with the same score and count (having used Undo aside).
pub fn same(a: &Game, b: &Game) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    a.set_used_undo();
    b.set_used_undo();
    format!("{a:?}") == format!("{b:?}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Difficulty;

    #[test]
    fn a_written_game_plays_back_the_same() {
        for kind in GameKind::ALL {
            for seed in 1..25u32 {
                let (first, _) = Game::new(kind, seed, Difficulty::Easy);
                let mut g = first.clone();
                let mut moves = vec![];
                // hints with a wander in between, foundation moves back down included
                while !g.is_won() && moves.len() < 260 {
                    let m = match &g {
                        Game::Klondike(s) if moves.len() % 5 == 4 => klondike::all_moves(s).last().map(|&m| Move::K(m)),
                        _ => None,
                    };
                    let Some(m) = m.or_else(|| g.hint()) else { break };
                    g.apply(&m);
                    moves.push(m);
                }
                let text = write(&moves);
                assert_eq!(text.len(), moves.len() * 2);
                let (before, back) = replay(&first, &text, &g).expect("plays back");
                assert_eq!(back, moves);
                assert_eq!(before.len(), moves.len());
                if !moves.is_empty() {
                    assert!(replay(&first, &text[2..], &g).is_none() || moves.len() < 2, "a cut text must not pass");
                }
            }
        }
    }
}
