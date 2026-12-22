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
    Resume,
    Home,
    Open(Modal),
    Close,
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
            Act::Play(k, d) if self.game_in_progress() => self.open_modal(Modal::ConfirmNew(NewChoice::Play(k, d))),
            Act::Obj(o) if self.other_obj_in_progress(&o).is_some() => self.open_modal(Modal::ConfirmNew(NewChoice::Obj(o))),
            Act::Play(k, d) | Act::PlayNow(k, d) => self.new_game(k, d, None),
            Act::Obj(o) | Act::ObjNow(o) => self.start_objective(o),
            Act::Restart => self.restart(),
            Act::NextRound => self.next_round(),
            Act::Resume => self.resume(),
            Act::Home => self.go_home(),
            Act::Challenges(d) => {
                self.go_home();
                self.open_modal(Modal::Calendar { y: d.y, m: d.m, sel: d });
            }
            Act::Open(m) => self.open_modal(m),
            Act::Close => self.close_modal(),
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
        let tb = top_bar_h(w);
        let hh = hud_h(w);
        let kind = p.kind();
        let ki = kind_index(kind);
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
        let started = !p.history.is_empty();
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
        // ---- top bar: back, game XP, score ----
        self.ui.rail(Rect::new(0.0, 0.0, w, tb), true);
        let br = Rect::new(0.0, 0.0, tb, tb);
        let bhov = self.ui.hover(br);
        self.ui.rect(0.0, 0.0, tb, tb - 2.0, Color::new(0.0, 0.0, 0.0, if bhov { 0.12 } else { 0.34 }));
        self.ui.rect(tb, 0.0, 1.5, tb - 2.0, rgba("#d1a640", 0.55));
        let isz = tb * 0.5;
        self.ui.icon(Icon::Back, (tb - isz) / 2.0, (tb - isz) / 2.0, isz, WHITE);
        if bhov {
            self.ui.hand = true;
        }
        if self.ui.click(br) {
            act = Some(Act::Home);
        }
        // XP pill with the game's level ball
        let pw = if small { 150.0 } else { 210.0 };
        let px = tb + 8.0;
        let py = 6.0;
        let ph = tb - 12.0;
        self.ui.rrect_grad(px, py, pw, ph, 8.0, Color::new(0.0, 0.0, 0.0, 0.55), Color::new(0.0, 0.0, 0.0, 0.32));
        self.ui.rrect_line(px, py, pw, ph, 8.0, 1.0, rgba("#e8c877", 0.30));
        let (_, _, _, la, lb) = TILE_COLORS[ki];
        let r = ph * 0.36;
        self.level_orb(px + 10.0 + r, py + ph / 2.0, r, &glv, rgba(la, 1.0), rgba(lb, 1.0));
        let xs = format!("{} XP", fmt_num(xp as i64));
        let fs = if small { 19.0 } else { 23.0 };
        let tx0 = px + 2.0 * r + 22.0;
        self.ui.text_c(&xs, tx0 + (px + pw - tx0) / 2.0, py + (ph - fs * 1.2) / 2.0, fs, Weight::Medium, WHITE);
        // score on the right
        let ss = format!("Score: {score}");
        self.ui.text_r(&ss, w - 14.0, (tb - fs * 1.2) / 2.0, fs, Weight::Medium, WHITE);

        // ---- second line: level and rules on the left, moves and time on the right ----
        let ly = tb + 6.0;
        let ls = if small { 15.0 } else { 18.0 };
        let right = if small { format!("{moves} moves   {time}") } else { format!("Moves {moves}     {time}") };
        let rw = self.ui.measure(&right, ls, Weight::Medium);
        let sub_fit = self.fit(&sub, w - rw - 44.0, ls);
        self.ui.text(&sub_fit, 14.0, ly, ls, Weight::Medium, TEXT);
        self.ui.text_r(&right, w - 14.0, ly, ls, Weight::Medium, TEXT);
        let _ = hh;
        self.hud_seen.clear();
        for (label, val) in [("SCORE", &score), ("TIME", &time), ("MOVES", &moves)] {
            self.hud_seen.push(format!("{label} {val}"));
        }

        // ---- bottom toolbar ----
        let th = tool_bar_h(w);
        let ty = h - th;
        self.ui.rail(Rect::new(0.0, ty, w, th), false);
        // daily challenges and events are played unaided: no Solver, no Hint
        let guided = self.guided();
        let items: [(usize, Icon, &str, bool, &str); 6] = [
            (0, Icon::Add, "New", true, "#4aa8ff"),
            (1, Icon::Key, &slabel, true, scol),
            (2, Icon::Hint, "Hint", !finished, "#ffe066"),
            (3, Icon::Recycle, "Undo All", started && !finished, "#e0a35a"),
            (4, Icon::Undo, "Undo", can_undo, "#e0a35a"),
            (5, Icon::Dots, "More", true, "#ffffff"),
        ];
        let items: Vec<_> = items.into_iter().filter(|it| guided || !matches!(it.0, 1 | 2)).collect();
        let maxw = w.min(720.0);
        let x0 = (w - maxw) / 2.0;
        let cw = maxw / items.len() as f32;
        let isz = if small { 26.0 } else { 30.0 };
        let lfs = if small { 13.0 } else { 15.0 };
        for (at, (i, icon, label, enabled, col)) in items.iter().enumerate() {
            let i = *i;
            let r = Rect::new(x0 + at as f32 * cw, ty, cw, th);
            let hov = *enabled && self.ui.hover(r);
            let on = i == 1 && solver_on;
            if on {
                self.ui.rrect(r.x + 6.0, r.y + 5.0, r.w - 12.0, r.h - 10.0, 10.0, rgba(scol, 0.16));
                self.ui.rrect_line(r.x + 6.0, r.y + 5.0, r.w - 12.0, r.h - 10.0, 10.0, 1.2, rgba(scol, 0.55));
            } else if hov {
                self.ui.rrect(r.x + 6.0, r.y + 5.0, r.w - 12.0, r.h - 10.0, 10.0, Color::new(1.0, 1.0, 1.0, 0.08));
            }
            let a = if *enabled { 1.0 } else { 0.35 };
            let cy = r.y + (th - isz - lfs * 1.25 - 2.0) / 2.0;
            self.ui.icon(*icon, r.x + (cw - isz) / 2.0, cy, isz, rgba(col, a));
            self.ui.text_c(label, r.x + cw / 2.0, cy + isz + 2.0, lfs, Weight::Medium, Color::new(1.0, 1.0, 1.0, if *enabled { 0.95 } else { 0.4 }));
            if hov {
                self.ui.hand = true;
            }
            if *enabled && self.ui.click(r) {
                act = Some(match i {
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
        if self.ui.measure(s, size, Weight::Regular) <= maxw {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && self.ui.measure(&format!("{t}…"), size, Weight::Regular) > maxw {
            t.pop();
        }
        format!("{}…", t.trim_end())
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
        self.ui.rect(0.0, 0.0, sw, sh, Color::new(0.0, 0.01, 0.05, 0.62));
        let w = w.min(sw - 20.0);
        let h = h.min(sh - 20.0);
        let x = (sw - w) / 2.0;
        let y = (sh - h) / 2.0;
        self.ui.shadow(x, y, w, h, 24.0, 0.8);
        self.ui.rrect_grad(x, y, w, h, 24.0, rgba("#121b3f", 0.98), rgba("#070c22", 0.98));
        self.ui.rrect_tex(&self.ui.mat.leather, Rect::new(x, y, w, h), 24.0, 420.0, Color::new(1.0, 1.0, 1.0, 0.30));
        self.ui.rrect_line(x, y, w, h, 24.0, 1.6, rgba("#e3bd62", 0.70));
        self.ui.rrect_line(x + 5.0, y + 5.0, w - 10.0, h - 10.0, 19.0, 1.0, rgba("#e3bd62", 0.16));
        self.ui.rrect_grad(x + 1.0, y + 1.0, w - 2.0, 80.0, 24.0, Color::new(1.0, 1.0, 1.0, 0.05), Color::new(1.0, 1.0, 1.0, 0.0));
        let ts = if w < 420.0 { 20.0 } else { 23.0 };
        self.ui.text(title, x + 26.0, y + 22.0, ts, Weight::Semi, TEXT);
        let mut close = false;
        if closable {
            if self.ui.button(Rect::new(x + w - 54.0, y + 16.0, 38.0, 38.0), "", Some(Icon::Close), Style::Ghost) {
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
        let (r, close) = self.dialog("No more moves", 460.0, if self.guided() { 432.0 } else { 290.0 }, true);
        let mut keep = !close;
        if !self.guided() {
            let text = "There are no plays left here. Undo a few moves, or start this deal again: every daily deal is proven to reach its goal.";
            self.ui.text_wrap(text, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
            let bw = (r.w - 10.0) / 2.0;
            let by = r.bottom() - 102.0;
            if self.ui.button(Rect::new(r.x, by, r.w, 46.0), "Undo", Some(Icon::Undo), Style::Gold) {
                *act = Some(Act::Undo);
                keep = false;
            }
            if self.ui.button(Rect::new(r.x, by + 56.0, bw, 46.0), "Restart", Some(Icon::Recycle), Style::Glass) {
                *act = Some(Act::Restart);
            }
            if self.ui.button(Rect::new(r.x + bw + 10.0, by + 56.0, bw, 46.0), "Home", Some(Icon::Grid), Style::Glass) {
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
        let mut by = r.y + r.h - 46.0 * 4.0 - 30.0;
        match back {
            Some(n) => {
                if self.ui.button(Rect::new(r.x, by, r.w, 46.0), &format!("Go back {}", moves_word(n)), Some(Icon::Undo), Style::Gold) {
                    *act = Some(Act::Rescue(false));
                    keep = false;
                }
                if self.ui.button(Rect::new(r.x, by + 56.0, r.w, 46.0), "Go back and show me how", Some(Icon::Key), Style::Glass) {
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
        by += 112.0;
        let can_undo = self.play.as_ref().is_some_and(|p| !p.history.is_empty());
        if can_undo && self.ui.button(Rect::new(r.x, by, bw, 46.0), "Undo", Some(Icon::Undo), Style::Glass) {
            *act = Some(Act::Undo);
            keep = false;
        }
        if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "Restart", Some(Icon::Recycle), Style::Glass) {
            *act = Some(Act::Restart);
        }
        by += 56.0;
        if self.ui.button(Rect::new(r.x, by, bw, 46.0), "Home", Some(Icon::Grid), Style::Glass) {
            *act = Some(Act::Home);
        }
        if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "New game", None, Style::Glass) {
            let k = self.play.as_ref().map_or(GameKind::Klondike, |p| p.kind());
            // no moves are left, so there is nothing to lose: no need to ask
            *act = Some(Act::PlayNow(k, self.prog.difficulty(k)));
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
            Modal::Settings { confirm_reset } => {
                let (r, close) = self.dialog("Settings", 560.0, 750.0, true);
                keep &= !close;
                let mut confirm = *confirm_reset;
                self.settings_body(r, &mut confirm, &mut act);
                next = Some(Modal::Settings { confirm_reset: confirm });
            }
            Modal::Stats => {
                let (r, close) = self.dialog("Statistics", 640.0, 620.0, true);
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
                let (r, close) = self.dialog("Daily challenges", 560.0, 860.0, true);
                keep &= !close;
                let (mut yy, mut mm, mut s) = (*y, *mo, *sel);
                self.calendar_body(r, &mut yy, &mut mm, &mut s, &mut act);
                next = Some(Modal::Calendar { y: yy, m: mm, sel: s });
            }
            Modal::Win(info) => {
                let title = match info.kind {
                    _ if info.goal => "Challenge complete!",
                    GameKind::Klondike => "Solved!",
                    GameKind::Pyramid => "Pyramid cleared!",
                    GameKind::Tripeaks => "All peaks cleared!",
                };
                let mut extra = if info.unlocked.is_empty() { 0.0 } else { 34.0 + info.unlocked.len().min(4) as f32 * 30.0 };
                extra += 30.0 + if info.level_up.is_some() { 30.0 } else { 0.0 } + if info.game_level_up.is_some() { 30.0 } else { 0.0 } + if info.obj_done.is_some() { 30.0 } else { 0.0 } + if info.event_done.is_some() { 30.0 } else { 0.0 } + if info.carry > 0 { 30.0 } else { 0.0 };
                let (r, _) = self.dialog(title, 460.0, 430.0 + extra, false);
                self.win_body(r, info, &mut act);
            }
            Modal::Stuck => keep &= self.stuck_body(&mut act),
            Modal::Rescue => keep &= self.rescue_body(&mut act),
            Modal::ConfirmNew(choice) => {
                let cur = match choice {
                    NewChoice::Play(..) => self.free_in_progress(),
                    NewChoice::Obj(o) => self.other_obj_in_progress(o),
                };
                let (r, close) = self.dialog("Leave this game?", 460.0, 250.0, true);
                keep &= !close;
                let what = match choice {
                    NewChoice::Play(k, d) => format!("a new {} {} game", d.label(), k.name()),
                    NewChoice::Obj(o) => format!("this {}", o.title().to_lowercase()),
                };
                let msg = format!(
                    "Your {} game is still in progress. Starting {what} ends it, and it counts as a loss in your stats.",
                    cur.map_or("current", |k| k.name())
                );
                self.ui.text_wrap(&msg, r.x, r.y, r.w, 14.5, 22.0, Weight::Regular, MUTED);
                let bw = (r.w - 10.0) / 2.0;
                let by = r.y + r.h - 46.0;
                if self.ui.button(Rect::new(r.x, by, bw, 46.0), "Keep playing", Some(Icon::Play), Style::Glass) {
                    keep = false;
                }
                if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, 46.0), "Start new", None, Style::Gold) {
                    act = Some(match choice {
                        NewChoice::Play(k, d) => Act::PlayNow(*k, *d),
                        NewChoice::Obj(o) => Act::ObjNow(o.clone()),
                    });
                }
            }
            Modal::NewGame(k) => {
                // laid out like the APK's chooser: the game type on top (Klondike
                // scoring and draw, or how many boards for Pyramid / TriPeaks), every
                // difficulty with the XP its win pays, then Play and Cancel. Choices
                // stay a draft until Play starts a game with them.
                let k = *k;
                if self.draft.map_or(true, |d| d.kind != k) {
                    let o = self.k_options();
                    self.draft = Some(Draft { kind: k, level: self.prog.difficulty(k), scoring: o.scoring, draw: o.draw, boards: self.prog.boards(k) });
                }
                let mut dr = self.draft.unwrap();
                let (r, close) = self.dialog(&format!("New {} game", k.name()), 520.0, 720.0, true);
                keep &= !close;
                let mut y = r.y - 4.0;
                let seg = Rect::new(r.x, y, r.w, 40.0);
                const MODES: [(klondike::Scoring, u8); 6] = [
                    (klondike::Scoring::Standard, 1),
                    (klondike::Scoring::Standard, 3),
                    (klondike::Scoring::Vegas, 1),
                    (klondike::Scoring::Vegas, 3),
                    (klondike::Scoring::Cumulative, 1),
                    (klondike::Scoring::Cumulative, 3),
                ];
                let mode_name = |s: klondike::Scoring, d: u8| format!("{} (Draw {d})", s.label());
                if k == GameKind::Klondike {
                    let hov = self.ui.hover(seg);
                    if hov {
                        self.ui.hand = true;
                    }
                    self.ui.rrect(seg.x, seg.y, seg.w, seg.h, 12.0, Color::new(1.0, 1.0, 1.0, if hov || self.mode_menu { 0.12 } else { 0.07 }));
                    self.ui.rrect_line(seg.x, seg.y, seg.w, seg.h, 12.0, 1.0, if self.mode_menu { with_alpha(GILT, 0.75) } else { Color::new(1.0, 1.0, 1.0, 0.14) });
                    self.ui.text(&mode_name(dr.scoring, dr.draw), seg.x + 16.0, seg.y + 10.0, 16.0, Weight::Semi, TEXT);
                    self.ui.icon(Icon::ChevD, seg.x + seg.w - 34.0, seg.y + 10.0, 20.0, GILT2);
                    if self.ui.click(seg) {
                        self.mode_menu = !self.mode_menu;
                    }
                } else if let Some(i) = self.ui.segmented(seg, &["1 board", "2 boards", "3 boards"], dr.boards as usize - 1) {
                    dr.boards = i as u8 + 1;
                }
                y += 52.0;
                let cap = if k == GameKind::Klondike {
                    "Choose a difficulty · winnable deals earn XP".to_string()
                } else {
                    format!("Clear {} to earn the XP shown", if dr.boards == 1 { "the board".to_string() } else { format!("all {} boards", dr.boards) })
                };
                let cap = self.fit(&cap, r.w, 12.5);
                self.ui.text(&cap, r.x, y, 12.5, Weight::Medium, MUTED);
                y += 24.0;
                let foot = 72.0;
                let n = Difficulty::ALL.len() as f32;
                let rh = ((r.bottom() - y - foot) / n).clamp(40.0, 66.0);
                let tall = rh >= 54.0;
                const TIER_COLORS: [&str; 7] = ["#3fcf8e", "#4aa8ff", "#a77bff", "#ff9b3d", "#ff5470", "#f4c95d", "#8a93ad"];
                let draw3 = k == GameKind::Klondike && dr.draw == 3;
                let shown = if k == GameKind::Klondike { klondike::fit_level(dr.level, dr.draw) } else { dr.level };
                for (i, d) in Difficulty::ALL.into_iter().enumerate() {
                    let row = Rect::new(r.x, y, r.w, rh - 6.0);
                    let off = draw3 && d == Difficulty::Easy;
                    let on = d == shown && !off;
                    let hov = !off && !self.mode_menu && self.ui.hover(row);
                    if hov {
                        self.ui.hand = true;
                    }
                    let a = if off { 0.4 } else { 1.0 };
                    self.ui.rrect(row.x, row.y, row.w, row.h, 14.0, if on { with_alpha(GILT, 0.12) } else { Color::new(1.0, 1.0, 1.0, if hov { 0.10 } else { 0.05 }) });
                    self.ui.rrect_line(row.x, row.y, row.w, row.h, 14.0, if on { 1.5 } else { 1.0 }, if on { with_alpha(GILT, 0.85) } else { Color::new(1.0, 1.0, 1.0, 0.08) });
                    self.ui.circle(row.x + 18.0, row.y + row.h / 2.0, 6.0, rgba(TIER_COLORS[i], a));
                    let xp = season::win_xp(k, d, draw3, dr.boards);
                    let pill = if off { "—".to_string() } else if xp == 0 { "No XP".to_string() } else { format!("+{} XP", fmt_num(xp as i64)) };
                    let pw = self.ui.measure(&pill, 12.5, Weight::Semi) + 22.0;
                    let pr = Rect::new(row.x + row.w - pw - 12.0, row.y + (row.h - 26.0) / 2.0, pw, 26.0);
                    self.ui.rrect(pr.x, pr.y, pr.w, pr.h, 13.0, if xp > 0 && !off { with_alpha(GILT, 0.2) } else { Color::new(1.0, 1.0, 1.0, 0.06) });
                    self.ui.text_c(&pill, pr.x + pr.w / 2.0, pr.y + 5.0, 12.5, Weight::Semi, if xp > 0 && !off { GILT2 } else { MUTED });
                    let tw = pr.x - row.x - 46.0;
                    let lc = if on { GILT2 } else { with_alpha(TEXT, a) };
                    if tall {
                        self.ui.text(d.label(), row.x + 36.0, row.y + row.h / 2.0 - 19.0, 16.0, Weight::Semi, lc);
                        let detail = if off { "Draw 3 starts at Medium".to_string() } else { level_detail(k, d).replace(" ↔ ", "–") };
                        let detail = self.fit(&detail, tw, 12.0);
                        self.ui.text(&detail, row.x + 36.0, row.y + row.h / 2.0 + 3.0, 12.0, Weight::Regular, with_alpha(MUTED, a));
                    } else {
                        self.ui.text(d.label(), row.x + 36.0, row.y + row.h / 2.0 - 10.0, 15.0, Weight::Semi, lc);
                    }
                    // tapping a row picks it; Play starts the game
                    if !off && !self.mode_menu && self.ui.click(row) {
                        self.ui.sounds_clicked = true;
                        dr.level = d;
                    }
                    y += rh;
                }
                let bw = (r.w - 12.0) / 2.0;
                let by = r.bottom() - 48.0;
                if !self.mode_menu && self.ui.button(Rect::new(r.x, by, bw, 48.0), "Play", Some(Icon::Play), Style::Gold) {
                    let level = if k == GameKind::Klondike { klondike::fit_level(dr.level, dr.draw) } else { dr.level };
                    let s = &mut self.prog.settings;
                    if k == GameKind::Klondike {
                        s.k_scoring = dr.scoring;
                        s.k_draw = dr.draw;
                    } else {
                        s.boards.insert(k, dr.boards);
                    }
                    act = Some(Act::Play(k, level));
                }
                if !self.mode_menu && self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Cancel", None, Style::Glass) {
                    keep = false;
                }
                // the open game-type list sits over the difficulty rows
                if k == GameKind::Klondike && self.mode_menu {
                    let ih = 42.0;
                    let list = Rect::new(seg.x, seg.bottom() + 4.0, seg.w, ih * MODES.len() as f32 + 8.0);
                    self.ui.shadow(list.x, list.y, list.w, list.h, 14.0, 0.7);
                    self.ui.rrect(list.x, list.y, list.w, list.h, 14.0, rgba("#0b1230", 0.99));
                    self.ui.rrect_line(list.x, list.y, list.w, list.h, 14.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.14));
                    let mut picked = false;
                    for (i, &(sc, dw)) in MODES.iter().enumerate() {
                        let it = Rect::new(list.x + 4.0, list.y + 4.0 + i as f32 * ih, list.w - 8.0, ih);
                        let on = (sc, dw) == (dr.scoring, dr.draw);
                        let hov = self.ui.hover(it);
                        if hov {
                            self.ui.hand = true;
                        }
                        if on || hov {
                            self.ui.rrect(it.x, it.y, it.w, it.h, 10.0, if on { with_alpha(GILT, 0.18) } else { Color::new(1.0, 1.0, 1.0, 0.07) });
                        }
                        self.ui.text(&mode_name(sc, dw), it.x + 12.0, it.y + 11.0, 15.0, if on { Weight::Semi } else { Weight::Medium }, if on { GILT2 } else { TEXT });
                        if on {
                            self.ui.icon(Icon::Check, it.x + it.w - 32.0, it.y + 11.0, 18.0, GILT2);
                        }
                        if self.ui.click(it) {
                            dr.scoring = sc;
                            dr.draw = dw;
                            picked = true;
                        }
                    }
                    // a pick, or a tap anywhere else, closes the list
                    let elsewhere = self.ui.released && !list.contains(self.ui.mouse) && !seg.contains(self.ui.mouse);
                    if picked || elsewhere {
                        self.mode_menu = false;
                    }
                }
                self.draft = Some(dr);
            }
            Modal::Players { erase } => {
                let mut e = *erase;
                keep &= self.players_body(&mut e);
                next = Some(Modal::Players { erase: e });
            }
            Modal::Naming { slot } => keep &= self.naming_body(*slot),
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
            if next.is_some() {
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

    fn settings_body(&mut self, r: Rect, confirm: &mut bool, act: &mut Option<Act>) {
        self.scroll_area(r, self.settings_h);
        self.ui.clip(Some(r));
        let mut y = r.y - self.modal_scroll;
        let x = r.x;
        let w = r.w;
        let mut changed = false;
        let s = &self.prog.settings;
        let (sound, ac, rm, vol) = (s.sound, s.auto_complete, s.reduce_motion, s.volume);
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
        if self.ui.toggle(Rect::new(x, y, w, 48.0), "Offer Auto-complete", "Klondike: a button once the rest can play itself", ac) {
            self.prog.settings.auto_complete = !ac;
            changed = true;
        }
        y += 60.0;
        if self.ui.toggle(Rect::new(x, y, w, 48.0), "Reduce motion", "Quicker, calmer card movement", rm) {
            self.prog.settings.reduce_motion = !rm;
            changed = true;
        }
        y += 60.0;
        let er = self.prog.settings.easy_read;
        if self.ui.toggle(Rect::new(x, y, w, 48.0), "Large, easy-read cards", "Much bigger numbers and suits", er) {
            self.prog.settings.easy_read = !er;
            self.dirty = true;
            changed = true;
        }
        y += 66.0;
        // Klondike options
        self.ui.text("Klondike options", x, y, 15.0, Weight::Semi, GILT2);
        y += 22.0;
        self.ui.text("Draw and scoring start with your next deal. The Solver is for free play only.", x, y, 12.0, Weight::Regular, MUTED);
        y += 26.0;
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
        }
        y += 44.0;
        self.ui.text("Card back", x, y, 15.0, Weight::Medium, TEXT);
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
        self.ui.text("Table felt", x, y, 15.0, Weight::Medium, TEXT);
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
        y += 90.0;
        let fps = self.prog.settings.show_fps;
        let hint = if cfg!(target_arch = "wasm32") {
            "Frames per second in the corner"
        } else if cfg!(target_os = "macos") {
            "Frames per second in the corner (Cmd+Shift+F)"
        } else {
            "Frames per second in the corner (Ctrl+Shift+F)"
        };
        if self.ui.toggle(Rect::new(x, y, w, 48.0), "Show frame rate", hint, fps) {
            self.prog.settings.show_fps = !fps;
            changed = true;
        }
        y += 72.0;
        y = self.updates_section(x, y, w);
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
        self.settings_h = y + 40.0 + 12.0 + self.modal_scroll - r.y;
        self.ui.clip(None);
        if changed {
            self.persist();
        }
    }

    fn stats_body(&mut self, r: Rect) {
        let rows: [&str; 7] = ["Played", "Won", "Win rate", "Best score", "Best time", "Current streak", "Best streak"];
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
                    0 => s.played.to_string(),
                    1 => s.won.to_string(),
                    2 => {
                        if s.played == 0 {
                            "—".into()
                        } else {
                            format!("{}%", (s.won as f64 * 100.0 / s.played as f64).round())
                        }
                    }
                    3 => {
                        if s.won == 0 {
                            "—".into()
                        } else {
                            fmt_num(s.best_score as i64)
                        }
                    }
                    4 => s.best_time.map_or("—".into(), |t| fmt_time(t as f64)),
                    5 => s.streak.to_string(),
                    _ => s.best_streak.to_string(),
                };
                self.ui.text_r(&v, r.x + label_w + (i as f32 + 1.0) * cw - 6.0, y, 14.5, Weight::Medium, TEXT);
            }
            y += 38.0;
        }
        y += 14.0;
        let unlocked = ACHIEVEMENTS.iter().filter(|a| self.prog.achievements.contains_key(a.id)).count();
        let lv = self.prog.level();
        let (ty, tm) = (self.today.y, self.today.m);
        let items = [
            (Icon::Trophy, format!("{}", lv.level), "Player level"),
            (Icon::Hint, fmt_num(self.prog.xp as i64), "Total XP"),
            (Icon::Trophy, format!("{}", self.prog.event_trophies), "Event trophies"),
            (Icon::Crown, format!("{}", self.prog.crown_count()), "Daily crowns"),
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
        let rh = 92.0;
        let content = list.len().div_ceil(cols) as f32 * (rh + 10.0);
        self.scroll_area(area, content);
        self.ui.clip(Some(area));
        let today = self.today;
        for (i, a) in list.iter().enumerate() {
            let x = r.x + (i % cols) as f32 * (cw + gap);
            let y = area.y + (i / cols) as f32 * (rh + 10.0) - self.modal_scroll;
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
            let d = if got { a.earned_desc() } else { a.desc.to_string() };
            let d = self.fit(&d, tw, 12.5);
            self.ui.text(&d, tx, y + 37.0, 12.5, Weight::Regular, MUTED);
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
        let room = r.bottom() - y - 12.0 - 28.0 - 26.0 - season::CHALLENGES_PER_DAY as f32 * 44.0;
        let ch = (room / weeks_n - 6.0).min(cell * 0.8).clamp(30.0, 48.0);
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
            self.ui.text_c(&day.to_string(), rect.x + rect.w / 2.0, rect.y + 7.0, 14.0, Weight::Medium, if future { Color::new(1.0, 1.0, 1.0, 0.28) } else { TEXT });
            // one dot per daily challenge
            let n = season::CHALLENGES_PER_DAY;
            for k in 0..n {
                let dx = rect.x + rect.w / 2.0 + (k as f32 - (n as f32 - 1.0) / 2.0) * 7.0;
                let c = if k < done { GILT2 } else { Color::new(1.0, 1.0, 1.0, if future { 0.06 } else { 0.16 }) };
                self.ui.circle(dx, rect.y + ch - 10.0, 2.4, c);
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
        let line = self.fit(&line, r.w - 26.0, 12.5);
        self.ui.text(&line, r.x + 26.0, y, 12.5, Weight::Medium, MUTED);
        y += 28.0;
        // the selected day's three challenges
        let label = format!("{} {} {}", weekday_name(sel.weekday()), sel.month_name(), sel.d);
        self.ui.text(&label, r.x, y, 15.0, Weight::Semi, GILT2);
        y += 26.0;
        let rh = ((r.bottom() - y) / season::CHALLENGES_PER_DAY as f32).clamp(44.0, 58.0);
        // challenges are fitted to the player's level in each game (season::challenge_tier)
        let lv = self.prog.day_levels(&sel.key());
        for o in self.prog.challenges(&sel.key()) {
            let season::ObjKind::Challenge(t) = o.kind else { continue };
            let done = self.prog.challenge_done(&o.date, o.slot());
            let tc = rgba(t.color(), 1.0);
            self.ui.rrect(r.x, y, r.w, rh - 6.0, 12.0, Color::new(1.0, 1.0, 1.0, 0.05));
            self.ui.circle(r.x + 18.0, y + (rh - 6.0) / 2.0, 6.0, if done { GILT2 } else { tc });
            // the APK challenge type up front: "Medium Score Challenge · Klondike"
            let mut head = format!("{} · {}", o.title(), o.game.name());
            if o.difficulty != Difficulty::Easy {
                head += &format!(" · {} deal", o.difficulty.label());
            }
            let head = self.fit(&head, r.w - 34.0 - 96.0, 13.5);
            self.ui.text(&head, r.x + 34.0, y + 5.0, 13.5, Weight::Semi, TEXT);
            let goal = self.fit(&format!("{} · Lv {}", o.text, lv[o.slot() as usize]), r.w - 34.0 - 100.0, 11.5);
            self.ui.text(&goal, r.x + 34.0, y + 24.0, 11.5, Weight::Regular, MUTED);
            let br = Rect::new(r.x + r.w - 88.0, y + (rh - 6.0 - 30.0) / 2.0, 80.0, 30.0);
            if done {
                self.ui.text_r("Done", r.x + r.w - 14.0, y + (rh - 6.0) / 2.0 - 8.0, 13.0, Weight::Medium, GILT2);
            } else if self.ui.button(br, "Play", None, Style::Gold) {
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
        self.ui.text(&sub, r.x, y, 14.0, Weight::Regular, MUTED);
        if info.best {
            let t = "New best score";
            let tw = self.ui.measure(t, 12.0, Weight::Semi) + 20.0;
            self.ui.rrect(r.x + r.w - tw, y - 4.0, tw, 24.0, 12.0, with_alpha(GILT, 0.2));
            self.ui.text_c(t, r.x + r.w - tw / 2.0, y, 12.0, Weight::Semi, GILT2);
        }
        y += 34.0;
        if info.carry > 0 {
            self.ui.text("Earlier boards", r.x, y, 15.0, Weight::Regular, MUTED);
            self.ui.text_r(&fmt_num(info.carry as i64), r.x + r.w, y, 15.0, Weight::Medium, TEXT);
            y += 30.0;
        }
        let rows = [
            ("Score", fmt_num(info.base as i64)),
            ("Time bonus", format!("+{}", fmt_num(info.bonus as i64))),
            ("Time", fmt_time(info.secs as f64)),
            ("Moves", info.moves.to_string()),
        ];
        for (l, v) in rows.iter() {
            self.ui.text(l, r.x, y, 15.0, Weight::Regular, MUTED);
            self.ui.text_r(v, r.x + r.w, y, 15.0, Weight::Medium, TEXT);
            y += 30.0;
        }
        self.ui.rect(r.x, y + 2.0, r.w, 1.0, Color::new(1.0, 1.0, 1.0, 0.12));
        y += 14.0;
        self.ui.text("Total", r.x, y + 4.0, 17.0, Weight::Semi, TEXT);
        self.ui.text_r(&fmt_num((info.carry + info.base + info.bonus) as i64), r.x + r.w, y - 2.0, 28.0, Weight::Semi, GILT2);
        y += 46.0;
        {
            self.ui.icon(Icon::Hint, r.x, y, 20.0, GILT2);
            let line = if info.can_next {
                // part-way through a set: the XP comes with its last board
                let set = season::win_xp(info.kind, info.difficulty, false, info.boards);
                format!("Clear board {} for +{} XP", info.boards, fmt_num(set as i64))
            } else if info.xp == 0 && info.difficulty == Difficulty::Random {
                "Random deal · no XP".to_string()
            } else {
                format!("+{} XP", fmt_num(info.xp as i64))
            };
            let line = self.fit(&line, r.w * 0.55, 14.0);
            self.ui.text(&line, r.x + 28.0, y + 1.0, 14.0, Weight::Semi, GILT2);
            let gl = self.prog.game_level(info.kind);
            let lt = format!("{} Lv {} · {}", info.kind.name(), gl.level, season::game_level_title(info.kind, gl.level));
            self.ui.text_r(&lt, r.x + r.w, y + 1.0, 13.0, Weight::Medium, MUTED);
        }
        y += 30.0;
        if let Some(l) = info.game_level_up {
            self.ui.icon(Icon::Trophy, r.x, y, 20.0, GILT2);
            self.ui.text(&format!("{} level up! Level {l} · {}", info.kind.name(), season::game_level_title(info.kind, l)), r.x + 28.0, y + 1.0, 14.0, Weight::Semi, GILT2);
            y += 30.0;
        }
        if let Some(l) = info.level_up {
            self.ui.icon(Icon::Trophy, r.x, y, 20.0, GILT2);
            self.ui.text(&format!("Player level up! You reached Level {l}"), r.x + 28.0, y + 1.0, 14.0, Weight::Semi, GILT2);
            y += 30.0;
        }
        if let Some(d) = &info.obj_done {
            self.ui.icon(Icon::Crown, r.x, y, 20.0, GILT2);
            let t = self.fit(d, r.w - 28.0, 14.0);
            self.ui.text(&t, r.x + 28.0, y + 1.0, 14.0, Weight::Medium, GILT2);
            y += 30.0;
        }
        if let Some(n) = info.event_done {
            self.ui.icon(Icon::Trophy, r.x, y, 20.0, GILT2);
            let t = self.fit(&format!("{n} finished — trophy earned"), r.w - 28.0, 14.0);
            self.ui.text(&t, r.x + 28.0, y + 1.0, 14.0, Weight::Medium, GILT2);
            y += 30.0;
        }
        if !info.unlocked.is_empty() {
            self.ui.text("Victories unlocked", r.x, y, 14.0, Weight::Semi, TEXT);
            y += 26.0;
            for a in info.unlocked.iter().take(4) {
                self.ui.icon(Icon::Medal, r.x, y, 20.0, GILT2);
                self.ui.text(a.name, r.x + 28.0, y + 1.0, 14.0, Weight::Medium, TEXT);
                y += 30.0;
            }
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
        } else if let (Some(d), false) = (info.challenge_day, info.can_next) {
            // a daily challenge: back to that day's challenges, not another game
            if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Challenges", Some(Icon::Calendar), Style::Gold) {
                *act = Some(Act::Challenges(d));
            }
        } else if info.can_next {
            if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Next board", Some(Icon::Play), Style::Gold) {
                *act = Some(Act::NextRound);
            }
        } else if self.ui.button(Rect::new(r.x + bw + 12.0, by, bw, 48.0), "Play again", Some(Icon::Play), Style::Gold) {
            *act = Some(Act::Play(info.kind, self.prog.difficulty(info.kind)));
        }
        let _ = Act::Close;
        let _ = kind_index;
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

    /// The frame-rate counter, top left.
    pub fn draw_fps(&self, label: &str) {
        let tw = self.ui.measure(label, 12.0, Weight::Medium);
        self.ui.rrect(10.0, 10.0, tw + 20.0, 26.0, 8.0, Color::new(0.02, 0.04, 0.11, 0.82));
        self.ui.text(label, 20.0, 15.0, 12.0, Weight::Medium, TEXT);
    }
}
