//! Deals many hands of every game, level and Klondike option set, checks each
//! one is proven winnable, and times it. Run with --release.
use tstrio_core::klondike::{Options, Scoring};
use tstrio_core::{Difficulty, Game, GameKind};
use std::time::Instant;

fn main() {
    let n = 60u32;
    let opts = [(1, Scoring::Standard), (3, Scoring::Standard), (1, Scoring::Vegas), (3, Scoring::Vegas), (3, Scoring::Cumulative)];
    let mut bad = 0;
    for kind in [GameKind::Klondike, GameKind::Pyramid, GameKind::Tripeaks] {
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let sets: &[(u8, Scoring)] = if kind == GameKind::Klondike { &opts } else { &opts[..1] };
            for &(draw, scoring) in sets {
                let o = Options { draw, scoring };
                let (mut ok, mut worst) = (0, 0u128);
                let t = Instant::now();
                for s in 0..n {
                    let t1 = Instant::now();
                    let (g, proven) = Game::new_with(kind, s.wrapping_mul(2_654_435_761), d, o);
                    worst = worst.max(t1.elapsed().as_millis());
                    // re-check the dealt hand independently
                    if proven && g.solve(60_000).is_some() {
                        ok += 1;
                    }
                }
                bad += n - ok;
                let tag = if kind == GameKind::Klondike { format!(" draw {draw} {scoring:?}") } else { String::new() };
                println!("{kind:?} {d:?}{tag}: proven {ok}/{n}, avg {} ms, worst {worst} ms", t.elapsed().as_millis() / n as u128);
            }
        }
    }
    println!("unproven deals: {bad}");
}
