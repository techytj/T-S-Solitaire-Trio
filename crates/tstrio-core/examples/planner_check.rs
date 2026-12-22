//! Rescues for games gone wrong: deals every level of every mode, lets a clumsy
//! player wander, asks the planner for a way to win and plays it out to check.
//! `planner_check [games per mode] [light]`
use std::sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Mutex};
use tstrio_core::solver::{plan::Effort, Aim, Plan, Planner};
use tstrio_core::{cards::*, klondike as k, pyramid as p, tripeaks as t, Game, Move};

fn legal(g: &Game) -> Vec<Move> {
    let mut v: Vec<Move> = vec![];
    match g {
        Game::Klondike(s) => {
            let mut from = vec![k::From::Waste];
            for i in 0..7 { for idx in 0..s.tableau[i].len() { from.push(k::From::Tab { i, idx }); } }
            for f in from {
                v.push(Move::K(k::Move::Move { from: f, to: k::To::Found }));
                for j in 0..7 { v.push(Move::K(k::Move::Move { from: f, to: k::To::Tab(j) })); }
            }
        }
        Game::Pyramid(s) => v.extend(p::legal_moves(s).into_iter().map(Move::P)),
        Game::Tripeaks(s) => v.extend(t::playable(s).into_iter().map(|i| Move::T(t::Move::Play(i)))),
    }
    v.retain(|m| g.is_legal(m));
    v
}
fn draw(g: &Game) -> Move {
    match g { Game::Klondike(_) => Move::K(k::Move::Draw), Game::Pyramid(_) => Move::P(p::Move::Draw), Game::Tripeaks(_) => Move::T(t::Move::Draw) }
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(6);
    let effort = if std::env::args().any(|a| a == "light") { Effort::LIGHT } else { Effort::FULL };
    let mut jobs: Vec<(String, GameKind, Difficulty, k::Options)> = vec![];
    for d in Difficulty::RATED {
        for draw in [1, 3] {
            for sc in [k::Scoring::Standard, k::Scoring::Vegas] {
                if k::fit_level(d, draw) == d { jobs.push((format!("Klondike {} draw {draw} {}", sc.label(), d.label()), GameKind::Klondike, d, k::Options { draw, scoring: sc })); }
            }
        }
        for g in [GameKind::Pyramid, GameKind::Tripeaks] { jobs.push((format!("{} {}", g.name(), d.label()), g, d, k::Options { draw: 1, scoring: k::Scoring::Standard })); }
    }
    let total = jobs.len() * n;
    let next = AtomicUsize::new(0);
    let rows: Mutex<Vec<Vec<(usize, usize, bool, f64)>>> = Mutex::new(vec![vec![]; jobs.len()]);
    let bad: Mutex<Vec<String>> = Mutex::new(vec![]);
    std::thread::scope(|sc| {
        for _ in 0..12 {
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(sc, || loop {
                let i = next.fetch_add(1, Relaxed);
                if i >= total { break; }
                let (name, kind, d, o) = &jobs[i / n];
                let seed = 77_000 + (i as u32) * 977;
                let (g0, ok) = Game::new_with(*kind, seed, *d, *o);
                assert!(ok, "{name}: no deal");
                let mut r = Mulberry32::new(seed ^ 0xabcd);
                let mut games = vec![g0.clone()];
                let far = 5 + (r.next_f64() * 150.0) as usize;
                let mut idle = 0;
                while games.len() < far && idle < 60 {
                    let mut g = games.last().unwrap().clone();
                    let v = legal(&g);
                    let m = if !v.is_empty() && r.next_f64() < 0.6 { idle = 0; v[(r.next_f64() * v.len() as f64) as usize] } else { idle += 1; draw(&g) };
                    if !g.is_legal(&m) { if v.is_empty() { break; } continue; }
                    g.apply(&m);
                    if g.is_won() { break; }
                    games.push(g);
                }
                let len = games.len() - 1;
                let t0 = std::time::Instant::now();
                let plan = Planner::new(games.clone(), Aim::WIN, effort, None).finish();
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                match plan {
                    Plan::Go { at, line, exact, goal } => {
                        let mut g = games[at].clone();
                        for m in &line { if !g.is_legal(m) { bad.lock().unwrap().push(format!("{name} seed {seed}: illegal move")); break; } g.apply(m); }
                        if !g.is_won() || !goal { bad.lock().unwrap().push(format!("{name} seed {seed}: line does not win")); }
                        rows.lock().unwrap()[i / n].push((len, len - at, exact, ms));
                    }
                    Plan::Lost { proven, .. } => bad.lock().unwrap().push(format!("{name} seed {seed}: LOST (proven {proven})")),
                }
            }).unwrap();
        }
    });
    let rows = rows.into_inner().unwrap();
    println!("{:44} {:>7} {:>9} {:>9} {:>7} {:>8} {:>8}", "", "rescued", "avg moves", "avg back", "exact", "avg ms", "max ms");
    for (j, v) in jobs.iter().zip(&rows) {
        let c = v.len().max(1) as f64;
        println!("{:44} {:>3}/{:<3} {:>9.0} {:>9.1} {:>6.0}% {:>8.0} {:>8.0}", j.0, v.len(), n, v.iter().map(|x| x.0).sum::<usize>() as f64 / c, v.iter().map(|x| x.1).sum::<usize>() as f64 / c, v.iter().filter(|x| x.2).count() as f64 * 100.0 / c, v.iter().map(|x| x.3).sum::<f64>() / c, v.iter().map(|x| x.3).fold(0.0, f64::max));
    }
    let bad = bad.into_inner().unwrap();
    println!("{} of {total} rescued", total - bad.len());
    for b in &bad { println!("PROBLEM {b}"); }
    std::process::exit(!bad.is_empty() as i32);
}
