//! The per-frame loop, the card table (drawing, taps, drags), toasts,
//! confetti, the shuffle loader and the scripted self-test.

use crate::app::*;
use crate::art::{self, Icon};
use crate::layout::{self, Loc, SlotIcon, SlotKind};
use crate::sound::Sfx;
use crate::ui::*;
use tstrio_core::cards::{rank, Card};
use tstrio_core::{klondike, pyramid, tripeaks, Difficulty, Game, GameKind, Move};
use macroquad::prelude::*;

/// Saves the window as a PNG (opaque, whatever the framebuffer's alpha says).
fn save_png(path: &str) {
    let mut img = get_screen_data();
    for px in img.bytes.chunks_exact_mut(4) {
        px[3] = 255;
    }
    img.export_png(path);
}

/// Foil flashes bright when it turns to the light and dark when it turns away.
fn foil(c: Color, rot: f32) -> Color {
    let l = (rot * 2.0 + 0.6).cos();
    if l > 0.0 { lerp_c(c, WHITE, l.powi(4) * 0.8) } else { lerp_c(c, Color::new(0.1, 0.06, 0.0, 1.0), -l * 0.4) }
}

fn hint_pulse(t: f64) -> f32 {
    let t = t as f32;
    let fade = (1.0 - ((t - 1.3) / 0.4).max(0.0)).clamp(0.0, 1.0);
    (0.55 + 0.45 * (t * 9.0).sin().abs()) * fade
}

impl App {
    pub async fn frame(&mut self) {
        self.now = get_time();
        self.load_sounds().await;
        let blocking = self.modal.is_some() || self.pending.is_some() || self.intro.is_some();
        self.ui.begin(blocking);
        if self.ui.w <= 1.0 || self.ui.h <= 1.0 {
            return;
        }
        crate::work::collect();
        self.poll_pending();
        self.help_clock();
        self.run_solver();
        self.run_events();
        self.keys();
        self.draw_felt();

        if !self.home && self.play.is_some() {
            self.update_geometry();
            self.ensure_cards();
            self.table_input();
            self.update_views();
            self.draw_table();
            self.finish_button();
            self.hud();
        } else {
            self.ensure_cards();
            self.home_screen();
        }
        self.ui.layer = Layer::Modal;
        self.draw_modal();
        self.ui.layer = Layer::Base;
        self.draw_confetti();
        self.draw_toasts();
        self.draw_loader();
        self.draw_intro();
        if self.ui.sounds_clicked {
            self.sfx(Sfx::Button);
        }
        use macroquad::miniquad::{window::set_mouse_cursor, CursorIcon};
        set_mouse_cursor(if self.ui.hand { CursorIcon::Pointer } else { CursorIcon::Default });
        self.run_script();
        self.rest();
    }

    fn draw_felt(&mut self) {
        let key = self.prog.settings.felt.clone();
        if self.felt.as_ref().is_none_or(|(k, _)| *k != key) {
            self.felt = Some((key.clone(), art::texture(&art::felt_svg(&key), 512, 512)));
        }
        clear_background(BLACK);
        let (_, t) = self.felt.as_ref().unwrap();
        draw_texture_ex(t, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(crate::ui::screen_px()), ..Default::default() });
        self.ui.tile(&self.ui.mat.felt, Rect::new(0.0, 0.0, self.ui.w, self.ui.h), 400.0, WHITE);
    }

    fn keys(&mut self) {
        if self.intro.is_some() {
            return; // the intro takes the first key itself
        }
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl) || is_key_down(KeyCode::LeftSuper) || is_key_down(KeyCode::RightSuper);
        // F11; on a Mac (where F11 shows the desktop) the usual Ctrl+Cmd+F
        let mac_fs = cfg!(target_os = "macos")
            && (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl))
            && (is_key_down(KeyCode::LeftSuper) || is_key_down(KeyCode::RightSuper))
            && is_key_pressed(KeyCode::F);
        if is_key_pressed(KeyCode::F11) || mac_fs {
            self.fullscreen = !self.fullscreen;
            set_fullscreen(self.fullscreen);
        }
        if is_key_pressed(KeyCode::Escape) {
            if let Some(Modal::Grand(w)) = &self.modal {
                let w = w.clone();
                self.collect_grand(w);
            } else if self.modal.is_some() {
                self.close_modal();
            } else if !self.home && self.play.is_some() {
                self.go_home();
            } else if self.fullscreen {
                self.fullscreen = false;
                set_fullscreen(false);
            }
            return;
        }
        if is_key_pressed(KeyCode::F1) && self.modal.is_none() && self.pending.is_none() && self.intro.is_none() {
            let k = self.play.as_ref().filter(|_| !self.home).map_or(GameKind::ALL[self.lobby_sel], |p| p.kind());
            self.open_help(k, false);
            return;
        }
        if self.modal.is_some() || self.pending.is_some() || self.home || self.play.is_none() {
            return;
        }
        if ctrl && is_key_pressed(KeyCode::Z) {
            if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                if self.play.as_ref().is_some_and(|p| p.can_restart()) {
                    self.restart();
                }
            } else {
                self.undo();
            }
        } else if is_key_pressed(KeyCode::H) {
            self.hint();
        } else if is_key_pressed(KeyCode::A) {
            self.finish_game();
        } else if is_key_pressed(KeyCode::N) && self.guided() {
            let k = self.play.as_ref().map_or(GameKind::Klondike, |p| p.kind());
            self.open_modal(Modal::NewGame(k));
        } else if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
            self.tap_stock();
        }
    }

    fn reject(&mut self, id: Option<u8>) {
        self.sfx(Sfx::Invalid);
        let now = self.now;
        if let (Some(id), Some(p)) = (id, self.play.as_mut()) {
            p.shake = Some((id, now));
        }
    }

    fn tap_card(&mut self, id: u8, loc: Loc) {
        let Some(p) = &self.play else { return };
        match &p.game {
            Game::Klondike(st) => {
                let Some(from) = layout::k_from(loc) else { return };
                match klondike::best_move_for(st, from) {
                    Some(mv) => {
                        self.do_move(Move::K(mv), false, false);
                    }
                    None => self.reject(Some(id)),
                }
            }
            Game::Pyramid(st) => {
                let r = match loc {
                    Loc::Pyr(pos) => pyramid::Ref::Pyr(pos),
                    Loc::PWaste => pyramid::Ref::Waste,
                    Loc::PStock => pyramid::Ref::Stock,
                    _ => return,
                };
                let avail = match r {
                    pyramid::Ref::Pyr(_) => pyramid::is_legal(st, &pyramid::Move::King(r)) || pyramid::is_available(st, r),
                    pyramid::Ref::Waste | pyramid::Ref::Stock => true,
                };
                if !avail {
                    self.reject(Some(id));
                    return;
                }
                if rank(id as Card) == 13 {
                    self.do_move(Move::P(pyramid::Move::King(r)), false, false);
                    return;
                }
                let sel = p.sel;
                if sel.is_some_and(|(sid, _)| sid == id) {
                    self.play.as_mut().unwrap().sel = None;
                    return;
                }
                if let Some((_, sref)) = sel {
                    let mv = pyramid::Move::Pair(sref, r);
                    if pyramid::is_legal(st, &mv) {
                        self.do_move(Move::P(mv), false, false);
                        return;
                    }
                    self.reject(Some(id));
                }
                self.play.as_mut().unwrap().sel = Some((id, r));
                self.sfx(Sfx::Select);
            }
            Game::Tripeaks(_) => {
                if let Loc::Peak(pos) = loc {
                    let mv = Move::T(tripeaks::Move::Play(pos));
                    if p.game.is_legal(&mv) {
                        self.do_move(mv, false, false);
                    } else {
                        self.reject(Some(id));
                    }
                }
            }
        }
    }

    /// The topmost card under a point (logical pixels).
    fn card_at(&self, pt: Vec2) -> Option<u8> {
        let (w, h) = (self.geo.w, self.geo.h);
        let mut order: Vec<usize> = (0..52).collect();
        order.sort_by_key(|&i| self.views[i].z);
        order
            .into_iter()
            .rev()
            .find(|&i| {
                let v = self.views[i].cur;
                pt.x >= v.x && pt.x <= v.x + w && pt.y >= v.y && pt.y <= v.y + h
            })
            .map(|i| i as u8)
    }

    fn finish_rect(&self) -> Rect {
        let k = if self.prog.settings.easy_read { 1.2 } else { 1.0 };
        let (w, h) = (212.0 * k, 50.0 * k);
        let y = self.ui.h - tool_bar_h(self.ui.w, self.ui.h) - h - 14.0;
        // in the middle, or to the side the columns leave free
        let clear = |x: f32| self.views.iter().all(|v| v.target.x > x + w + 6.0 || v.target.x + self.geo.w < x - 6.0 || v.target.y + self.geo.h < y - 6.0);
        let mid = (self.ui.w - w) / 2.0;
        let x = [0.0, 0.5, -0.5, 1.0, -1.0].into_iter().map(|k| mid + k * (mid - 14.0 - self.geo.side).max(0.0)).find(|&x| clear(x)).unwrap_or(mid);
        Rect::new(x, y, w, h)
    }

    /// Klondike with every card face up: says so once, and offers to play the rest.
    fn finish_button(&mut self) {
        if !self.can_finish() {
            return;
        }
        let p = self.play.as_mut().unwrap();
        if !p.finish_told && self.modal.is_none() {
            p.finish_told = true;
            self.toast(Icon::Play, "Every card is face up", "Tap Auto-complete to finish, or play on.", true, false);
            self.sfx(Sfx::Hint);
        }
        let r = self.finish_rect();
        let a = if self.prog.settings.reduce_motion { 0.8 } else { 0.55 + 0.35 * (self.now * 3.0).sin() as f32 };
        self.ui.glow(r, r.h / 2.0, with_alpha(GILT2, a));
        if self.ui.button(r, "Auto-complete", Some(Icon::Play), Style::Gold) {
            self.finish_game();
        }
    }

    fn table_input(&mut self) {
        // (the Auto-complete button takes its own clicks)
        if self.drag.is_none() && self.finish_rect().contains(self.ui.mouse) && self.can_finish() {
            return;
        }
        if !self.ui.live() {
            return;
        }
        let m = self.ui.mouse;
        let Some(p) = &self.play else { return };
        if p.finished || p.auto || self.now < self.celebrating_until {
            self.drag = None;
            return;
        }
        // the bottom toolbar takes its own clicks
        if self.ui.pressed && m.y > self.table_y && m.y < self.ui.h - tool_bar_h(self.ui.w, self.ui.h) {
            match self.card_at(m) {
                None => {
                    let (_, slots) = layout::layout(&p.game, &self.geo);
                    // Pyramid draws from its button; the other games from the stock slot
                    let pyr = matches!(p.game, Game::Pyramid(_));
                    let hit = slots.iter().any(|s| match s.kind {
                        SlotKind::DrawButton => self.draw_button_rect(s).contains(m),
                        SlotKind::Stock if !pyr => Rect::new(s.x, s.y + self.table_y, self.geo.w, self.geo.h).contains(m),
                        _ => false,
                    });
                    if hit {
                        self.tap_stock();
                    }
                }
                Some(id) => {
                    let Some(loc) = layout::locate(&p.game, id) else { return };
                    if loc == Loc::Stock {
                        self.tap_stock();
                        return;
                    }
                    let mut d = Drag { id, loc, cards: vec![], start: vec![], press: m, active: false, delta: Vec2::ZERO };
                    if let (Game::Klondike(st), Some(from)) = (&p.game, layout::k_from(loc)) {
                        if let Some(cs) = klondike::pickup(st, from) {
                            d.start = cs.iter().map(|&c| self.views[c as usize].cur).collect();
                            d.cards = cs;
                        }
                    }
                    self.drag = Some(d);
                }
            }
        }
        let mut picked = false;
        if let Some(d) = &mut self.drag {
            d.delta = m - d.press;
            if !d.active && !d.cards.is_empty() && d.delta.length() >= 6.0 && self.ui.down {
                d.active = true;
                picked = true;
            }
        }
        if picked {
            self.sfx(Sfx::Pick);
        }
        if self.ui.released {
            let Some(d) = self.drag.take() else { return };
            if !d.active {
                self.tap_card(d.id, d.loc);
                return;
            }
            let dropped: Vec<Vis> = d.start.iter().map(|s| Vis { x: s.x + d.delta.x, y: s.y + d.delta.y, ..*s }).collect();
            if let (Some(to), Some(from)) = (self.drop_target(&d), layout::k_from(d.loc)) {
                let mv = Move::K(klondike::Move::Move { from, to });
                if self.play.as_ref().unwrap().game.is_legal(&mv) {
                    // settle from where the cards were let go
                    for (i, &c) in d.cards.iter().enumerate() {
                        self.views[c as usize].cur = dropped[i];
                    }
                    self.do_move(mv, false, false);
                    return;
                }
            }
            self.sfx(Sfx::Invalid);
            let dur = self.motion();
            for (i, &c) in d.cards.iter().enumerate() {
                let now = self.now;
                let v = &mut self.views[c as usize];
                v.cur = dropped[i];
                v.anim = Some(Anim { from: dropped[i], to: v.target, t0: now, dur, glide: false });
            }
        }
    }

    fn drop_target(&self, d: &Drag) -> Option<klondike::To> {
        let Game::Klondike(st) = &self.play.as_ref()?.game else { return None };
        let g = &self.geo;
        let s = d.start[0];
        let r = Rect::new(s.x + d.delta.x, s.y + d.delta.y, g.w, g.h);
        let overlap = |b: Rect| (r.right().min(b.right()) - r.x.max(b.x)).max(0.0) * (r.bottom().min(b.bottom()) - r.y.max(b.y)).max(0.0);
        let mut best = None;
        let mut best_a = 0.0;
        for i in 0..7 {
            if matches!(d.loc, Loc::KTab(j, _) if j == i) {
                continue;
            }
            let y = st.tableau[i].last().map_or(g.tab_y + self.table_y, |&c| self.views[c as usize].target.y);
            let a = overlap(Rect::new(g.col_x(i), y, g.w, g.h));
            if a > best_a {
                best_a = a;
                best = Some(klondike::To::Tab(i));
            }
        }
        if d.cards.len() == 1 {
            for f in 0..4 {
                let a = overlap(Rect::new(g.top_x(g.found_col(f)), g.top_y + self.table_y, g.w, g.h));
                if a > best_a {
                    best_a = a;
                    best = Some(klondike::To::Found);
                }
            }
        }
        best
    }

    // ---------- drawing ----------

    /// One card at (x, y), `w` wide, rotated `rot` degrees; `face` 0 = back, 1 = face.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_card_tex(&self, id: u8, x: f32, y: f32, w: f32, rot: f32, face: f32, lift: f32, alpha: f32) {
        let Some(cs) = &self.cards else { return };
        let u = self.ui.u;
        let h = w * 1.4;
        let sx = (face * std::f32::consts::PI).cos().abs().max(0.02);
        let at = if face > 0.5 { cs.face_at(id as usize) } else { cs.back_at() };
        let cx = x + w / 2.0;
        let cy = y + h / 2.0 - lift;
        // the higher the card, the wider, softer and further off its shadow
        let grow = 1.0 + lift * 0.006;
        let sw = w * 330.0 / 250.0 * sx * grow;
        let sh = h * 430.0 / 350.0 * grow;
        let so = 1.0 + lift * 1.15;
        draw_texture_ex(
            &cs.sheet,
            (cx - sw / 2.0 + lift * 0.35) * u,
            (cy - sh / 2.0 + so) * u,
            Color::new(1.0, 1.0, 1.0, alpha * (0.66 - lift * 0.012).max(0.35)),
            DrawTextureParams { dest_size: Some(vec2(sw * u, sh * u)), source: Some(cs.shadow_at()), rotation: rot.to_radians(), ..Default::default() },
        );
        let dw = w * sx;
        let snap = rot == 0.0 && sx > 0.999;
        let (px, py) = ((cx - dw / 2.0) * u, (cy - h / 2.0) * u);
        // a card turning over darkens as it stands on edge
        let l = 0.62 + 0.38 * sx;
        draw_texture_ex(
            &cs.sheet,
            if snap { px.round() } else { px },
            if snap { py.round() } else { py },
            Color::new(l, l, l, alpha),
            DrawTextureParams { dest_size: Some(vec2(dw * u, h * u)), source: Some(at), rotation: rot.to_radians(), ..Default::default() },
        );
    }

    /// Pyramid's draw button: a square between the stock and the waste (screen pixels).
    fn draw_button_rect(&self, s: &layout::Slot) -> Rect {
        let g = self.geo;
        let bw = g.w * 0.75;
        Rect::new(s.x, s.y + self.table_y + (g.h - bw) / 2.0, bw, bw)
    }

    /// The Pyramid pairs chart (K, Q A, J 2, 10 3, 9 4, 8 5, 7 6) in the top-right corner
    /// of the table, shrunk if needed so it stays clear of the pyramid. `sel` lights the
    /// row of the selected card.
    fn pairs_chart(&self, sel: Option<usize>) {
        const ROWS: [(&str, &str); 7] = [("K", ""), ("Q", "A"), ("J", "2"), ("10", "3"), ("9", "4"), ("8", "5"), ("7", "6")];
        let Some(p) = &self.play else { return };
        let Game::Pyramid(st) = &p.game else { return };
        let g = self.geo;
        let cards: Vec<Rect> = (0..28).filter(|&i| !st.removed[i]).map(|i| {
            let v = self.views[st.pyr[i] as usize].target;
            Rect::new(v.x, v.y, g.w, g.h)
        }).collect();
        let w = self.ui.w;
        let margin = if w < 640.0 { 6.0 } else { 12.0 };
        let top = self.table_y + margin;
        let mut rh = if w < 640.0 { 19.0 } else { 24.0 };
        let rect_for = |rh: f32| {
            let pw = rh * 2.9;
            Rect::new(w - g.side - margin - pw, top, pw, rh * 7.0 + rh * 0.5)
        };
        while rh > 13.0 && cards.iter().any(|c| c.overlaps(&rect_for(rh))) {
            rh -= 1.0;
        }
        let r = rect_for(rh);
        let rad = rh * 0.35;
        self.ui.rrect(r.x, r.y, r.w, r.h, rad, Color::new(0.0, 0.05, 0.03, 0.45));
        self.ui.rrect_line(r.x, r.y, r.w, r.h, rad, 1.5, Color::new(1.0, 1.0, 1.0, 0.35));
        let fs = rh * 0.68;
        let y0 = r.y + rh * 0.25;
        for (i, (a, b)) in ROWS.iter().enumerate() {
            let y = y0 + i as f32 * rh;
            if sel == Some(i) {
                self.ui.rrect(r.x + 3.0, y + 1.0, r.w - 6.0, rh - 2.0, rad * 0.6, with_alpha(GILT, 0.30));
            }
            if i > 0 {
                self.ui.rect(r.x + rh * 0.35, y, r.w - rh * 0.7, 1.0, Color::new(1.0, 1.0, 1.0, 0.28));
            }
            let col = if sel == Some(i) { GILT2 } else { WHITE };
            let ty = y + (rh - fs * 1.25) / 2.0;
            if b.is_empty() {
                self.ui.text_c(a, r.x + r.w / 2.0, ty, fs, Weight::Medium, col);
            } else {
                self.ui.text_c(a, r.x + r.w * 0.3, ty, fs, Weight::Medium, col);
                self.ui.text_c(b, r.x + r.w * 0.7, ty, fs, Weight::Medium, col);
            }
        }
    }

    fn draw_table(&mut self) {
        let Some(p) = &self.play else { return };
        let g = self.geo;
        let ty = self.table_y;
        let (_, slots) = layout::layout(&p.game, &g);
        let r = g.w * 0.07;
        // Pyramid and TriPeaks: a darker band behind the stock and waste row
        if !matches!(p.game, Game::Klondike(_)) {
            if let Some(st) = slots.iter().find(|s| s.kind == SlotKind::Stock) {
                let pad = (g.h * 0.12).max(8.0);
                let label = slots.iter().any(|s| !s.label.is_empty());
                let by = st.y + ty - pad;
                let bh = g.h + 2.0 * pad + if label { 16.0 } else { 0.0 };
                let w = self.ui.w;
                let bh = bh.min(self.ui.h - tool_bar_h(w, self.ui.h) - by);
                self.ui.rect(0.0, by, w, bh, Color::new(0.0, 0.0, 0.0, 0.20));
                self.ui.rect(0.0, by, w, 1.0, Color::new(0.0, 0.0, 0.0, 0.18));
                self.ui.rect(0.0, by + bh - 1.0, w, 1.0, Color::new(1.0, 1.0, 1.0, 0.06));
            }
        }
        // Pyramid: the pairs that make 13, as a small chart in the table's top-right corner
        if matches!(p.game, Game::Pyramid(_)) {
            let sel_row = p.sel.map(|(id, _)| {
                let r = rank(id as Card) as usize;
                if r == 13 { 0 } else { r.min(13 - r) }
            });
            self.pairs_chart(sel_row);
        }
        for s in &slots {
            let (x, y) = (s.x, s.y + ty);
            if s.kind == SlotKind::DrawButton {
                let b = self.draw_button_rect(s);
                let on = s.icon != SlotIcon::Empty;
                let hov = on && self.ui.hover(b);
                if hov {
                    self.ui.hand = true;
                }
                let br = b.w * 0.12;
                self.ui.rrect(b.x, b.y, b.w, b.h, br, Color::new(1.0, 1.0, 1.0, if hov { 0.10 } else { 0.04 }));
                self.ui.rrect_line(b.x, b.y, b.w, b.h, br, 2.0, Color::new(1.0, 1.0, 1.0, if on { 0.55 } else { 0.18 }));
                let isz = b.w * 0.62;
                let icon = match s.icon {
                    SlotIcon::Recycle => Icon::Recycle,
                    SlotIcon::Empty => Icon::None,
                    SlotIcon::Blank => Icon::Deal,
                };
                self.ui.icon(icon, b.x + (b.w - isz) / 2.0, b.y + (b.h - isz) / 2.0, isz, Color::new(1.0, 1.0, 1.0, if on { 0.92 } else { 0.3 }));
                if !s.label.is_empty() {
                    let fs = (g.w * 0.14).clamp(11.0, 14.0);
                    self.ui.text_c(&s.label, b.x + b.w / 2.0, y + g.h + 6.0, fs, Weight::Medium, Color::new(1.0, 1.0, 1.0, 0.72));
                }
                continue;
            }
            if s.kind == SlotKind::Stock && matches!(p.game, Game::Pyramid(_)) {
                // an empty face-up stock: just an outline
                self.ui.rrect_line(x, y, g.w, g.h, r, 1.5, Color::new(1.0, 1.0, 1.0, 0.12));
                continue;
            }
            if s.kind == SlotKind::Waste && matches!(p.game, Game::Pyramid(_)) {
                // the waste: a lit outline, ready for the next card
                self.ui.rrect(x, y, g.w, g.h, r, Color::new(0.0, 0.0, 0.0, 0.12));
                self.ui.rrect_line(x, y, g.w, g.h, r, 2.0, rgba("#7fe0c0", 0.55));
                continue;
            }
            // (the suits inlaid on the sheet run S, H, D, C, like the card numbers)
            self.ui.slot(Rect::new(x, y, g.w, g.h), if let SlotKind::Found(Some(f)) = s.kind { Some(f as u8) } else { None });
            let isz = g.w * 0.36;
            match (s.kind, s.icon) {
                (SlotKind::Stock, SlotIcon::Recycle) => self.ui.icon(Icon::Recycle, x + (g.w - isz) / 2.0, y + (g.h - isz) / 2.0, isz, Color::new(1.0, 1.0, 1.0, 0.42)),
                (SlotKind::Stock, SlotIcon::Empty) => self.ui.icon(Icon::None, x + (g.w - isz) / 2.0, y + (g.h - isz) / 2.0, isz, Color::new(1.0, 1.0, 1.0, 0.22)),
                _ => {}
            }
            if !s.label.is_empty() {
                let fs = (g.w * 0.14).clamp(11.0, 14.0);
                self.ui.text_c(&s.label, x + g.w / 2.0, y + g.h + 6.0, fs, Weight::Medium, Color::new(1.0, 1.0, 1.0, 0.72));
            }
        }
        let mut marks: Vec<Rect> = vec![];
        let hold = p.hint_hold;
        // easy-read cards: a bolder marker that breathes slowly, never fades low, and
        // stays longer after a Hint
        let easy = self.prog.settings.easy_read;
        let mark = (g.w * 0.075).clamp(4.5, 10.0);
        let hint_a = if easy {
            let t = self.now - p.hint_t;
            let a = if self.prog.settings.reduce_motion { 1.0 } else { 0.5 + 0.5 * (t * 3.6).cos() as f32 };
            (hold || t < 5.0).then_some(a)
        } else if hold { Some(hint_pulse((self.now - p.hint_t) % 1.2)) } else if self.now - p.hint_t < 1.7 { Some(hint_pulse(self.now - p.hint_t)) } else { None };
        if let (true, Some(a)) = (p.hint_stock, hint_a) {
            if let Some(s) = slots.iter().find(|s| s.kind == SlotKind::DrawButton) {
                let b = self.draw_button_rect(s);
                if easy {
                    self.ui.beacon(b, b.w * 0.12, mark, a);
                } else {
                    self.ui.rrect_line(b.x - 4.0, b.y - 4.0, b.w + 8.0, b.h + 8.0, b.w * 0.12 + 4.0, 3.0, with_alpha(GILT2, a));
                }
            } else if let Some(s) = slots.iter().find(|s| s.kind == SlotKind::Stock && !easy) {
                self.ui.rrect_line(s.x - 4.0, s.y + ty - 4.0, g.w + 8.0, g.h + 8.0, r + 4.0, 3.0, with_alpha(GILT2, a));
            }
        }

        // cards, back to front; moving cards ride above the rest
        let dragging: Vec<u8> = self.drag.as_ref().filter(|d| d.active).map(|d| d.cards.clone()).unwrap_or_default();
        let celebrating = self.now < self.celebrating_until;
        let key = |i: usize| {
            let v = &self.views[i];
            if let Some(k) = dragging.iter().position(|&c| c as usize == i) {
                return 100_000 + k as i32;
            }
            if v.anim.is_some_and(|a| self.now >= a.t0) || celebrating {
                10_000 + v.z
            } else {
                v.z
            }
        };
        let mut order: Vec<usize> = (0..52).collect();
        order.sort_by_key(|&i| key(i));
        let playable: Vec<u8> = match &p.game {
            Game::Tripeaks(st) => tripeaks::playable(st).iter().map(|&i| st.cards[i]).collect(),
            _ => vec![],
        };
        for i in order {
            let v = self.views[i];
            let mut vis = v.cur;
            let mut lift = 0.0;
            if let Some(k) = dragging.iter().position(|&c| c as usize == i) {
                let d = self.drag.as_ref().unwrap();
                vis.x = d.start[k].x + d.delta.x;
                vis.y = d.start[k].y + d.delta.y;
                lift = 11.0;
            }
            let mut size = 1.0;
            if let (Some(a), false) = (v.anim, self.prog.settings.reduce_motion) {
                let t = (((self.now - a.t0) / a.dur) as f32).clamp(0.0, 1.0);
                let (dx, dy) = (a.to.x - a.from.x, a.to.y - a.from.y);
                let arc = (t * std::f32::consts::PI).sin();
                lift = arc * (dx.hypot(dy) * 0.07).min(16.0);
                size += arc * 0.045;
                if !celebrating {
                    vis.rot += arc * (dx * 0.018).clamp(-5.0, 5.0);
                }
            }
            let selected = p.sel.is_some_and(|(sid, _)| sid as usize == i);
            if selected {
                lift = 7.0;
            }
            if let Some((sid, t0)) = p.shake {
                if sid as usize == i && self.now - t0 < 0.4 {
                    let t = ((self.now - t0) / 0.4) as f32;
                    vis.x += (t * 28.0).sin() * 5.0 * (1.0 - t);
                }
            }
            let grow = (size - 1.0) * 0.5;
            self.draw_card_tex(i as u8, vis.x - g.w * grow, vis.y - g.h * grow, g.w * size, vis.rot, vis.face, lift, 1.0);
            let settled = v.anim.is_none() && !celebrating;
            let hinted = settled && p.hint_ids.contains(&(i as u8)) && hint_a.is_some();
            if easy && hinted {
                // (a run of cards gets one marker round the whole of it)
                let c = Rect::new(vis.x, vis.y - if selected { lift } else { 0.0 }, g.w, g.h);
                let run = matches!(p.game, Game::Klondike(_));
                match marks.iter_mut().find(|m| run && (m.x - c.x).abs() < 1.0 && (m.y - c.y).abs() < m.h) {
                    Some(m) => *m = m.combine_with(c),
                    None => marks.push(c),
                }
            } else if selected {
                self.ui.glow(Rect::new(vis.x, vis.y - lift, g.w, g.h), r, GILT2);
            } else if let (true, Some(a)) = (settled && p.hint_ids.contains(&(i as u8)), hint_a) {
                self.ui.glow(Rect::new(vis.x, vis.y, g.w, g.h), r, with_alpha(GILT2, a));
            } else if settled && !p.finished && playable.contains(&(i as u8)) && vis.face > 0.5 {
                self.ui.rrect_line(vis.x - 1.0, vis.y - 1.0, g.w + 2.0, g.h + 2.0, r + 1.0, 2.0, with_alpha(GILT, 0.5));
            }
        }
        if let (true, Some(a)) = (easy && !celebrating, hint_a) {
            if let Some(s) = slots.iter().find(|s| p.hint_slot == Some(s.kind)) {
                marks.push(Rect::new(s.x, s.y + ty, g.w, g.h));
            }
            if let (true, Some(s)) = (p.hint_stock && !slots.iter().any(|s| s.kind == SlotKind::DrawButton), slots.iter().find(|s| s.kind == SlotKind::Stock)) {
                marks.push(Rect::new(s.x, s.y + ty, g.w, g.h));
            }
            for m in marks {
                self.ui.beacon(m, r, mark, a);
            }
        }
    }

    fn draw_confetti(&mut self) {
        if self.confetti.is_empty() {
            return;
        }
        let now = self.now;
        let dt = get_frame_time().min(0.05);
        let (u, h) = (self.ui.u, self.ui.h);
        for p in &mut self.confetti {
            if now < p.t0 {
                continue;
            }
            if let Some(end) = p.until {
                p.vy += 120.0 * dt;
                p.x += p.vx * dt;
                p.y += p.vy * dt;
                let a = ((end - now) / 0.45).clamp(0.0, 1.0) as f32;
                draw_circle(p.x * u, p.y * u, p.w * 2.4 * u, with_alpha(p.color, a * 0.22));
                draw_circle(p.x * u, p.y * u, p.w * 0.7 * u, with_alpha(p.color, a));
                continue;
            }
            p.vy += 260.0 * dt;
            p.vx *= 0.995;
            p.x += p.vx * dt + (now as f32 * 3.0 + p.rot).sin() * 0.6;
            p.y += p.vy * dt;
            p.rot += p.vr * dt;
            let squash = (p.rot * 2.0).cos().abs().max(0.2);
            draw_rectangle_ex(p.x * u, p.y * u, p.w * u, p.h * squash * u, DrawRectangleParams { rotation: p.rot, color: foil(p.color, p.rot), offset: vec2(0.5, 0.5) });
        }
        self.confetti.retain(|p| p.y < h + 40.0 && p.until.is_none_or(|t| t > now));
    }

    fn draw_toasts(&mut self) {
        // the win screen lists these itself, and its buttons must stay clear
        if matches!(self.modal, Some(Modal::Win(_) | Modal::Grand(_))) {
            return;
        }
        let now = self.now;
        // (at the foot of the screen while a box is open, clear of its title)
        let mut y = if self.modal.is_some() { self.ui.h - 70.0 - 66.0 * (self.toasts.len().max(1) - 1) as f32 } else if self.home || self.play.is_none() { 20.0 } else { self.table_y + 10.0 };
        let items: Vec<(String, String, Icon, bool, f32)> = self
            .toasts
            .iter()
            .map(|t| {
                let age = (now - t.t0) as f32;
                let a = (age / 0.2).min(1.0).min(((t.dur as f32 - age) / 0.3).max(0.0));
                (t.title.clone(), t.text.clone(), t.icon, t.gold, a)
            })
            .collect();
        for (title, text, icon, gold, a) in items {
            let w = (self.ui.measure(&title, 15.0, Weight::Semi).max(self.ui.measure(&text, 13.0, Weight::Regular)) + 86.0).min(self.ui.w - 24.0);
            let x = (self.ui.w - w) / 2.0;
            let yy = y - (1.0 - a) * 12.0;
            self.ui.plate(Rect::new(x, yy, w, 58.0), 18.0, a, false);
            self.ui.circle(x + 30.0, yy + 29.0, 17.0, if gold { with_alpha(GILT, 0.18 * a) } else { Color::new(1.0, 1.0, 1.0, 0.08 * a) });
            self.ui.icon(icon, x + 19.0, yy + 18.0, 22.0, with_alpha(if gold { GILT2 } else { TEXT }, a));
            self.ui.text(&title, x + 58.0, yy + 10.0, 15.0, Weight::Semi, with_alpha(if gold { GILT2 } else { TEXT }, a));
            self.ui.text(&text, x + 58.0, yy + 31.0, 13.0, Weight::Regular, with_alpha(MUTED, a));
            y += 66.0;
        }
    }

    fn draw_loader(&mut self) {
        let Some(p) = &self.pending else { return };
        let t = (self.now - p.t0) as f32;
        let a = (t / 0.15).min(1.0);
        self.ui.rect(0.0, 0.0, self.ui.w, self.ui.h, Color::new(0.01, 0.02, 0.07, 0.55 * a));
        let (cx, cy) = (self.ui.w / 2.0, self.ui.h / 2.0 - 20.0);
        let cw = 64.0;
        for k in 0..5 {
            let ph = t * 5.0 - k as f32 * 0.5;
            let off = (ph.sin() * 0.5 + 0.5) * 34.0 * if k % 2 == 0 { 1.0 } else { -1.0 };
            self.draw_card_tex(51, cx - cw / 2.0 + off, cy - cw * 0.7, cw, ph.sin() * 6.0, 0.0, 2.0, a);
        }
        self.ui.text_c("Shuffling…", cx, cy + cw * 0.85, 17.0, Weight::Medium, with_alpha(TEXT, a));
    }

    // ---------- scripted runs (self-test and screenshots) ----------

    fn run_script(&mut self) {
        let Some(script) = self.script.clone() else { return };
        let now = self.now;
        match script {
            Script::SelfTest { out, step, t } => match step {
                0 => {
                    self.new_game(GameKind::Klondike, Difficulty::Easy, None);
                    self.script = Some(Script::SelfTest { out, step: 1, t: now });
                }
                1 if self.play.is_some() && now - t > 2.5 => {
                    let mv = self.play.as_ref().unwrap().game.hint();
                    if !mv.is_some_and(|m| self.do_move(m, false, false)) {
                        eprintln!("selftest: the first hint move failed");
                        self.exit_code = 1;
                    }
                    self.script = Some(Script::SelfTest { out, step: 2, t: now });
                }
                2 if now - t > 0.8 => {
                    if let Some(o) = &out {
                        save_png(o);
                    }
                    let p = self.play.as_ref().unwrap();
                    let cards_ok = self.cards.is_some();
                    let sounds = crate::sound::render(Sfx::Win).0.len();
                    println!("selftest ok: dealt {} (seed {}), {} move(s), card art {}, {} samples of sound", p.kind().name(), p.game.seed(), p.game.moves(), if cards_ok { "ready" } else { "MISSING" }, sounds);
                    if !cards_ok || p.game.moves() == 0 || sounds == 0 {
                        self.exit_code = 1;
                    }
                    self.quit = true;
                }
                _ if now > 40.0 => {
                    eprintln!("selftest: timed out at step {step}");
                    self.exit_code = 1;
                    self.quit = true;
                }
                _ => {}
            },
            Script::Shot { scene, out, step, t } => {
                if std::env::var_os("TSTRIO_EASY").is_some() {
                    self.prog.settings.easy_read = true;
                }
                if std::env::var("TSTRIO_SOLVER").is_ok() {
                    self.prog.settings.k_solver = true;
                }
                if std::env::var_os("TSTRIO_DRAW3").is_some() {
                    self.prog.settings.k_draw = 3;
                }
                let next = |s: &mut App, st: u32| s.script = Some(Script::Shot { scene: scene.clone(), out: out.clone(), step: st, t: now });
                match step {
                    0 => {
                        // TSTRIO_SAMPLE=1: a player with a different level in each game
                        if std::env::var_os("TSTRIO_SAMPLE").is_some() {
                            self.prog.name = "Alex".into();
                            self.prog.game_xp = [(GameKind::Klondike, 32_600), (GameKind::Pyramid, 5_900), (GameKind::Tripeaks, 640_000)].into_iter().collect();
                            self.prog.stats.entry(GameKind::Klondike).or_default().won = 48;
                        }
                        let kind = match scene.as_str() {
                            "pyramid" | "pair" | "pyramid-win" | "pyramid-mid" | "newgame-pyramid" | "pyramid-boards" => Some(GameKind::Pyramid),
                            "tripeaks" | "tripeaks-win" | "missed" => Some(GameKind::Tripeaks),
                            "klondike" | "choices" | "grand-day" | "grand-event" | "more" | "rescue" | "stuck-rescue" | "win" | "stuck" | "newgame" | "newgame-modes" | "confirmnew" | "klondike-mid" | "finish" | "finish-win" | "drag" | "switch" | "celebrate" | "celebrate-exit" => Some(GameKind::Klondike),
                            "solver-win" => Some(GameKind::Klondike),
                            "klondike-options" => {
                                // Compact, stock on the right, Vegas, Draw 3 (solver switched on after the deal)
                                let s = &mut self.prog.settings;
                                (s.k_compact, s.k_right, s.k_draw, s.k_scoring) = (true, true, 3, klondike::Scoring::Vegas);
                                Some(GameKind::Klondike)
                            }
                            _ => None,
                        };
                        if let Some(k) = kind {
                            // (an Easy deal can hardly be lost, so the lost positions need a Hard one)
                            let d = if scene.contains("rescue") { Difficulty::Hard } else { Difficulty::Easy };
                            self.new_game(k, d, None);
                        } else {
                            match scene.as_str() {
                                "today" => self.scroll = 1.0e6,
                                "intro" => self.intro = Some(crate::intro::Intro::new(now, true)),
                                "options" => self.open_modal(Modal::Options(GameKind::Klondike)),
                                // TriPeaks wrap-around: on by default, remembered, never at Grandmaster
                                "wrap" => {
                                    let t = GameKind::Tripeaks;
                                    self.go_home();
                                    let was = self.options(t);
                                    assert!(was.wrap && was.wraps(), "on by default");
                                    for level in Difficulty::ALL {
                                        for wrap in [true, false] {
                                            self.set_options(Draft { level, wrap, ..was });
                                            self.new_game(t, level, None);
                                            let (g, ok) = self.pending.take().unwrap().rx.recv().unwrap();
                                            let Game::Tripeaks(s) = &g else { panic!() };
                                            assert!(ok && s.wrap == (wrap && level != Difficulty::Grandmaster), "{level:?} {wrap}");
                                        }
                                    }
                                    // a visit to Grandmaster keeps the choice for the other levels
                                    self.set_options(Draft { level: Difficulty::Grandmaster, ..was });
                                    assert!(!self.options(t).wraps() && self.options(t).wrap);
                                    // a started game: switching the rule asks, the same rule doesn't
                                    self.set_options(was);
                                    let (g, _) = Game::new_free(t, 7, was.level, self.k_options(), true);
                                    let mut p = crate::app::Play::new(g.clone(), g);
                                    p.started = true;
                                    self.play = Some(p);
                                    self.persist();
                                    self.go_home();
                                    self.choose_options(Draft { wrap: false, ..was }, false);
                                    assert!(matches!(self.modal, Some(Modal::ConfirmOptions(_))) && self.options(t).wrap, "asks before ending it");
                                    self.close_modal();
                                    self.choose_options(Draft { wrap: false, ..was }, true);
                                    assert!(!self.options(t).wrap && !self.prog.saved_games.contains_key(&t), "switched");
                                    println!("wrap check passed");
                                }
                                "options-tripeaks" => self.open_modal(Modal::Options(GameKind::Tripeaks)),
                                "options-tripeaks-gm" => {
                                    self.set_options(Draft { level: Difficulty::Grandmaster, ..self.options(GameKind::Tripeaks) });
                                    self.open_modal(Modal::Options(GameKind::Tripeaks));
                                }
                                "options-tripeaks-sure" => {
                                    let d = Draft { level: Difficulty::Hard, boards: 3, wrap: false, ..self.options(GameKind::Tripeaks) };
                                    self.open_modal(Modal::ConfirmOptions(d));
                                }
                                "options-pyramid" => self.open_modal(Modal::Options(GameKind::Pyramid)),
                                "options-sure" | "options-long" => {
                                    let d = Draft { level: Difficulty::Grandmaster, draw: 3, scoring: if scene == "options-sure" { klondike::Scoring::Cumulative } else { klondike::Scoring::Standard }, ..self.options(GameKind::Klondike) };
                                    self.set_options(d);
                                    if scene == "options-sure" {
                                        self.open_modal(Modal::ConfirmOptions(d));
                                    }
                                }
                                "settings" => self.open_modal(Modal::Settings { tab: 0, confirm_reset: false }),
                                // help-<game 0-2>-<page 0-3>
                                x if x.starts_with("help-") => {
                                    let n: Vec<usize> = x[5..].split('-').filter_map(|v| v.parse().ok()).collect();
                                    if std::env::var("TSTRIO_DRAW").is_ok() {
                                        self.prog.settings.k_draw = 3;
                                        self.prog.settings.k_scoring = klondike::Scoring::Vegas;
                                    }
                                    self.open_modal(Modal::Help { kind: GameKind::ALL[n[0]], page: n[1], pos: n[1] as f32, first: n[1] == 0 });
                                }
                                "settings-sound" => self.open_modal(Modal::Settings { tab: 1, confirm_reset: false }),
                                "settings-updates" => {
                                    self.open_modal(Modal::Settings { tab: 3, confirm_reset: false });
                                    // TSTRIO_UPDATE_PREVIEW=found|downloading|failed: the section in that state
                                    use crate::update::Phase;
                                    let v = "2.5.0".to_string();
                                    match std::env::var("TSTRIO_UPDATE_PREVIEW").as_deref() {
                                        Ok("found") => self.updater.preview(Phase::Found { version: v, notes: vec!["Settings > Updates".into(), "Smoother frames".into()], size: Some(9_400_000) }),
                                        Ok("downloading") => self.updater.preview(Phase::Downloading { version: v, got: 5_200_000, total: 9_400_000 }),
                                        Ok("failed") => self.updater.preview(Phase::Failed { msg: "Couldn't reach GitHub. Check your internet connection and try again.".into() }),
                                        _ => {}
                                    }
                                }
                                "settings-klondike" => self.open_modal(Modal::Settings { tab: 2, confirm_reset: false }),
                                "menu" => self.open_modal(Modal::Menu { in_game: false }),
                                "home2" | "home3" => {
                                    self.lobby_sel = if scene == "home2" { 1 } else { 2 };
                                    self.lobby_pos = self.lobby_sel as f32;
                                }
                                "players" | "naming" => {
                                    self.prog.name = "Alex".into();
                                    self.others[1] = Some(tstrio_core::progress::Progress { name: "Sam".into(), game_xp: [(GameKind::Klondike, 9000), (GameKind::Tripeaks, 2500)].into_iter().collect(), ..Default::default() });
                                    self.open_players();
                                    if scene == "naming" {
                                        self.naming = "Jo".into();
                                        self.open_modal(Modal::Naming { slot: 2 });
                                    }
                                }
                                "stats" => self.open_modal(Modal::Stats),
                                "achievements" => {
                                    // sample progress (scripted runs never save) to show earned achievements
                                    for id in ["k_royal", "k_draw3", "p_fast"] {
                                        self.prog.achievements.insert(id.into(), 1_796_652_942);
                                    }
                                    self.prog.stats.entry(GameKind::Klondike).or_default().won = 7;
                                    self.open_modal(Modal::Achievements { tab: 0 })
                                }
                                "daily" | "daily-stuck" => {
                                    let o = self.prog.challenges(&self.today.key())[0].clone();
                                    self.start_objective(o);
                                }
                                // a challenge that takes two boards, for the Restart check below
                                "retry" => {
                                    let o = (1..=28).flat_map(|d| self.prog.challenges(&format!("2026-12-{d:02}"))).find(|o| o.target.boards == Some(2));
                                    self.start_objective(o.expect("a two-board challenge this month"));
                                }
                                "calendar" => {
                                    let d = self.today;
                                    self.open_modal(Modal::Calendar { y: d.y, m: d.m, sel: d })
                                }
                                _ => {}
                            }
                        }
                        next(self, 1);
                    }
                    1 if now - t > 2.6 => {
                        if self.play.is_some() {
                            match scene.as_str() {
                                // the last of today's challenges, or of its event, is met
                                "grand-day" | "grand-event" => {
                                    let day = self.today.key();
                                    let mut o = if scene == "grand-day" {
                                        for slot in 1..3 {
                                            self.prog.mark_challenge(&day, slot, tstrio_core::progress::DailyRecord { score: 900, seconds: 80 });
                                        }
                                        self.prog.challenges(&day)[0].clone()
                                    } else {
                                        for s in 0..2 {
                                            self.prog.mark_event_stage(&day, s);
                                        }
                                        self.prog.event(&day).stages[2].clone()
                                    };
                                    o.target = Default::default();
                                    let p = self.play.as_mut().unwrap();
                                    (p.obj, p.started, p.elapsed_base) = (Some(o), true, 154.0);
                                    self.finish(true);
                                }
                                // the board is cleared, but the last event stage's goal is not met
                                "missed" => {
                                    let day = self.today.key();
                                    let mut o = self.prog.event(&day).stages[2].clone();
                                    o.game = GameKind::Tripeaks;
                                    o.target = tstrio_core::season::Target { streak: Some(60), ..Default::default() };
                                    o.text = "Make a streak of 60 cards";
                                    let sol = self.play.as_ref().unwrap().game.solve(200_000).unwrap_or_default();
                                    let p = self.play.as_mut().unwrap();
                                    for m in &sol { p.game.apply(m); }
                                    (p.obj, p.started, p.elapsed_base) = (Some(o), true, 154.0);
                                    self.dirty = true;
                                    self.later(0.1, Event::Finish);
                                }
                                "win" | "solver-win" | "pyramid-win" | "tripeaks-win" => {
                                    if scene == "solver-win" {
                                        // deals start with the solver off: switch it on, then the win must earn nothing
                                        assert!(!self.prog.settings.k_solver, "a new deal must start with the solver off");
                                        self.prog.settings.k_solver = true;
                                        self.run_solver();
                                    }
                                    let sol = self.play.as_ref().unwrap().game.solve(200_000).unwrap_or_default();
                                    let p = self.play.as_mut().unwrap();
                                    for m in sol {
                                        p.history.push(p.game.clone());
                                        p.game.apply(&m);
                                    }
                                    p.started = true;
                                    p.elapsed_base = 154.0;
                                    self.dirty = true;
                                    self.later(0.1, Event::Finish);
                                }
                                // a matched pair leaves together, no faster than a normal move at its fastest
                                "pair" => {
                                    self.modal = None;
                                    for _ in 0..60 {
                                        let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                        self.do_move(m, true, true);
                                        self.update_views();
                                        let w = self.geo.w;
                                        let list: Vec<_> = self.views.iter().filter_map(|v| v.anim).filter(|a| a.t0 == now && a.to.x > self.geo.width).collect();
                                        for a in &list {
                                            let cards = ((a.to.x - a.from.x).hypot(a.to.y - a.from.y) / w) as f64;
                                            // (a glide peaks at 1.5 times its average speed, a normal move at 3 times)
                                            let (top, normal) = (1.5 * cards / a.dur, 3.0 * 2.5 / self.motion());
                                            println!("pair: {cards:.1} cards in {:.2} s, at most {top:.1} a second (a normal move: {normal:.1})", a.dur);
                                            assert!(a.glide && a.dur == list[0].dur && top < normal * 1.01, "a pair leaves calmly");
                                        }
                                        if !list.is_empty() {
                                            break;
                                        }
                                    }
                                }
                                // Klondike, then Pyramid, then back: neither game ends the other
                                "switch" => {
                                    use crate::screens::Act;
                                    let deal = |s: &mut App, a: Act| {
                                        s.apply(a);
                                        assert!(s.modal.is_none(), "no warning when nothing would end");
                                        while let Some(p) = &mut s.pending {
                                            p.t0 = f64::NEG_INFINITY; // (no pause for the shuffle)
                                            s.poll_pending();
                                            std::thread::sleep(std::time::Duration::from_millis(5));
                                        }
                                        s.modal = None; // (How to play, the first time)
                                    };
                                    let board = |s: &App| format!("{:?}", s.play.as_ref().unwrap().game);
                                    let (k, y) = (GameKind::Klondike, GameKind::Pyramid);
                                    for g in [k, y] {
                                        self.prog.stats.entry(g).or_default().streak = 3; // (a loss ends a streak)
                                    }
                                    self.modal = None;
                                    let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                    self.do_move(m, true, true);
                                    let first = board(self);
                                    self.go_home();
                                    deal(self, Act::Play(y, Difficulty::Easy));
                                    let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                    self.do_move(m, true, true);
                                    let second = board(self);
                                    self.go_home();
                                    self.apply(Act::Resume(k));
                                    assert!(board(self) == first && self.play.as_ref().unwrap().history.len() == 1, "Klondike is as it was left");
                                    self.go_home();
                                    self.apply(Act::Resume(y));
                                    assert!(board(self) == second, "Pyramid is as it was left");
                                    assert!(self.prog.stats(k).streak == 3 && self.prog.stats(y).streak == 3, "nothing counts as a loss");
                                    // a new Klondike does end the saved one: ask first, then count the loss
                                    self.apply(Act::Play(k, Difficulty::Easy));
                                    assert!(matches!(self.modal, Some(Modal::ConfirmNew(..))), "asks before ending a game");
                                    self.modal = None;
                                    deal(self, Act::PlayNow(k, Difficulty::Easy));
                                    assert!(self.prog.stats(k).streak == 0 && self.prog.stats(y).streak == 3, "a loss in Klondike only");
                                    assert!(self.prog.saved_games.contains_key(&y), "Pyramid is still waiting");
                                    // Restart is not a loss, but leaving the restarted game for a new one still is
                                    self.prog.stats.entry(k).or_default().streak = 3;
                                    let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                    self.do_move(m, true, true);
                                    let played = self.prog.stats(k).played;
                                    self.apply(Act::Restart);
                                    assert!(self.play.as_ref().unwrap().history.is_empty() && self.prog.stats(k).streak == 3, "Restart is not a loss");
                                    let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                    self.do_move(m, true, true);
                                    assert!(self.prog.stats(k).played == played && self.game_in_progress(k), "still one game");
                                    // the same for today's challenges: Klondike's doesn't stand in Pyramid's way
                                    let today = self.prog.challenges(&crate::app::today().key());
                                    let goal = |g| today.iter().find(|o| o.game == g).unwrap().clone();
                                    self.prog.stats.entry(k).or_default().streak = 3;
                                    let mut left = vec![];
                                    for g in [k, y] {
                                        self.go_home();
                                        deal(self, Act::Obj(goal(g)));
                                        let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                        self.do_move(m, true, true);
                                        left.push(board(self));
                                    }
                                    for (g, b) in [k, y].into_iter().zip(&left) {
                                        self.go_home();
                                        self.apply(Act::Obj(goal(g)));
                                        assert!(self.modal.is_none() && board(self) == *b, "each challenge is as it was left");
                                    }
                                    assert!(self.prog.stats(k).streak == 3 && self.prog.stats(y).streak == 3, "no challenge counts as a loss");
                                    assert!(self.prog.saved_games.len() == 2 && self.prog.saved_goals.len() == 2, "all four are kept");
                                    // nor does Klondike's challenge stand in the way of the event stage
                                    // or another day's challenge in Klondike itself
                                    let day = crate::app::today().key();
                                    let stage = self.prog.event(&day).stages.iter().find(|o| o.game == k).unwrap().clone();
                                    let old = self.prog.challenges("2026-12-01").iter().find(|o| o.game == k).unwrap().clone();
                                    let mut kept = vec![(goal(k), left[0].clone())];
                                    for o in [stage, old] {
                                        self.go_home();
                                        deal(self, Act::Obj(o.clone()));
                                        let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                        self.do_move(m, true, true);
                                        kept.push((o, board(self)));
                                    }
                                    for (o, b) in &kept {
                                        self.go_home();
                                        self.apply(Act::Obj(o.clone()));
                                        let p = self.play.as_ref().unwrap();
                                        assert!(self.modal.is_none() && self.pending.is_none() && p.goal() == Some(o.id()) && board(self) == *b, "{} is as it was left", o.id());
                                    }
                                    assert!(self.prog.stats(k).streak == 3 && self.prog.saved_goals.len() == 4, "none of them ended another");
                                    // nothing of a game left behind opens over the home screen
                                    self.go_home();
                                    self.events.clear();
                                    self.later(-1.0, Event::Stuck);
                                    self.later(-1.0, Event::AutoStep);
                                    let b = board(self);
                                    self.run_events();
                                    assert!(self.modal.is_none() && board(self) == b, "the game left behind stays quiet");
                                    self.lobby_sel = 1;
                                    println!("switch check passed");
                                }
                                // Restart on the first board, then on the second
                                "retry" => {
                                    let p = self.play.as_ref().unwrap();
                                    let (start, m, k) = (format!("{:?}", p.initial), p.game.hint().unwrap(), p.kind());
                                    self.prog.stats.entry(k).or_default().streak = 3; // (a loss ends a streak)
                                    let played = self.prog.stats(k).played;
                                    self.do_move(m, true, true);
                                    assert!(!self.play.as_ref().unwrap().history.is_empty(), "a move was made");
                                    self.apply(crate::screens::Act::Restart);
                                    let p = self.play.as_mut().unwrap();
                                    assert!(p.history.is_empty() && p.boards == 2 && p.obj.is_some() && format!("{:?}", p.game) == start, "Restart deals the same first board");
                                    (p.round, p.carry) = (2, 500);
                                    self.do_move(m, true, true);
                                    assert!(self.prog.stats(k).played == played + 1, "one game, however often it is restarted");
                                    self.naming = start;
                                    self.apply(crate::screens::Act::Restart);
                                    assert!(self.prog.stats(k).played == played && self.prog.stats(k).streak == 3, "restarting is never a loss");
                                }
                                // the win card pattern on its own (TSTRIO_CELEBRATION picks which)
                                "celebrate" | "celebrate-exit" => self.celebrate(),
                                "pyramid-mid" => {
                                    // turn three cards, then tap the stock's face-up card to select it
                                    for _ in 0..3 {
                                        self.tap_stock();
                                    }
                                    if let Some(Game::Pyramid(st)) = self.play.as_ref().map(|p| &p.game) {
                                        if let Some(&id) = st.stock.last() {
                                            self.tap_card(id, Loc::PStock);
                                        }
                                    }
                                }
                                // played to where Auto-complete is offered (-win: and pressed)
                                "finish" | "finish-win" => {
                                    use tstrio_core::solver::{quick, Aim, Found};
                                    let g = self.play.as_ref().unwrap().game.clone();
                                    if let Found::Win(line) = quick(&g, &g, Aim::WIN, 3_000_000) {
                                        for m in line {
                                            if self.can_finish() {
                                                break;
                                            }
                                            self.do_move(m, true, false);
                                        }
                                    }
                                    let p = self.play.as_ref().unwrap();
                                    println!("finish: offered, playing by itself: {}, won: {}", p.auto, p.game.is_won());
                                    // (TSTRIO_SEED: write the game out, to load it in a browser test)
                                    self.persist();
                                    if let Ok(f) = std::env::var("TSTRIO_SEED") {
                                        let _ = std::fs::write(f, serde_json::to_string(&self.prog).unwrap_or_default());
                                    }
                                    if scene == "finish-win" {
                                        self.finish_game();
                                    }
                                }
                                "klondike-mid" => {
                                    for _ in 0..14 {
                                        let m = self.play.as_ref().unwrap().game.hint();
                                        if let Some(m) = m {
                                            self.do_move(m, true, true);
                                        }
                                    }
                                    self.hint();
                                }
                                // OK in the difficulty box: nothing starts, and a game under way is only
                                // ended once the player agrees
                                "choices" => {
                                    let (k, y) = (GameKind::Klondike, GameKind::Pyramid);
                                    let m = self.play.as_ref().unwrap().game.hint().unwrap();
                                    self.do_move(m, true, true);
                                    self.go_home();
                                    self.prog.stats.entry(k).or_default().streak = 3;
                                    let was = self.options(k);
                                    self.choose_options(was, false);
                                    assert!(self.modal.is_none() && self.prog.saved_games.contains_key(&k), "the same choices change nothing");
                                    let hard = Draft { level: Difficulty::Hard, draw: 3, ..was };
                                    self.choose_options(hard, false);
                                    assert!(matches!(self.modal, Some(Modal::ConfirmOptions(_))) && self.options(k) == was && self.prog.saved_games.contains_key(&k), "asks first, and nothing has changed yet");
                                    self.close_modal();
                                    // set to something else in Settings meanwhile: back to what the game has is no loss
                                    self.prog.settings.k_draw = 3;
                                    self.choose_options(was, false);
                                    assert!(self.modal.is_none() && self.options(k) == was && self.prog.saved_games.contains_key(&k), "the game's own choices keep it");
                                    self.choose_options(hard, true);
                                    assert!(self.home && self.play.is_none() && self.pending.is_none(), "nothing starts by itself");
                                    assert!(self.options(k) == hard && !self.prog.saved_games.contains_key(&k) && self.prog.stats(k).streak == 0, "switched: a loss");
                                    self.persist();
                                    assert!(!self.prog.saved_games.contains_key(&k), "it stays gone");
                                    // no game under way: no question
                                    let two = Draft { kind: y, level: Difficulty::Medium, boards: 2, ..self.options(y) };
                                    self.choose_options(two, false);
                                    assert!(self.modal.is_none() && self.options(y) == two, "kept for the next Play");
                                    // Play then uses them
                                    self.new_game(k, self.prog.difficulty(k), None);
                                    let p = self.pending.take().unwrap();
                                    let (g, _) = p.rx.recv().unwrap();
                                    assert!(g.difficulty() == Difficulty::Hard && matches!(&g, Game::Klondike(s) if s.draw_count == 3), "Play uses the choices");
                                    println!("choices check passed");
                                }
                                "newgame" => self.open_modal(Modal::NewGame(GameKind::Klondike)),
                                "newgame-modes" => {
                                    self.open_modal(Modal::NewGame(GameKind::Klondike));
                                }
                                "confirmnew" => {
                                    if let Some(m) = self.play.as_ref().unwrap().game.hint() {
                                        self.do_move(m, true, true);
                                    }
                                    self.open_modal(Modal::ConfirmNew(GameKind::Klondike, Difficulty::Hard));
                                }
                                "pyramid-boards" => {
                                    if let Some(p) = self.play.as_mut() {
                                        p.boards = 3;
                                    }
                                }
                                "newgame-pyramid" => {
                                    self.prog.settings.boards.insert(GameKind::Pyramid, 2);
                                    if let Some(p) = self.play.as_mut() {
                                        p.boards = 2;
                                    }
                                    self.open_modal(Modal::NewGame(GameKind::Pyramid))
                                }
                                "klondike-options" => self.prog.settings.k_solver = true,
                                "more" => self.open_modal(Modal::Menu { in_game: true }),
                                "stuck" => self.open_modal(Modal::Stuck),
                                // blunder into a dead end, then let the Solver ask to go back
                                "daily-stuck" => self.open_modal(Modal::Stuck),
                                "rescue" | "stuck-rescue" => {
                                    for _ in 0..400 {
                                        let p = self.play.as_ref().unwrap();
                                        if p.game.is_stuck() || p.game.is_won() {
                                            break;
                                        }
                                        let m = Move::K(klondike::Move::Draw);
                                        let m = if p.moves.len() % 3 == 2 { p.game.hint().unwrap_or(m) } else { m };
                                        if !self.do_move(m, true, true) {
                                            break;
                                        }
                                    }
                                    if scene == "rescue" {
                                        self.prog.settings.k_solver = true;
                                    } else {
                                        self.open_modal(Modal::Stuck);
                                    }
                                }
                                _ => {}
                            }
                        }
                        next(self, 2);
                    }
                    2 if now - t > if scene.starts_with("grand") {
                        // (TSTRIO_GRAND_AT: how far into the celebration)
                        let at = std::env::var("TSTRIO_GRAND_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0);
                        if matches!(self.modal, Some(Modal::Grand(_))) { self.modal_t - t + at } else { 30.0 }
                    } else if scene.ends_with("win") { 4.3 } else if scene == "missed" { 2.5 } else if scene == "celebrate" { 2.0 } else if scene == "retry" { 3.0 } else if scene == "celebrate-exit" { 2.85 } else { 1.0 } => {
                        save_png(&out);
                        println!("saved {out}");
                        if scene.starts_with("grand") && !matches!(self.modal, Some(Modal::Grand(_))) {
                            println!("the celebration did not open: FAILED");
                            self.exit_code = 1;
                        }
                        if scene == "missed" {
                            let ok = matches!(&self.modal, Some(Modal::Win(i)) if i.missed.is_some() && i.obj_done.is_none()) && self.celebrating_until == 0.0;
                            println!("missed goal: {}", if ok { "ok" } else { "FAILED" });
                            if !ok {
                                self.exit_code = 1;
                            }
                        }
                        if scene == "retry" {
                            let p = self.play.as_ref().unwrap();
                            let ok = p.round == 1 && p.carry == 0 && p.boards == 2 && p.history.is_empty() && p.obj.is_some() && format!("{:?}", p.game) == self.naming;
                            println!("retry: board {} of {}, carried {} -> {}", p.round, p.boards, p.carry, if ok { "ok" } else { "FAILED" });
                            if !ok {
                                self.exit_code = 1;
                            }
                        }
                        if scene == "solver-win" {
                            let st = self.prog.stats(GameKind::Klondike);
                            let (xp, ach) = (self.prog.xp, self.prog.achievements.len());
                            // as in the APK, a Solver win still pays XP and counts
                            let ok = xp > 0 && st.won == 1 && self.solver_used();
                            println!("solver-win: xp {xp}, achievements {ach}, games counted {} -> {}", st.played, if ok { "ok" } else { "FAILED" });
                            if !ok {
                                self.exit_code = 1;
                            }
                        }
                        self.quit = true;
                    }
                    _ if now > 40.0 => {
                        self.exit_code = 1;
                        self.quit = true;
                    }
                    _ => {}
                }
            }
            Script::Screenshot { out, frames } => {
                if frames >= 120 {
                    save_png(&out);
                    println!("saved {out}");
                    self.quit = true;
                } else {
                    self.script = Some(Script::Screenshot { out, frames: frames + 1 });
                }
            }
            Script::Check { out, step, t, tries, results } => self.run_check(out, step, t, tries, results),
            Script::Bench => self.script = Some(Script::Bench),
        }
    }

    /// Klondike stock/waste sizes, for the self-test.
    fn k_piles(&self) -> Option<(usize, usize)> {
        match &self.play.as_ref()?.game {
            Game::Klondike(st) => Some((st.stock.len(), st.waste.len())),
            _ => None,
        }
    }

    /// A card a single tap would move (Klondike), with where it sits now.
    fn tappable_card(&self) -> Option<(u8, Loc)> {
        let p = self.play.as_ref()?;
        let Game::Klondike(st) = &p.game else { return None };
        (0..52u8).find_map(|id| {
            let loc = layout::locate(&p.game, id)?;
            let from = layout::k_from(loc)?;
            let mv = klondike::best_move_for(st, from)?;
            if matches!(mv, klondike::Move::Draw) {
                return None;
            }
            // the tap has to land on this card on screen
            let v = self.views[id as usize].cur;
            let centre = vec2(v.x + self.geo.w * 0.5, v.y + self.geo.h * 0.12);
            (self.card_at(centre) == Some(id)).then_some((id, loc))
        })
    }

    fn run_check(&mut self, out: String, step: u32, t: f64, tries: u32, mut results: Vec<CheckStep>) {
        let now = self.now;
        let next = |s: &mut App, step: u32, tries: u32, results: Vec<CheckStep>| s.script = Some(Script::Check { out: out.clone(), step, t: now, tries, results });
        let ready = self.play.is_some() && self.pending.is_none();
        match step {
            // deal Klondike (Easy, Draw 1) the way the New game button does
            0 => {
                self.new_game(GameKind::Klondike, Difficulty::Easy, None);
                next(self, 1, 0, results);
            }
            // act: tap the stock, a card must go from stock to waste
            1 if ready && now - t > 2.5 => {
                let before = self.k_piles();
                self.tap_stock();
                let after = self.k_piles();
                let passed = matches!((before, after), (Some((s0, w0)), Some((s1, w1))) if s1 + 1 == s0 && w1 == w0 + 1);
                let detail = format!("tapped the stock: stock/waste {:?} -> {:?}", before, after);
                results.push(CheckStep { step: "act", passed, detail });
                next(self, 2, 0, results);
            }
            // move: tap a card that can move; it must change pile
            2 if now - t > 0.6 => match self.tappable_card() {
                Some((id, loc)) => {
                    let moves0 = self.play.as_ref().map_or(0, |p| p.game.moves());
                    self.tap_card(id, loc);
                    let p = self.play.as_ref().unwrap();
                    let after = layout::locate(&p.game, id);
                    let passed = after.is_some_and(|a| a != loc) && p.game.moves() > moves0;
                    let detail = format!("tapped {} at {:?}: now at {:?}, moves {} -> {}", tstrio_core::cards::card_name(id), loc, after, moves0, p.game.moves());
                    results.push(CheckStep { step: "move", passed, detail });
                    next(self, 3, tries, results);
                }
                None if tries < 30 => {
                    self.tap_stock();
                    next(self, 2, tries + 1, results);
                }
                None => {
                    results.push(CheckStep { step: "move", passed: false, detail: "no tappable card after 30 stock draws".into() });
                    next(self, 3, tries, results);
                }
            },
            // hud: score, time and moves were drawn this frame
            3 if now - t > 0.6 => {
                let seen = self.hud_seen.clone();
                let has = |k: &str| seen.iter().any(|s| s.starts_with(k));
                let passed = has("SCORE") && has("TIME") && has("MOVES");
                results.push(CheckStep { step: "hud", passed, detail: format!("drawn: {}", seen.join(", ")) });
                self.write_check(&out, &results);
                self.quit = true;
            }
            _ if now > 45.0 => {
                results.push(CheckStep { step: "timeout", passed: false, detail: format!("timed out at step {step}") });
                self.write_check(&out, &results);
                self.quit = true;
            }
            _ => {}
        }
    }

    fn write_check(&mut self, out: &str, results: &[CheckStep]) {
        let steps: Vec<serde_json::Value> = results.iter().map(|r| serde_json::json!({"step": r.step, "passed": r.passed, "detail": r.detail})).collect();
        let doc = serde_json::json!({"version": 1, "steps": steps});
        if let Some(dir) = std::path::Path::new(out).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(out, serde_json::to_string_pretty(&doc).unwrap_or_default());
        if results.iter().any(|r| !r.passed) {
            self.exit_code = 1;
        }
        println!("self-test written to {out}");
    }
}
