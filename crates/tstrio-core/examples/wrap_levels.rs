//! TriPeaks with and without wrap-around: how often each level finds a proven deal, how
//! long that takes and how casual players do on it.
//! cargo run --release --example wrap_levels
use std::time::Instant;
use tstrio_core::{tripeaks, Difficulty};

fn main() {
    std::thread::scope(|sc| {
        for wrap in [true, false] {
            for d in Difficulty::RATED {
                sc.spawn(move || {
                    let (t0, mut n, mut ok, mut worst, mut share) = (Instant::now(), 0, 0, 0f64, 0.0);
                    while n < 60 && t0.elapsed().as_secs() < 40 {
                        let t = Instant::now();
                        let (s, proven) = tripeaks::new_game_with(n * 104_729 + 13, d, wrap);
                        worst = worst.max(t.elapsed().as_secs_f64());
                        share += tripeaks::random_win_share(&s, 200);
                        ok += proven as u32;
                        n += 1;
                    }
                    println!("wrap {wrap:5} {:12} proven {ok}/{n}  avg {:.2}s worst {worst:.2}s  casual wins {:.0}%", d.label(), t0.elapsed().as_secs_f64() / n as f64, 100.0 * share as f64 / n as f64);
                });
            }
        }
    });
}
