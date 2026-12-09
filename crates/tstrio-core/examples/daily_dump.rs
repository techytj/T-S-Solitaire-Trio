//! Prints the daily event stages and challenges for some dates, with whether
//! each deal was proven winnable and how long the solver's line is.
use tstrio_core::season::{challenges_for, event_for};
use tstrio_core::Game;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dates = if args.is_empty() { vec!["2026-12-07".to_string()] } else { args };
    for date in dates {
        let ev = event_for(&date, [1, 1, 1]);
        let chals = challenges_for(&date, [1, 1, 1]);
        let rows: Vec<(&str, &tstrio_core::season::Objective)> = ev.stages.iter().map(|o| ("event", o)).chain(chals.iter().map(|o| ("chal", o))).collect();
        for (what, o) in rows {
            let t = Instant::now();
            let (g, ok) = Game::new_winnable(o.game, o.seed, o.difficulty);
            let dt = t.elapsed().as_millis();
            let sol = g.solve(200_000);
            println!("{date} {what} {:?} {:?} {:?} seed {} dealt {} ok={ok} ({dt} ms) solve200k={} len={:?} :: {}", o.kind, o.game, o.difficulty, o.seed, g.seed(), sol.is_some(), sol.as_ref().map(|v| v.len()), o.text);
        }
    }
}
