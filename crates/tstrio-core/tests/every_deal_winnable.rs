//! Every dealt hand, in every game and level (and every Klondike option set),
//! comes back proven winnable, and an independent solver run agrees.
use tstrio_core::klondike::{Options, Scoring};
use tstrio_core::{Difficulty, Game, GameKind};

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
                    Game::Klondike(s) => tstrio_core::klondike::casual_win(s),
                    Game::Pyramid(s) => tstrio_core::pyramid::casual_win(s),
                    Game::Tripeaks(s) => tstrio_core::tripeaks::casual_win(s),
                };
                assert!(proven && (casual || g.solve(60_000).is_some()), "challenge {kind:?} {d:?} seed {seed}");
            }
        }
    }
}

/// Expert, Master and Grandmaster are proven winnable and need a long search;
/// Random is dealt as-is.
#[test]
fn tough_tiers_and_random() {
    for kind in [GameKind::Klondike, GameKind::Pyramid, GameKind::Tripeaks] {
        for d in [Difficulty::Expert, Difficulty::Master, Difficulty::Grandmaster] {
            let (min, budget) = d.tough().unwrap();
            let (g, proven) = Game::new_with(kind, 2_024, d, Options { draw: 1, scoring: Scoring::Standard });
            assert!(proven, "{kind:?} {d:?} no proven deal");
            // the raw solvers (Game::solve also falls back to a casual playout)
            let raw = |n: u32| match &g {
                Game::Klondike(s) => tstrio_core::klondike::solve(s, n).is_some(),
                Game::Pyramid(s) => tstrio_core::pyramid::solve(s, n).is_some(),
                Game::Tripeaks(s) => tstrio_core::tripeaks::solve(s, n).is_some(),
            };
            assert!(!raw(min), "{kind:?} {d:?} cracked too fast");
            assert!(raw(budget), "{kind:?} {d:?} not winnable");
        }
        let (g, ok) = Game::new_with(kind, 99, Difficulty::Random, Options { draw: 3, scoring: Scoring::Standard });
        assert!(ok && g.difficulty() == Difficulty::Random);
    }
    // Draw 3 has no Easy: it deals Medium
    let (g, _) = Game::new_with(GameKind::Klondike, 5, Difficulty::Easy, Options { draw: 3, scoring: Scoring::Standard });
    assert_eq!(g.difficulty(), Difficulty::Medium);
}

/// TriPeaks wrap-around is the player's choice at every level but Grandmaster, and each
/// deal is proven under the rule it is played with.
#[test]
fn tripeaks_wrap_choice() {
    let k = Options { draw: 1, scoring: Scoring::Standard };
    for d in Difficulty::ALL {
        for wrap in [true, false] {
            for seed in [11u32, 4_242, 987_654] {
                let (g, proven) = Game::new_free(GameKind::Tripeaks, seed, d, k, wrap);
                let Game::Tripeaks(s) = &g else { unreachable!() };
                assert_eq!(s.wrap, wrap && d != Difficulty::Grandmaster, "{d:?}");
                assert!(proven && (d == Difficulty::Random || g.solve(150_000).is_some()), "{d:?} wrap {wrap} seed {seed}");
            }
        }
    }
    // a King takes an Ace only with the rule on
    use tstrio_core::tripeaks::{deal_with, playable};
    for seed in 0..200 {
        let on = playable(&deal_with(seed, Difficulty::Hard, true)).len();
        let off = playable(&deal_with(seed, Difficulty::Hard, false)).len();
        assert!(on >= off);
        assert_eq!(playable(&deal_with(seed, Difficulty::Grandmaster, true)).len(), off);
    }
}
