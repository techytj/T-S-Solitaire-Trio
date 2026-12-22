//! The intro screen shown when the game opens: a deep navy backdrop with a
//! warm glow, three cards rising and fanning out, then the gold T&S wordmark
//! and "SOLITAIRE TRIO". It moves on by itself; a tap or key skips it.

use crate::app::App;
use crate::art;
use crate::ui::{rgba, Weight};
use macroquad::prelude::*;

/// when the intro starts to fade away on its own (seconds)
const STAY: f64 = 3.4;
/// how long the fade to the menu takes
const FADE: f64 = 0.55;
/// the moment every part is in place (used for still pictures)
const SETTLED: f64 = 2.4;

pub struct Intro {
    t0: f64,
    /// when the fade-out began
    leave: Option<f64>,
    /// a still picture: keep the settled frame
    hold: bool,
    bg: Texture2D,
    glow: Texture2D,
    shadow: Texture2D,
    cards: [Texture2D; 3],
    mark: Texture2D,
}

const CARD_W: u32 = 300;
const CARD_H: u32 = 414;

fn shadow_svg() -> &'static str {
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-70 -89 140 178"><defs><filter id="b" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="7"/></filter></defs><rect x="-47" y="-66" width="94" height="132" rx="12" fill="#000" filter="url(#b)"/></svg>"##
}

fn mark_svg() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -76 214 80"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF0BE"/><stop offset="0.45" stop-color="#EBC86C"/><stop offset="1" stop-color="#B07F2A"/></linearGradient></defs><path fill="url(#g)" d="{}"/></svg>"##,
        art::TS_PATH
    )
}

const BG_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" preserveAspectRatio="none"><defs><radialGradient id="r" cx="0.5" cy="0.44" r="0.75"><stop offset="0" stop-color="#173472"/><stop offset="0.45" stop-color="#0B1B44"/><stop offset="1" stop-color="#03060F"/></radialGradient></defs><rect width="100" height="100" fill="url(#r)"/></svg>"##;

const GLOW_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><radialGradient id="r" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#F4D27A" stop-opacity="0.55"/><stop offset="0.4" stop-color="#E8B85A" stop-opacity="0.18"/><stop offset="1" stop-color="#E8B85A" stop-opacity="0"/></radialGradient></defs><rect width="100" height="100" fill="url(#r)"/></svg>"##;

/// Every picture the intro draws, at the size it draws it (for the web build's
/// prebuilt art; see art::prebuilt_list).
pub fn art_list() -> Vec<(String, u32, u32)> {
    let mut v = vec![
        (BG_SVG.to_string(), 512, 512),
        (GLOW_SVG.to_string(), 256, 256),
        (shadow_svg().to_string(), 140 * 3, 178 * 3),
        (mark_svg(), 856, 320),
    ];
    for i in 0..3 {
        v.push((art::logo_card_svg(i), CARD_W, CARD_H));
    }
    v
}

impl Intro {
    pub fn new(now: f64, hold: bool) -> Intro {
        Intro {
            t0: if hold { now - SETTLED } else { now },
            leave: None,
            hold,
            bg: art::texture(BG_SVG, 512, 512),
            glow: art::texture(GLOW_SVG, 256, 256),
            shadow: art::texture(shadow_svg(), 140 * 3, 178 * 3),
            // Klondike left, TriPeaks right, Pyramid in front (as in the logo)
            cards: [0, 2, 1].map(|i| art::texture(&art::logo_card_svg(i), CARD_W, CARD_H)),
            mark: art::texture(&mark_svg(), 856, 320),
        }
    }
}

fn clamp01(x: f64) -> f32 {
    x.clamp(0.0, 1.0) as f32
}
fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}
fn ease_back(x: f32) -> f32 {
    let (c1, c3) = (1.45f32, 2.45f32);
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

impl App {
    /// Draws the intro over everything; returns once it has gone.
    pub fn draw_intro(&mut self) {
        let Some(it) = &self.intro else { return };
        let now = self.now;
        let quick = self.prog.settings.reduce_motion;
        // reduced motion: everything already in place, then a short pause
        let mut t = if it.hold { SETTLED } else { now - it.t0 };
        if quick {
            t = t.max(SETTLED) + 0.0;
        }
        let stay = if quick { SETTLED + 1.2 } else { STAY };
        // a tap, click or key moves straight on
        let skip = !it.hold && t > 0.25 && (self.ui.pressed || get_last_key_pressed().is_some());
        let leave = match it.leave {
            Some(l) => Some(l),
            None if skip || (!it.hold && t >= stay) => Some(now),
            None => None,
        };
        if let Some(i) = self.intro.as_mut() {
            i.leave = leave;
        }
        let out = leave.map_or(0.0, |l| clamp01((now - l) / FADE));
        if out >= 1.0 && !self.ui.down {
            self.intro = None;
            return;
        }
        let it = self.intro.as_ref().unwrap();
        let fade = 1.0 - ease_out(out);
        let u = self.ui.u;
        let (w, h) = (self.ui.w, self.ui.h);
        let tex = |t: &Texture2D, cx: f32, cy: f32, tw: f32, th: f32, rot: f32, c: Color| {
            draw_texture_ex(
                t,
                (cx - tw / 2.0) * u,
                (cy - th / 2.0) * u,
                c,
                DrawTextureParams { dest_size: Some(vec2(tw * u, th * u)), rotation: rot, ..Default::default() },
            );
        };
        let white = |a: f32| Color::new(1.0, 1.0, 1.0, a);

        // backdrop
        tex(&it.bg, w / 2.0, h / 2.0, w, h, 0.0, white(fade));

        // sizes: fit a phone held upright as well as a wide window
        let ch = (h * 0.27).min(w * 0.40).min(270.0);
        let cw = ch * CARD_W as f32 / CARD_H as f32;
        let mw = (ch * 1.45).min(w * 0.78);
        let mh = mw * 80.0 / 214.0;
        let sub = (mw * 0.085).clamp(13.0, 26.0);
        let block = ch * 1.15 + ch * 0.18 + mh + sub * 2.6 + sub;
        // a gentle push forward while it fades
        let zoom = 1.0 + 0.05 * ease_out(out);
        let top = h * 0.49 - block / 2.0;
        let ccy = top + ch * 0.62;

        // the warm glow behind the cards, breathing slowly
        let g_in = ease_out(clamp01(t / 0.9));
        let breathe = 1.0 + 0.04 * (t as f32 * 1.6).sin();
        let gs = ch * 3.1 * breathe * zoom;
        tex(&it.glow, w / 2.0, ccy, gs, gs, 0.0, white(g_in * fade * 0.9));

        // drifting gold specks
        for k in 0..22 {
            let f = k as f32;
            let sx = ((f * 0.618_034).fract() * 1.1 - 0.05) * w;
            let speed = 10.0 + (f * 0.37).fract() * 16.0;
            let sy = h - ((f * 0.754_877).fract() * h + t as f32 * speed).rem_euclid(h + 40.0) + 20.0;
            let tw = 0.5 + 0.5 * (t as f32 * (1.2 + (f * 0.29).fract() * 1.8) + f).sin();
            let r = 0.8 + (f * 0.41).fract() * 1.6;
            let a = g_in * fade * (0.18 + 0.5 * tw);
            draw_circle(sx * u, sy * u, r * 2.2 * u, Color::new(0.96, 0.82, 0.45, a * 0.18));
            draw_circle(sx * u, sy * u, r * u, Color::new(1.0, 0.93, 0.70, a));
        }

        // cards: rise together, then fan out
        let rise = ease_out(clamp01((t - 0.15) / 0.65));
        let fan = ease_back(clamp01((t - 0.7) / 0.62));
        // left spade, right diamond, then the heart on top in the middle
        let finals = [(-0.72 * cw, 0.10 * ch, -17.0f32), (0.72 * cw, 0.10 * ch, 17.0), (0.0, -0.04 * ch, 0.0)];
        for (i, (fx, fy, fr)) in finals.iter().enumerate() {
            let x = w / 2.0 + fx * fan * zoom;
            let y = ccy + (1.0 - rise) * ch * 0.55 + fy * fan * zoom;
            let rot = (fr * fan).to_radians();
            let a = rise * fade;
            let (sw, sh) = (cw * 1.49 * zoom, ch * 1.35 * zoom);
            tex(&it.shadow, x + 2.0, y + ch * 0.05, sw, sh, rot, Color::new(1.0, 1.0, 1.0, a * 0.55));
            tex(&it.cards[i], x, y, cw * zoom, ch * zoom, rot, white(a));
        }

        // the wordmark
        let m_in = ease_out(clamp01((t - 1.05) / 0.6));
        let my = top + ch * 1.15 + ch * 0.18 + mh / 2.0 + (1.0 - m_in) * 14.0;
        tex(&it.mark, w / 2.0, my, mw * zoom, mh * zoom, 0.0, white(m_in * fade));

        // a gold rule with a small diamond, drawn out from the middle
        let d_in = ease_out(clamp01((t - 1.35) / 0.6));
        let ry = top + ch * 1.15 + ch * 0.18 + mh + sub * 1.0;
        let half = mw * 0.36 * d_in;
        let gold = rgba("#E8C468", 0.85 * d_in * fade);
        draw_line((w / 2.0 - 10.0 - half) * u, ry * u, (w / 2.0 - 10.0) * u, ry * u, 1.0 * u, gold);
        draw_line((w / 2.0 + 10.0) * u, ry * u, (w / 2.0 + 10.0 + half) * u, ry * u, 1.0 * u, gold);
        draw_poly(w / 2.0 * u, ry * u, 4, 4.0 * u, 0.0, gold);

        // SOLITAIRE TRIO, spaced out
        let s_in = ease_out(clamp01((t - 1.55) / 0.6));
        let text = "SOLITAIRE TRIO";
        let gap = sub * 0.32;
        let widths: Vec<f32> = text.chars().map(|c| self.ui.measure(&c.to_string(), sub, Weight::Medium)).collect();
        let total: f32 = widths.iter().sum::<f32>() + gap * (widths.len() as f32 - 1.0);
        let mut x = w / 2.0 - total / 2.0;
        let sy = ry + sub * 0.75 + (1.0 - s_in) * 8.0;
        let col = rgba("#FBF7EE", 0.92 * s_in * fade);
        for (c, cw) in text.chars().zip(widths) {
            self.ui.text(&c.to_string(), x, sy, sub, Weight::Medium, col);
            x += cw + gap;
        }
    }
}
