//! How often does the Solver draw past a card that could be played?
//! `natural_check [deals per mode] [nodes]`
use tstrio_core::cards::Difficulty;
use tstrio_core::klondike as k;
use tstrio_core::solver::{natural, plan::Effort, Aim, Plan, Planner};
use tstrio_core::{Game, GameKind, Move};

fn main() {
    let arg = |i: usize, d: u32| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (n, nodes) = (arg(1, 40), arg(2, 20_000));
    for (d, draw) in [(Difficulty::Easy, 1), (Difficulty::Medium, 1), (Difficulty::Hard, 1), (Difficulty::Medium, 3)] {
        for tidy in [false, true] {
            let rows: Vec<_> = std::thread::scope(|s| {
                let hs: Vec<_> = (0..8u32).map(|t| s.spawn(move || {
                    let mut r = [0f64; 7];
                    for i in (t..n).step_by(8) {
                        let opts = k::Options { draw, scoring: k::Scoring::Standard };
                        let (first, _) = Game::new_with(GameKind::Klondike, 5_000 + i * 131, d, opts);
                        let Plan::Go { mut line, .. } = Planner::new(vec![first.clone()], Aim::WIN, Effort::LIGHT, None).finish() else { r[6] += 1.0; continue };
                        let mut g = first.clone();
                        while !g.is_won() {
                            if tidy {
                                let t0 = std::time::Instant::now();
                                if let Some(l) = natural::natural(&first, &g, &line, nodes) { line = l; }
                                r[4] = r[4].max(t0.elapsed().as_secs_f64() * 1e3);
                            }
                            let m = line.remove(0);
                            if m == Move::K(k::Move::Draw) {
                                r[1] += 1.0;
                                if !natural::passed_over(&g).is_empty() { r[2] += 1.0; }
                            }
                            r[3] += 1.0;
                            g.apply(&m);
                            assert!(r[3] < 1e6);
                        }
                        r[0] += 1.0;
                    }
                    r
                })).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let sum = |i: usize| rows.iter().map(|r| r[i]).sum::<f64>();
            let won = sum(0);
            println!("{d:?} draw {draw} {:8} won {won} unsolved {} | moves {:.0} draws {:.0} past a playable card {:.1} a game | slowest {:.0} ms",
                if tidy { "natural" } else { "before" }, sum(6), sum(3) / won, sum(1) / won, sum(2) / won, rows.iter().map(|r| r[4]).fold(0.0, f64::max));
        }
    }
}
