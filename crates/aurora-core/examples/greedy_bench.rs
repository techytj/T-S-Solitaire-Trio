//! How often a casual player (no planning) wins a raw deal, per game and level.
use aurora_core::{klondike, pyramid, tripeaks, Difficulty};
fn main() {
    let n = 1000u32;
    for d in [Difficulty::Easy, Difficulty::Medium] {
        let seeds = || (0..n).map(|s| s * 7919 + 13);
        let k = seeds().filter(|&s| klondike::casual_win(&klondike::deal(s, d))).count();
        let p = seeds().filter(|&s| pyramid::casual_win(&pyramid::deal(s, d))).count();
        let t = seeds().filter(|&s| tripeaks::casual_win(&tripeaks::deal(s, d))).count();
        println!("{d:?}: Klondike {k}/{n}, Pyramid {p}/{n}, TriPeaks {t}/{n}");
    }
}
