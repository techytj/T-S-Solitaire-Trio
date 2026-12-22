//! How long Easy, Medium and daily deals take to find.
use std::time::{Duration, Instant};
use tstrio_core::klondike::{Options, Scoring};
use tstrio_core::season::{challenges_for, event_for};
use tstrio_core::{Difficulty, Game, GameKind};
fn show(name: &str, mut t: Vec<(Duration, bool)>) {
    t.sort();
    println!("{name}: median {:.0?}, worst {:.0?}, unproven {} of {}", t[t.len() / 2].0, t[t.len() - 1].0, t.iter().filter(|x| !x.1).count(), t.len());
}
fn time(f: impl Fn() -> (Game, bool)) -> (Duration, bool) {
    let t = Instant::now();
    let ok = f().1;
    (t.elapsed(), ok)
}
fn main() {
    for d in [Difficulty::Easy, Difficulty::Medium] {
        for (kind, draw, scoring) in [(GameKind::Klondike, 1, Scoring::Standard), (GameKind::Klondike, 3, Scoring::Standard), (GameKind::Klondike, 1, Scoring::Vegas), (GameKind::Klondike, 3, Scoring::Vegas), (GameKind::Pyramid, 1, Scoring::Standard), (GameKind::Tripeaks, 1, Scoring::Standard)] {
            show(&format!("{kind:?} {d:?} draw {draw} {scoring:?}"), (0..60u32).map(|i| time(|| Game::new_with(kind, i * 7_001 + 5, d, Options { draw, scoring }))).collect());
        }
    }
    let mut all = vec![];
    for day in 1..=20 {
        for lv in [1, 10, 20, 40] {
            let date = format!("2027-01-{day:02}");
            all.extend(event_for(&date, [lv; 3]).stages);
            all.extend(challenges_for(&date, [lv; 3]));
        }
    }
    show("Dailies and events", all.iter().map(|o| time(|| Game::new_for_goal(o.game, o.seed, o.difficulty, &o.target))).collect());
}
