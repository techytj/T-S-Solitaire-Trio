//! The big celebration: all three of a day's challenges done, or a whole event finished.
//! It opens as the cards leave the table, before the results.

use crate::app::*;
use crate::art::{self, Icon};
use crate::ui::*;
use macroquad::prelude::*;
use tstrio_core::progress::Date;
use tstrio_core::season::{self, Badge, Objective};
use tstrio_core::GameKind;

#[derive(Clone)]
pub struct Grand {
    /// the event's name; none for a day's three challenges
    pub event: Option<&'static str>,
    pub sub: String,
    pub foot: String,
    /// the event's games, stage by stage
    pub games: Vec<GameKind>,
}

/// The prize and the rays behind it, made when the screen opens and dropped after it.
pub struct GrandArt {
    prize: Texture2D,
    rays: Texture2D,
    /// when the next firework goes up
    next: f64,
}

// when each part arrives, in seconds (the notes of Sfx::Grand land on these)
const LAND: f32 = 0.6;
const CHIPS: [f32; 3] = [0.95, 1.2, 1.45];
const FOOT: f32 = 1.75;
const BUTTON: f32 = 2.0;

/// 0 to 1, a little past it and back.
fn pop(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.70158 * t * t * t + 1.70158 * t * t
}

/// Where everything goes: (prize, text column centre x, its top, its width).
/// Sideways phones have the prize beside the words, everything else above them.
pub fn places(w: f32, h: f32) -> (Rect, f32, f32, f32) {
    const WORDS: f32 = 272.0;
    if h < 520.0 && w > h {
        let p = (h * 0.74).min(w * 0.38);
        let tw = (w * 0.46).min(400.0);
        let x = (w - p - 28.0 - tw) / 2.0;
        (Rect::new(x, (h - p) / 2.0, p, p), x + p + 28.0 + tw / 2.0, ((h - WORDS) / 2.0).max(8.0), tw)
    } else {
        let p = (w * 0.74).min(h - WORDS - 60.0).min(h * 0.46).min(400.0);
        let y = (h - p - 14.0 - WORDS) / 2.0;
        (Rect::new((w - p) / 2.0, y, p, p), w / 2.0, y + p + 14.0, (w - 36.0).min(430.0))
    }
}

impl App {
    /// What to celebrate now that `o` has just been completed, if it was the last one.
    pub(crate) fn grand_for(&self, o: &Objective, event_done: Option<&'static str>) -> Option<Grand> {
        let date = Date::parse(&o.date)?;
        if let Some(name) = event_done {
            let n = self.prog.event_trophies;
            return Some(Grand { event: Some(name), sub: name.to_string(), foot: format!("Trophy number {n} · +{} bonus XP", season::EVENT_BONUS_XP), games: self.prog.event(&o.date).stages.iter().map(|s| s.game).collect() });
        }
        if !matches!(o.kind, season::ObjKind::Challenge(_)) || self.prog.challenges_done_on(&o.date) < season::CHALLENGES_PER_DAY {
            return None;
        }
        let sub = if date == self.today { "All three daily challenges done".to_string() } else { format!("All three challenges of {} {} done", date.month_name(), date.d) };
        let (days, needs) = (self.prog.perfect_days(date.y, date.m), season::badge_needs(date.y, date.m));
        let count = format!("{days} perfect day{} this month", if days == 1 { "" } else { "s" });
        let foot = if let Some(i) = needs.iter().position(|&n| n == days) {
            // this very day earned the month's next badge
            format!("{} badge earned for {}!", [Badge::Bronze, Badge::Silver, Badge::Gold][i].label(), date.month_name())
        } else {
            match needs.iter().position(|&n| n > days) {
                Some(i) => format!("{count} · {} more for {}", needs[i] - days, ["Bronze", "Silver", "Gold"][i]),
                None => count,
            }
        };
        Some(Grand { event: None, sub, foot, games: GameKind::ALL.to_vec() })
    }

    pub(crate) fn open_grand(&mut self, info: WinInfo) {
        let Some(g) = &info.grand else { return self.open_modal(Modal::Win(info)) };
        self.grand_art = Some(GrandArt { prize: art::prize(g.event.is_some()), rays: art::rays(), next: self.now + LAND as f64 });
        self.sfx(crate::sound::Sfx::Grand);
        self.open_modal(Modal::Grand(info));
    }

    /// On to the results.
    pub(crate) fn collect_grand(&mut self, info: WinInfo) {
        self.grand_art = None;
        self.open_modal(Modal::Win(info));
    }

    /// A round firework at (x, y).
    fn firework(&mut self, x: f32, y: f32, n: usize, power: f32, palette: usize) {
        const COLORS: [[&str; 3]; 4] = [["#ffe9a8", "#ffd45a", "#fff6da"], ["#8fc7ff", "#cfe6ff", "#5a9bff"], ["#ff9db8", "#ffd0dc", "#ff5f8c"], ["#8df0c8", "#d6ffee", "#43d69c"]];
        let set = COLORS[palette % COLORS.len()];
        for i in 0..n {
            let r = |k: u32| ((random_seed() ^ (i as u32 * 7919 + k * 104_729)) % 1000) as f32 / 1000.0;
            let a = (i as f32 + r(1)) / n as f32 * std::f32::consts::TAU;
            let speed = power * (0.35 + 0.65 * r(2).sqrt());
            let size = 1.8 + r(3) * 2.4;
            self.confetti.push(Particle {
                x,
                y,
                vx: a.cos() * speed,
                vy: a.sin() * speed - 30.0,
                rot: 0.0,
                vr: 0.0,
                w: size,
                h: size,
                color: rgba(set[i % 3], 1.0),
                t0: self.now,
                until: Some(self.now + 0.75 + r(4) as f64 * 0.6),
            });
        }
    }

    /// Draws the celebration. True once the player moves on.
    pub(crate) fn grand_body(&mut self, g: &Grand) -> bool {
        let (w, h) = (self.ui.w, self.ui.h);
        let calm = self.prog.settings.reduce_motion;
        let age = (self.now - self.modal_t) as f32;
        let t = if calm { 60.0 } else { age };
        let part = |at: f32, d: f32| ((t - at) / d).clamp(0.0, 1.0);
        self.ui.rect(0.0, 0.0, w, h, Color::new(0.004, 0.012, 0.045, 0.86 * part(0.0, 0.35)));
        let (p, cx, top, tw) = places(w, h);
        let (px, py) = (p.center().x, p.center().y);
        let warm = if g.event.is_some() { rgba("#cfa8ff", 1.0) } else { rgba("#8fbcff", 1.0) };

        // the light behind the prize: two fans of rays turning against each other
        let u = self.ui.u;
        let lit = part(LAND - 0.15, 0.5);
        if let Some(a) = &self.grand_art {
            let turn = if calm { 0.0 } else { age * 0.10 };
            for (size, rot, c) in [(p.w * 2.7, turn, with_alpha(GILT2, 0.34 * lit)), (p.w * 2.1, 0.3 - turn * 1.4, with_alpha(warm, 0.30 * lit))] {
                let s = size * (0.6 + 0.4 * ease_out(lit)) * u;
                draw_texture_ex(&a.rays, px * u - s / 2.0, py * u - s / 2.0, c, DrawTextureParams { dest_size: Some(vec2(s, s)), rotation: rot, ..Default::default() });
            }
            // it spins in like a tossed coin, lands, and floats
            let fall = part(0.05, LAND - 0.05);
            let spin = (1.0 - ease_out(fall)) * std::f32::consts::PI * 3.0;
            let wide = spin.cos().abs().max(0.04);
            let float = if calm || t < LAND { 0.0 } else { ((t - LAND) * 1.7).sin() * 4.0 };
            let s = p.w * (0.25 + 0.75 * pop(fall));
            let a_in = part(0.05, 0.2);
            draw_texture_ex(&a.prize, (px - s * wide / 2.0) * u, (py - s / 2.0 + float) * u, Color::new(1.0, 1.0, 1.0, a_in), DrawTextureParams { dest_size: Some(vec2(s * wide * u, s * u)), ..Default::default() });
        }
        // a flash as it lands
        let flash = part(LAND - 0.06, 0.06) * (1.0 - part(LAND, 0.45));
        if flash > 0.0 {
            self.ui.glow(Rect::new(px - p.w * 0.3, py - p.h * 0.3, p.w * 0.6, p.h * 0.6), p.w * 0.6, Color::new(1.0, 0.95, 0.78, 0.7 * flash));
        }

        // the words
        let a = part(LAND, 0.3);
        let title = if g.event.is_some() { "Event complete!" } else { "Perfect day!" };
        let mut size: f32 = 42.0;
        while size > 26.0 && self.ui.measure(title, size, Weight::Semi) > tw {
            size -= 1.0;
        }
        let y = top + (1.0 - ease_out(a)) * 14.0;
        self.ui.text_c(title, cx, y + 2.0 + (42.0 - size) / 2.0, size, Weight::Semi, Color::new(0.0, 0.0, 0.0, 0.5 * a));
        self.ui.text_c(title, cx, y + (42.0 - size) / 2.0, size, Weight::Semi, with_alpha(GILT2, a));
        let sub = self.fit_in(&g.sub, tw, 16.0, Weight::Medium);
        self.ui.text_c(&sub, cx, top + 54.0, 16.0, Weight::Medium, with_alpha(TEXT, part(LAND + 0.15, 0.3)));

        // the three it took, ticked off one by one
        let gap = 10.0;
        let cw = ((tw - gap * 2.0) / 3.0).min(126.0);
        let x0 = cx - (cw * 3.0 + gap * 2.0) / 2.0;
        for (i, at) in CHIPS.into_iter().enumerate() {
            let k = part(at, 0.32);
            if k <= 0.0 {
                continue;
            }
            let s = 0.7 + 0.3 * pop(k);
            let c = vec2(x0 + i as f32 * (cw + gap) + cw / 2.0, top + 124.0);
            let q = Rect::new(c.x - cw * s / 2.0, c.y - 37.0 * s, cw * s, 74.0 * s);
            self.ui.plate(q, 16.0, k, false);
            let game = g.games.get(i).copied().unwrap_or(GameKind::ALL[i]);
            let gi = crate::screens::kind_index(game);
            let (icon, tint) = ([Icon::Suit(0), Icon::Pyramid, Icon::Peaks][gi], rgba(crate::lobby::ACCENT[gi], 1.0));
            let label = if g.event.is_some() { format!("Stage {}", i + 1) } else { game.name().to_string() };
            self.ui.icon(icon, c.x - 13.0, c.y - 27.0, 26.0, with_alpha(tint, k));
            self.ui.text_c(&label, c.x, c.y + 8.0, 13.5, Weight::Semi, with_alpha(TEXT, k));
            // the tick on its corner
            let m = vec2(q.right() - 9.0, q.y + 7.0);
            self.ui.circle(m.x, m.y, 11.0 * s, with_alpha(GILT2, k));
            self.ui.icon(Icon::Check, m.x - 7.0, m.y - 7.0, 14.0, with_alpha(INK, k));
        }
        let foot = self.fit_in(&g.foot, tw, 14.0, Weight::Medium);
        self.ui.text_c(&foot, cx, top + 178.0, 14.0, Weight::Medium, with_alpha(GILT2, part(FOOT, 0.3)));

        // fireworks: a big one as the prize lands, then more round the edges
        if !calm {
            if let Some(next) = self.grand_art.as_ref().map(|a| a.next).filter(|&n| self.now >= n && age < 14.0) {
                let first = age < LAND + 0.3;
                if first {
                    self.firework(px, py, 70, p.w * 1.5, 0);
                } else {
                    let r = random_seed();
                    let (fx, fy) = ((r % 1000) as f32 / 1000.0, (r / 1000 % 1000) as f32 / 1000.0);
                    // (left and right in turn, clear of the words)
                    let side = if r & 1 == 0 { 0.06 + fx * 0.24 } else { 0.70 + fx * 0.24 };
                    self.firework(w * side, h * (0.08 + fy * 0.42), 34, 150.0 + fx * 90.0, (r / 7) as usize);
                }
                let wait = if first { 0.5 } else if age < 5.0 { 0.42 } else { 1.1 };
                self.grand_art.as_mut().unwrap().next = next.max(self.now - 0.1) + wait;
            }
        }
        if t < BUTTON {
            return false;
        }
        let bw = tw.min(240.0);
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space);
        self.ui.button(Rect::new(cx - bw / 2.0, top + 212.0, bw, 52.0), "Collect", Some(if g.event.is_some() { Icon::Trophy } else { Icon::Crown }), Style::Gold) || enter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_on_every_screen() {
        for (w, h) in [(320.0, 568.0), (360.0, 640.0), (390.0, 844.0), (568.0, 320.0), (667.0, 375.0), (844.0, 390.0), (744.0, 1133.0), (820.0, 1180.0), (1180.0, 820.0), (1280.0, 720.0), (2560.0, 1440.0)] {
            let (p, cx, top, tw) = places(w, h);
            assert!(p.w >= 120.0 && p.x >= 0.0 && p.y >= 0.0 && p.right() <= w && p.bottom() <= h, "prize {w}x{h}: {p:?}");
            assert!(top >= 0.0 && top + 264.0 <= h && cx - tw / 2.0 >= 0.0 && cx + tw / 2.0 <= w, "words {w}x{h}: {top} {tw}");
            let words = Rect::new(cx - tw / 2.0, top, tw, 264.0);
            assert!(!p.overlaps(&words), "apart {w}x{h}");
        }
    }
}
