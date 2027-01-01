//! Home screen, the in-game bar, and every dialog (settings, stats,
//! achievements, daily calendar, win, no-moves, new game).

use crate::guide::{Outlook, SolverState};
use crate::app::*;
use crate::art::{self, Icon};
use crate::ui::*;
use tstrio_core::progress::{Date, ACHIEVEMENTS};
use tstrio_core::season::{self, Badge, Objective, Tier};
use tstrio_core::{klondike, level_detail, Difficulty, Game, GameKind};
use macroquad::prelude::*;

/// Menu tile colours per game: frame, title bar top/bottom, level ball light/dark.
pub(crate) const TILE_COLORS: [(&str, &str, &str, &str, &str); 3] = [
    ("#4aa3ec", "#2f86d6", "#1d62ad", "#5fb6ff", "#1546a0"),
    ("#ffad3b", "#f58a1f", "#cf6410", "#ffb347", "#c2560e"),
    ("#57c96a", "#36a84c", "#227a35", "#7fe07a", "#1f7a30"),
];

/// The Settings groups: icon, name, and the short name for the tabs on a phone.
const SETTINGS: [(Icon, &str, &str); 4] = [
    (Icon::Cards, "Cards & table", "Cards"),
    (Icon::Sound, "Sound", "Sound"),
    (Icon::Suit(0), "Klondike", "Klondike"),
    (Icon::Gear, "App", "App"),
];

pub(crate) fn kind_index(k: GameKind) -> usize {
    match k {
        GameKind::Klondike => 0,
        GameKind::Pyramid => 1,
        GameKind::Tripeaks => 2,
    }
}

pub(crate) enum Act {
    Play(GameKind, Difficulty),
    Obj(Objective),
    /// start without asking (the player already agreed to leave the current game)
    PlayNow(GameKind, Difficulty),
    ObjNow(Objective),
    Restart,
    NextRound,
    /// back to the home screen with the daily challenges calendar open on this day
    Challenges(Date),
    Resume(GameKind),
    Home,
    Open(Modal),
    /// web: put the game on the device
    Install,
    Undo,
    Hint,
    ToggleSolver,
    /// go back to where the game can be won (true: with the Solver on)
    Rescue(bool),
    RescueLater,
    Players,
    FollowFar,
    Fullscreen,
    ToggleSound,
    Reset,
}

fn moves_word(n: usize) -> String {
    format!("{n} move{}", if n == 1 { "" } else { "s" })
}

fn subtitle(g: &Game) -> String {
    let d = g.difficulty().label();
    match g {
        Game::Klondike(s) => match tstrio_core::klondike::max_passes(s) {
            Some(m) => format!("{d} · Draw {} · {} · pass {} of {m}", s.draw_count, s.scoring.label(), (s.recycles + 1).min(m)),
            None => format!("{d} · Draw {}", s.draw_count),
        },
        Game::Pyramid(s) => {
            if s.max_passes > 0 {
                format!("{d} · {} passes", s.max_passes)
            } else {
                format!("{d} · Unlimited passes")
            }
        }
        Game::Tripeaks(s) => format!("{d} · {}", if s.wrap { "King–Ace wraps" } else { "No wrap" }),
    }
}

impl App {
    pub(crate) fn apply(&mut self, a: Act) {
        match a {
            Act::Play(k, d) if self.game_in_progress(k) => self.open_modal(Modal::ConfirmNew(k, d)),
            Act::Play(k, d) | Act::PlayNow(k, d) => self.new_game(k, d, None),
            Act::Obj(o) | Act::ObjNow(o) => self.start_objective(o),
            Act::Restart => self.restart(),
            Act::NextRound => self.next_round(),
            Act::Resume(k) => self.resume(k),
            Act::Home => self.go_home(),
            Act::Challenges(d) => {
                self.go_home();
                self.open_modal(Modal::Calendar { y: d.y, m: d.m, sel: d });
            }
            Act::Open(m) => self.open_modal(m),
            Act::Install => crate::web::install(),
            Act::Undo => self.undo(),
            Act::Hint => self.hint(),
            Act::ToggleSolver => self.toggle_solver(),
            Act::Rescue(guide) => self.rescue(guide),
            Act::Players => self.open_players(),
            Act::RescueLater => self.rescue_later(),
            Act::FollowFar => self.follow_far(),
            Act::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                set_fullscreen(self.fullscreen);
            }
            Act::ToggleSound => {
                self.prog.settings.sound = !self.prog.settings.sound;
                self.persist();
            }
            Act::Reset => {
                self.reset_progress();
                self.close_modal();
                self.toast(Icon::Check, "Progress reset", "Stats, crowns and victories were cleared.", false, true);
            }
        }
    }

    // ---------- in-game bar ----------

    pub fn hud(&mut self) {
        let Some(p) = &self.play else { return };
        let (w, h) = (self.ui.w, self.ui.h);
        let small = w < 640.0;
        let kind = p.kind();
        let ki = kind_index(kind);
        let goal = p.obj.as_ref().map(|o| (o.text.to_string(), o.title().to_string()));
        let sub = match &p.obj {
            Some(o) => format!("{} · {}", o.title(), o.text),
            None => subtitle(&p.game),
        };
        let sub = if p.boards > 1 { format!("Board {} of {} · {sub}", p.round.min(p.boards as u32), p.boards) } else if p.round > 1 { format!("Board {} · {sub}", p.round) } else { sub };
        let score = match &p.game {
            Game::Klondike(s) if s.scoring == klondike::Scoring::Vegas => fmt_money(s.score as i64),
            // Cumulative Vegas shows the bank plus this game's money
            Game::Klondike(s) if s.scoring == klondike::Scoring::Cumulative => fmt_money(self.prog.vegas_bank + s.score as i64),
            _ => fmt_num(p.total() as i64),
        };
        let time = fmt_time(p.elapsed(self.now));
        let moves = p.game.moves().to_string();
        let can_undo = !p.history.is_empty() && !p.finished;
        let can_restart = p.can_restart();
        let finished = p.finished;
        let solver_on = self.solver_on();
        let (slabel, sstate) = self.solver_label();
        let scol = match sstate {
            SolverState::Off => "#e2c58a",
            SolverState::Lost => "#ff9b6b",
            _ => "#ffd45a",
        };
        let xp = self.prog.game_xp.get(&kind).copied().unwrap_or(0);
        let glv = self.prog.game_level(kind);

        let mut act = None;
        // ---- floating over the felt: back, the game, and the numbers ----
        let (m, bh) = if small || rail_w(w, h) > 0.0 { (10.0, 46.0) } else { (16.0, 54.0) };
        let br = Rect::new(m, m, bh, bh);
        if self.press(br) {
            act = Some(Act::Home);
        }
        let rail = rail_w(w, h);
        let isz = bh * 0.46;
        self.ui.icon(Icon::Back, br.x + (bh - isz) / 2.0, m + (bh - isz) / 2.0, isz, TEXT);

        // the numbers, in one capsule on the right
        let (vs, ls) = if small { (18.0, 11.5) } else { (20.0, 11.5) };
        let left_edge = if rail > 0.0 {
            // stacked at the foot of the left rail
            let (rw, ch) = (rail - m - 4.0, 42.0);
            let c = Rect::new(m, h - m - 3.0 * ch - 8.0, rw, 3.0 * ch + 8.0);
            self.panel(c, false);
            for (i, (l, v)) in [("Score", &score), ("Moves", &moves), ("Time", &time)].into_iter().enumerate() {
                let y = c.y + 4.0 + i as f32 * ch;
                if i > 0 {
                    self.ui.rect(c.x + 16.0, y, rw - 32.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.12));
                }
                self.ui.text_c(l, c.x + rw / 2.0, y + 4.0, 11.0, Weight::Medium, MUTED);
                self.ui.text_c(v, c.x + rw / 2.0, y + 17.0, 17.0, Weight::Semi, if i == 0 { GILT2 } else { TEXT });
            }
            c.y
        } else if small {
            let line = format!("{moves} move{} · {time}", if moves == "1" { "" } else { "s" });
            let cw = self.ui.measure(&line, ls, Weight::Medium).max(self.ui.measure(&score, vs, Weight::Semi)) + 28.0;
            let c = Rect::new(w - m - cw, m, cw, bh);
            self.panel(c, false);
            self.ui.text_r(&score, c.right() - 14.0, m + 5.0, vs, Weight::Semi, GILT2);
            self.ui.text_r(&line, c.right() - 14.0, m + 27.0, ls, Weight::Medium, MUTED);
            c.x
        } else {
            let cell = |s: &App, v: &str| (s.ui.measure(v, vs, Weight::Semi) + 32.0).max(84.0);
            let cells = [("Score", &score, cell(self, &score)), ("Moves", &moves, cell(self, &moves)), ("Time", &time, cell(self, &time))];
            let cw: f32 = cells.iter().map(|c| c.2).sum::<f32>() + 8.0;
            let c = Rect::new(w - m - cw, m, cw, bh);
            self.panel(c, false);
            let mut x = c.x + 4.0;
            for (i, (l, v, cw)) in cells.into_iter().enumerate() {
                if i > 0 {
                    self.ui.rect(x, m + 14.0, 1.0, bh - 28.0, Color::new(1.0, 1.0, 1.0, 0.12));
                }
                self.ui.text_c(l, x + cw / 2.0, m + 8.0, ls, Weight::Medium, MUTED);
                self.ui.text_c(v, x + cw / 2.0, m + 23.0, vs, Weight::Semi, if i == 0 { GILT2 } else { TEXT });
                x += cw;
            }
            c.x
        };

        // the game being played: its level, then the rules or the goal
        let parts: Vec<&str> = sub.split(" · ").collect();
        let at = parts.len().min(2);
        let level = format!("Level {} · {} XP", glv.level, fmt_num(xp as i64));
        let has_goal = goal.is_some();
        let (l1, l2) = match goal {
            Some(g) => g,
            None if parts.len() > at => (parts[..at].join(" · "), parts[at..].join(" · ")),
            None => (sub.clone(), level.clone()),
        };
        let (_, _, _, la, lb) = TILE_COLORS[ki];
        let r = bh * 0.29;
        let (s1, s2) = if small { (14.0, 11.5) } else { (15.5, 12.5) };
        if rail > 0.0 {
            // the level beside Back, and the rules under them
            let rw = rail - m - 4.0;
            self.level_orb(m + rw - r - 6.0, m + bh / 2.0, r, &glv, rgba(la, 1.0), rgba(lb, 1.0));
            let mut lines: Vec<(String, f32, Weight, Color)> = Vec::new();
            for part in l1.split(" · ") {
                let c = if lines.is_empty() { TEXT } else { MUTED };
                let (s, wt) = if lines.is_empty() { (13.5, Weight::Semi) } else { (12.0, Weight::Medium) };
                lines.extend(self.ui.wrap(part, rw - 16.0, s, wt).into_iter().map(|t| (t, s, wt, c)));
            }
            if l2 != level {
                for part in l2.split(" · ") {
                    lines.extend(self.ui.wrap(part, rw - 16.0, 12.0, Weight::Medium).into_iter().map(|t| (t, 12.0, Weight::Medium, MUTED)));
                }
            }
            let top = m + bh + 8.0;
            let lh = 17.0;
            // (as many lines as fit above the numbers)
            lines.truncate(((left_edge - 8.0 - top - 16.0) / lh).max(1.0) as usize);
            let c = Rect::new(m, top, rw, lines.len() as f32 * lh + 16.0);
            self.panel(c, false);
            for (i, (t, s, wt, col)) in lines.iter().enumerate() {
                self.ui.text_c(t, c.x + rw / 2.0, c.y + 8.0 + i as f32 * lh, *s, *wt, *col);
            }
        } else {
            let room = left_edge - 8.0 - (br.right() + 8.0) - (2.0 * r + 36.0);
            // a rule too long for the chip gets the second line to itself
            let (l1, l2) = match l1.split_once(" · ") {
                Some((a, b)) if rail == 0.0 && self.ui.measure(&l1, s1, Weight::Semi) > room => (a.to_string(), b.to_string()),
                _ => (l1, l2),
            };
            // a long goal takes both lines (the challenge's name is on the screen it came from)
            let long = has_goal && self.ui.measure(&l1, s1, Weight::Semi) > room;
            // (in the largest size that shows all of it)
            let ls = [12.5, 11.5, 10.5].into_iter().find(|&s| self.ui.wrap(&l1, room, s, Weight::Semi).len() <= 2).unwrap_or(10.5);
            let (s1, s2, w2, c2) = if long { (ls, ls, Weight::Semi, TEXT) } else { (s1, s2, Weight::Medium, MUTED) };
            // the XP goes first where the level line is too long
            let l2 = if l2 == level && self.ui.measure(&l2, s2, w2) > room { format!("Level {}", glv.level) } else { l2 };
            let (l1, l2) = if long {
                let mut two = self.fit_lines(&l1, room, s1, Weight::Semi, 2).into_iter();
                (two.next().unwrap_or_default(), two.next().unwrap_or(l2))
            } else {
                (self.fit_in(&l1, room, s1, Weight::Semi), self.fit_in(&l2, room, s2, w2))
            };
            let tw = self.ui.measure(&l1, s1, Weight::Semi).max(self.ui.measure(&l2, s2, w2));
            let chip = Rect::new(br.right() + 8.0, m, tw + 2.0 * r + 36.0, bh);
            self.panel(chip, false);
            self.level_orb(chip.x + 12.0 + r, m + bh / 2.0, r, &glv, rgba(la, 1.0), rgba(lb, 1.0));
            let tx = chip.x + 2.0 * r + 22.0;
            self.ui.text(&l1, tx, m + bh / 2.0 - s1 * 1.22, s1, Weight::Semi, TEXT);
            self.ui.text(&l2, tx, m + bh / 2.0 + 3.0, s2, w2, c2);
        }
        self.hud_seen.clear();
        for (label, val) in [("SCORE", &score), ("TIME", &time), ("MOVES", &moves)] {
            self.hud_seen.push(format!("{label} {val}"));
        }

        // ---- the dock: start and guidance, taking back, everything else ----
        let gap = if small { 8.0 } else { 14.0 };
        let dh = tool_bar_h(w, h) - gap - 8.0;
        // daily challenges and events are played unaided: no Solver, no Hint
        let guided = self.guided();
        // (there is no other deal to pick there either: the first button starts the same
        // one over, unless its goal has just been met)
        let again = self.play.as_ref().is_some_and(|p| !p.finished || p.obj.as_ref().is_some_and(|o| !self.objective_done(o)));
        let items: [(usize, Icon, &str, bool); 6] = [
            if guided { (0, Icon::Add, "New", true) } else { (0, Icon::Recycle, "Restart", again) },
            (1, Icon::Key, &slabel, true),
            (2, Icon::Hint, "Hint", !finished),
            (3, Icon::Recycle, "Restart", can_restart),
            (4, Icon::Undo, "Undo", can_undo),
            (5, Icon::Dots, "More", true),
        ];
        // (so no Restart as well)
        let items: Vec<_> = items.into_iter().filter(|it| guided || !matches!(it.0, 1..=3)).collect();
        let dw = (w - 2.0 * gap).min(items.len() as f32 * 98.0 + 12.0);
        let n = items.len() as f32;
        let dock = if rail > 0.0 {
            let dh = (h - 2.0 * m).min(n * 66.0 + 12.0);
            Rect::new(w - rail + 14.0, (h - dh) / 2.0, rail - m - 14.0, dh)
        } else {
            Rect::new((w - dw) / 2.0, h - gap - dh, dw, dh)
        };
        self.panel(dock, false);
        let (cw, dh) = if rail > 0.0 { (dock.w, (dock.h - 12.0) / n) } else { ((dw - 12.0) / n, dh) };
        let isz = if small { 23.0 } else { 25.0 };
        let lfs = if small { 12.0 } else { 13.0 };
        for (at, (i, icon, label, enabled)) in items.iter().enumerate() {
            let i = *i;
            let (r, inset) = if rail > 0.0 {
                (Rect::new(dock.x, dock.y + 6.0 + at as f32 * dh, cw, dh), vec2(6.0, 2.0))
            } else {
                (Rect::new(dock.x + 6.0 + at as f32 * cw, dock.y, cw, dh), vec2(3.0, 6.0))
            };
            let pill = Rect::new(r.x + inset.x, r.y + inset.y, r.w - 2.0 * inset.x, r.h - 2.0 * inset.y);
            let hov = *enabled && self.ui.hover(r);
            let on = i == 1 && solver_on;
            if on {
                self.ui.rrect(pill.x, pill.y, pill.w, pill.h, 15.0, rgba(scol, 0.18));
                self.ui.rrect_line(pill.x, pill.y, pill.w, pill.h, 15.0, 1.2, rgba(scol, 0.60));
            } else if hov {
                self.ui.rrect(pill.x, pill.y, pill.w, pill.h, 15.0, Color::new(1.0, 1.0, 1.0, 0.09));
            }
            // a hairline between the groups
            if at > 0 && (matches!(i, 3 | 5) || i == 4 && !guided) {
                let c = Color::new(1.0, 1.0, 1.0, 0.13);
                if rail > 0.0 {
                    self.ui.rect(r.x + 18.0, r.y, r.w - 36.0, 1.0, c);
                } else {
                    self.ui.rect(r.x, r.y + 18.0, 1.0, r.h - 36.0, c);
                }
            }
            let a = if *enabled { 1.0 } else { 0.32 };
            let cy = r.y + (dh - isz - lfs * 1.25 - 2.0) / 2.0;
            let ic = if on { rgba(scol, 1.0) } else { GILT2 };
            self.ui.icon(*icon, r.x + (cw - isz) / 2.0, cy, isz, with_alpha(ic, a));
            let lab = self.fit(label, cw - 4.0, lfs);
            self.ui.text_c(&lab, r.x + cw / 2.0, cy + isz + 3.0, lfs, Weight::Medium, with_alpha(if on { rgba(scol, 1.0) } else { TEXT }, a));
            if hov {
                self.ui.hand = true;
            }
            if *enabled && self.ui.click(r) {
                act = Some(match i {
                    0 if !guided => Act::Restart,
                    0 => Act::Open(Modal::NewGame(kind)),
                    // lost: open the way back again
                    1 if sstate == SolverState::Lost => Act::Open(Modal::Rescue),
                    1 => Act::ToggleSolver,
                    2 => Act::Hint,
                    3 => Act::Restart,
                    4 => Act::Undo,
                    _ => Act::Open(Modal::Menu { in_game: true }),
                });
            }
        }
        if let Some(a) = act {
            self.apply(a);
        }
    }

    /// Shortens text with an ellipsis to fit a width.
    pub(crate) fn fit(&self, s: &str, maxw: f32, size: f32) -> String {
        self.fit_in(s, maxw, size, Weight::Regular)
    }

    /// The same, measured in the weight it will be drawn in.
    pub(crate) fn fit_in(&self, s: &str, maxw: f32, size: f32, wt: Weight) -> String {
        if self.ui.measure(s, size, wt) <= maxw {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && self.ui.measure(&format!("{t}…"), size, wt) > maxw {
            t.pop();
        }
        format!("{}…", t.trim_end())
    }

    /// Wraps text over at most `n` lines, so a long goal is read in full.
    pub(crate) fn fit_lines(&self, s: &str, maxw: f32, size: f32, wt: Weight, n: usize) -> Vec<String> {
        let mut lines = self.ui.wrap(s, maxw, size, wt);
        if lines.len() > n.max(1) {
            let rest = lines.split_off(n.max(1) - 1).join(" ");
            lines.push(rest);
        }
        lines.iter().map(|l| self.fit_in(l, maxw, size, wt)).collect()
    }

    // ---------- home ----------

    /// A level badge: coloured ball, gold progress ring, level number.
    pub(crate) fn level_orb(&mut self, cx: f32, cy: f32, r: f32, lv: &season::LevelInfo, a: Color, b: Color) {
        self.ui.circle(cx, cy, r + 5.0, Color::new(0.0, 0.0, 0.0, 0.45));
        self.ui.rrect_grad(cx - r, cy - r, 2.0 * r, 2.0 * r, r, a, b);
        self.ui.circle(cx - r * 0.32, cy - r * 0.38, r * 0.32, Color::new(1.0, 1.0, 1.0, 0.16));
        self.ui.rrect_line(cx - r - 2.5, cy - r - 2.5, 2.0 * r + 5.0, 2.0 * r + 5.0, r + 2.5, 3.0, Color::new(1.0, 1.0, 1.0, 0.22));
        let frac = (lv.into as f32 / lv.need.max(1) as f32).clamp(0.0, 1.0);
        let n = (64.0 * frac).ceil() as usize;
        let rr = r + 2.5;
        for i in 0..n {
            let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 / 64.0 * std::f32::consts::TAU;
            let a1 = -std::f32::consts::FRAC_PI_2 + ((i + 1) as f32 / 64.0).min(frac) * std::f32::consts::TAU;
            self.ui.line(cx + rr * a0.cos(), cy + rr * a0.sin(), cx + rr * a1.cos(), cy + rr * a1.sin(), 3.4, GILT2);
        }
        let t = lv.level.to_string();
        let fs = if t.len() > 2 { r * 0.72 } else { r * 0.92 };
        self.ui.text_c(&t, cx + 1.0, cy - fs * 0.62 + 1.5, fs, Weight::Semi, Color::new(0.0, 0.0, 0.0, 0.35));
        self.ui.text_c(&t, cx, cy - fs * 0.62, fs, Weight::Semi, WHITE);
    }

    /// Draws the dim backdrop and the dialog card; returns the content rect.
    pub(crate) fn dialog(&mut self, title: &str, w: f32, h: f32, closable: bool) -> (Rect, bool) {
        let (sw, sh) = (self.ui.w, self.ui.h);
        // a sheet that rises from the bottom on a phone, a card in the middle elsewhere
        let sheet = sw < 640.0;
        let t = if self.prog.settings.reduce_motion || self.script.is_some() { 1.0 } else { ((self.now - self.modal_t) / 0.24).clamp(0.0, 1.0) as f32 };
        let e = 1.0 - (1.0 - t).powi(3);
        self.ui.rect(0.0, 0.0, sw, sh, Color::new(0.0, 0.01, 0.03, 0.58 * e));
        let w = if sheet { sw - 12.0 } else { w.min(sw - 20.0) };
        let h = h.min(sh - 20.0);
        let x = (sw - w) / 2.0;
        let y = if sheet { sh - (h + 6.0) * e } else { (sh - h) / 2.0 + 26.0 * (1.0 - e) };
        self.ui.plate(Rect::new(x, y, w, h), 26.0, 1.0, false);
        if sheet {
            self.ui.rrect(sw / 2.0 - 20.0, y + 8.0, 40.0, 4.0, 2.0, Color::new(1.0, 1.0, 1.0, 0.25));
        }
        self.ui.text(title, x + 26.0, y + 22.0, if w < 420.0 { 21.0 } else { 24.0 }, Weight::Semi, TEXT);
        let mut close = false;
        if closable {
            if self.ui.button(Rect::new(x + w - 56.0, y + 16.0, 40.0, 40.0), "", Some(Icon::Close), Style::Glass) {
                close = true;
            }
            // click outside closes
            let outside = !Rect::new(x, y, w, h).contains(self.ui.mouse) && !Rect::new(x, y, w, h).contains(self.ui.press_at);
            if self.ui.released && outside && self.ui.press_id > self.modal_press {
                close = true;
            }
        }
        (Rect::new(x + 26.0, y + 70.0, w - 52.0, h - 70.0 - 22.0), close)
    }

    /// "No more moves": how far back the game can still be won, and the other ways out.
    fn stuck_body(&mut self, act: &mut Option<Act>) -> bool {
        // sideways phones: wider and shorter, with more buttons in a row
        let low = self.ui.h < 480.0 && self.ui.w >= 600.0;
        let top_rows = match self.play.as_ref().and_then(|p| p.guide.outlook.as_ref()) {
            Some(Outlook::Rescue(_)) => if low { 1.0 } else { 2.0 },
            Some(Outlook::Good) => 1.0,
            _ => 0.0,
        };
        let (r, close) = self.dialog("No more moves", if low { 600.0 } else { 460.0 }, if self.guided() { 280.0 + 56.0 * top_rows } else { 290.0 }, true);
        let mut keep = !close;
        if !self.guided() {
            let text = "There are no plays left here. Undo a few moves, or start this deal again: every daily deal is proven to reach its goal.";
            self.ui.text_wrap(text, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
            let bw = (r.w - 10.0) / 2.0;
            let by = r.bottom() - 102.0;
            if self.ui.button(Rect::new(r.x, by, bw, 46.0), "Undo", Some(Icon::Undo), Style::Gold) {
                *act = Some(Act::Undo);
                keep = false;
            }
            if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "Restart", Some(Icon::Recycle), Style::Glass) {
                *act = Some(Act::Restart);
            }
            if self.ui.button(Rect::new(r.x, by + 56.0, r.w, 46.0), "Home", Some(Icon::Grid), Style::Glass) {
                *act = Some(Act::Home);
            }
            return keep;
        }
        let (text, back) = match self.play.as_ref().and_then(|p| p.guide.outlook.as_ref()) {
            Some(Outlook::Rescue(x)) => (format!("There are no plays left here, but this deal can still be won from {} back.", moves_word(x.back)), Some(x.back)),
            Some(Outlook::Lost { proven: true, .. }) => ("There are no plays left, and this deal can't be won from any point. Restart it or deal a fresh one.".to_string(), None),
            Some(Outlook::Lost { .. }) => ("There are no plays left, and the Solver found no way to win this deal. Restart it or deal a fresh one.".to_string(), None),
            Some(Outlook::Good) => ("There is still a way to win from here. Let the Solver show you.".to_string(), None),
            None => ("There are no plays left here. Finding the last point this deal can still be won from…".to_string(), None),
        };
        self.ui.text_wrap(&text, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
        let bw = (r.w - 10.0) / 2.0;
        let mut by = r.bottom() - 102.0 - 56.0 * top_rows;
        match back {
            Some(n) => {
                let (one, two) = if low {
                    (Rect::new(r.x, by, bw, 46.0), Rect::new(r.x + bw + 10.0, by, bw, 46.0))
                } else {
                    (Rect::new(r.x, by, r.w, 46.0), Rect::new(r.x, by + 56.0, r.w, 46.0))
                };
                if self.ui.button(one, &format!("Go back {}", moves_word(n)), Some(Icon::Undo), Style::Gold) {
                    *act = Some(Act::Rescue(false));
                    keep = false;
                }
                if self.ui.button(two, "Go back and show me how", Some(Icon::Key), Style::Glass) {
                    *act = Some(Act::Rescue(true));
                    keep = false;
                }
            }
            None => {
                let good = matches!(self.play.as_ref().and_then(|p| p.guide.outlook.as_ref()), Some(Outlook::Good));
                if good && self.ui.button(Rect::new(r.x, by, r.w, 46.0), "Show me", Some(Icon::Key), Style::Gold) {
                    if !self.prog.settings.k_solver {
                        *act = Some(Act::ToggleSolver);
                    }
                    keep = false;
                }
            }
        }
        by += 56.0 * top_rows;
        // Undo, Restart, New game, Home: two to a row
        let cell = |i: usize| {
            Rect::new(r.x + (i % 2) as f32 * (bw + 10.0), by + (i / 2) as f32 * 56.0, bw, 46.0)
        };
        if self.ui.button(cell(0), "Undo", Some(Icon::Undo), Style::Glass) {
            *act = Some(Act::Undo);
            keep = false;
        }
        if self.ui.button(cell(1), "Restart", Some(Icon::Recycle), Style::Glass) {
            *act = Some(Act::Restart);
        }
        if self.ui.button(cell(2), "New game", None, Style::Glass) {
            let k = self.play.as_ref().map_or(GameKind::Klondike, |p| p.kind());
            // no moves are left, so there is nothing to lose: no need to ask
            *act = Some(Act::PlayNow(k, self.prog.difficulty(k)));
        }
        if self.ui.button(cell(3), "Home", Some(Icon::Grid), Style::Glass) {
            *act = Some(Act::Home);
        }
        keep
    }

    /// The Solver's warning before it takes any moves back.
    fn rescue_body(&mut self, act: &mut Option<Act>) -> bool {
        let Some(p) = &self.play else { return false };
        let (title, text, first, second) = match &p.guide.outlook {
            Some(Outlook::Rescue(x)) => {
                let n = moves_word(x.back);
                let what = if x.exact { "This position can't be won any more." } else { "The Solver can't find a way to win from here." };
                (
                    "Go back?",
                    format!("{what} It still can from {n} back. The moves since then will be undone."),
                    Some((format!("Go back {n}"), Icon::Undo, Act::Rescue(true))),
                    None,
                )
            }
            Some(Outlook::Lost { proven, .. }) => {
                let k = p.kind();
                (
                    "No way to win",
                    format!("{} The Solver can show the line that gets furthest, or you can deal a new game.", if *proven { "This deal can't be won, whatever is played." } else { "The Solver found no way to win this deal, even from the start." }),
                    Some(("Deal a new game".to_string(), Icon::Add, Act::Play(k, self.prog.difficulty(k)))),
                    Some(("Show the furthest line".to_string(), Icon::Key, Act::FollowFar)),
                )
            }
            _ => return false,
        };
        let (r, close) = self.dialog(title, 460.0, if second.is_some() { 392.0 } else { 336.0 }, true);
        self.ui.text_wrap(&text, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
        let mut picked = None;
        let bw = (r.w - 10.0) / 2.0;
        let mut by = r.y + r.h - 46.0;
        if self.ui.button(Rect::new(r.x, by, bw, 46.0), "Keep playing", None, Style::Glass) || close {
            picked = Some(Act::RescueLater);
        }
        if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "Solver off", Some(Icon::Key), Style::Glass) {
            picked = Some(Act::ToggleSolver);
        }
        for (row, gold) in [(second, false), (first, true)] {
            if let Some((label, icon, a)) = row {
                by -= 56.0;
                if self.ui.button(Rect::new(r.x, by, r.w, 46.0), &label, Some(icon), if gold { Style::Gold } else { Style::Glass }) {
                    picked = Some(a);
                }
            }
        }
        let keep = picked.is_none();
        if !keep {
            *act = picked;
        }
        keep
    }

    pub fn draw_modal(&mut self) {
        let Some(m) = self.modal.take() else { return };
        let mut keep = true;
        let mut act: Option<Act> = None;
        let mut next: Option<Modal> = None;
        match &m {
            Modal::Settings { tab, confirm_reset } => {
                let (r, close) = self.dialog("Settings", 740.0, 560.0, true);
                keep &= !close;
                let (mut tab, mut confirm) = (*tab, *confirm_reset);
                self.settings_body(r, &mut tab, &mut confirm, &mut act);
                next = Some(Modal::Settings { tab, confirm_reset: confirm });
            }
            Modal::Stats => {
                let (r, close) = self.dialog("Statistics", 640.0, 658.0, true);
                keep &= !close;
                self.stats_body(r);
            }
            Modal::Achievements { tab } => {
                let (r, close) = self.dialog("Victories", 760.0, 720.0, true);
                keep &= !close;
                let mut t = *tab;
                self.achievements_body(r, &mut t);
                next = Some(Modal::Achievements { tab: t });
            }
            Modal::Calendar { y, m: mo, sel } => {
                let (r, close) = self.dialog("Daily challenges", if rail_w(self.ui.w, self.ui.h) > 0.0 { 800.0 } else { 560.0 }, 744.0, true);
                keep &= !close;
                let (mut yy, mut mm, mut s) = (*y, *mo, *sel);
                self.calendar_body(r, &mut yy, &mut mm, &mut s, &mut act);
                next = Some(Modal::Calendar { y: yy, m: mm, sel: s });
            }
            Modal::Grand(info) => {
                if info.grand.as_ref().is_none_or(|g| self.grand_body(g)) {
                    self.ui.sounds_clicked = true;
                    self.collect_grand(info.clone());
                }
            }
            Modal::Win(info) => {
                let title = match info.kind {
                    _ if info.missed.is_some() => "Challenge not completed",
                    _ if info.goal => "Challenge complete!",
                    GameKind::Klondike => "Solved!",
                    GameKind::Pyramid => "Pyramid cleared!",
                    GameKind::Tripeaks => "All peaks cleared!",
                };
                let rewards = info.unlocked.len().min(4) + [info.game_level_up.is_some(), info.obj_done.is_some(), info.event_done.is_some()].iter().filter(|&&b| b).count();
                let (r, _) = self.dialog(title, 480.0, if info.missed.is_some() { 400.0 } else { 418.0 } + rewards as f32 * 42.0, false);
                self.win_body(r, info, &mut act);
            }
            Modal::Stuck => keep &= self.stuck_body(&mut act),
            Modal::Rescue => keep &= self.rescue_body(&mut act),
            Modal::ConfirmNew(cur, d) => {
                let (r, close) = self.dialog("Leave this game?", 460.0, 250.0, true);
                keep &= !close;
                let what = format!("a new {} {} game", d.label(), cur.name());
                let msg = format!(
                    "Your {} game is still in progress. Starting {what} ends it, and it counts as a loss in your stats.",
                    cur.name()
                );
                self.ui.text_wrap(&msg, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
                let bw = (r.w - 10.0) / 2.0;
                let by = r.y + r.h - 46.0;
                if self.ui.button(Rect::new(r.x, by, bw, 46.0), "Keep playing", Some(Icon::Play), Style::Glass) {
                    keep = false;
                }
                if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "Start new", None, Style::Gold) {
                    act = Some(Act::PlayNow(*cur, *d));
                }
            }
            Modal::ConfirmOptions(d) => {
                let d = *d;
                let (r, close) = self.dialog("Lose this game?", 460.0, 270.0, true);
                keep &= !close;
                let msg = format!("Your {} game isn't finished. Switching ends it, and it counts as a loss in your stats.", d.kind.name());
                let h = self.ui.text_wrap(&msg, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
                self.ui.text_wrap(&format!("New: {}", d.label()), r.x, r.y + h + 8.0, r.w, 14.5, 22.0, Weight::Medium, TEXT);
                let bw = (r.w - 10.0) / 2.0;
                let by = r.bottom() - 46.0;
                if self.ui.button(Rect::new(r.x, by, bw, 46.0), "Keep game", None, Style::Glass) {
                    keep = false;
                }
                if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "Switch", None, Style::Gold) {
                    self.choose_options(d, true);
                    keep = false;
                }
            }
            Modal::NewGame(k) | Modal::Options(k) => {
                // the rules on top, a tile for every difficulty with the XP its win pays,
                // and what the picked one means. Choices stay a draft until Play, or OK when
                // it was opened from the home screen's difficulty button.
                let pick = matches!(&m, Modal::Options(_));
                let k = *k;
                if self.draft.map_or(true, |d| d.kind != k) {
                    self.draft = Some(self.options(k));
                }
                let mut dr = self.draft.unwrap();
                let kl = k == GameKind::Klondike;
                let tp = k == GameKind::Tripeaks;
                // short, wide screens: the rules beside the tiles instead of above
                let low = self.ui.h < 600.0 && self.ui.w >= 640.0;
                let (r, close) = self.dialog(&if pick { format!("{} difficulty", k.name()) } else { format!("New {} game", k.name()) }, if low { 760.0 } else { 520.0 }, if low { 400.0 } else if kl || tp { 566.0 } else { 516.0 }, true);
                keep &= !close;
                let side = if low { Rect::new(r.x, r.y, r.w * 0.42, r.h) } else { r };
                let mut y = r.y;
                if kl {
                    if let Some(i) = self.ui.segmented(Rect::new(side.x, y, side.w, 42.0), &["Draw 1", "Draw 3"], (dr.draw == 3) as usize) {
                        dr.draw = [1, 3][i];
                    }
                    y += 50.0;
                    const RULES: [klondike::Scoring; 3] = [klondike::Scoring::Standard, klondike::Scoring::Vegas, klondike::Scoring::Cumulative];
                    let at = RULES.iter().position(|&s| s == dr.scoring).unwrap_or(0);
                    if let Some(i) = self.ui.segmented(Rect::new(side.x, y, side.w, 42.0), &["Standard", "Las Vegas", "Cumulative"], at) {
                        dr.scoring = RULES[i];
                    }
                } else if let Some(i) = self.ui.segmented(Rect::new(side.x, y, side.w, 42.0), &["1 board", "2 boards", "3 boards"], dr.boards as usize - 1) {
                    dr.boards = i as u8 + 1;
                }
                if tp {
                    y += 50.0;
                    let can = tstrio_core::tripeaks::can_wrap(dr.level);
                    let sub = if can { "King and Ace connect" } else { "Not available at Grandmaster" };
                    let q = Rect::new(side.x + 4.0, y, side.w - 8.0, 42.0);
                    if self.ui.toggle_if(can, q, "Wrap-around", sub, dr.wraps()) {
                        dr.wrap = !dr.wrap;
                    }
                }
                y += 58.0;
                let draw3 = kl && dr.draw == 3;
                let shown = if kl { klondike::fit_level(dr.level, dr.draw) } else { dr.level };
                let (tx, tw, mut ty) = if low { (side.right() + 18.0, r.w - side.w - 18.0, r.y) } else { (r.x, r.w, y) };
                let gap = 8.0;
                let cw = (tw - 2.0 * gap) / 3.0;
                let bottom = if low { r.bottom() } else { r.bottom() - 52.0 - 60.0 };
                let th = ((bottom - ty - 46.0 - 2.0 * gap) / 2.0).clamp(60.0, 100.0);
                for (i, d) in Difficulty::ALL.into_iter().enumerate() {
                    let wide = i == 6;
                    let q = if wide { Rect::new(tx, ty + 2.0 * (th + gap), tw, 46.0) } else { Rect::new(tx + (i % 3) as f32 * (cw + gap), ty + (i / 3) as f32 * (th + gap), cw, th) };
                    let off = draw3 && d == Difficulty::Easy;
                    let on = d == shown && !off;
                    let hov = !off && self.ui.hover(q);
                    if hov {
                        self.ui.hand = true;
                    }
                    let a = if off { 0.35 } else { 1.0 };
                    self.ui.rrect(q.x, q.y, q.w, q.h, 16.0, if on { with_alpha(GILT, 0.17) } else { Color::new(1.0, 1.0, 1.0, if hov { 0.12 } else { 0.055 }) });
                    self.ui.rrect_line(q.x, q.y, q.w, q.h, 16.0, if on { 2.0 } else { 1.0 }, if on { GILT2 } else { Color::new(1.0, 1.0, 1.0, 0.09) });
                    let xp = season::win_xp(k, d, draw3, dr.boards);
                    let pay = if off { "Draw 1 only".to_string() } else if xp == 0 { "Any shuffle, no XP".to_string() } else { format!("+{} XP", fmt_num(xp as i64)) };
                    let lc = with_alpha(if on { GILT2 } else { TEXT }, a);
                    if wide {
                        self.ui.text(d.label(), q.x + 16.0, q.y + 13.0, 15.0, Weight::Semi, lc);
                        self.ui.text_r(&pay, q.right() - 16.0, q.y + 14.0, 13.0, Weight::Medium, MUTED);
                    } else {
                        // one pip lit for each step up
                        let c = q.center();
                        let top = q.y + (th - 56.0) / 2.0;
                        for p in 0..6 {
                            let lit = p <= i;
                            self.ui.circle(c.x - 25.0 + p as f32 * 10.0, top + 4.0, if lit { 3.4 } else { 2.4 }, if lit { with_alpha(GILT2, a) } else { Color::new(1.0, 1.0, 1.0, 0.2) });
                        }
                        // (Grandmaster is a tight fit on small phones)
                        let size = (15.0 * (q.w - 14.0) / self.ui.measure(d.label(), 15.0, Weight::Semi)).min(15.0);
                        self.ui.text_c(d.label(), c.x, top + 16.0 + (15.0 - size) / 2.0, size, Weight::Semi, lc);
                        self.ui.text_c(&pay, c.x, top + 39.0, 12.5, Weight::Medium, with_alpha(if on { TEXT } else { MUTED }, a));
                    }
                    // tapping a tile picks it; Play starts the game
                    if !off && self.ui.click(q) {
                        self.ui.sounds_clicked = true;
                        dr.level = d;
                    }
                }
                ty += 2.0 * (th + gap) + 46.0;
                let mut detail = format!("{}: {}", shown.label(), level_detail(k, shown).replace(" ↔ ", "–"));
                if !kl && dr.boards > 1 {
                    detail += &format!(". Clear all {} boards to earn the XP.", dr.boards);
                }
                self.ui.text_wrap(&detail, side.x, if low { y } else { ty + 10.0 }, side.w, 13.0, 19.0, Weight::Regular, MUTED);
                self.draft = Some(dr);
                let by = r.bottom() - 50.0;
                if pick {
                    let bw = (side.w - 10.0) / 2.0;
                    if self.ui.button(Rect::new(side.x, by, bw, 50.0), "Cancel", None, Style::Glass) {
                        keep = false;
                    }
                    if self.ui.button(Rect::new(side.x + bw + 10.0, by, bw, 50.0), "OK", None, Style::Gold) {
                        keep = false;
                        self.choose_options(dr, false);
                    }
                } else if self.ui.button(Rect::new(side.x, by, side.w, 50.0), "Play", Some(Icon::Play), Style::Gold) {
                    let s = &mut self.prog.settings;
                    if kl {
                        s.k_scoring = dr.scoring;
                        s.k_draw = dr.draw;
                    } else {
                        s.boards.insert(k, dr.boards);
                    }
                    if tp {
                        s.t_wrap = dr.wrap;
                    }
                    act = Some(Act::Play(k, shown));
                }
            }
            Modal::Players { erase } => {
                let mut e = *erase;
                keep &= self.players_body(&mut e);
                next = Some(Modal::Players { erase: e });
            }
            Modal::Naming { slot } => keep &= self.naming_body(*slot),
            Modal::Help { kind, page, pos, first } => {
                let (mut page, mut pos) = (*page, *pos);
                keep &= self.help_body(*kind, &mut page, &mut pos, *first);
                next = Some(Modal::Help { kind: *kind, page, pos, first: *first });
            }
            Modal::Menu { in_game } => {
                let (a, close) = self.more_sheet(*in_game);
                keep &= !close;
                if let Some(a) = a {
                    keep &= matches!(a, Act::ToggleSound | Act::Fullscreen);
                    act = Some(a);
                }
            }
        }
        if keep && self.modal.is_none() {
            if next.is_some() && !matches!(next, Some(Modal::Help { .. })) {
                self.modal_press = self.ui.press_id;
            }
            self.modal = Some(next.unwrap_or(m));
        }
        if let Some(a) = act {
            self.apply(a);
        }
    }

    fn scroll_area(&mut self, r: Rect, content_h: f32) {
        if self.ui.live() && self.ui.wheel != 0.0 && r.contains(self.ui.mouse) {
            self.modal_scroll -= self.ui.wheel.signum() * 60.0;
        }
        if self.ui.live() && self.ui.down && r.contains(self.ui.press_at) && (self.ui.mouse - self.ui.press_at).length() > 12.0 {
            self.modal_scroll -= self.ui.delta.y;
        }
        self.modal_scroll = self.modal_scroll.clamp(0.0, (content_h - r.h).max(0.0));
    }

    /// Settings in groups (`SETTINGS`): a list down the side on wide screens, tabs on phones.
    fn settings_body(&mut self, r: Rect, tab: &mut usize, confirm: &mut bool, act: &mut Option<Act>) {
        let mut pick = None;
        let list = r.w >= 520.0;
        let r = if list {
            let lw = 170.0;
            let rh = ((r.h + 6.0) / SETTINGS.len() as f32 - 6.0).min(46.0);
            for (i, (icon, name, _)) in SETTINGS.iter().enumerate() {
                let b = Rect::new(r.x - 8.0, r.y + i as f32 * (rh + 6.0), lw, rh);
                let on = i == *tab;
                let hov = self.ui.hover(b);
                if on {
                    self.ui.rrect(b.x, b.y, b.w, b.h, 14.0, rgba("#e8c877", 0.14));
                    self.ui.rrect_line(b.x, b.y, b.w, b.h, 14.0, 1.0, rgba("#e8c877", 0.45));
                } else if hov {
                    self.ui.hand = true;
                    self.ui.rrect(b.x, b.y, b.w, b.h, 14.0, Color::new(1.0, 1.0, 1.0, 0.07));
                }
                let c = if on { GILT2 } else { MUTED };
                self.ui.icon(*icon, b.x + 14.0, b.y + (rh - 20.0) / 2.0, 20.0, c);
                self.ui.text(name, b.x + 44.0, b.y + rh / 2.0 - 9.0, 14.5, Weight::Medium, if on { TEXT } else { MUTED });
                if self.ui.click(b) {
                    pick = Some(i);
                }
            }
            let x = r.x + lw + 14.0;
            self.ui.rect(x - 11.0, r.y, 1.0, r.h, Color::new(1.0, 1.0, 1.0, 0.10));
            Rect::new(x + 10.0, r.y, r.right() - x - 10.0, r.h)
        } else {
            let names = SETTINGS.map(|s| s.2);
            pick = self.ui.segmented(Rect::new(r.x, r.y, r.w, 40.0), &names, *tab);
            Rect::new(r.x, r.y + 58.0, r.w, r.h - 58.0)
        };
        if let Some(i) = pick.filter(|i| i != tab) {
            self.ui.sounds_clicked = true;
            (*tab, *confirm) = (i, false);
            self.modal_scroll = 0.0;
            self.settings_h = 1.0e7;
        }
        self.scroll_area(r, self.settings_h);
        // (room for the ring around the first card back)
        self.ui.clip(Some(Rect::new(r.x - 6.0, r.y, r.w + 12.0, r.h)));
        let mut y = r.y + 4.0 - self.modal_scroll;
        let x = r.x;
        let w = r.w;
        let mut changed = false;
        let s = &self.prog.settings;
        let (sound, ac, rm, vol) = (s.sound, s.auto_complete, s.reduce_motion, s.volume);
        match *tab {
            0 => {
                self.ui.text("Card back", x, y, 14.0, Weight::Medium, TEXT);
                y += 28.0;
                let n = art::BACKS.len() as f32;
                let cw = ((w - (n - 1.0) * 12.0) / n).min(72.0);
                let px = (cw * self.ui.u).round() as u32;
                self.ensure_thumbs(px);
                let cur_back = self.prog.settings.back.clone();
                for (i, b) in art::BACKS.iter().enumerate() {
                    let bx = x + i as f32 * (cw + 12.0);
                    let rr = Rect::new(bx, y, cw, cw * 1.4);
                    if let Some((_, th)) = &self.thumbs {
                        draw_texture_ex(&th[i], bx * self.ui.u, y * self.ui.u, WHITE, DrawTextureParams { dest_size: Some(vec2(cw * self.ui.u, cw * 1.4 * self.ui.u)), ..Default::default() });
                    }
                    if b.key == cur_back {
                        self.ui.rrect_line(bx - 4.0, y - 4.0, cw + 8.0, cw * 1.4 + 8.0, 10.0, 2.5, GILT2);
                    } else if self.ui.hover(rr) {
                        self.ui.hand = true;
                        self.ui.rrect_line(bx - 4.0, y - 4.0, cw + 8.0, cw * 1.4 + 8.0, 10.0, 1.5, Color::new(1.0, 1.0, 1.0, 0.3));
                    }
                    self.ui.text_c(b.name, bx + cw / 2.0, y + cw * 1.4 + 8.0, 12.0, Weight::Regular, MUTED);
                    if self.ui.click(rr) {
                        self.prog.settings.back = b.key.to_string();
                        self.ui.sounds_clicked = true;
                        changed = true;
                    }
                }
                y += cw * 1.4 + 40.0;
                self.ui.text("Table felt", x, y, 14.0, Weight::Medium, TEXT);
                y += 30.0;
                let fw = ((w - (n - 1.0) * 12.0) / n).min(72.0);
                let cur_felt = self.prog.settings.felt.clone();
                for (i, f) in art::FELTS.iter().enumerate() {
                    let fx = x + i as f32 * (fw + 12.0);
                    let rr = Rect::new(fx, y, fw, 44.0);
                    self.ui.rrect_grad(fx, y, fw, 44.0, 12.0, rgba(f.stops[0], 1.0), rgba(f.stops[2], 1.0));
                    if f.key == cur_felt {
                        self.ui.rrect_line(fx - 4.0, y - 4.0, fw + 8.0, 52.0, 15.0, 2.5, GILT2);
                    } else if self.ui.hover(rr) {
                        self.ui.hand = true;
                    }
                    self.ui.text_c(f.name, fx + fw / 2.0, y + 52.0, 12.0, Weight::Regular, MUTED);
                    if self.ui.click(rr) {
                        self.prog.settings.felt = f.key.to_string();
                        self.ui.sounds_clicked = true;
                        changed = true;
                    }
                }
                y += 84.0;
                let er = self.prog.settings.easy_read;
                if self.ui.toggle(Rect::new(x, y, w, 48.0), "Large, easy-read cards", "Much bigger numbers and suits", er) {
                    self.prog.settings.easy_read = !er;
                    self.dirty = true;
                    changed = true;
                }
                y += 64.0;
                if self.ui.toggle(Rect::new(x, y, w, 48.0), "Reduce motion", "Quicker, calmer card movement", rm) {
                    self.prog.settings.reduce_motion = !rm;
                    changed = true;
                }
                y += 60.0;
            }
            1 => {
                if self.ui.toggle(Rect::new(x, y, w, 44.0), "Sound effects", "", sound) {
                    self.prog.settings.sound = !sound;
                    changed = true;
                }
                y += 52.0;
                // volume slider
                self.ui.text("Volume", x, y + 8.0, 15.0, Weight::Medium, TEXT);
                let tx = x + 110.0;
                let tw = w - 110.0;
                let track = Rect::new(tx, y + 8.0, tw, 20.0);
                self.ui.rrect(tx, y + 15.0, tw, 6.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.14));
                self.ui.rrect_grad(tx, y + 15.0, tw * vol, 6.0, 3.0, rgba("#ffd97a", 1.0), rgba("#d9a441", 1.0));
                self.ui.circle(tx + tw * vol, y + 18.0, 10.0, WHITE);
                if self.ui.live() && self.ui.down && Rect::new(track.x - 10.0, track.y - 8.0, track.w + 20.0, track.h + 16.0).contains(self.ui.press_at) {
                    let v = ((self.ui.mouse.x - tx) / tw).clamp(0.0, 1.0);
                    if (v - vol).abs() > 0.001 {
                        self.prog.settings.volume = v;
                        changed = true;
                    }
                }
                if self.ui.live() && self.ui.released && Rect::new(track.x - 10.0, track.y - 8.0, track.w + 20.0, track.h + 16.0).contains(self.ui.press_at) {
                    self.ui.sounds_clicked = true;
                }
                y += 52.0;
            }
            2 => {
                let ks = self.prog.settings.clone();
                let scoring_i = klondike::Scoring::ALL.iter().position(|&s| s == ks.k_scoring).unwrap_or(0);
                let rows: [(&str, Vec<&str>, usize); 5] = [
                    ("Cards per draw", vec!["Draw 1", "Draw 3"], if ks.k_draw == 3 { 1 } else { 0 }),
                    ("Scoring type", vec!["Standard", "Las Vegas", "Cumulative"], scoring_i),
                    ("Layout style", vec!["Classic", "Compact"], ks.k_compact as usize),
                    ("Layout direction", vec!["Left", "Right"], ks.k_right as usize),
                    ("Solver hints", vec!["Off", "On"], ks.k_solver as usize),
                ];
                // label beside the switch on wide dialogs, above it on phones
                let side = w >= 470.0;
                for (i, (label, opts, cur)) in rows.iter().enumerate() {
                    let (sx, sy, sw) = if side { (x + 200.0, y, w - 200.0) } else { (x, y + 22.0, w) };
                    self.ui.text(label, x, if side { y + 9.0 } else { y }, 14.0, Weight::Medium, TEXT);
                    if let Some(n) = self.ui.segmented(Rect::new(sx, sy, sw, 34.0), opts, *cur) {
                        let s = &mut self.prog.settings;
                        match i {
                            0 => s.k_draw = if n == 1 { 3 } else { 1 },
                            1 => s.k_scoring = klondike::Scoring::ALL[n],
                            2 => s.k_compact = n == 1,
                            3 => s.k_right = n == 1,
                            _ => s.k_solver = n == 1,
                        }
                        changed = true;
                    }
                    y += if side { 48.0 } else { 66.0 };
                }
                if ks.k_scoring == klondike::Scoring::Cumulative {
                    let t = format!("Vegas bank: {}", fmt_money(self.prog.vegas_bank));
                    self.ui.text(&t, x, y + 2.0, 13.0, Weight::Medium, GILT);
                    if self.prog.vegas_bank != 0 && self.ui.button(Rect::new(x + w - 140.0, y - 6.0, 140.0, 32.0), "Reset bank", None, Style::Glass) {
                        self.prog.vegas_bank = 0;
                        changed = true;
                    }
                    y += 44.0;
                }
                self.ui.text("Draw and scoring start with your next deal.", x, y, 12.0, Weight::Regular, MUTED);
                y += 28.0;
                if self.ui.toggle(Rect::new(x, y, w, 48.0), "Offer Auto-complete", "A button plays the rest in Klondike", ac) {
                    self.prog.settings.auto_complete = !ac;
                    changed = true;
                }
                y += 60.0;
            }
            _ => {
                y = self.updates_section(x, y, w);
                y += 14.0;
                self.ui.rect(x, y, w, 1.0, Color::new(1.0, 1.0, 1.0, 0.10));
                y += 20.0;
                self.ui.text("Progress", x, y, 15.0, Weight::Semi, GILT2);
                y += 24.0;
                if crate::web::can_restore() {
                    y += self.ui.text_wrap("A copy is kept on your game server, in case this app is deleted.", x, y, w, 13.0, 19.0, Weight::Regular, MUTED) + 8.0;
                    if self.ui.button(Rect::new(x, y, 190.0, 40.0), "Restore progress", None, Style::Glass) {
                        crate::web::restore();
                    }
                    y += 58.0;
                }
                self.ui.text("Erases levels, statistics and victories.", x, y, 13.0, Weight::Regular, MUTED);
                y += 28.0;
                let label = if *confirm { "Click again to erase all progress" } else { "Reset all progress" };
                let lw = self.ui.measure(label, 14.0, Weight::Medium) + 40.0;
                if self.ui.button(Rect::new(x, y, lw, 40.0), label, None, Style::Glass) {
                    if *confirm {
                        *act = Some(Act::Reset);
                    } else {
                        *confirm = true;
                    }
                }
                y += 48.0;
            }
        }
        self.settings_h = y + 4.0 + self.modal_scroll - r.y;
        self.ui.clip(None);
        // more below or above: a slim scroll bar in the margin
        if self.settings_h > r.h + 1.0 {
            let th = (r.h * r.h / self.settings_h).max(30.0);
            let ty = r.y + (r.h - th) * (self.modal_scroll / (self.settings_h - r.h)).clamp(0.0, 1.0);
            self.ui.rrect(r.right() + 11.0, r.y, 4.0, r.h, 2.0, Color::new(1.0, 1.0, 1.0, 0.07));
            self.ui.rrect(r.right() + 11.0, ty, 4.0, th, 2.0, rgba("#e8c877", 0.65));
        }
        if changed {
            self.persist();
        }
    }

    fn stats_body(&mut self, r: Rect) {
        let rows: [&str; 8] = ["Level", "Played", "Won", "Win rate", "Best score", "Best time", "Current streak", "Best streak"];
        let narrow = r.w < 460.0;
        let label_w = if narrow { 104.0 } else { 160.0 };
        let cw = (r.w - label_w) / 3.0;
        let mut y = r.y;
        for (i, k) in GameKind::ALL.iter().enumerate() {
            let name = if narrow { &k.name()[..k.name().len().min(8)] } else { k.name() };
            self.ui.text_r(name, r.x + label_w + (i as f32 + 1.0) * cw - 6.0, y, 14.0, Weight::Semi, GILT2);
        }
        y += 34.0;
        for (ri, row) in rows.iter().enumerate() {
            if ri % 2 == 0 {
                self.ui.rrect(r.x - 10.0, y - 7.0, r.w + 20.0, 34.0, 10.0, Color::new(1.0, 1.0, 1.0, 0.04));
            }
            self.ui.text(row, r.x, y, 14.0, Weight::Regular, MUTED);
            for (i, k) in GameKind::ALL.iter().enumerate() {
                let s = self.prog.stats(*k);
                let v = match ri {
                    0 => self.prog.game_level(*k).level.to_string(),
                    1 => s.played.to_string(),
                    2 => s.won.to_string(),
                    3 => {
                        if s.played == 0 {
                            "—".into()
                        } else {
                            format!("{}%", (s.won as f64 * 100.0 / s.played as f64).round())
                        }
                    }
                    4 => {
                        if s.won == 0 {
                            "—".into()
                        } else {
                            fmt_num(s.best_score as i64)
                        }
                    }
                    5 => s.best_time.map_or("—".into(), |t| fmt_time(t as f64)),
                    6 => s.streak.to_string(),
                    _ => s.best_streak.to_string(),
                };
                self.ui.text_r(&v, r.x + label_w + (i as f32 + 1.0) * cw - 6.0, y, 14.5, Weight::Medium, TEXT);
            }
            y += 38.0;
        }
        y += 14.0;
        let unlocked = ACHIEVEMENTS.iter().filter(|a| self.prog.achievements.contains_key(a.id)).count();
        let wins: u32 = GameKind::ALL.iter().map(|&k| self.prog.stats(k).won).sum();
        let (ty, tm) = (self.today.y, self.today.m);
        let items = [
            (Icon::Play, fmt_num(wins as i64), if narrow { "Wins" } else { "Games won" }),
            (Icon::Hint, fmt_num(self.prog.xp as i64), "Total XP"),
            (Icon::Trophy, format!("{}", self.prog.event_trophies), if narrow { "Trophies" } else { "Event trophies" }),
            (Icon::Crown, format!("{}", self.prog.crown_count()), if narrow { "Crowns" } else { "Daily crowns" }),
            (Icon::Calendar, format!("{}", self.prog.perfect_days(ty, tm)), "Perfect days"),
            (Icon::Medal, format!("{unlocked}/{}", ACHIEVEMENTS.len()), "Victories"),
        ];
        let bw = (r.w - 24.0) / 3.0;
        let bh = 84.0;
        for (i, (icon, v, l)) in items.iter().enumerate() {
            let bx = r.x + (i % 3) as f32 * (bw + 12.0);
            let byy = y + (i / 3) as f32 * (bh + 10.0);
            self.ui.rrect(bx, byy, bw, bh, 16.0, Color::new(1.0, 1.0, 1.0, 0.05));
            self.ui.icon(*icon, bx + 14.0, byy + 14.0, 18.0, GILT2);
            self.ui.text(v, bx + 40.0, byy + 12.0, 20.0, Weight::Semi, TEXT);
            let l = self.fit(l, bw - 28.0, 12.0);
            self.ui.text(&l, bx + 14.0, byy + 52.0, 12.0, Weight::Regular, MUTED);
        }
    }

    /// The Achievements screen, laid out like the APK's: a summary of awards and points, one tab
    /// per game plus Challenges, Events and Global, and a card per award with its medallion
    /// (grey until earned), points, progress bar or "Earned" date.
    fn achievements_body(&mut self, r: Rect, tab: &mut usize) {
        use tstrio_core::progress::AwardCat;
        let wide = r.w >= 600.0;
        let tabs = ["All", "Klondike", "Pyramid", "TriPeaks", if wide { "Challenges" } else { "Daily" }, "Events", "Global"];
        // summary: awards and points earned
        let earned: Vec<_> = ACHIEVEMENTS.iter().filter(|a| self.prog.achievements.contains_key(a.id)).collect();
        let pts: u32 = earned.iter().map(|a| a.points()).sum();
        let total_pts: u32 = ACHIEVEMENTS.iter().map(|a| a.points()).sum();
        self.ui.icon(Icon::Medal, r.x, r.y + 2.0, 22.0, GILT2);
        self.ui.text(&format!("{} of {} victories", earned.len(), ACHIEVEMENTS.len()), r.x + 30.0, r.y + 2.0, 16.0, Weight::Semi, TEXT);
        self.ui.text_r(&format!("{pts} / {total_pts} points"), r.right(), r.y + 4.0, 14.0, Weight::Medium, GILT2);
        let by = r.y + 30.0;
        self.ui.rrect(r.x, by, r.w, 6.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.08));
        let f = earned.len() as f32 / ACHIEVEMENTS.len() as f32;
        if f > 0.0 {
            self.ui.rrect_grad(r.x, by, (r.w * f).max(6.0), 6.0, 3.0, rgba("#ffe08a", 1.0), rgba("#d9a441", 1.0));
        }
        let ty = r.y + 48.0;
        if let Some(t) = self.ui.segmented(Rect::new(r.x, ty, r.w, 36.0), &tabs, *tab) {
            *tab = t;
            self.modal_scroll = 0.0;
        }
        let list: Vec<_> = ACHIEVEMENTS
            .iter()
            .filter(|a| match *tab {
                1 => a.category() == AwardCat::Game(GameKind::Klondike),
                2 => a.category() == AwardCat::Game(GameKind::Pyramid),
                3 => a.category() == AwardCat::Game(GameKind::Tripeaks),
                4 => a.category() == AwardCat::Challenges,
                5 => a.category() == AwardCat::Events,
                6 => a.category() == AwardCat::Global,
                _ => true,
            })
            .collect();
        let top = ty + 50.0;
        let area = Rect::new(r.x - 6.0, top, r.w + 12.0, r.bottom() - top);
        let cols = if r.w >= 560.0 { 2 } else { 1 };
        let gap = 12.0;
        let cw = (r.w - gap * (cols as f32 - 1.0)) / cols as f32;
        // each row is as tall as its longest description needs
        let descs: Vec<Vec<String>> = list
            .iter()
            .map(|a| {
                let d = if self.prog.achievements.contains_key(a.id) { a.earned_desc() } else { a.desc.to_string() };
                self.ui.wrap(&d, cw - 94.0, 12.5, Weight::Regular)
            })
            .collect();
        let mut content = 0.0;
        let rows: Vec<(f32, f32)> = descs
            .chunks(cols)
            .map(|c| {
                let rh = 92.0 + (c.iter().map(|l| l.len()).max().unwrap_or(1).max(1) - 1) as f32 * 17.0;
                content += rh + 10.0;
                (content - rh - 10.0, rh)
            })
            .collect();
        self.scroll_area(area, content);
        self.ui.clip(Some(area));
        let today = self.today;
        for (i, a) in list.iter().enumerate() {
            let x = r.x + (i % cols) as f32 * (cw + gap);
            let (ry, rh) = rows[i / cols];
            let y = area.y + ry - self.modal_scroll;
            if y > area.bottom() || y + rh < area.y {
                continue;
            }
            let when = self.prog.achievements.get(a.id).copied();
            let got = when.is_some();
            self.ui.rrect(x, y, cw, rh, 16.0, Color::new(1.0, 1.0, 1.0, if got { 0.075 } else { 0.035 }));
            self.ui.rrect_line(x, y, cw, rh, 16.0, 1.0, if got { with_alpha(GILT, 0.5) } else { Color::new(1.0, 1.0, 1.0, 0.06) });
            // medallion: the group's colour and icon when earned, a grey silhouette until then
            let (icon, ca, cb) = match a.category() {
                AwardCat::Game(g) => {
                    let i = kind_index(g);
                    ([Icon::Suit(0), Icon::Pyramid, Icon::Peaks][i], TILE_COLORS[i].3, TILE_COLORS[i].4)
                }
                AwardCat::Challenges => (Icon::Calendar, "#7d9bff", "#3552b8"),
                AwardCat::Events => (Icon::Crown, "#b994ff", "#6a3fc8"),
                AwardCat::Global => (Icon::Trophy, "#ffd45a", "#c9851a"),
            };
            let (mx, my, mr) = (x + 40.0, y + rh / 2.0, 26.0);
            self.ui.circle(mx, my + 2.0, mr + 2.5, Color::new(0.0, 0.0, 0.0, 0.35));
            if got {
                self.ui.circle(mx, my, mr + 2.5, GILT);
                self.ui.circle(mx, my, mr, rgba(cb, 1.0));
                self.ui.circle(mx, my - 2.5, mr - 4.0, rgba(ca, 1.0));
                self.ui.icon(icon, mx - 12.0, my - 12.0, 24.0, WHITE);
            } else {
                self.ui.circle(mx, my, mr + 2.5, Color::new(1.0, 1.0, 1.0, 0.12));
                self.ui.circle(mx, my, mr, rgba("#1b2440", 1.0));
                self.ui.icon(icon, mx - 12.0, my - 12.0, 24.0, Color::new(1.0, 1.0, 1.0, 0.22));
                self.ui.circle(mx + mr * 0.72, my + mr * 0.72, 10.0, rgba("#2a3354", 1.0));
                self.ui.icon(Icon::Lock, mx + mr * 0.72 - 7.0, my + mr * 0.72 - 7.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.55));
            }
            // points pill
            let pt = format!("{}", a.points());
            let pw = 44.0;
            let (px, py) = (x + cw - pw - 12.0, y + 12.0);
            if got {
                self.ui.rrect_grad(px, py, pw, 22.0, 11.0, rgba("#ffe08a", 1.0), rgba("#d9a441", 1.0));
            } else {
                self.ui.rrect(px, py, pw, 22.0, 11.0, Color::new(1.0, 1.0, 1.0, 0.07));
            }
            self.ui.text_c(&format!("{pt} pts"), px + pw / 2.0, py + 4.0, 11.5, Weight::Semi, if got { INK } else { MUTED });
            let tx = x + 80.0;
            let tw = cw - 80.0 - 14.0;
            let name = self.fit(a.name, tw - pw - 8.0, 15.0);
            self.ui.text(&name, tx, y + 13.0, 15.0, Weight::Semi, if got { TEXT } else { Color::new(1.0, 1.0, 1.0, 0.75) });
            for (k, d) in descs[i].iter().enumerate() {
                self.ui.text(d, tx, y + 37.0 + k as f32 * 17.0, 12.5, Weight::Regular, MUTED);
            }
            let ly = y + rh - 26.0;
            if let Some(t) = when {
                let date = crate::web::local(t as i64).map(|d| d.format("%b %-d, %Y").to_string()).unwrap_or_default();
                self.ui.icon(Icon::Check, tx, ly - 1.0, 15.0, GILT2);
                self.ui.text(&format!("Earned {date}"), tx + 20.0, ly, 12.0, Weight::Medium, GILT2);
            } else if let Some((have, need)) = a.progress(&self.prog, today) {
                let bw = tw - 58.0;
                self.ui.rrect(tx, ly + 4.0, bw, 7.0, 3.5, Color::new(1.0, 1.0, 1.0, 0.08));
                let f = have as f32 / need.max(1) as f32;
                if f > 0.0 {
                    self.ui.rrect_grad(tx, ly + 4.0, (bw * f).max(7.0), 7.0, 3.5, rgba("#8fd0ff", 1.0), rgba("#3a86e0", 1.0));
                }
                self.ui.text_r(&format!("{have}/{need}"), tx + tw, ly, 12.0, Weight::Medium, TEXT);
            } else {
                self.ui.text("Incomplete", tx, ly, 12.0, Weight::Medium, Color::new(1.0, 1.0, 1.0, 0.4));
            }
        }
        self.ui.clip(None);
    }

    fn calendar_body(&mut self, r: Rect, yy: &mut i32, mm: &mut u32, sel: &mut Date, act: &mut Option<Act>) {
        let today = self.today;
        // a phone held sideways: the month on the left, the chosen day on the right
        let two = rail_w(self.ui.w, self.ui.h) > 0.0;
        let full = r;
        let r = if two { Rect::new(r.x, r.y - 6.0, r.w * 0.45, r.h + 6.0) } else { r };
        let first = Date { y: *yy, m: *mm, d: 1 };
        // month header
        let title = format!("{} {}", first.month_name(), first.y);
        self.ui.text_c(&title, r.x + r.w / 2.0, r.y + 6.0, 18.0, Weight::Semi, TEXT);
        if self.ui.button(Rect::new(r.x, r.y, 38.0, 38.0), "", Some(Icon::ChevL), Style::Glass) {
            if *mm == 1 {
                *mm = 12;
                *yy -= 1;
            } else {
                *mm -= 1;
            }
        }
        let at_now = *yy > today.y || (*yy == today.y && *mm >= today.m);
        if !at_now && self.ui.button(Rect::new(r.x + r.w - 38.0, r.y, 38.0, 38.0), "", Some(Icon::ChevR), Style::Glass) {
            if *mm == 12 {
                *mm = 1;
                *yy += 1;
            } else {
                *mm += 1;
            }
        }
        let mut y = r.y + 54.0;
        let cell = (r.w / 7.0).min(64.0);
        let gx = r.x + (r.w - cell * 7.0) / 2.0;
        for (i, d) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
            self.ui.text_c(d, gx + i as f32 * cell + cell / 2.0, y, 12.0, Weight::Medium, MUTED);
        }
        y += 24.0;
        let start = first.weekday() as usize;
        let dim = first.days_in_month();
        let weeks_n = (start + dim as usize).div_ceil(7) as f32;
        // leave room below the grid for the badge line and the day's three challenges
        let room = r.bottom() - y - if two { 0.0 } else { 12.0 + 28.0 + 26.0 + season::CHALLENGES_PER_DAY as f32 * if r.w < 420.0 { 58.0 } else { 44.0 } };
        let ch = (room / weeks_n - 6.0).min(cell * 0.8).clamp(24.0, 48.0);
        let tight = ch < 36.0;
        for day in 1..=dim {
            let idx = start + day as usize - 1;
            let (c, rr) = (idx % 7, idx / 7);
            let cx = gx + c as f32 * cell;
            let cy = y + rr as f32 * (ch + 6.0);
            let date = Date { y: *yy, m: *mm, d: day };
            let future = date.days() > today.days();
            let done = self.prog.challenges_done_on(&date.key());
            let event_won = self.prog.event_stage(&date.key()) >= 3;
            let rect = Rect::new(cx + 3.0, cy, cell - 6.0, ch);
            let is_sel = date == *sel;
            let is_today = date == today;
            let bg = if is_sel { Color::new(1.0, 0.85, 0.45, 0.22) } else if self.ui.hover(rect) && !future { Color::new(1.0, 1.0, 1.0, 0.10) } else { Color::new(1.0, 1.0, 1.0, if future { 0.02 } else { 0.05 }) };
            self.ui.rrect(rect.x, rect.y, rect.w, rect.h, 12.0, bg);
            if is_today {
                self.ui.rrect_line(rect.x, rect.y, rect.w, rect.h, 12.0, 1.5, GILT);
            }
            self.ui.text_c(&day.to_string(), rect.x + rect.w / 2.0, rect.y + if tight { 2.0 } else { 7.0 }, if tight { 13.0 } else { 14.0 }, Weight::Medium, if future { Color::new(1.0, 1.0, 1.0, 0.28) } else { TEXT });
            // one dot per daily challenge
            let n = season::CHALLENGES_PER_DAY;
            for k in 0..n {
                let dx = rect.x + rect.w / 2.0 + (k as f32 - (n as f32 - 1.0) / 2.0) * 7.0;
                let c = if k < done { GILT2 } else { Color::new(1.0, 1.0, 1.0, if future { 0.06 } else { 0.16 }) };
                self.ui.circle(dx, rect.y + ch - if tight { 5.5 } else { 10.0 }, if tight { 1.8 } else { 2.4 }, c);
            }
            if event_won {
                self.ui.circle(rect.x + rect.w - 8.0, rect.y + 8.0, 3.5, rgba("#a77bff", 1.0));
            }
            if !future {
                if self.ui.hover(rect) {
                    self.ui.hand = true;
                }
                if self.ui.click(rect) {
                    *sel = date;
                    self.ui.sounds_clicked = true;
                }
            }
        }
        let weeks = (start + dim as usize).div_ceil(7);
        y += weeks as f32 * (ch + 6.0) + 12.0;
        let r = if two {
            y = full.y + 4.0;
            Rect::new(r.right() + 24.0, full.y, full.w - r.w - 24.0, full.h)
        } else {
            r
        };
        // monthly badge progress
        let pd = self.prog.perfect_days(*yy, *mm);
        let needs = season::badge_needs(*yy, *mm);
        let badge = self.prog.month_badge(*yy, *mm);
        let next = match badge {
            None => Some((needs[0], "Bronze")),
            Some(Badge::Bronze) => Some((needs[1], "Silver")),
            Some(Badge::Silver) => Some((needs[2], "Gold")),
            Some(Badge::Gold) => None,
        };
        let have = badge.map_or("No badge yet".to_string(), |b| format!("{} badge", b.label()));
        let line = match next {
            Some((n, name)) => format!("{have} · {pd} perfect days · {} more for {name}", n.saturating_sub(pd)),
            None => format!("{have} · every day perfect"),
        };
        self.ui.icon(Icon::Medal, r.x, y - 2.0, 18.0, if badge.is_some() { GILT2 } else { MUTED });
        let line = match next {
            Some((n, name)) if self.ui.measure(&line, 12.5, Weight::Medium) > r.w - 26.0 => format!("{pd} perfect days · {} more for {name}", n.saturating_sub(pd)),
            _ => line,
        };
        let line = self.fit(&line, r.w - 26.0, 12.5);
        self.ui.text(&line, r.x + 26.0, y, 12.5, Weight::Medium, MUTED);
        y += 28.0;
        // the selected day's three challenges
        let label = format!("{} {} {}", weekday_name(sel.weekday()), sel.month_name(), sel.d);
        self.ui.text(&label, r.x, y, 15.0, Weight::Semi, GILT2);
        y += 26.0;
        let fair = (r.bottom() - y) / season::CHALLENGES_PER_DAY as f32;
        let rh = fair.clamp(44.0, 58.0);
        // challenges are fitted to the player's level in each game (season::challenge_tier)
        let lv = self.prog.day_levels(&sel.key());
        for o in self.prog.challenges(&sel.key()) {
            let season::ObjKind::Challenge(t) = o.kind else { continue };
            let done = self.prog.challenge_done(&o.date, o.slot());
            let tc = rgba(t.color(), 1.0);
            let room = r.w - 34.0 - 100.0;
            // the APK challenge type up front: "Medium Score Challenge · Klondike"
            let mut head = format!("{} · {}", o.title(), o.game.name());
            let mut goal = o.text.to_string();
            // (a narrow row keeps the title short and names the deal on the second line)
            let narrow = r.w < 420.0;
            if narrow {
                head = head.replacen(" Challenge", "", 1);
            }
            if o.difficulty != Difficulty::Easy {
                let long = format!("{head} · {} deal", o.difficulty.label());
                if narrow || self.ui.measure(&long, 13.5, Weight::Semi) > room {
                    goal += &format!(" · {}", o.difficulty.label());
                } else {
                    head = long;
                }
            }
            // (still too long: the game and tier, as the goal says the rest)
            if self.ui.measure(&head, 13.5, Weight::Semi) > room {
                head = format!("{} · {}", o.game.name(), t.label());
            }
            let head = self.fit_in(&head, room, 13.5, Weight::Semi);
            // a goal too long for one line takes a second where the screen has the height
            let full = format!("{goal} · Lv\u{a0}{}", lv[o.slot() as usize]);
            let goal = self.fit_lines(&full, room, 11.5, Weight::Regular, if fair >= 57.0 { 2 } else { 1 });
            // (with no height for that, the goal matters more than the level)
            let goal = if goal.iter().any(|l| l.ends_with('…')) { self.fit_lines(o.text, room, 11.5, Weight::Regular, goal.len()) } else { goal };
            let rh = if goal.len() > 1 { fair.min(64.0) } else { rh };
            self.ui.rrect(r.x, y, r.w, rh - 6.0, 12.0, Color::new(1.0, 1.0, 1.0, 0.05));
            self.ui.circle(r.x + 18.0, y + (rh - 6.0) / 2.0, 6.0, if done { GILT2 } else { tc });
            self.ui.text(&head, r.x + 34.0, y + 5.0, 13.5, Weight::Semi, TEXT);
            for (i, l) in goal.iter().enumerate() {
                self.ui.text(l, r.x + 34.0, y + 24.0 + i as f32 * 15.0, 11.5, Weight::Regular, MUTED);
            }
            let br = Rect::new(r.x + r.w - 88.0, y + (rh - 6.0 - 30.0) / 2.0, 80.0, 30.0);
            if done {
                self.ui.text_r("Done", r.x + r.w - 14.0, y + (rh - 6.0) / 2.0 - 8.0, 13.0, Weight::Medium, GILT2);
            } else if self.ui.button(br, if self.goal_in_progress(&o.id()) { "Continue" } else { "Play" }, None, Style::Gold) {
                *act = Some(Act::Obj(o.clone()));
            }
            y += rh;
        }
        let _ = Tier::ALL;
    }

    fn win_body(&mut self, r: Rect, info: &WinInfo, act: &mut Option<Act>) {
        let mut y = r.y - 6.0;
        let sub = if info.boards > 1 {
            format!("{} · {} · Board {} of {}", info.kind.name(), info.difficulty.label(), info.round, info.boards)
        } else if info.round > 1 {
            format!("{} · {} · Board {}", info.kind.name(), info.difficulty.label(), info.round)
        } else {
            format!("{} · {}", info.kind.name(), info.difficulty.label())
        };
        self.ui.text(&sub, r.x, y - 6.0, 14.0, Weight::Regular, MUTED);
        if let Some((goal, why)) = &info.missed {
            // the goal and how close it came, where a win shows its total
            y += 20.0;
            let (tx, tw) = (r.x + 46.0, r.w - 60.0);
            // (how close it came takes a second line on a narrow phone)
            let near = self.fit_lines(why, tw, 13.5, Weight::Medium, 2);
            let extra = (near.len().max(1) - 1) as f32 * 19.0;
            let q = Rect::new(r.x, y, r.w, 76.0 + extra);
            let red = Color::new(1.0, 0.50, 0.45, 1.0);
            self.ui.rrect(q.x, q.y, q.w, q.h, 16.0, with_alpha(red, 0.12));
            self.ui.rrect_line(q.x, q.y, q.w, q.h, 16.0, 1.0, with_alpha(red, 0.45));
            self.ui.icon(Icon::Close, q.x + 14.0, q.y + 14.0, 20.0, red);
            let fit1 = |s: &str, sizes: [f32; 3], wt| sizes.into_iter().find(|&z| self.ui.measure(s, z, wt) <= tw).unwrap_or(sizes[2]);
            let z = fit1(goal, [16.0, 14.5, 12.5], Weight::Semi);
            self.ui.text(goal, tx, q.y + 14.0, z, Weight::Semi, TEXT);
            for (i, l) in near.iter().enumerate() {
                self.ui.text(l, tx, q.y + 42.0 + i as f32 * 19.0, 13.5, Weight::Medium, red);
            }
            y += 88.0 + extra;
        } else {
            // the total, counted up, over what it is made of
            y += 22.0;
            let t = if self.prog.settings.reduce_motion || self.script.is_some() { 1.0 } else { ((self.now - self.modal_t - 0.15) / 0.8).clamp(0.0, 1.0) };
            let total = (info.carry + info.base + info.bonus) as f64 * (1.0 - (1.0 - t).powi(3));
            let cx = r.center().x;
            self.ui.text_c(&fmt_num(total.round() as i64), cx, y, 46.0, Weight::Semi, GILT2);
            y += 56.0;
            let under = match (info.best, info.carry > 0) {
                (true, _) => "New best score".to_string(),
                (_, true) => format!("Total, with {} from earlier boards", fmt_num(info.carry as i64)),
                _ => "Total score".to_string(),
            };
            self.ui.text_c(&under, cx, y, 13.0, if info.best { Weight::Semi } else { Weight::Medium }, if info.best { GILT2 } else { MUTED });
            y += 30.0;
        }
        let cells = [
            ("Score", fmt_num(info.base as i64)),
            ("Time bonus", format!("+{}", fmt_num(info.bonus as i64))),
            ("Time", fmt_time(info.secs as f64)),
            ("Moves", info.moves.to_string()),
        ];
        let cw = (r.w - 24.0) / 4.0;
        for (i, (l, v)) in cells.iter().enumerate() {
            let q = Rect::new(r.x + i as f32 * (cw + 8.0), y, cw, 62.0);
            self.ui.rrect(q.x, q.y, q.w, q.h, 16.0, Color::new(1.0, 1.0, 1.0, 0.06));
            self.ui.rrect_line(q.x, q.y, q.w, q.h, 16.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.09));
            self.ui.text_c(v, q.center().x, q.y + 11.0, 17.0, Weight::Semi, TEXT);
            self.ui.text_c(l, q.center().x, q.y + 37.0, 11.5, Weight::Medium, MUTED);
        }
        y += 80.0;
        // the game's own level, filling up
        let line = if info.can_next {
            // part-way through a set: the XP comes with its last board
            let set = season::win_xp(info.kind, info.difficulty, false, info.boards);
            format!("Clear board {} for +{} XP", info.boards, fmt_num(set as i64))
        } else if info.xp == 0 && info.difficulty == Difficulty::Random {
            "Random deal · no XP".to_string()
        } else {
            format!("+{} XP", fmt_num(info.xp as i64))
        };
        // (a sideways phone has no height for it: the buttons come first)
        if y + 30.0 <= r.bottom() - 48.0 {
            let gl = self.prog.game_level(info.kind);
            let accent = rgba(crate::lobby::ACCENT[kind_index(info.kind)], 1.0);
            let line = self.fit(&line, r.w * 0.5, 14.0);
            self.ui.text(&line, r.x, y, 14.0, Weight::Semi, GILT2);
            let lt = self.fit(&format!("Level {} · {}", gl.level, season::game_level_title(info.kind, gl.level)), r.w * 0.48, 13.0);
            self.ui.text_r(&lt, r.right(), y + 1.0, 13.0, Weight::Medium, accent);
            self.bar(r.x, y + 24.0, r.w, gl.into as f32 / gl.need.max(1) as f32, accent);
        }
        y += 44.0;
        let mut rewards: Vec<(Icon, String)> = vec![];
        if let Some(l) = info.game_level_up {
            rewards.push((Icon::Trophy, format!("{} level {l}: {}", info.kind.name(), season::game_level_title(info.kind, l))));
        }
        if let Some(d) = &info.obj_done {
            rewards.push((Icon::Crown, d.clone()));
        }
        if let Some(n) = info.event_done {
            rewards.push((Icon::Trophy, format!("{n} finished, trophy earned")));
        }
        rewards.extend(info.unlocked.iter().take(4).map(|a| (Icon::Medal, format!("Victory: {}", a.name))));
        for (icon, text) in rewards {
            // a very short window shows the ones that fit
            if y + 36.0 > r.bottom() - 56.0 {
                break;
            }
            self.ui.rrect(r.x, y, r.w, 36.0, 12.0, with_alpha(GILT, 0.12));
            self.ui.icon(icon, r.x + 12.0, y + 9.0, 18.0, GILT2);
            let text = self.fit(&text, r.w - 52.0, 14.0);
            self.ui.text(&text, r.x + 40.0, y + 9.0, 14.0, Weight::Medium, TEXT);
            y += 42.0;
        }
        let by = r.y + r.h - 48.0;
        let bw = (r.w - 12.0) / 2.0;
        if self.ui.button(Rect::new(r.x, by, bw, 48.0), "Home", Some(Icon::Grid), Style::Glass) {
            *act = Some(Act::Home);
        }
        if let Some(o) = &info.next_stage {
            // Today's event: the next stage is the default choice
            let n = match o.kind {
                season::ObjKind::Event(s) => s + 1,
                _ => 1,
            };
            if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), &format!("Play stage {n}"), Some(Icon::Play), Style::Gold) {
                *act = Some(Act::ObjNow(o.clone()));
            }
        } else if info.missed.is_some() {
            // the board is clear but the goal wasn't met: have another go at it
            if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Try again", Some(Icon::Recycle), Style::Gold) {
                *act = Some(Act::Restart);
            }
        } else if let (Some(d), false) = (info.challenge_day, info.can_next) {
            // a daily challenge: back to that day's challenges, not another game
            if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Challenges", Some(Icon::Calendar), Style::Gold) {
                *act = Some(Act::Challenges(d));
            }
        } else if info.can_next {
            if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Next board", Some(Icon::Play), Style::Gold) {
                *act = Some(Act::NextRound);
            }
        } else if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "New deal", Some(Icon::Play), Style::Gold) {
            *act = Some(Act::Play(info.kind, self.prog.difficulty(info.kind)));
        }
    }
}

fn weekday_name(d: u32) -> &'static str {
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][(d % 7) as usize]
}

/// Vegas money: "$25", "-$52".
pub fn fmt_money(v: i64) -> String {
    if v < 0 { format!("-${}", fmt_num(-v)) } else { format!("${}", fmt_num(v)) }
}

// ---------- Settings > Updates ----------

fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

impl App {
    /// The lines of text the updates section shows under its heading, for the phase
    /// it's in: (text, size, weight, colour).
    fn updates_lines(&self, w: f32) -> Vec<(String, f32, Weight, Color)> {
        use crate::update::Phase;
        let warn = Color::new(1.0, 0.62, 0.55, 1.0);
        let mut out: Vec<(String, f32, Weight, Color)> = vec![];
        let para = |out: &mut Vec<(String, f32, Weight, Color)>, t: &str, size: f32, wt: Weight, c: Color| {
            for l in self.ui.wrap(t, w, size, wt) {
                out.push((l, size, wt, c));
            }
        };
        match self.updater.phase() {
            Phase::Idle => para(&mut out, "Checks GitHub for a newer version. Nothing is sent but the request itself.", 13.0, Weight::Regular, MUTED),
            Phase::Checking => para(&mut out, "Checking for updates…", 14.0, Weight::Medium, TEXT),
            Phase::Latest => para(&mut out, "You have the newest version.", 14.0, Weight::Medium, TEXT),
            Phase::Found { version, notes, .. } => {
                para(&mut out, &format!("Version {version} is ready"), 15.0, Weight::Semi, GILT2);
                for n in notes.iter().take(4) {
                    para(&mut out, &format!("•  {n}"), 13.0, Weight::Regular, TEXT);
                }
                para(&mut out, self.updater.kind.how(), 12.0, Weight::Regular, MUTED);
            }
            Phase::Downloading { version, .. } => para(&mut out, &format!("Downloading version {version}…"), 14.0, Weight::Medium, TEXT),
            Phase::Installing { version, note } => para(&mut out, &format!("Installing version {version}: {note}"), 14.0, Weight::Medium, TEXT),
            Phase::Restarting => para(&mut out, "Restarting…", 14.0, Weight::Medium, TEXT),
            Phase::Failed { msg } => para(&mut out, &msg, 13.0, Weight::Medium, warn),
        }
        out
    }

    /// Settings > Updates, drawn from `y`; returns the y below it.
    /// The web version is always the newest, so there it's only the version number.
    fn updates_section(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        if cfg!(target_arch = "wasm32") {
            self.ui.text(&format!("Version {}", crate::update::CURRENT), x, y, 13.0, Weight::Regular, MUTED);
            return y + 24.0;
        }
        use crate::update::Phase;
        self.ui.text("Updates", x, y, 15.0, Weight::Semi, GILT2);
        y += 24.0;
        let have = format!("You have version {}", crate::update::CURRENT);
        self.ui.text(&have, x, y, 14.0, Weight::Medium, TEXT);
        y += 26.0;
        for (l, size, wt, c) in self.updates_lines(w) {
            self.ui.text(&l, x, y, size, wt, c);
            y += size + 8.0;
        }
        let phase = self.updater.phase();
        if let Phase::Downloading { got, total, .. } = phase {
            let f = if total > 0 { (got as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
            self.ui.rrect(x, y + 6.0, w, 8.0, 4.0, Color::new(1.0, 1.0, 1.0, 0.14));
            self.ui.rrect_grad(x, y + 6.0, (w * f).max(8.0), 8.0, 4.0, rgba("#ffd97a", 1.0), rgba("#d9a441", 1.0));
            let t = if total > 0 { format!("{:.0}%  ·  {} of {}", f * 100.0, mb(got), mb(total)) } else { mb(got) };
            self.ui.text(&t, x, y + 18.0, 12.0, Weight::Regular, MUTED);
            y += 40.0;
        }
        // the buttons: (label, action, gold = the main choice)
        let mut row: Vec<(String, u8, bool)> = vec![];
        match &phase {
            Phase::Idle | Phase::Latest => row.push(("Check for updates".into(), 1, true)),
            Phase::Checking | Phase::Installing { .. } | Phase::Restarting => {}
            Phase::Found { size, .. } => {
                if self.updater.kind.can_install() && size.is_some() {
                    row.push((format!("Update now  ·  {}", mb(size.unwrap_or(0))), 2, true));
                }
                row.push(("Download page".into(), 3, !self.updater.kind.can_install() || size.is_none()));
            }
            Phase::Downloading { .. } => row.push(("Cancel".into(), 4, false)),
            Phase::Failed { .. } => {
                row.push(("Try again".into(), 1, true));
                row.push(("Download page".into(), 3, false));
            }
        }
        y += 8.0;
        let mut bx = x;
        for (label, act, gold) in row {
            let bw = self.ui.measure(&label, 14.0, Weight::Medium) + 44.0;
            if self.ui.button(Rect::new(bx, y, bw, 40.0), &label, None, if gold { Style::Gold } else { Style::Glass }) {
                match act {
                    1 => self.updater.check(),
                    2 => self.updater.install(),
                    3 => crate::update::open_page(&crate::update::release_page()),
                    _ => self.updater.cancel(),
                }
            }
            bx += bw + 12.0;
        }
        y + 56.0
    }
}
