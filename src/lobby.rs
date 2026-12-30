//! The home screen: a card table with the three games lying on it as big foil-stamped
//! cards. Swipe (or use the arrows) to bring one to the front, then Play deals at once.
//! Today's goals sit beside the cards, and a floating bar leads everywhere else.

use crate::app::*;
use crate::art::Icon;
use crate::screens::{kind_index, Act};
use crate::ui::*;
use macroquad::prelude::*;
use tstrio_core::progress::{Achievement, Date, ACHIEVEMENTS};
use tstrio_core::season;
use tstrio_core::{klondike, GameKind};

const PANEL: &str = "#0b1220";
/// Metal of each game's card: light and deep.
pub(crate) const ACCENT: [&str; 3] = ["#8fb8ff", "#ffb185", "#7fe0b4"];

/// The shortest way round from card `a` to card `b` (three cards in a circle).
fn round_trip(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(3.0);
    if d > 1.5 { d - 3.0 } else { d }
}

impl App {
    pub fn home_screen(&mut self) {
        let (w, h) = (self.ui.w, self.ui.h);
        // the player's own felt (already drawn) with the lamp turned down
        self.ui.rect(0.0, 0.0, w, h, rgba("#060b14", 0.46));
        self.ui.rrect_grad(0.0, h * 0.45, w, h * 0.55, 0.0, rgba("#04070d", 0.0), rgba("#04070d", 0.62));

        let mut act = None;
        let wide = w > h * 1.15 && w >= 620.0;
        if wide {
            let small = h < 560.0;
            let m = if small { 8.0 } else { 18.0 };
            let rail = Rect::new(m, m, if small { 66.0 } else { 92.0 }, h - 2.0 * m);
            let x = rail.right() + m;
            if w >= 980.0 && !small {
                let side = Rect::new(w - m - 356.0, m, 356.0, h - 2.0 * m);
                let mid = Rect::new(x, m, side.x - m - x, h - 2.0 * m);
                self.logo_at(mid.x + 6.0, mid.y + 2.0, 54.0);
                let foot = 206.0;
                let top = 74.0;
                self.stage(Rect::new(mid.x, mid.y + top, mid.w, mid.h - top - foot), &mut act);
                self.game_info(Rect::new(mid.x + (mid.w - 460.0f32.min(mid.w)) / 2.0, mid.bottom() - foot + 14.0, 460.0f32.min(mid.w), foot - 14.0), true, &mut act);
                self.today_panel(side, &mut act);
            } else {
                // a phone on its side, or a small window: cards left, everything else right
                let half = (w - x - m) * 0.46;
                self.stage(Rect::new(x, m, half, h - 2.0 * m), &mut act);
                let c = Rect::new(x + half + m, m, w - x - half - 2.0 * m, h - 2.0 * m);
                let strip = (c.h * 0.32).clamp(92.0, 124.0);
                let info = 176.0;
                let y = c.y + ((c.h - info - strip - 12.0) / 2.0).max(0.0);
                self.game_info(Rect::new(c.x, y, c.w, info), true, &mut act);
                self.today_strip(Rect::new(c.x, (y + info + 12.0).min(c.bottom() - strip), c.w, strip), &mut act);
            }
            self.nav_rail(rail, small, &mut act);
        } else {
            let tab = w >= 600.0;
            let m = if tab { 28.0 } else { 14.0 };
            let head = if tab { 78.0 } else { 60.0 };
            self.logo_at(m, (head - head * 0.72) / 2.0 + 4.0, head * 0.72);
            self.player_chip(w - m, head / 2.0 + 4.0, if tab { 23.0 } else { 19.0 }, &mut act);
            let nav = Rect::new(m.max((w - 560.0) / 2.0), h - 76.0 - 10.0, (w - 2.0 * m).min(560.0), 76.0);
            let strip_h = if tab { 138.0 } else if h < 720.0 { 96.0 } else { 116.0 };
            let more_h = if h > 900.0 { 92.0 } else { 0.0 };
            let strip = Rect::new(m, nav.y - 14.0 - more_h - strip_h, w - 2.0 * m, strip_h);
            let info_h = if h < 720.0 { 150.0 } else { 178.0 };
            let iw = (w - 2.0 * m).min(520.0);
            let info = Rect::new((w - iw) / 2.0, strip.y - 14.0 - info_h, iw, info_h);
            self.stage(Rect::new(0.0, head + 4.0, w, info.y - head - 12.0), &mut act);
            self.game_info(info, h >= 720.0, &mut act);
            self.today_strip(strip, &mut act);
            if more_h > 0.0 {
                let r = Rect::new(m, strip.bottom() + 12.0, w - 2.0 * m, more_h - 12.0);
                if tab {
                    let hw = (r.w - 12.0) / 2.0;
                    self.month_card(Rect::new(r.x, r.y, hw, r.h), &mut act);
                    self.next_victory(Rect::new(r.x + hw + 12.0, r.y, hw, r.h), &mut act);
                } else {
                    self.month_card(r, &mut act);
                }
            }
            self.nav_bar(nav, &mut act);
        }
        if self.ui.live() && self.intro.is_none() {
            let step = is_key_pressed(KeyCode::Right) as i32 - is_key_pressed(KeyCode::Left) as i32;
            if step != 0 {
                self.pick_game((self.lobby_sel as i32 + step).rem_euclid(3) as usize);
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                act = Some(self.play_act());
            }
        }
        if let Some(a) = act {
            self.apply(a);
        }
    }

    fn pick_game(&mut self, i: usize) {
        if self.lobby_sel != i {
            self.lobby_sel = i;
            self.sfx(crate::sound::Sfx::Pick);
        }
    }

    /// The card in front has a game waiting to be continued.
    fn waiting(&self) -> bool {
        self.prog.saved_games.contains_key(&GameKind::ALL[self.lobby_sel])
    }

    /// What the Play button does: carry on, or deal at the level last played.
    fn play_act(&self) -> Act {
        let k = GameKind::ALL[self.lobby_sel];
        if self.waiting() { Act::Resume(k) } else { Act::Play(k, self.prog.difficulty(k)) }
    }

    pub(crate) fn panel(&self, r: Rect, hov: bool) {
        self.ui.plate(r, 20.0, 1.0, hov);
    }

    /// A panel that can be pressed.
    pub(crate) fn press(&mut self, r: Rect) -> bool {
        let hov = self.ui.hover(r);
        if hov {
            self.ui.hand = true;
        }
        self.panel(r, hov);
        self.ui.click(r)
    }

    fn logo_at(&mut self, x: f32, y: f32, h: f32) {
        let logo = self.logo.clone();
        self.ui.image(&logo, x, y, h * 580.0 / 185.0, h);
    }

    /// A progress ring from the top, clockwise.
    fn ring(&self, c: Vec2, r: f32, t: f32, frac: f32, col: Color) {
        let arc = |to: f32, col: Color| {
            let n = 72;
            let mut m = Mesh { vertices: vec![], indices: vec![], texture: None };
            let steps = (n as f32 * to).ceil() as usize;
            for i in 0..=steps {
                let a = (i as f32 / n as f32).min(to) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                for rr in [r - t / 2.0, r + t / 2.0] {
                    let p = (c + vec2(a.cos(), a.sin()) * rr) * self.ui.u;
                    m.vertices.push(Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, col));
                }
                if i > 0 {
                    let k = (i * 2) as u16;
                    m.indices.extend_from_slice(&[k - 2, k - 1, k, k - 1, k + 1, k]);
                }
            }
            draw_mesh(&m);
        };
        arc(1.0, Color::new(1.0, 1.0, 1.0, 0.13));
        if frac > 0.0 {
            arc(frac.min(1.0), col);
            for f in [0.0, frac.min(1.0)] {
                let a = f * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                self.ui.circle(c.x + a.cos() * r, c.y + a.sin() * r, t / 2.0, col);
            }
        }
    }

    pub(crate) fn bar(&self, x: f32, y: f32, w: f32, frac: f32, c: Color) {
        self.ui.rrect(x, y, w, 6.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.13));
        if frac > 0.0 {
            self.ui.rrect(x, y, (w * frac.min(1.0)).max(6.0), 6.0, 3.0, c);
        }
    }

    // ---------- the three cards ----------

    fn stage(&mut self, r: Rect, act: &mut Option<Act>) {
        let ch = (r.h * 0.94).min(r.w * 0.94).min(620.0).max(90.0);
        let cw = ch * 0.75;
        // upright screens let the side cards run off the edge (there's more to swipe to);
        // beside a rail or a panel they stay clear of it
        let edge = if r.x < 1.0 { cw * 0.52 } else { cw * 0.94 };
        let spread = (cw * 0.80).min((r.w - edge) / 2.0).max(cw * 0.26);
        let c = r.center();
        // following the finger, then gliding to the nearest card
        let live = self.ui.live() && r.contains(self.ui.press_at);
        let moved = self.ui.mouse.x - self.ui.press_at.x;
        if live && self.ui.down && moved.abs() > 8.0 {
            self.lobby_drag = true;
            self.lobby_pos = self.lobby_sel as f32 - (moved / spread).clamp(-1.0, 1.0);
        } else if self.lobby_drag {
            // one swipe turns one card, however long or short it was
            self.lobby_drag = false;
            if moved.abs() > 28.0 {
                self.pick_game((self.lobby_sel as i32 - moved.signum() as i32).rem_euclid(3) as usize);
            }
        } else {
            let d = round_trip(self.lobby_pos, self.lobby_sel as f32);
            let k = if self.prog.settings.reduce_motion { 1.0 } else { 1.0 - (-get_frame_time() * 11.0).exp() };
            self.lobby_pos = if d.abs() < 0.001 { self.lobby_sel as f32 } else { self.lobby_pos + d * k };
        }
        self.ensure_tiles((cw * self.ui.u).round() as u32);
        self.engrave_levels();

        let mut order: Vec<(usize, f32)> = (0..3).map(|i| (i, round_trip(self.lobby_pos, i as f32))).collect();
        order.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        let front = order[2].0;
        let mut hit = None;
        for &(i, off) in &order {
            let far = off.abs();
            let s = 1.0 - 0.17 * far.min(1.5);
            let (tw, th) = (cw * s, ch * s);
            let q = Rect::new(c.x + off * spread - tw / 2.0, c.y - th / 2.0 + far * ch * 0.035, tw, th);
            // cards that pass behind from one side to the other fade out on the way
            let a = ((1.5 - far) / 0.3).clamp(0.0, 1.0);
            let hov = self.ui.hover(q) && !self.lobby_drag && (i == front || !order.iter().any(|&(j, o)| j == front && (self.ui.mouse.x - (c.x + o * spread)).abs() < cw / 2.0));
            let up = if hov && !self.prog.settings.reduce_motion { 5.0 } else { 0.0 };
            for (g, k) in [(26.0, 0.10), (14.0, 0.16), (5.0, 0.22)] {
                self.ui.rrect(q.x - g * 0.4, q.y + g * 0.7, q.w + g * 0.8, q.h + g * 0.4, 18.0 + g, Color::new(0.0, 0.0, 0.0, k * a * (1.0 - 0.4 * far.min(1.0))));
            }
            if let Some((_, cards)) = &self.tile_tex {
                let l = 1.0 - 0.42 * far.min(1.0);
                let u = self.ui.u;
                draw_texture_ex(&cards[i].tex, q.x * u, (q.y - up) * u, Color::new(l, l, l, a), DrawTextureParams { dest_size: Some(vec2(q.w * u, q.h * u)), rotation: (off * 0.075).clamp(-0.12, 0.12), ..Default::default() });
            }
            if hov {
                self.ui.hand = true;
                hit = Some(i);
            }
        }
        if let Some(i) = hit {
            let q = Rect::new(r.x, r.y - 6.0, r.w, r.h + 12.0);
            if self.ui.click(q) {
                if i == self.lobby_sel { *act = Some(self.play_act()) } else { self.pick_game(i) }
            }
        }
    }

    /// Name, record and progress of the card in front, and the way in.
    fn game_info(&mut self, r: Rect, full: bool, act: &mut Option<Act>) {
        let i = self.lobby_sel;
        let k = GameKind::ALL[i];
        let cx = r.center().x;
        // which of the three this is
        for j in 0..3 {
            let on = j == i;
            let dw = if on { 20.0 } else { 7.0 };
            let x = cx + (j as f32 - 1.0) * 22.0;
            self.ui.rrect(x - dw / 2.0, r.y, dw, 7.0, 3.5, if on { GILT2 } else { Color::new(1.0, 1.0, 1.0, 0.28) });
        }
        let mut y = r.y + 16.0;
        self.ui.text_c(k.name(), cx, y, 32.0, Weight::Semi, TEXT);
        // how to play, beside the name
        let hx = cx + self.ui.measure(k.name(), 32.0, Weight::Semi) / 2.0 + 8.0;
        if self.ui.button(Rect::new(hx, y - 2.0, 42.0, 42.0), "", Some(Icon::Help), Style::Ghost) {
            *act = Some(Act::Open(Modal::Help { kind: k, page: 0, pos: 0.0, first: false }));
        }
        y += 40.0;
        let s = self.prog.stats(k).clone();
        let line = if s.won == 0 {
            ["Build all four suits, Ace to King", "Clear the pyramid in pairs of 13", "Run up and down to clear the peaks"][i].to_string()
        } else {
            let mut v = vec![format!("{} won", fmt_num(s.won as i64))];
            if s.streak > 1 {
                v.push(format!("{} in a row", s.streak));
            }
            if let Some(t) = s.best_time {
                v.push(format!("best {}", fmt_time(t as f64)));
            }
            v.join("  ·  ")
        };
        self.ui.text_c(&line, cx, y, 14.5, Weight::Medium, Color::new(1.0, 1.0, 1.0, 0.72));
        y += 26.0;
        if full {
            let lv = self.prog.game_level(k);
            let bw = 250.0f32.min(r.w * 0.8);
            let x = cx - bw / 2.0;
            // (the level itself is on the card)
            let title = season::game_level_title(k, lv.level);
            self.ui.text(title.strip_prefix(k.name()).unwrap_or(&title).trim_start(), x, y, 13.0, Weight::Semi, rgba(ACCENT[i], 1.0));
            self.ui.text_r(&format!("{} / {} XP", fmt_num(lv.into as i64), fmt_num(lv.need as i64)), x + bw, y, 13.0, Weight::Medium, MUTED);
            self.bar(x, y + 20.0, bw, lv.into as f32 / lv.need.max(1) as f32, rgba(ACCENT[i], 1.0));
        }
        let bh = 54.0;
        let by = r.bottom() - bh;
        let gap = 10.0;
        let waiting = self.waiting();
        // the difficulty Play uses; tapping it changes that, and never starts a game
        let o = self.options(k);
        let lvl = o.level.label();
        let how = if k == GameKind::Klondike {
            if o.scoring == klondike::Scoring::Standard { format!("{lvl} · Draw {}", o.draw) } else { format!("Vegas · Draw {}", o.draw) }
        } else {
            lvl.to_string()
        };
        // (phones: more room for the longer label)
        let pw = (r.w - gap) * if r.w < 420.0 { 0.46 } else { 0.54 };
        // still too long (Grandmaster · Draw 3): the level alone
        let how = if self.ui.measure(&how, 17.0, Weight::Medium) + 30.0 > r.w - gap - pw - 28.0 { how.split(" · ").next().unwrap_or("").to_string() } else { how };
        if self.ui.button(Rect::new(r.x, by, pw, bh), if waiting { "Continue" } else { "Play" }, Some(Icon::Play), Style::Gold) {
            *act = Some(self.play_act());
        }
        let q = Rect::new(r.x + pw + gap, by, r.w - gap - pw, bh);
        self.ui.rrect(q.x, q.y, q.w, q.h, bh / 2.0, rgba(PANEL, 0.55));
        if self.ui.button(q, &how, Some(Icon::ChevD), Style::Glass) {
            *act = Some(Act::Open(Modal::Options(k)));
        }
    }

    // ---------- today ----------

    fn open_calendar(&self) -> Act {
        let d = self.today;
        Act::Open(Modal::Calendar { y: d.y, m: d.m, sel: d })
    }

    /// Challenges done this month, and how many there are.
    fn month_count(&self) -> (usize, usize) {
        let t = self.today;
        let all = t.days_in_month() as usize * season::CHALLENGES_PER_DAY;
        let done: usize = (1..=t.days_in_month()).map(|d| self.prog.challenges_done_on(&Date { y: t.y, m: t.m, d }.key())).sum();
        (done.min(all), all)
    }

    fn unlocked(&self) -> usize {
        ACHIEVEMENTS.iter().filter(|a| self.prog.achievements.contains_key(a.id)).count()
    }

    /// The locked victory that is closest to done.
    fn closest(&self) -> Option<(&'static Achievement, u32, u32)> {
        ACHIEVEMENTS
            .iter()
            .filter(|a| !self.prog.achievements.contains_key(a.id))
            .filter_map(|a| a.progress(&self.prog, self.today).map(|(have, need)| (a, have.min(need), need)))
            .max_by(|a, b| (a.1 as f32 / a.2.max(1) as f32).total_cmp(&(b.1 as f32 / b.2.max(1) as f32)).then(b.2.cmp(&a.2)))
    }

    /// Three rings: the day's challenges, the event, the victories.
    fn today_strip(&mut self, r: Rect, act: &mut Option<Act>) {
        let tk = self.today.key();
        let gap = 10.0;
        let cw = (r.w - 2.0 * gap) / 3.0;
        let ev = self.prog.event(&tk);
        let stage = self.prog.event_stage(&tk) as usize;
        let (done, all) = (self.prog.challenges_done_on(&tk), season::CHALLENGES_PER_DAY);
        let got = self.unlocked();
        let items = [
            (Icon::Calendar, "Daily", if done >= all { "All done".into() } else { format!("{done} of {all}") }, done as f32 / all as f32, "#ffcf6b"),
            (Icon::Crown, "Event", if stage >= ev.stages.len() { "Complete".into() } else { format!("Stage {} of {}", stage + 1, ev.stages.len()) }, stage as f32 / ev.stages.len().max(1) as f32, "#c9a4ff"),
            (Icon::Trophy, "Victories", format!("{got} of {}", ACHIEVEMENTS.len()), got as f32 / ACHIEVEMENTS.len() as f32, "#7fe0b4"),
        ];
        for (j, (icon, name, sub, frac, col)) in items.into_iter().enumerate() {
            let q = Rect::new(r.x + j as f32 * (cw + gap), r.y, cw, r.h);
            let hit = self.press(q);
            let rr = ((r.h - 62.0) / 2.0).min(r.h * 0.235).min(cw * 0.26);
            let c = vec2(q.center().x, q.y + 12.0 + rr);
            self.ring(c, rr, 4.5, frac, rgba(col, 1.0));
            self.ui.icon(icon, c.x - rr * 0.48, c.y - rr * 0.48, rr * 0.96, rgba(col, 1.0));
            let ty = q.bottom() - 40.0;
            self.ui.text_c(name, c.x, ty, 14.0, Weight::Semi, TEXT);
            let sub = self.fit(&sub, cw - 10.0, 12.0);
            self.ui.text_c(&sub, c.x, ty + 18.0, 12.0, Weight::Medium, MUTED);
            if hit {
                *act = Some(match j {
                    0 => self.open_calendar(),
                    1 if stage < ev.stages.len() => Act::Obj(ev.stages[stage].clone()),
                    1 => Act::Open(Modal::Achievements { tab: 5 }),
                    _ => Act::Open(Modal::Achievements { tab: 0 }),
                });
            }
        }
    }

    /// The month's challenges, with a mark where today falls.
    fn month_card(&mut self, r: Rect, act: &mut Option<Act>) {
        if self.press(r) {
            *act = Some(self.open_calendar());
        }
        let (done, all) = self.month_count();
        let t = self.today;
        let x = r.x + 18.0;
        let w = r.w - 36.0;
        let y = r.y + (r.h - 46.0) / 2.0;
        self.ui.text(&format!("{} challenges", t.month_name()), x, y, 14.5, Weight::Semi, TEXT);
        let pace = (t.d as usize * season::CHALLENGES_PER_DAY).min(all);
        let note = if done >= pace { format!("{done} of {all} · on pace") } else { format!("{done} of {all}") };
        self.ui.text_r(&note, x + w, y + 1.0, 12.5, Weight::Medium, if done >= pace { GILT2 } else { MUTED });
        self.bar(x, y + 32.0, w, done as f32 / all.max(1) as f32, rgba("#ffcf6b", 1.0));
        self.ui.rrect(x + w * pace as f32 / all.max(1) as f32 - 1.0, y + 28.0, 2.0, 14.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.65));
    }

    fn next_victory(&mut self, r: Rect, act: &mut Option<Act>) {
        if self.press(r) {
            *act = Some(Act::Open(Modal::Achievements { tab: 0 }));
        }
        let x = r.x + 18.0;
        let w = r.w - 36.0;
        let y = r.y + (r.h - 46.0) / 2.0;
        let Some((a, have, need)) = self.closest() else {
            self.ui.text("Every victory is yours", x, y + 12.0, 14.5, Weight::Semi, GILT2);
            return;
        };
        let count = format!("{} / {}", fmt_num(have as i64), fmt_num(need as i64));
        let cw = self.ui.measure(&count, 12.5, Weight::Medium);
        let name = self.fit(&format!("Next: {}", a.name), w - cw - 12.0, 14.5);
        self.ui.text(&name, x, y, 14.5, Weight::Semi, TEXT);
        self.ui.text_r(&count, x + w, y + 1.0, 12.5, Weight::Medium, MUTED);
        self.bar(x, y + 32.0, w, have as f32 / need.max(1) as f32, rgba("#7fe0b4", 1.0));
    }

    /// Wide screens: the player, the day's goals (each one tap away) and what's next.
    fn today_panel(&mut self, r: Rect, act: &mut Option<Act>) {
        let t = self.today;
        let tk = t.key();
        // who is playing
        let pr = Rect::new(r.x, r.y, r.w, 72.0);
        if self.press(pr) {
            *act = Some(Act::Players);
        }
        let name = self.fit(&self.player_name(), 220.0, 17.0);
        self.ui.text(&name, pr.x + 20.0, pr.y + 15.0, 17.0, Weight::Semi, TEXT);
        let wins: u32 = GameKind::ALL.iter().map(|&g| self.prog.stats(g).won).sum();
        self.ui.text(&format!("{} won · {} victories", fmt_num(wins as i64), self.unlocked()), pr.x + 20.0, pr.y + 39.0, 13.0, Weight::Medium, MUTED);
        self.ui.icon(Icon::ChevR, pr.right() - 34.0, pr.y + 27.0, 18.0, MUTED);

        let gap = 12.0;
        let small = 80.0;
        let mut left = r.h - pr.h - gap;
        // the smaller cards give way first when the window is short
        let month = left >= 520.0 + small;
        let next = left >= 428.0 + small;
        left -= if month { small + gap } else { 0.0 } + if next { small + gap } else { 0.0 };
        let rh = ((left - 164.0) / 3.0).clamp(54.0, 104.0);
        let main = Rect::new(r.x, pr.bottom() + gap, r.w, 164.0 + 3.0 * rh);
        self.panel(main, false);
        let (x, w) = (main.x + 18.0, main.w - 36.0);
        let mut y = main.y + 16.0;
        self.ui.text("Today", x, y, 21.0, Weight::Semi, TEXT);
        let cr = Rect::new(main.right() - 158.0, y - 6.0, 146.0, 36.0);
        if self.ui.button(cr, &format!("{} {}", t.month_name().chars().take(3).collect::<String>(), t.d), Some(Icon::Calendar), Style::Ghost) {
            *act = Some(self.open_calendar());
        }
        y += 40.0;
        // three challenges and the event share what height there is
        let day = self.prog.challenges(&tk);
        for o in &day {
            let ok = self.prog.challenge_done(&o.date, o.slot());
            let gi = kind_index(o.game);
            let q = Rect::new(main.x + 8.0, y, main.w - 16.0, rh - 4.0);
            let hov = !ok && self.ui.hover(q);
            if hov {
                self.ui.hand = true;
                self.ui.rrect(q.x, q.y, q.w, q.h, 14.0, Color::new(1.0, 1.0, 1.0, 0.07));
            }
            let c = vec2(x + 18.0, q.center().y);
            self.ring(c, 17.0, 3.0, if ok { 1.0 } else { 0.0 }, rgba(ACCENT[gi], 1.0));
            let icon = if ok { Icon::Check } else { [Icon::Suit(0), Icon::Pyramid, Icon::Peaks][gi] };
            self.ui.icon(icon, c.x - 9.0, c.y - 9.0, 18.0, rgba(ACCENT[gi], 1.0));
            let tag = if ok { "Done".to_string() } else if self.goal_in_progress(&o.id()) { "Continue".to_string() } else { format!("+{} XP", fmt_num(o.xp as i64)) };
            let room = w - 48.0 - 10.0 - self.ui.measure(&tag, 13.0, Weight::Semi);
            let mut title = o.title();
            if self.ui.measure(&title, 14.5, Weight::Semi) > room {
                title = title.replacen(" Challenge", "", 1);
            }
            let title = self.fit_in(&title, room, 14.5, Weight::Semi);
            // a long goal takes a second line where the row has the height
            let what = self.fit_lines(o.text, room, 12.5, Weight::Regular, if rh >= 64.0 { 2 } else { 1 });
            let up = (what.len() - 1) as f32 * 8.0;
            self.ui.text(&title, x + 48.0, c.y - 19.0 - up, 14.5, Weight::Semi, if ok { MUTED } else { TEXT });
            for (i, l) in what.iter().enumerate() {
                self.ui.text(l, x + 48.0, c.y + 2.0 - up + i as f32 * 16.0, 12.5, Weight::Regular, MUTED);
            }
            self.ui.text_r(&tag, x + w, c.y - 8.0, 13.0, Weight::Semi, GILT2);
            if hov && self.ui.click(q) {
                *act = Some(Act::Obj(o.clone()));
            }
            y += rh;
        }
        // the event: its stages as steps on a line
        self.ui.rect(x, y + 4.0, w, 1.0, Color::new(1.0, 1.0, 1.0, 0.10));
        let ev = self.prog.event(&tk);
        let stage = self.prog.event_stage(&tk) as usize;
        let n = ev.stages.len();
        let q = Rect::new(main.x + 8.0, y + 10.0, main.w - 16.0, main.bottom() - y - 18.0);
        let hov = self.ui.hover(q);
        if hov {
            self.ui.hand = true;
            self.ui.rrect(q.x, q.y, q.w, q.h, 14.0, Color::new(1.0, 1.0, 1.0, 0.07));
        }
        let violet = rgba("#c9a4ff", 1.0);
        let ty = q.y + 10.0;
        self.ui.icon(Icon::Crown, x, ty - 1.0, 18.0, violet);
        let nm = self.fit(ev.name, w - 120.0, 14.5);
        self.ui.text(&nm, x + 28.0, ty, 14.5, Weight::Semi, TEXT);
        let going = ev.stages.get(stage).is_some_and(|o| self.goal_in_progress(&o.id()));
        let go = if stage >= n { "Complete".to_string() } else { format!("{} stage {}", if going { "Continue" } else { "Play" }, stage + 1) };
        self.ui.text_r(&go, x + w, ty + 1.0, 13.0, Weight::Semi, if stage >= n { GILT2 } else { violet });
        let sy = (ty + 46.0).min(q.bottom() - 16.0);
        for j in 0..n {
            let sx = x + 14.0 + (w - 28.0) * j as f32 / (n.max(2) - 1) as f32;
            if j + 1 < n {
                let ex = x + 14.0 + (w - 28.0) * (j + 1) as f32 / (n.max(2) - 1) as f32;
                self.ui.rect(sx, sy - 1.5, ex - sx, 3.0, if j < stage { violet } else { Color::new(1.0, 1.0, 1.0, 0.15) });
            }
        }
        for (j, o) in ev.stages.iter().enumerate() {
            let sx = x + 14.0 + (w - 28.0) * j as f32 / (n.max(2) - 1) as f32;
            let gi = kind_index(o.game);
            self.ui.circle(sx, sy, 15.0, if j == stage { violet } else { rgba("#39435a", 1.0) });
            self.ui.circle(sx, sy, 13.0, if j < stage { violet } else { rgba("#121a2a", 1.0) });
            let icon = if j < stage { Icon::Check } else { [Icon::Suit(0), Icon::Pyramid, Icon::Peaks][gi] };
            self.ui.icon(icon, sx - 7.0, sy - 7.0, 14.0, if j < stage { INK } else if j == stage { WHITE } else { MUTED });
        }
        if hov && self.ui.click(q) {
            *act = Some(if stage < n { Act::Obj(ev.stages[stage].clone()) } else { Act::Open(Modal::Achievements { tab: 5 }) });
        }
        let mut y = main.bottom() + gap;
        if next {
            self.next_victory(Rect::new(r.x, y, r.w, small), act);
            y += small + gap;
        }
        if month {
            self.month_card(Rect::new(r.x, y, r.w, small), act);
        }
    }

    // ---------- getting around ----------

    fn player_chip(&mut self, right: f32, cy: f32, r: f32, act: &mut Option<Act>) {
        let name = self.fit(&self.player_name(), 104.0, 14.0);
        let nw = self.ui.measure(&name, 14.0, Weight::Semi);
        let q = Rect::new(right - nw - 40.0, cy - r - 2.0, nw + 40.0, 2.0 * r + 4.0);
        let hov = self.ui.hover(q);
        self.ui.plate(q, q.h / 2.0, 1.0, hov);
        self.ui.text(&name, q.x + 20.0, cy - 9.0, 14.0, Weight::Semi, TEXT);
        if hov {
            self.ui.hand = true;
        }
        if self.ui.click(q) {
            *act = Some(Act::Players);
        }
    }

    fn nav_items(&self) -> Vec<(Icon, &'static str, Option<Act>)> {
        vec![
            (Icon::Suit(0), "Play", None),
            (Icon::Calendar, "Daily", Some(self.open_calendar())),
            (Icon::Trophy, "Victories", Some(Act::Open(Modal::Achievements { tab: 0 }))),
            (Icon::Chart, "Stats", Some(Act::Open(Modal::Stats))),
        ]
    }

    /// One stop of the bar or rail: an icon over its name; the current one sits in a pill.
    fn nav_item(&mut self, q: Rect, icon: Icon, name: &str, here: bool, label: bool) -> bool {
        let hov = self.ui.hover(q) && !here;
        let c = q.center();
        let iy = if label { c.y - 12.0 } else { c.y };
        let (pw, ph) = (56.0f32.min(q.w - 6.0), 32.0);
        if here {
            self.ui.piece(Piece::GOLD, Rect::new(c.x - pw / 2.0, iy - ph / 2.0, pw, ph), ph / 2.0, WHITE);
        } else if hov {
            self.ui.hand = true;
            self.ui.rrect(c.x - pw / 2.0, iy - ph / 2.0, pw, ph, ph / 2.0, Color::new(1.0, 1.0, 1.0, 0.10));
        }
        self.ui.icon(icon, c.x - 11.0, iy - 11.0, 22.0, if here { INK } else { TEXT });
        if label {
            self.ui.text_c(name, c.x, iy + ph / 2.0 + 4.0, 12.5, if here { Weight::Semi } else { Weight::Medium }, if here { GILT2 } else { MUTED });
        }
        self.ui.click(q)
    }

    fn nav_bar(&mut self, r: Rect, act: &mut Option<Act>) {
        self.panel(r, false);
        let mut v = self.nav_items();
        v.push((Icon::Dots, "More", Some(Act::Open(Modal::Menu { in_game: false }))));
        let cw = (r.w - 12.0) / v.len() as f32;
        for (j, (icon, name, a)) in v.into_iter().enumerate() {
            if self.nav_item(Rect::new(r.x + 6.0 + j as f32 * cw, r.y, cw, r.h), icon, name, a.is_none(), true) && a.is_some() {
                *act = a;
            }
        }
    }

    fn nav_rail(&mut self, r: Rect, small: bool, act: &mut Option<Act>) {
        self.panel(r, false);
        let ih = if small { ((r.h - 12.0) / 7.0).min(56.0) } else { 72.0 };
        let mut y = r.y + if small { 6.0 } else { 14.0 };
        let label = !small;
        let mut v = self.nav_items();
        v.push((Icon::Gear, "Settings", Some(Act::Open(Modal::Settings { tab: 0, confirm_reset: false }))));
        for (icon, name, a) in v {
            if self.nav_item(Rect::new(r.x, y, r.w, ih), icon, name, a.is_none(), label) && a.is_some() {
                *act = a;
            }
            y += ih;
        }
        // at the foot: things that switch at once
        let sound = self.prog.settings.sound;
        let mut foot = vec![(if sound { Icon::Sound } else { Icon::Mute }, "Sound", Act::ToggleSound)];
        if small {
            foot.push((Icon::Player, "Players", Act::Players));
        } else if crate::web::can_fullscreen() && r.h > 620.0 {
            foot.push((Icon::Expand, "Full screen", Act::Fullscreen));
        }
        if !small && crate::web::can_install() && r.h > 660.0 {
            foot.insert(0, (Icon::Download, "Install", Act::Install));
        }
        let mut fy = r.bottom() - 8.0 - ih * foot.len() as f32;
        for (icon, name, a) in foot {
            if fy >= y - 1.0 && self.nav_item(Rect::new(r.x, fy, r.w, ih), icon, name, false, label) {
                *act = Some(a);
            }
            fy += ih;
        }
    }

    /// Everything else, as a sheet of buttons that rises from the bottom.
    pub(crate) fn more_sheet(&mut self, in_game: bool) -> (Option<Act>, bool) {
        let (sw, sh) = (self.ui.w, self.ui.h);
        let t = if self.prog.settings.reduce_motion { 1.0 } else { ((self.now - self.modal_t) / 0.24).clamp(0.0, 1.0) as f32 };
        let e = 1.0 - (1.0 - t).powi(3);
        self.ui.rect(0.0, 0.0, sw, sh, Color::new(0.0, 0.01, 0.03, 0.58 * e));
        let sound = self.prog.settings.sound;
        let mut v: Vec<(Icon, String, Option<usize>, Act)> = vec![];
        if in_game {
            if let Some(kind) = self.play.as_ref().map(|p| p.kind()) {
                v.push((Icon::Help, "How to play".into(), None, Act::Open(Modal::Help { kind, page: 0, pos: 0.0, first: false })));
            }
            v.push((Icon::Grid, "Home".into(), None, Act::Home));
            v.push((Icon::Calendar, "Daily".into(), None, self.open_calendar()));
            v.push((Icon::Trophy, "Victories".into(), None, Act::Open(Modal::Achievements { tab: 0 })));
            for (i, k) in GameKind::ALL.into_iter().enumerate() {
                v.push(([Icon::Suit(0), Icon::Pyramid, Icon::Peaks][i], format!("New {}", k.name()), Some(i), Act::Open(Modal::NewGame(k))));
            }
        }
        v.push((Icon::Chart, "Statistics".into(), None, Act::Open(Modal::Stats)));
        v.push((Icon::Player, self.player_name(), None, Act::Players));
        v.push((Icon::Gear, "Settings".into(), None, Act::Open(Modal::Settings { tab: 0, confirm_reset: false })));
        v.push((if sound { Icon::Sound } else { Icon::Mute }, if sound { "Sound on" } else { "Sound off" }.into(), None, Act::ToggleSound));
        if crate::web::can_install() {
            v.push((Icon::Download, "Install".into(), None, Act::Install));
        }
        if crate::web::can_fullscreen() {
            v.push((Icon::Expand, if self.fullscreen { "Leave full screen" } else { "Full screen" }.into(), None, Act::Fullscreen));
        }
        let low = sh < 560.0;
        let cols = if low { 6 } else { 3 };
        let pw = (sw - 20.0).min(if low { 720.0 } else { 460.0 });
        let rows = v.len().div_ceil(cols);
        let (head, gap) = (58.0, 10.0);
        // (a little lower where the rows would not fit)
        let th = (if low { 82.0f32 } else { 92.0 }).min((sh - 20.0 - head - 34.0) / rows as f32 - gap);
        let ph = head + rows as f32 * (th + gap) + 34.0;
        let p = Rect::new((sw - pw) / 2.0, sh - (ph + 10.0) * e, pw, ph);
        self.ui.plate(p, 26.0, 1.0, false);
        self.ui.rrect(p.center().x - 20.0, p.y + 8.0, 40.0, 4.0, 2.0, Color::new(1.0, 1.0, 1.0, 0.25));
        self.ui.text("More", p.x + 22.0, p.y + 22.0, 20.0, Weight::Semi, TEXT);
        let mut close = self.ui.button(Rect::new(p.right() - 52.0, p.y + 14.0, 40.0, 40.0), "", Some(Icon::Close), Style::Ghost);
        let mut act = None;
        let cw = (p.w - 28.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        for (j, (icon, name, game, a)) in v.into_iter().enumerate() {
            let q = Rect::new(p.x + 14.0 + (j % cols) as f32 * (cw + gap), p.y + head + (j / cols) as f32 * (th + gap), cw, th);
            let hov = self.ui.hover(q);
            if hov {
                self.ui.hand = true;
            }
            self.ui.rrect(q.x, q.y, q.w, q.h, 18.0, Color::new(1.0, 1.0, 1.0, if hov { 0.13 } else { 0.06 }));
            self.ui.rrect_line(q.x, q.y, q.w, q.h, 18.0, 1.0, if hov { rgba("#e8c877", 0.6) } else { Color::new(1.0, 1.0, 1.0, 0.09) });
            let c = q.center();
            self.ui.icon(icon, c.x - 14.0, q.y + th * 0.18, 28.0, game.map_or(GILT2, |i| rgba(ACCENT[i], 1.0)));
            // small phones: a slightly smaller name rather than a cut-off one
            let fs = (13.5 * (cw - 8.0) / self.ui.measure(&name, 13.5, Weight::Medium)).clamp(11.5, 13.5);
            let name = self.fit(&name, cw - 6.0, fs);
            self.ui.text_c(&name, c.x, q.y + th * 0.64, fs, Weight::Medium, TEXT);
            if self.ui.click(q) {
                act = Some(a);
            }
        }
        self.ui.text_c(&format!("T&S Solitaire Trio {}", env!("CARGO_PKG_VERSION")), p.center().x, p.bottom() - 26.0, 12.0, Weight::Medium, Color::new(1.0, 1.0, 1.0, 0.38));
        if self.ui.released && !p.contains(self.ui.mouse) && !p.contains(self.ui.press_at) && self.ui.press_id > self.modal_press {
            close = true;
        }
        (act, close)
    }
}
