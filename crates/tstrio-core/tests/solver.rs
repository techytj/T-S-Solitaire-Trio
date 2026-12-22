//! The Solver: rescues lost games in every mode, reaches every daily goal, and
//! never claims a deal is lost when it isn't.

use tstrio_core::solver::{plan::Effort, quick, Aim, Found, Plan, Planner};
use tstrio_core::{cards::*, klondike, progress::*, pyramid, season, tripeaks, Game, Move};

fn legal(g: &Game) -> Vec<Move> {
    let mut v: Vec<Move> = vec![];
    match g {
        Game::Klondike(s) => {
            let mut from = vec![klondike::From::Waste];
            for i in 0..7 {
                from.extend((0..s.tableau[i].len()).map(|idx| klondike::From::Tab { i, idx }));
            }
            for f in from {
                v.push(Move::K(klondike::Move::Move { from: f, to: klondike::To::Found }));
                v.extend((0..7).map(|j| Move::K(klondike::Move::Move { from: f, to: klondike::To::Tab(j) })));
            }
            v.push(Move::K(klondike::Move::Draw));
        }
        Game::Pyramid(s) => {
            v.extend(pyramid::legal_moves(s).into_iter().map(Move::P));
            v.push(Move::P(pyramid::Move::Draw));
        }
        Game::Tripeaks(s) => {
            v.extend(tripeaks::playable(s).into_iter().map(|i| Move::T(tripeaks::Move::Play(i))));
            v.push(Move::T(tripeaks::Move::Draw));
        }
    }
    v.retain(|m| g.is_legal(m));
    v
}

/// A deal played badly for up to `n` moves: every position, deal first.
fn wander(g: Game, seed: u32, n: usize) -> Vec<Game> {
    let mut r = Mulberry32::new(seed);
    let mut games = vec![g];
    while games.len() <= n {
        let mut g = games.last().unwrap().clone();
        let v = legal(&g);
        if v.is_empty() || g.is_won() {
            break;
        }
        let m = v[(r.next_f64() * v.len() as f64) as usize];
        g.apply(&m);
        games.push(g);
    }
    if games.last().unwrap().is_won() {
        games.pop();
    }
    games
}

fn plays_out(g: &Game, line: &[Move]) -> Game {
    let mut g = g.clone();
    for m in line {
        assert!(g.is_legal(m), "{m:?} is not legal");
        g.apply(m);
    }
    g
}

fn rescue(kind: GameKind, d: Difficulty, o: klondike::Options, seeds: std::ops::Range<u32>) {
    for s in seeds {
        let (g, ok) = Game::new_with(kind, 5_000 + s * 7, d, o);
        assert!(ok);
        let games = wander(g, s, 10 + (s as usize * 37) % 120);
        match Planner::new(games.clone(), Aim::WIN, Effort::LIGHT, None).finish() {
            Plan::Go { at, line, exact, goal } => {
                assert!(goal && plays_out(&games[at], &line).is_won());
                // "exact" means the very next position really is lost
                if exact && at + 1 < games.len() && kind != GameKind::Klondike {
                    assert_eq!(quick(&games[0], &games[at + 1], Aim::WIN, 12_000_000), Found::Never);
                }
            }
            Plan::Lost { .. } => panic!("{kind:?} {d:?} {o:?} seed {s}: called lost"),
        }
    }
}

const STD: klondike::Options = klondike::Options { draw: 1, scoring: klondike::Scoring::Standard };

fn deep(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(64 << 20).spawn(f).unwrap().join().unwrap();
}

#[test]
fn rescues_pyramid() {
    deep(|| Difficulty::RATED.into_iter().for_each(|d| rescue(GameKind::Pyramid, d, STD, 0..4)));
}
#[test]
fn rescues_tripeaks() {
    deep(|| Difficulty::RATED.into_iter().for_each(|d| rescue(GameKind::Tripeaks, d, STD, 0..4)));
}
#[test]
fn rescues_klondike_draw_1() {
    deep(|| [Difficulty::Easy, Difficulty::Hard, Difficulty::Grandmaster].into_iter().for_each(|d| rescue(GameKind::Klondike, d, STD, 0..2)));
}
#[test]
fn rescues_klondike_draw_3() {
    deep(|| [Difficulty::Medium, Difficulty::Expert, Difficulty::Master].into_iter().for_each(|d| rescue(GameKind::Klondike, d, klondike::Options { draw: 3, ..STD }, 0..2)));
}
#[test]
fn rescues_vegas() {
    deep(|| {
        for draw in [1, 3] {
            rescue(GameKind::Klondike, Difficulty::Medium, klondike::Options { draw, scoring: klondike::Scoring::Vegas }, 0..2);
            rescue(GameKind::Klondike, Difficulty::Expert, klondike::Options { draw, scoring: klondike::Scoring::Cumulative }, 0..1);
        }
    });
}

/// The exact searches agree with trying everything the slow way on small endgames.
#[test]
fn proofs_match_brute_force() {
    fn brute(g: &Game, seen: &mut std::collections::HashSet<String>) -> Option<bool> {
        if g.is_won() {
            return Some(true);
        }
        let key = match g {
            Game::Pyramid(s) => format!("{:?}{:?}{:?}{}", s.removed, s.stock, s.waste, s.pass),
            Game::Tripeaks(s) => format!("{:?}{}{:?}", s.removed, s.stock.len(), s.waste.last()),
            Game::Klondike(_) => unreachable!(),
        };
        if !seen.insert(key) {
            return Some(false);
        }
        if seen.len() > 6_000 {
            return None;
        }
        for m in legal(g) {
            let mut n = g.clone();
            n.apply(&m);
            if brute(&n, seen)? {
                return Some(true);
            }
        }
        Some(false)
    }
    deep(|| {
        let (mut won, mut lost) = (0, 0);
        for s in 0..400u32 {
            let g = if s % 2 == 0 { Game::Pyramid(pyramid::deal(s, Difficulty::Hard)) } else { Game::Tripeaks(tripeaks::deal(s, if s % 4 == 1 { Difficulty::Easy } else { Difficulty::Hard })) };
            let games = wander(g, s, 40);
            let at = games.last().unwrap();
            let Some(truth) = brute(at, &mut Default::default()) else { continue };
            let ours = quick(&games[0], at, Aim::WIN, 12_000_000);
            assert_eq!(matches!(ours, Found::Win(_)), truth, "seed {s}: {ours:?}");
            if truth { won += 1 } else { lost += 1 }
        }
        assert!(won > 5 && lost > 50, "{won} won, {lost} lost");
    });
}

/// Every goal the daily challenges and events can ask for, reached by its line.
#[test]
fn reaches_daily_goals() {
    deep(|| {
        let mut seen = std::collections::BTreeSet::new();
        for d in 0..60 {
            let date = Date { y: 2026, m: 12, d: 21 }.add_days(d).key();
            for lv in [1, 10, 20, 40] {
                for o in season::challenges_for(&date, [lv; 3]).into_iter().chain(season::event_for(&date, [lv; 3]).stages) {
                    if !seen.insert((o.game, o.text)) {
                        continue;
                    }
                    let (g, _) = Game::new_for_goal(o.game, o.seed, o.difficulty, &o.target);
                    let Plan::Go { at, line, goal, .. } = Planner::new(vec![g.clone()], Aim::of(&o.target, o.game), Effort::LIGHT, None).finish() else { panic!("{}: lost", o.text) };
                    assert_eq!((at, goal), (0, true), "{:?}: {}", o.game, o.text);
                    let end = plays_out(&g, &line);
                    let (best_streak, peaks_cleared) = if let Game::Tripeaks(s) = &end { (s.best_streak, s.peaks_cleared) } else { (0, 0) };
                    let f = Finish {
                        scoring: Default::default(),
                        recycles: 0,
                        boards: 1,
                        helped: false,
                        hints: 0,
                        game: o.game, won: end.is_won(), seconds: 60, final_score: end.score(), moves: end.moves(), difficulty: o.difficulty, used_undo: false, pyramid_pass: 1,
                        best_streak, peaks_cleared, stock_left: 0, score_before_bonus: end.score(), feats: Default::default(), challenge: None,
                        round: o.target.boards.unwrap_or(1) as u32, draw3: false, cleared: end.cleared(),
                    };
                    assert!(o.target.met(&f), "{:?}: {} ({} moves, {} points)", o.game, o.text, end.moves(), end.score());
                }
            }
        }
        assert!(seen.len() > 25, "only {} goals seen", seen.len());
    });
}

/// Daily challenges and events have no Solver or hints, so every deal must come with
/// a proof: a legal line to its goal within its moves and time, on the right rules.
#[test]
fn every_daily_deal_is_proven() {
    use tstrio_core::{progress::Date, season, Game};
    std::thread::scope(|s| {
        for part in 0..6i64 {
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
                for d in (0..60).filter(|d| d % 6 == part) {
                    let date = Date { y: 2027, m: 2, d: 1 }.add_days(d).key();
                    for lv in [1, 8, 20, 35] {
                        for o in season::challenges_for(&date, [lv; 3]).into_iter().chain(season::event_for(&date, [lv; 3]).stages) {
                            for board in 0..o.target.boards.unwrap_or(1).max(1) as u32 {
                                let seed = o.seed.wrapping_add(board * 7_919);
                                let (g, ok) = Game::new_for_goal(o.game, seed, o.difficulty, &o.target);
                                assert!(ok && g.difficulty() == o.difficulty, "{date} {}", o.text);
                                let line = g.goal_line(&o.target).unwrap_or_else(|| panic!("{date} {}: no line", o.text));
                                let mut x = g.clone();
                                for m in &line {
                                    assert!(x.is_legal(m));
                                    x.apply(m);
                                }
                                assert!(!o.target.win || x.is_won(), "{date} {}", o.text);
                                assert!(o.target.reach_score.is_none_or(|n| x.score() >= n), "{date} {}", o.text);
                                assert!(o.target.max_moves.is_none_or(|n| x.moves() <= n), "{date} {}", o.text);
                            }
                        }
                    }
                }
            }).unwrap();
        }
    });
}

/// Auto-complete is offered only where it really wins, whatever the rules, and it is
/// there to be offered in almost every game that is played to the end.
#[test]
fn auto_complete_is_offered_only_when_it_wins() {
    use tstrio_core::klondike::{self, Options, Scoring};
    use tstrio_core::solver::{quick, Aim, Found};
    use tstrio_core::{Difficulty, Game, GameKind};
    let (mut won, mut offered) = (0, 0);
    for (draw, scoring) in [(1, Scoring::Standard), (3, Scoring::Standard), (3, Scoring::Vegas)] {
        for seed in 0..12u32 {
            let (first, _) = Game::new_with(GameKind::Klondike, 40 + seed * 91, Difficulty::Easy, Options { draw, scoring });
            let Found::Win(line) = quick(&first, &first, Aim::WIN, 2_000_000) else { continue };
            won += 1;
            let mut g = first.clone();
            for m in line {
                let Game::Klondike(st) = &g else { unreachable!() };
                if klondike::auto_wins(st) {
                    offered += 1;
                    assert!(st.stock.is_empty() && klondike::can_auto_complete(st), "a card is still face down");
                    let mut s = st.clone();
                    while !klondike::is_won(&s) {
                        let m = klondike::auto_step(&s).expect("a next card");
                        klondike::apply(&mut s, &m);
                    }
                    break;
                }
                g.apply(&m);
            }
        }
    }
    assert!(won >= 24 && offered * 10 >= won * 9, "offered in {offered} of {won}");
}
