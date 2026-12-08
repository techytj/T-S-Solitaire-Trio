//! Measures how many solver positions random deals need, to set the Expert /
//! Master / Grandmaster thresholds. cargo run --release --example tier_nodes
use aurora_core::klondike::{self, Options, Scoring};
use aurora_core::{pyramid, tripeaks, Difficulty};
use std::time::Instant;

const STEPS: [u32; 7] = [300, 1_500, 4_000, 10_000, 25_000, 60_000, 150_000];

fn bucket(f: impl Fn(u32) -> bool) -> usize {
    STEPS.iter().position(|&b| f(b)).unwrap_or(STEPS.len())
}

fn main() {
    let n = 300u32;
    for mode in ["k1", "k3", "p", "t"] {
        let t0 = Instant::now();
        let mut hist = [0u32; STEPS.len() + 1];
        for seed in 1..=n {
            let b = match mode {
                "k1" | "k3" => {
                    let st = klondike::deal_with(seed, Difficulty::Hard, Options { draw: if mode == "k1" { 1 } else { 3 }, scoring: Scoring::Standard });
                    bucket(|b| klondike::solve(&st, b).is_some())
                }
                "p" => {
                    let st = pyramid::deal(seed, Difficulty::Hard);
                    bucket(|b| pyramid::solve(&st, b).is_some())
                }
                _ => {
                    let st = tripeaks::deal(seed, Difficulty::Hard);
                    bucket(|b| tripeaks::solve(&st, b).is_some())
                }
            };
            hist[b] += 1;
        }
        println!("{mode}: solved within {:?} / unsolved: {:?}  ({:.1}s)", STEPS, hist, t0.elapsed().as_secs_f64());
    }
}
