//! Easy and Medium must never ask the player to pass up an obvious move, in
//! any game, draw count or scoring.
use tstrio_core::klondike::{Options, Scoring};
use tstrio_core::{klondike, pyramid, tripeaks, Difficulty, Game, GameKind};

fn check(kind: GameKind, draw: u8, scoring: Scoring) {
    for d in [Difficulty::Easy, Difficulty::Medium] {
        let mut total = 0.0;
        for i in 0..25u32 {
            let what = format!("{kind:?} {d:?} draw {draw} {scoring:?} deal {i}");
            let (g, ok) = Game::new_with(kind, i * 104_729 + 13, d, Options { draw, scoring });
            assert!(ok, "{what}: not proven");
            // more players than the deal was picked with, so most are new to it
            let share = match &g {
                Game::Klondike(s) => klondike::random_win_share(s, 400),
                Game::Pyramid(s) => pyramid::random_win_share(s, 400),
                Game::Tripeaks(s) => tripeaks::random_win_share(s, 400),
            };
            assert!(share >= 0.8, "{what}: only {share} win");
            total += share;
        }
        println!("{kind:?} {d:?} draw {draw} {scoring:?}: {:.1}% win", total * 4.0);
    }
}

#[test]
fn klondike_draw_1() {
    check(GameKind::Klondike, 1, Scoring::Standard);
}
#[test]
fn klondike_draw_3() {
    check(GameKind::Klondike, 3, Scoring::Standard);
}
#[test]
fn klondike_vegas_draw_1() {
    check(GameKind::Klondike, 1, Scoring::Vegas);
}
#[test]
fn klondike_vegas_draw_3() {
    check(GameKind::Klondike, 3, Scoring::Vegas);
}
#[test]
fn pyramid() {
    check(GameKind::Pyramid, 1, Scoring::Standard);
}
#[test]
fn tripeaks() {
    check(GameKind::Tripeaks, 1, Scoring::Standard);
}
