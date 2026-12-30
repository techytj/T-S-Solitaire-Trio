//! How often the original search finds a win: random deals (each game and rule set),
//! and dealt games after a player has wandered off for a while.
use tstrio_core::{cards::*, klondike, pyramid, tripeaks, Game, Move};
fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(200);
    let modes: Vec<(&str, Box<dyn Fn(u32) -> Game + Send + Sync>)> = vec![
        ("klondike draw 1", Box::new(|s| Game::Klondike(klondike::deal_with(s, Difficulty::Random, klondike::Options { draw: 1, scoring: klondike::Scoring::Standard })))),
        ("klondike draw 3", Box::new(|s| Game::Klondike(klondike::deal_with(s, Difficulty::Random, klondike::Options { draw: 3, scoring: klondike::Scoring::Standard })))),
        ("vegas draw 1", Box::new(|s| Game::Klondike(klondike::deal_with(s, Difficulty::Random, klondike::Options { draw: 1, scoring: klondike::Scoring::Vegas })))),
        ("vegas draw 3", Box::new(|s| Game::Klondike(klondike::deal_with(s, Difficulty::Random, klondike::Options { draw: 3, scoring: klondike::Scoring::Vegas })))),
        ("pyramid unlimited", Box::new(|s| Game::Pyramid(pyramid::deal(s, Difficulty::Easy)))),
        ("pyramid 3 passes", Box::new(|s| Game::Pyramid(pyramid::deal(s, Difficulty::Random)))),
        ("pyramid 2 passes", Box::new(|s| Game::Pyramid(pyramid::deal(s, Difficulty::Hard)))),
        ("tripeaks wrap", Box::new(|s| Game::Tripeaks(tripeaks::deal(s, Difficulty::Easy)))),
        ("tripeaks no wrap", Box::new(|s| Game::Tripeaks(tripeaks::deal_with(s, Difficulty::Random, false)))),
    ];
    std::thread::scope(|sc| {
        for (name, make) in &modes {
            sc.spawn(move || {
                std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(sc, move || {
                    let t = std::time::Instant::now();
                    let won = (0..n).filter(|i| make(9_000 + i * 131).solve(60_000).is_some()).count();
                    println!("{name:20} {won:4}/{n} = {:5.1}%  {:6.1} ms each", won as f64 * 100.0 / n as f64, t.elapsed().as_secs_f64() * 1000.0 / n as f64);
                    let _: Option<Move> = None;
                }).unwrap();
            });
        }
    });
}
