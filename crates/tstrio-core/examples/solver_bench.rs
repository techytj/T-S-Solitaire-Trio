//! The Solver on random deals of every rule set: won, proven lost, unknown, time.
use tstrio_core::solver::{self, Aim, Found};
use tstrio_core::{cards::*, klondike as k, pyramid as p, tripeaks as t};
fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(200);
    let cap: u32 = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(2_000_000);
    let only = std::env::args().nth(3).unwrap_or_default();
    let modes: [(&str, u8, u8); 9] = [("klondike draw 1", 0, 1), ("klondike draw 3", 0, 3), ("vegas draw 1", 1, 1), ("vegas draw 3", 1, 3), ("pyramid unlimited", 2, 0), ("pyramid 3 passes", 2, 3), ("pyramid 2 passes", 2, 2), ("tripeaks wrap", 3, 1), ("tripeaks no wrap", 3, 0)];
    std::thread::scope(|sc| {
        for (name, g, x) in modes.into_iter().filter(|m| m.0.contains(&only)) {
            sc.spawn(move || {
                let (mut won, mut lost, mut unk, mut slow, mut moves, mut most) = (0, 0, 0, 0.0f64, 0usize, 0u64);
                let t0 = std::time::Instant::now();
                for i in 0..n {
                    let seed = 9_000 + i * 131;
                    let t1 = std::time::Instant::now();
                    let mut nodes = cap;
                    let r: Result<usize, bool> = match g {
                        0 | 1 => {
                            let st = k::deal_with(seed, Difficulty::Random, k::Options { draw: x, scoring: if g == 0 { k::Scoring::Standard } else { k::Scoring::Vegas } });
                            match solver::klondike::Engine::new(&st, Aim::WIN, cap).run(&mut nodes) {
                                Found::Win(l) => {
                                    let mut s = st.clone();
                                    for m in &l { assert!(k::is_legal(&s, m), "{name} {seed}: {m:?}"); k::apply(&mut s, m); }
                                    assert!(k::is_won(&s));
                                    Ok(l.len())
                                }
                                Found::Never => Err(true),
                                _ => Err(false),
                            }
                        }
                        2 => {
                            let mut st = p::deal(seed, Difficulty::Random);
                            st.max_passes = x as u32;
                            match solver::pyramid::Engine::new(&st, &st, Aim::WIN).run(&mut nodes) {
                                Found::Win(l) => {
                                    let mut s = st.clone();
                                    for m in &l { assert!(p::is_legal(&s, m), "{name} {seed}: {m:?}"); p::apply(&mut s, m); }
                                    assert!(p::is_won(&s));
                                    Ok(l.len())
                                }
                                Found::Never => Err(true),
                                _ => Err(false),
                            }
                        }
                        _ => {
                            let mut st = t::deal(seed, Difficulty::Random);
                            st.wrap = x == 1;
                            match solver::tripeaks::Engine::new(&st, Aim::WIN).run(&mut nodes) {
                                Found::Win(l) => {
                                    let mut s = st.clone();
                                    for m in &l { assert!(t::is_legal(&s, m), "{name} {seed}: {m:?}"); t::apply(&mut s, m); }
                                    assert!(t::is_won(&s));
                                    Ok(l.len())
                                }
                                Found::Never => Err(true),
                                _ => Err(false),
                            }
                        }
                    };
                    slow = slow.max(t1.elapsed().as_secs_f64());
                    most = most.max((cap - nodes) as u64);
                    match r {
                        Ok(l) => { won += 1; moves += l; }
                        Err(true) => lost += 1,
                        Err(false) => unk += 1,
                    }
                }
                println!("{name:18} won {:5.1}%  lost {:5.1}%  unknown {:4.1}%   {:7.1} ms each, slowest {:6.2} s, most {most} positions, {:.0} moves", won as f64 * 100.0 / n as f64, lost as f64 * 100.0 / n as f64, unk as f64 * 100.0 / n as f64, t0.elapsed().as_secs_f64() * 1000.0 / n as f64, slow, moves as f64 / (won.max(1)) as f64);
            });
        }
    });
}
