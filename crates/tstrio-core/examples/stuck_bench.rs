//! Times the Klondike "no more moves" check over many played-out Hard deals.
use tstrio_core::klondike::*;
use tstrio_core::Difficulty;
fn main() {
    let (mut worst, mut stuck_n, mut checks) = (0f64, 0, 0);
    for seed in 0..60u32 {
        let mut st = deal(seed * 31 + 5, Difficulty::Hard);
        for _ in 0..250 {
            let t = std::time::Instant::now();
            let s = is_stuck_within(&st, std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20_000));
            worst = worst.max(t.elapsed().as_secs_f64());
            checks += 1;
            if s { stuck_n += 1; break; }
            let Some(m) = hint(&st) else { break };
            apply(&mut st, &m);
            if is_won(&st) { break; }
        }
    }
    println!("{checks} checks, {stuck_n} deals ended stuck, slowest check {:.1} ms", worst * 1000.0);
}
