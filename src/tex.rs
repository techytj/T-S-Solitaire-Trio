//! The materials: felt, leather, walnut, brushed metal and linen card stock, made
//! from noise at start-up (nothing to download, sharp at any size). Felt, leather
//! and metal are overlays: black and white with alpha, laid over any colour.

use macroquad::prelude::*;

/// Side of the square overlay tiles, in texels.
pub const TILE: usize = 512;
const WOOD_W: usize = 1024;
const WOOD_H: usize = 128;

pub struct Materials {
    pub felt: Texture2D,
    pub leather: Texture2D,
    pub wood: Texture2D,
    pub metal: Texture2D,
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h as f32 / u32::MAX as f32
}

/// Smooth noise repeating every `px` by `py` cells.
fn noise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let at = |a: i32, b: i32| hash((ix as i32 + a).rem_euclid(px), (iy as i32 + b).rem_euclid(py), seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let bot = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    top + (bot - top) * sy
}

/// A height map as light from the top left: white where it faces the light, black away.
fn emboss(h: &[f32], w: usize, ht: usize, depth: f32, max: f32) -> Vec<u8> {
    let mut out = vec![0u8; w * ht * 4];
    for y in 0..ht {
        for x in 0..w {
            let here = h[y * w + x];
            let lit = 2.0 * here - h[y * w + (x + w - 1) % w] - h[((y + ht - 1) % ht) * w + x];
            let v = (lit * depth).clamp(-max, max);
            let c = if v > 0.0 { 255 } else { 0 };
            out[(y * w + x) * 4..][..4].copy_from_slice(&[c, c, c, (v.abs() * 255.0) as u8]);
        }
    }
    out
}

/// Short wool fibres lying every way over a fine weave.
fn felt() -> Vec<u8> {
    let n = TILE;
    let mut h = vec![0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32, y as f32);
            let cloud = noise(fx / 64.0, fy / 64.0, 8, 8, 3);
            let weave = ((fx * std::f32::consts::TAU / 4.0).sin() * (fy * std::f32::consts::TAU / 4.0).sin()) * 0.10;
            h[y * n + x] = weave + noise(fx / 2.0, fy / 2.0, 256, 256, 5) * 0.35 + cloud * 0.6;
        }
    }
    for i in 0..9_000i32 {
        let (mut x, mut y) = (hash(i, 1, 9) * n as f32, hash(i, 2, 9) * n as f32);
        let a = hash(i, 3, 9) * std::f32::consts::TAU;
        let bend = (hash(i, 4, 9) - 0.5) * 0.25;
        let tall = 0.25 + hash(i, 5, 9) * 0.45;
        let len = 5 + (hash(i, 6, 9) * 9.0) as i32;
        for k in 0..len {
            let t = a + bend * k as f32;
            x += t.cos();
            y += t.sin();
            let at = (y.rem_euclid(n as f32) as usize % n) * n + x.rem_euclid(n as f32) as usize % n;
            h[at] = h[at].max(tall + h[at] * 0.5);
        }
    }
    emboss(&h, n, n, 0.16, 0.17)
}

/// Pebbled hide: rounded cells with creases between them.
fn leather() -> Vec<u8> {
    let n = TILE;
    let cells = 44i32;
    let k = cells as f32 / n as f32;
    let mut h = vec![0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32, y as f32);
            // bend the cells a little, so they never line up
            let wx = fx * k + noise(fx / 32.0, fy / 32.0, 16, 16, 21) * 1.1;
            let wy = fy * k + noise(fx / 32.0, fy / 32.0, 16, 16, 22) * 1.1;
            let (cx, cy) = (wx.floor() as i32, wy.floor() as i32);
            let (mut a, mut b) = (9.0f32, 9.0f32);
            for j in -1..=1 {
                for i in -1..=1 {
                    let (gx, gy) = ((cx + i).rem_euclid(cells), (cy + j).rem_euclid(cells));
                    let px = (cx + i) as f32 + hash(gx, gy, 31);
                    let py = (cy + j) as f32 + hash(gx, gy, 32);
                    let d = (px - wx).hypot(py - wy);
                    if d < a {
                        b = a;
                        a = d;
                    } else if d < b {
                        b = d;
                    }
                }
            }
            h[y * n + x] = ((b - a) * 3.2).min(1.0).sqrt() + noise(fx / 2.0, fy / 2.0, 256, 256, 23) * 0.12;
        }
    }
    emboss(&h, n, n, 0.30, 0.20)
}

/// Dark walnut, its grain running along the length.
fn wood() -> Vec<u8> {
    let (w, h) = (WOOD_W, WOOD_H);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let sway = noise(fx / 128.0, fy / 32.0, 8, 4, 41) * 14.0 + noise(fx / 64.0, fy / 64.0, 16, 2, 42) * 5.0;
            let ring = ((fy + sway) * 0.42).sin() * 0.5 + 0.5;
            let fine = noise(fx / 32.0, fy * 0.9, 32, 4096, 43);
            let pore = (noise(fx / 16.0, fy, 64, 4096, 44) - 0.72).max(0.0) * 1.8;
            let v = 0.55 + ring * 0.22 + fine * 0.28 - pore;
            let c = [74.0 * v, 43.0 * v, 26.0 * v];
            for (i, c) in c.into_iter().enumerate() {
                out[(y * w + x) * 4 + i] = c.clamp(0.0, 255.0) as u8;
            }
            out[(y * w + x) * 4 + 3] = 255;
        }
    }
    out
}

/// Fine scratches along the length, for gold and steel.
fn metal() -> Vec<u8> {
    let (w, h) = (256, 64);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let v = noise(x as f32 / 64.0, y as f32, 4, 64, 51) * 0.7 + noise(x as f32 / 16.0, y as f32, 16, 64, 52) * 0.3 - 0.5;
            let c = if v > 0.0 { 255 } else { 40 };
            out[(y * w + x) * 4..][..4].copy_from_slice(&[c, c, if v > 0.0 { 235 } else { 10 }, (v.abs() * 100.0) as u8]);
        }
    }
    out
}

/// Presses a linen weave into a card's face or back (straight-alpha pixels).
pub fn linen(px: &mut [u8], w: usize, strength: f32) {
    let cell = (w as f32 / 74.0).max(2.4);
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        if p[3] < 200 {
            continue;
        }
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let (cx, cy) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
        // threads take turns going over and under, each a little different
        let over = (cx + cy) & 1 == 0;
        let along = if over { (y / cell).fract() } else { (x / cell).fract() };
        let round = 1.0 - (along * 2.0 - 1.0).abs();
        let v = (round - 0.5) * 1.3 + (hash(cx, cy, 61) - 0.5) * 0.9;
        let k = 1.0 + v * strength;
        for c in &mut p[..3] {
            *c = (*c as f32 * k).clamp(0.0, 255.0) as u8;
        }
    }
}

fn upload(w: usize, h: usize, px: &[u8]) -> Texture2D {
    let t = Texture2D::from_rgba8(w as u16, h as u16, px);
    t.set_filter(FilterMode::Linear);
    t
}

impl Materials {
    pub fn new() -> Materials {
        #[cfg(not(target_arch = "wasm32"))]
        let (f, l, w) = std::thread::scope(|s| {
            let (f, l, w) = (s.spawn(felt), s.spawn(leather), s.spawn(wood));
            (f.join().unwrap(), l.join().unwrap(), w.join().unwrap())
        });
        #[cfg(target_arch = "wasm32")]
        let (f, l, w) = (felt(), leather(), wood());
        Materials { felt: upload(TILE, TILE, &f), leather: upload(TILE, TILE, &l), wood: upload(WOOD_W, WOOD_H, &w), metal: upload(256, 64, &metal()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Overlay tiles must meet without a seam.
    #[test]
    fn tiles_repeat() {
        for t in [felt(), leather()] {
            let at = |x: usize, y: usize| {
                let p = &t[(y * TILE + x) * 4..];
                if p[0] > 0 { p[3] as f32 } else { -(p[3] as f32) }
            };
            let step = |x: usize| (0..TILE).map(|y| (at(x, y) - at((x + 1) % TILE, y)).abs()).sum::<f32>() / TILE as f32;
            let inside = (100..110).map(step).sum::<f32>() / 10.0;
            assert!(step(TILE - 1) < inside * 1.6, "seam {} inside {}", step(TILE - 1), inside);
        }
    }
}
