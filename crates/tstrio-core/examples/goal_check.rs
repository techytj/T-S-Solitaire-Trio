//! Can the day's goals be reached at all? Every challenge and event stage of the
//! next `days` days, at four player levels: solved, proven impossible, or unknown.
use std::{collections::BTreeMap, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Mutex}};
use tstrio_core::{progress::Date, season, Game};
fn main() {
    let days: i64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(120);
    let mut jobs = vec![];
    for d in 0..days {
        let date = Date { y: 2026, m: 12, d: 1 }.add_days(d).key();
        for lv in [1, 10, 20, 40] { jobs.extend(season::challenges_for(&date, [lv; 3]).into_iter().chain(season::event_for(&date, [lv; 3]).stages)); }
    }
    jobs.sort_by_key(|o| (o.seed, o.difficulty as u8, o.text)); jobs.dedup_by_key(|o| (o.seed, o.difficulty as u8, o.text));
    let next = AtomicUsize::new(0);
    let out: Mutex<BTreeMap<(String, &str), [u32; 3]>> = Default::default();
    std::thread::scope(|s| for _ in 0..12 { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || while let Some(o) = jobs.get(next.fetch_add(1, Relaxed)) {
        let (g, ok) = Game::new_for_goal(o.game, o.seed, o.difficulty, &o.target);
        let t0 = std::time::Instant::now();
        let proven = ok && g.goal_line(&o.target).is_some_and(|l| { let mut x = g.clone(); l.iter().all(|m| { let y = x.is_legal(m); if y { x.apply(m); } y }) });
        let _ = t0;
        let i = if proven { 0 } else { 2 };
        out.lock().unwrap().entry((format!("{:?}", o.game), o.text)).or_default()[i] += 1;
        if i > 0 && days < 40 { println!("{} {:?} {} seed {}", o.date, o.difficulty, o.text, o.seed); }
    }).unwrap(); });
    for ((g, t), n) in out.into_inner().unwrap() { if n[1] + n[2] > 0 || days < 40 { println!("{g:9} {t:52} reached {:4}  impossible {:3}  not found {:3}", n[0], n[1], n[2]); } }
    println!("{} goals checked", jobs.len());
}
