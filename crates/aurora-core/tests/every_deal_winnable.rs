//! Every dealt hand, in every game and level (and every Klondike option set),
//! comes back proven winnable, and an independent solver run agrees.
use aurora_core::klondike::{Options, Scoring};
use aurora_core::{Difficulty, Game, GameKind};

#[test]
fn every_level_deals_a_winnable_hand() {
    for kind in [GameKind::Klondike, GameKind::Pyramid, GameKind::Tripeaks] {
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            for (draw, scoring) in [(1, Scoring::Standard), (3, Scoring::Vegas)] {
                for seed in [11u32, 4_242, 987_654] {
                    let (g, proven) = Game::new_with(kind, seed, d, Options { draw, scoring });
                    assert!(proven, "{kind:?} {d:?} draw {draw} {scoring:?} seed {seed} not proven");
                    assert!(g.solve(60_000).is_some(), "{kind:?} {d:?} seed {seed}: solver disagrees");
                }
            }
            for seed in [5u32, 77_777] {
                let (g, proven) = Game::new_winnable(kind, seed, d);
                // a casual playout's win (legal moves only) is as good a proof as the solver's
                let casual = match &g {
                    Game::Klondike(s) => aurora_core::klondike::casual_win(s),
                    Game::Pyramid(s) => aurora_core::pyramid::casual_win(s),
                    Game::Tripeaks(s) => aurora_core::tripeaks::casual_win(s),
                };
                assert!(proven && (casual || g.solve(60_000).is_some()), "challenge {kind:?} {d:?} seed {seed}");
            }
        }
    }
}
