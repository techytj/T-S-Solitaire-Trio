//! For each daily deal (Pyramid, TriPeaks) over 61 days: the share of 200
//! random casual players (any legal match at random, else draw) who win.
use aurora_core::cards::Mulberry32;
use aurora_core::season::{challenges_for, event_for};
use aurora_core::{pyramid, tripeaks, Game};

pub fn pyr(st: &pyramid::State, r: &mut Mulberry32) -> bool {
    let mut s = st.clone();
    for _ in 0..2000 {
        if pyramid::is_won(&s) { return true; }
        let ms = pyramid::legal_moves(&s);
        let m = if !ms.is_empty() { ms[(r.next_f64() * ms.len() as f64) as usize % ms.len()] } else if pyramid::can_draw(&s) { pyramid::Move::Draw } else { return false };
        pyramid::apply(&mut s, &m);
    }
    false
}
pub fn tri(st: &tripeaks::State, r: &mut Mulberry32) -> bool {
    let mut s = st.clone();
    for _ in 0..300 {
        if tripeaks::is_won(&s) { return true; }
        let ps = tripeaks::playable(&s);
        let m = if !ps.is_empty() { tripeaks::Move::Play(ps[(r.next_f64() * ps.len() as f64) as usize % ps.len()]) } else if !s.stock.is_empty() { tripeaks::Move::Draw } else { return false };
        tripeaks::apply(&mut s, &m);
    }
    false
}
fn main() {
    let (mut pv, mut tv) = (vec![], vec![]);
    for m in [11u32, 12] {
        for d in 1..=31u32 {
            if m == 11 && d > 30 { continue; }
            let date = format!("2026-{m:02}-{d:02}");
            let mut all = event_for(&date, [1, 1, 1]).stages;
            all.extend(challenges_for(&date, [1, 1, 1]));
            for o in all {
                let (g, _) = Game::new_winnable(o.game, o.seed, o.difficulty);
                let mut r = Mulberry32::new(o.seed);
                let wins = (0..200).filter(|_| match &g { Game::Pyramid(s) => pyr(s, &mut r), Game::Tripeaks(s) => tri(s, &mut r), _ => true }).count();
                match &g { Game::Pyramid(_) => pv.push(wins), Game::Tripeaks(_) => tv.push(wins), _ => {} }
            }
        }
    }
    for (n, mut v) in [("Pyramid", pv), ("TriPeaks", tv)] {
        v.sort();
        let avg = v.iter().sum::<usize>() as f64 / v.len() as f64 / 2.0;
        println!("{n}: {} deals, random-player win% min {:.0} median {:.0} avg {avg:.0}", v.len(), v[0] as f64 / 2.0, v[v.len() / 2] as f64 / 2.0);
    }
}
