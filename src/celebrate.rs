//! Win celebrations: where each of the 52 cards flies to when a round is won.
//! One pattern is picked at random per win (never the same one twice in a row).
//! Pure layout maths, so it is unit-tested below.

use tstrio_core::cards::{rank, suit};
use std::f32::consts::{PI, TAU};

pub const NAMES: [&str; 8] = ["Ring", "Spiral", "Heart", "Star", "Suit rows", "Fan", "Flower", "Waterfall"];
pub const COUNT: usize = NAMES.len();

/// Where one card ends up: its centre, its rotation (degrees) and when it leaves
/// (0 = first, 51 = last; scaled into a delay by the caller).
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub order: f32,
}

/// Picks the next pattern: random, but never the same as `last`
/// (`last` = `COUNT` or more means nothing has been shown yet).
pub fn pick(last: usize, r: f32) -> usize {
    if last >= COUNT {
        return ((r.clamp(0.0, 0.9999) * COUNT as f32) as usize).min(COUNT - 1);
    }
    let step = 1 + ((r.clamp(0.0, 0.9999) * (COUNT - 1) as f32) as usize);
    (last + step) % COUNT
}

/// The 52 card spots (indexed by card id) for a pattern inside the area
/// `(x0, y0, w, h)`, for cards `cw` × `ch`.
pub fn spots(pattern: usize, x0: f32, y0: f32, w: f32, h: f32, cw: f32, ch: f32) -> Vec<Spot> {
    let cx = x0 + w / 2.0;
    let cy = y0 + h / 2.0;
    let big = cw.max(ch);
    // radius that keeps round patterns (plus a card) inside the area
    let r = (w.min(h) * 0.46 - big * 0.55).max(big * 0.6);
    // a scattered but fixed order, so cards fly out one after another around the shape
    let k_of = |id: usize| (id * 7) % 52;
    (0..52usize)
        .map(|id| {
            let k = k_of(id) as f32;
            let t = k / 52.0;
            let c = id as u8;
            let (sx, ry) = (suit(c), rank(c) as usize - 1); // suit 0..3, rank 0..12
            match pattern % COUNT {
                // 0: a ring, each card pointing outwards
                0 => {
                    let a = t * TAU;
                    Spot { x: cx + a.cos() * r, y: cy + a.sin() * r, rot: a.to_degrees() + 90.0, order: k }
                }
                // 1: a spiral winding out from the middle
                1 => {
                    let a = t * TAU * 2.25 - PI / 2.0;
                    let rr = r * (0.12 + 0.88 * t);
                    Spot { x: cx + a.cos() * rr, y: cy + a.sin() * rr, rot: a.to_degrees() + 90.0, order: k }
                }
                // 2: a heart
                2 => {
                    let a = t * TAU;
                    let s = r / 14.5;
                    let hx = 16.0 * a.sin().powi(3);
                    let hy = -(13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos());
                    Spot { x: cx + hx * s, y: cy + (hy - 2.5) * s, rot: hx * 0.8, order: k }
                }
                // 3: a five-pointed star outline
                3 => {
                    let (px, py) = star_point(t, r, r * 0.42);
                    Spot { x: cx + px, y: cy + py, rot: py.atan2(px).to_degrees() + 90.0, order: k }
                }
                // 4: four rows, one per suit, Ace to King, on a gentle wave
                4 => {
                    let step_x = (cw * 1.08).min((w - cw - 24.0) / 12.0);
                    let step_y = (ch * 1.12).min((h - ch - 16.0) / 3.0);
                    let x = cx + (ry as f32 - 6.0) * step_x;
                    let y = cy + (sx as f32 - 1.5) * step_y + (ry as f32 * 0.6).sin() * ch * 0.1;
                    Spot { x, y, rot: 0.0, order: (ry * 3 + sx * 2) as f32 }
                }
                // 5: a fanned hand of cards, suit by suit
                5 => {
                    let i = (sx * 13 + ry) as f32;
                    let a = (-60.0 + i / 51.0 * 120.0).to_radians();
                    let l = r * 1.3;
                    let pivot_y = cy + 0.75 * l;
                    Spot { x: cx + a.sin() * l, y: pivot_y - a.cos() * l, rot: a.to_degrees(), order: i }
                }
                // 6: a flower: an outer ring and a counter-turned inner ring
                6 => {
                    let outer = id % 2 == 0;
                    let j = (id / 2) as f32 / 26.0;
                    let (a, rr) = if outer { (j * TAU, r) } else { (-j * TAU + PI / 26.0, r * 0.52) };
                    Spot { x: cx + a.cos() * rr, y: cy + a.sin() * rr, rot: a.to_degrees() + 90.0, order: j * 51.0 }
                }
                // 7: a waterfall: four cascading columns, one per suit
                _ => {
                    let dy = ((h - ch - 8.0) / 12.0).min(ch * 0.4);
                    let x = cx + (sx as f32 - 1.5) * cw * 1.3;
                    let y = cy - 6.0 * dy + ry as f32 * dy;
                    let rot = if (sx + ry) % 2 == 0 { -4.0 } else { 4.0 };
                    Spot { x, y, rot, order: (ry * 4 + sx) as f32 }
                }
            }
        })
        .collect()
}

/// A point `t` (0..1) of the way round a five-pointed star outline.
fn star_point(t: f32, outer: f32, inner: f32) -> (f32, f32) {
    let corner = |i: usize| {
        let a = -PI / 2.0 + i as f32 * PI / 5.0;
        let rr = if i % 2 == 0 { outer } else { inner };
        (a.cos() * rr, a.sin() * rr)
    };
    let f = t * 10.0;
    let i = (f.floor() as usize) % 10;
    let u = f - f.floor();
    let (a, b) = (corner(i), corner((i + 1) % 10));
    (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_keeps_cards_on_screen() {
        // a phone, a laptop and a wide desktop table area
        for &(w, h, cw, ch) in &[(390.0, 620.0, 48.0, 67.0), (1272.0, 500.0, 70.0, 98.0), (1920.0, 900.0, 110.0, 154.0)] {
            for p in 0..COUNT {
                let s = spots(p, 0.0, 0.0, w, h, cw, ch);
                assert_eq!(s.len(), 52);
                for sp in &s {
                    assert!(sp.x.is_finite() && sp.y.is_finite() && sp.rot.is_finite());
                    assert!(sp.x > -cw * 0.1 && sp.x < w + cw * 0.1, "{} x {} in {w}", NAMES[p], sp.x);
                    assert!(sp.y > -ch * 0.3 && sp.y < h + ch * 0.3, "{} y {} in {h}", NAMES[p], sp.y);
                }
            }
        }
    }

    #[test]
    fn pick_never_repeats() {
        for last in 0..COUNT {
            for i in 0..100 {
                let n = pick(last, i as f32 / 100.0);
                assert_ne!(n, last);
                assert!(n < COUNT);
            }
        }
    }
}
