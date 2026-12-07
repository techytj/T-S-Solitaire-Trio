//! Solution-length spread of proven deals per game and level (for the
//! move-count difficulty bands).
use aurora_core::{klondike, Difficulty, Game, GameKind};
fn main() {
    for kind in GameKind::ALL {
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let t = std::time::Instant::now();
            let mut v: Vec<usize> = (0..150u32).filter_map(|s| {
                let g = match kind {
                    GameKind::Klondike => Game::Klondike(klondike::deal(s * 7919 + 3, d)),
                    GameKind::Pyramid => Game::Pyramid(aurora_core::pyramid::deal(s * 7919 + 3, d)),
                    GameKind::Tripeaks => Game::Tripeaks(aurora_core::tripeaks::deal(s * 7919 + 3, d)),
                };
                g.solve(30_000).map(|l| l.len())
            }).collect();
            v.sort();
            let p = |q: f64| v.get(((v.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0);
            println!("{kind:?} {d:?}: solved {}/150, len p10 {} p33 {} p50 {} p66 {} p90 {} ({:.1}s)", v.len(), p(0.1), p(0.33), p(0.5), p(0.66), p(0.9), t.elapsed().as_secs_f64());
        }
    }
}
