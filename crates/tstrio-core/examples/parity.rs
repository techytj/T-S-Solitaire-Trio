//! Prints deals, solver results and daily challenges in a neutral text form.
//! `tests/parity.mjs` prints the same from the browser engine; the outputs must match.

use tstrio_core::cards::*;
use tstrio_core::progress::{daily_for, Date};
use tstrio_core::*;

fn mv(m: &Move) -> String {
    match m {
        Move::K(klondike::Move::Draw) => "D".into(),
        Move::K(klondike::Move::Move { from, to }) => {
            let f = match from {
                klondike::From::Waste => "W".to_string(),
                klondike::From::Tab { i, idx } => format!("T{i}.{idx}"),
                klondike::From::Found { i } => format!("F{i}"),
            };
            let t = match to {
                klondike::To::Tab(j) => format!("T{j}"),
                klondike::To::Found => "F".into(),
            };
            format!("{f}>{t}")
        }
        Move::P(pyramid::Move::Draw) => "D".into(),
        Move::P(pyramid::Move::King(a)) => format!("K{}", pref(a)),
        Move::P(pyramid::Move::Pair(a, b)) => format!("P{}+{}", pref(a), pref(b)),
        Move::T(tripeaks::Move::Draw) => "D".into(),
        Move::T(tripeaks::Move::Play(p)) => format!("{p}"),
    }
}
fn pref(r: &pyramid::Ref) -> String {
    match r {
        pyramid::Ref::Pyr(p) => format!("{p}"),
        pyramid::Ref::Waste => "w".into(),
        pyramid::Ref::Stock => "s".into(),
    }
}

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    for i in 0..n {
        let base = i.wrapping_mul(2_654_435_761).wrapping_add(17);
        let deck: Vec<String> = shuffled_deck(base).iter().map(|c| c.to_string()).collect();
        println!("deck {base} {}", deck.join(","));
        for kind in GameKind::ALL {
            for d in Difficulty::ALL {
                let (g, ok) = Game::new(kind, base, d);
                let sol = g.solve(30_000);
                let mut replay = g.clone();
                if let Some(s) = &sol {
                    for m in s {
                        replay.apply(m);
                    }
                }
                let first: Vec<String> = sol.iter().flatten().take(12).map(mv).collect();
                let hint = g.hint().map(|m| mv(&m)).unwrap_or("-".into());
                println!("{} {} {} seed={} ok={} sol={} won={} score={} first={} hint={}", kind.key(), d.key(), base, g.seed(), ok, sol.as_ref().map_or(-1, |s| s.len() as i64), replay.is_won(), replay.score(), first.join(" "), hint);
            }
        }
    }
    let start = Date { y: 2026, m: 11, d: 1 };
    for k in 0..60 {
        let key = start.add_days(k).key();
        for g in GameKind::ALL {
            let dl = daily_for(&key, g);
            println!("daily {key} {} seed={} goal={} level={}", g.key(), dl.seed, dl.goal_text, dl.difficulty.key());
        }
    }
}
