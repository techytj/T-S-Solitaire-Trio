//! A fingerprint of what the deal picker does (which seeds, which lines, which
//! positions count as stuck), and how long it takes. Must not change: daily deals
//! and difficulty levels depend on it.
use tstrio_core::{cards::*, klondike as k, Game, Move};
fn level(d: Difficulty) -> (String, Vec<String>) {
    let (mut log, mut rows) = (String::new(), vec![]);
    for kind in GameKind::ALL {
        for draw in [1u8, 3] {
            if kind != GameKind::Klondike && draw == 3 { continue; }
            let t = std::time::Instant::now();
            let mut worst = 0.0f64;
            for s in 0..12u32 {
                let t1 = std::time::Instant::now();
                let (g, ok) = Game::new_with(kind, s * 7717 + 5, d, k::Options { draw, scoring: if s % 4 == 3 { k::Scoring::Vegas } else { k::Scoring::Standard } });
                worst = worst.max(t1.elapsed().as_secs_f64());
                log += &format!("{}{ok}{:?}", g.seed(), g.solve(30_000));
                let mut r = Mulberry32::new(s);
                let mut g = g;
                for _ in 0..40 {
                    log += if g.is_stuck() { "S" } else { "." };
                    let m = if r.next_f64() < 0.5 { g.hint() } else { None }.unwrap_or(match &g { Game::Klondike(_) => Move::K(k::Move::Draw), Game::Pyramid(_) => Move::P(tstrio_core::pyramid::Move::Draw), _ => Move::T(tstrio_core::tripeaks::Move::Draw) });
                    if !g.is_legal(&m) { break; }
                    g.apply(&m);
                }
            }
            rows.push(format!("{:9} draw {draw} {:12} {:7.1} ms a deal, worst {:6.0} ms", kind.name(), d.label(), t.elapsed().as_secs_f64() * 1000.0 / 12.0, worst * 1000.0));
        }
    }
    (log, rows)
}
fn main() {
    let ts: Vec<_> = Difficulty::RATED.into_iter().map(|d| std::thread::Builder::new().stack_size(64 << 20).spawn(move || level(d)).unwrap()).collect();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for t in ts {
        let (log, rows) = t.join().unwrap();
        for b in log.bytes() { h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3); }
        rows.iter().for_each(|r| println!("{r}"));
    }
    println!("digest {h:016x}");
}
