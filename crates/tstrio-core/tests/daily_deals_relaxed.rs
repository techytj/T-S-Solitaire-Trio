//! Daily challenges and event stages are meant to be fun: every one deals on
//! Easy rules, a casual player (no planning ahead) wins the deal while also
//! meeting the goal's score, streak and peak counts, and
//! nearly every random casual player wins as well.
use tstrio_core::season::{challenges_for, event_for, Objective};
use tstrio_core::{klondike, pyramid, tripeaks, Difficulty, Game};

#[test]
fn every_daily_deal_is_relaxed() {
    let mut n = 0;
    for m in [11u32, 12] {
        for d in 1..=31u32 {
            if m == 11 && d > 30 {
                continue;
            }
            let date = format!("2026-{m:02}-{d:02}");
            let mut all: Vec<Objective> = event_for(&date, [1, 1, 1]).stages;
            all.extend(challenges_for(&date, [1, 1, 1]));
            for o in all {
                let what = format!("{date} {:?} {:?} {}", o.kind, o.game, o.text);
                assert_eq!(o.difficulty, Difficulty::Easy, "{what}");
                let (g, proven) = Game::new_winnable(o.game, o.seed, o.difficulty);
                assert!(proven, "{what}: not proven");
                // replay the casual player's game and read off what it reached
                let (score, streak, peaks) = match &g {
                    Game::Klondike(s) => {
                        assert!(klondike::forgiving(s), "{what}: not forgiving");
                        let line = klondike::casual_line(s).unwrap_or_else(|| panic!("{what}: casual player loses"));
                        let mut s = s.clone();
                        line.iter().for_each(|m| { klondike::apply(&mut s, m); });
                        assert!(klondike::is_won(&s), "{what}");
                        (s.score, 0, 0)
                    }
                    Game::Pyramid(s) => {
                        assert!(pyramid::forgiving(s), "{what}: not relaxed");
                        let line = pyramid::casual_line(s).unwrap();
                        let mut s = s.clone();
                        line.iter().for_each(|m| { pyramid::apply(&mut s, m); });
                        assert!(pyramid::is_won(&s), "{what}");
                        (s.score, 0, 0)
                    }
                    Game::Tripeaks(s) => {
                        assert!(tripeaks::relaxed(s), "{what}: not relaxed");
                        let line = tripeaks::casual_line(s).unwrap();
                        let mut s = s.clone();
                        line.iter().for_each(|m| { tripeaks::apply(&mut s, m); });
                        assert!(tripeaks::is_won(&s), "{what}");
                        (s.score, s.best_streak, s.peaks_cleared)
                    }
                };
                let t = o.target;
                assert!(t.min_score.is_none_or(|v| score >= v), "{what}: score {score}");
                assert!(t.streak.is_none_or(|v| streak >= v), "{what}: streak {streak}");
                assert!(t.peaks.is_none_or(|v| peaks >= v), "{what}: peaks {peaks}");
                assert!(t.max_moves.is_none(), "{what}: daily goals have no move limit");
                n += 1;
            }
        }
    }
    assert_eq!(n, 61 * 6);
}
