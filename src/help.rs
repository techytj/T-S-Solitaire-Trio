//! "How to play": four small panels for each game (the goal, the moves, the deck and
//! one good tip), drawn with the player's own cards and felt. The words follow the
//! level and options in play. Phones swipe through them; wide screens show all four.
//! It is offered once, before a player's first game of each kind.

use crate::app::*;
use crate::art::{self, Icon};
use crate::ui::*;
use macroquad::prelude::*;
use tstrio_core::{klondike, pyramid, tripeaks, Difficulty, Game, GameKind};

pub const PAGES: usize = 4;

/// The rules that change with the level and options.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    draw: u8,
    vegas: bool,
    /// trips through the deck (Klondike and Pyramid); 0 = no limit
    passes: u32,
    /// TriPeaks: King and Ace connect
    wrap: bool,
    /// Hint and Solver can be used (not in dailies and events)
    guided: bool,
}

/// The title and words of one panel.
pub fn words(kind: GameKind, page: usize, r: Rules) -> (&'static str, String) {
    let trips = |n: u32| match n {
        0 => "Go through it as often as you like.".to_string(),
        1 => "You go through it only once.".to_string(),
        n => format!("You can go through it {n} times."),
    };
    match (kind, page) {
        (GameKind::Klondike, 0) => ("The goal", "Build each suit up from Ace to King in the four piles at the top. Fill all four to win.".into()),
        (GameKind::Klondike, 1) => ("Making moves", "In the columns, place a card on one that is one higher and the other color. Only a King can fill an empty column.".into()),
        (GameKind::Klondike, 2) => {
            let turn = if r.draw == 3 { "Tap the deck to turn over three cards. Only the top one can be played." } else { "Tap the deck to turn over a card you can play." };
            let vegas = if r.vegas { " Vegas: a deal costs $52, and each card home pays $5." } else { "" };
            ("Using the deck", format!("{turn} {}{vegas}", trips(r.passes)))
        }
        (GameKind::Klondike, _) => ("A good tip", format!("Turn over face-down cards whenever you can. {}", stuck(r))),
        (GameKind::Pyramid, 0) => ("The goal", "Clear every card in the pyramid. You can use a card once nothing is lying on top of it.".into()),
        (GameKind::Pyramid, 1) => ("Making moves", "Tap two cards that add up to 13. Ace is 1, Jack is 11 and Queen is 12. A King is 13, so tap it on its own.".into()),
        (GameKind::Pyramid, 2) => ("Using the deck", format!("The two face-up cards by the deck can be used in pairs too. Tap the button between them for the next card. {}", trips(r.passes))),
        (GameKind::Pyramid, _) => ("A good tip", format!("Pair two pyramid cards before using one from the deck: it opens up more. {}", stuck(r))),
        (GameKind::Tripeaks, 0) => ("The goal", "Clear all three peaks. You can play a face-up card once nothing is lying on top of it.".into()),
        (GameKind::Tripeaks, 1) => {
            let wrap = if r.wrap { "King and Ace connect too." } else { "King and Ace don't connect at this level." };
            ("Making moves", format!("Play any card one higher or one lower than the card by the deck. Suits don't matter. {wrap}"))
        }
        (GameKind::Tripeaks, 2) => ("Using the deck", "Nothing fits? Tap the deck for a new card. You go through it only once, so look over the peaks first.".into()),
        (GameKind::Tripeaks, _) => ("A good tip", format!("Every card in a row without using the deck scores more than the last. {}", stuck(r))),
    }
}

fn stuck(r: Rules) -> &'static str {
    if r.guided {
        "Stuck? Try Undo, Hint or the Solver."
    } else {
        "Stuck? Undo as many moves as you like."
    }
}

impl App {
    /// The rules in force: the game on the table, or the next deal's.
    fn help_rules(&self, kind: GameKind) -> Rules {
        if let Some(p) = self.play.as_ref().filter(|p| !self.home && p.kind() == kind) {
            let guided = self.guided();
            return match &p.game {
                Game::Klondike(s) => Rules { draw: s.draw_count, vegas: s.scoring.is_vegas(), passes: klondike::max_passes(s).unwrap_or(0), wrap: false, guided },
                Game::Pyramid(s) => Rules { draw: 1, vegas: false, passes: s.max_passes, wrap: false, guided },
                Game::Tripeaks(s) => Rules { draw: 1, vegas: false, passes: 1, wrap: s.wrap, guided },
            };
        }
        let d: Difficulty = self.prog.difficulty(kind);
        let o = self.k_options();
        let vegas = kind == GameKind::Klondike && o.scoring.is_vegas();
        let passes = match kind {
            GameKind::Klondike if vegas => if o.draw == 1 { 1 } else { 3 },
            GameKind::Klondike => 0,
            GameKind::Pyramid => pyramid::passes(d),
            GameKind::Tripeaks => 1,
        };
        Rules { draw: o.draw, vegas, passes, wrap: tripeaks::wraps(d), guided: true }
    }

    pub fn open_help(&mut self, kind: GameKind, first: bool) {
        self.open_modal(Modal::Help { kind, page: 0, pos: 0.0, first });
    }

    /// Before a player's very first game of a kind: offer the rules, once.
    pub fn offer_help(&mut self) {
        let Some(k) = self.play.as_ref().map(|p| p.kind()) else { return };
        if self.script.is_none() && self.prog.stats(k).played == 0 && !self.prog.settings.help_seen.contains(&k) {
            self.open_help(k, true);
            self.persist();
        }
    }

    /// The clock stands still while the rules are open.
    pub fn help_clock(&mut self) {
        let open = matches!(self.modal, Some(Modal::Help { .. }));
        let (now, home) = (self.now, self.home);
        let Some(p) = self.play.as_mut() else { return };
        if open && p.run_from.is_some() {
            p.pause(now);
            p.help_paused = true;
        } else if !open && p.help_paused {
            p.help_paused = false;
            if !home && p.started {
                p.start_timer(now);
            }
        }
    }

    /// Returns whether to stay open.
    pub(crate) fn help_body(&mut self, kind: GameKind, page: &mut usize, pos: &mut f32, first: bool) -> bool {
        let (sw, sh) = (self.ui.w, self.ui.h);
        // all four in a row, two by two, or one at a time
        let (cols, dw, dh) = if sw >= 1000.0 && sh >= 500.0 {
            (4, 1040.0, 500.0)
        } else if sw >= 700.0 && sh >= 800.0 {
            (2, 720.0, 790.0)
        } else {
            (1, 640.0, if sw < 640.0 { 540.0 } else { 440.0 })
        };
        let (r, close) = self.dialog(&format!("How to play {}", kind.name()), dw, dh, true);
        let mut keep = !close;
        let rules = self.help_rules(kind);
        let bh = 46.0;
        let body = Rect::new(r.x, r.y, r.w, r.h - bh - 14.0);
        let by = r.bottom() - bh;
        let done = if first { "Let's play" } else { "Got it" };
        if cols > 1 {
            let gap = 18.0;
            let rows = PAGES / cols;
            let pw = (body.w - gap * (cols as f32 - 1.0)) / cols as f32;
            let ph = (body.h - gap * (rows as f32 - 1.0)) / rows as f32;
            for i in 0..PAGES {
                let q = Rect::new(body.x + (i % cols) as f32 * (pw + gap), body.y + (i / cols) as f32 * (ph + gap), pw, ph);
                self.help_panel(kind, i, q, rules);
            }
            if self.ui.button(Rect::new(r.center().x - 100.0, by, 200.0, bh), done, None, Style::Gold) {
                keep = false;
            }
            return keep;
        }
        // one at a time: swipe, the arrow keys, or Next
        let mut to = *page as i32;
        let dragging = self.ui.live() && self.ui.down && body.contains(self.ui.press_at);
        let dx = self.ui.mouse.x - self.ui.press_at.x;
        if self.ui.released && body.contains(self.ui.press_at) && dx.abs() > 40.0 {
            to -= dx.signum() as i32;
        }
        if is_key_pressed(KeyCode::Right) {
            to += 1;
        }
        if is_key_pressed(KeyCode::Left) {
            to -= 1;
        }
        let last = *page == PAGES - 1;
        let bw = (r.w - 10.0) / 2.0;
        let left = if *page > 0 { "Back" } else if first { "Skip" } else { "Close" };
        if self.ui.button(Rect::new(r.x, by, bw, bh), left, None, Style::Glass) {
            if *page > 0 {
                to -= 1;
            } else {
                keep = false;
            }
        }
        if self.ui.button(Rect::new(r.x + bw + 10.0, by, bw, bh), if last { done } else { "Next" }, None, Style::Gold) {
            if last {
                keep = false;
            } else {
                to += 1;
            }
        }
        *page = to.clamp(0, PAGES as i32 - 1) as usize;
        let step = body.w + 40.0;
        if dragging {
            *pos = (*page as f32 - dx / step).clamp(-0.12, PAGES as f32 - 0.88);
        } else if self.prog.settings.reduce_motion || self.script.is_some() {
            *pos = *page as f32;
        } else {
            *pos += (*page as f32 - *pos) * (1.0 - (-get_frame_time() * 14.0).exp());
        }
        // which panel this is
        for j in 0..PAGES {
            let on = j == *page;
            let w = if on { 20.0 } else { 7.0 };
            let x = r.center().x + (j as f32 - 1.5) * 22.0;
            self.ui.rrect(x - w / 2.0, body.bottom() - 5.0, w, 7.0, 3.5, if on { GILT2 } else { Color::new(1.0, 1.0, 1.0, 0.25) });
        }
        let view = Rect::new(body.x, body.y, body.w, body.h - 14.0);
        self.ui.clip(Some(view));
        for i in 0..PAGES {
            let off = i as f32 - *pos;
            if off.abs() < 0.99 {
                self.help_panel(kind, i, Rect::new(view.x + off * step, view.y, view.w, view.h), rules);
            }
        }
        self.ui.clip(None);
        keep
    }

    /// A picture on felt with its title and words: below it, or beside it when low and wide.
    fn help_panel(&mut self, kind: GameKind, i: usize, r: Rect, rules: Rules) {
        let (title, text) = words(kind, i, rules);
        let (pic, t) = if r.w > r.h * 1.7 {
            let pw = r.w * 0.44;
            (Rect::new(r.x, r.y, pw, r.h), Rect::new(r.x + pw + 20.0, r.y + 4.0, r.w - pw - 20.0, r.h))
        } else {
            let ph = (r.h * 0.52).min(r.h - 158.0).max(110.0);
            (Rect::new(r.x, r.y, r.w, ph), Rect::new(r.x, r.y + ph + 14.0, r.w, r.h - ph - 14.0))
        };
        let felt = art::FELTS.iter().find(|f| f.key == self.prog.settings.felt).unwrap_or(&art::FELTS[0]);
        self.ui.rrect_grad(pic.x, pic.y, pic.w, pic.h, 18.0, rgba(felt.stops[0], 1.0), rgba(felt.stops[2], 1.0));
        self.ui.rrect_line(pic.x, pic.y, pic.w, pic.h, 18.0, 1.0, rgba("#e8c877", 0.40));
        self.help_picture(kind, i, pic, rules);
        self.ui.text(title, t.x, t.y, 17.0, Weight::Semi, GILT2);
        self.ui.text_wrap(&text, t.x, t.y + 27.0, t.w, 14.0, 20.0, Weight::Regular, TEXT);
    }

    fn help_picture(&mut self, kind: GameKind, page: usize, r: Rect, rules: Rules) {
        const S: u8 = 0;
        const H: u8 = 13;
        const D: u8 = 26;
        const C: u8 = 39;
        // laid out in a 200 x 130 box
        let k = (r.w / 200.0).min(r.h / 130.0);
        let (ox, oy) = (r.center().x - 100.0 * k, r.center().y - 65.0 * k);
        let at = |x: f32, y: f32| vec2(ox + x * k, oy + y * k);
        // rank 1-13 of a suit, at the middle of its top edge
        let card = |s: &Self, id: u8, x: f32, y: f32, w: f32, up: bool| {
            let p = at(x - w / 2.0, y);
            s.draw_card_tex(id, p.x, p.y, w * k, 0.0, up as u8 as f32, 0.0, 1.0);
        };
        let c = |suit: u8, rank: u8| suit + rank - 1;
        let glow = |s: &Self, x: f32, y: f32, w: f32| {
            let p = at(x - w / 2.0, y);
            s.ui.rrect_line(p.x - 2.0, p.y - 2.0, w * k + 4.0, w * 1.4 * k + 4.0, w * k * 0.1 + 2.0, 2.5, GILT2);
        };
        let say = |s: &Self, t: &str, x: f32, y: f32, size: f32| {
            let p = at(x, y);
            s.ui.text_c(t, p.x, p.y, size * k, Weight::Semi, WHITE);
        };
        let point = |s: &mut Self, icon: Icon, x: f32, y: f32, size: f32| {
            let p = at(x - size / 2.0, y - size / 2.0);
            s.ui.icon(icon, p.x, p.y, size * k, GILT2);
        };
        let arrow = |s: &mut Self, x: f32, y: f32, size: f32| point(s, Icon::ChevR, x, y, size);
        match (kind, page) {
            (GameKind::Klondike, 0) => {
                for (i, (s, n)) in [(S, 13), (H, 9), (D, 4), (C, 1)].into_iter().enumerate() {
                    card(self, c(s, n), 34.0 + i as f32 * 44.0, 38.0, 38.0, true);
                }
            }
            (GameKind::Klondike, 1) => {
                for (i, id) in [c(S, 13), c(H, 12), c(C, 11)].into_iter().enumerate() {
                    card(self, id, 62.0, 10.0 + i as f32 * 17.0, 44.0, true);
                }
                point(self, Icon::ChevL, 101.0, 75.0, 20.0);
                card(self, c(D, 10), 140.0, 44.0, 44.0, true);
                glow(self, 140.0, 44.0, 44.0);
            }
            (GameKind::Klondike, 2) => {
                card(self, 0, 58.0, 32.0, 46.0, false);
                arrow(self, 95.0, 64.0, 20.0);
                if rules.draw == 3 {
                    card(self, c(C, 4), 126.0, 32.0, 46.0, true);
                    card(self, c(H, 11), 140.0, 32.0, 46.0, true);
                    card(self, c(S, 8), 154.0, 32.0, 46.0, true);
                    glow(self, 154.0, 32.0, 46.0);
                } else {
                    card(self, c(S, 8), 136.0, 32.0, 46.0, true);
                    glow(self, 136.0, 32.0, 46.0);
                }
            }
            (GameKind::Klondike, _) => {
                for i in 0..3 {
                    card(self, 0, 60.0, 14.0 + i as f32 * 8.0, 44.0, false);
                }
                card(self, c(H, 6), 60.0, 40.0, 44.0, true);
                arrow(self, 100.0, 70.0, 20.0);
                card(self, c(C, 7), 140.0, 26.0, 44.0, true);
                glow(self, 140.0, 26.0, 44.0);
            }
            (GameKind::Pyramid, 0) => {
                let ids = [c(S, 9), c(H, 4), c(C, 12), c(D, 7), c(S, 1), c(H, 10), c(C, 5), c(D, 8), c(S, 6), c(H, 2)];
                let mut n = 0;
                for row in 0..4 {
                    for i in 0..=row {
                        card(self, ids[n], 100.0 + (i as f32 - row as f32 / 2.0) * 38.0, 8.0 + row as f32 * 22.0, 34.0, true);
                        n += 1;
                    }
                }
            }
            (GameKind::Pyramid, 1) => {
                card(self, c(D, 8), 32.0, 30.0, 40.0, true);
                say(self, "+", 60.0, 46.0, 20.0);
                card(self, c(S, 5), 88.0, 30.0, 40.0, true);
                say(self, "or", 126.0, 50.0, 14.0);
                card(self, c(H, 13), 164.0, 30.0, 40.0, true);
                say(self, "8 + 5 = 13", 60.0, 94.0, 13.0);
                say(self, "13", 164.0, 94.0, 13.0);
            }
            (GameKind::Pyramid, 2) => {
                card(self, c(C, 9), 46.0, 32.0, 46.0, true);
                let p = at(100.0, 64.0);
                self.ui.circle(p.x, p.y, 16.0 * k, rgba("#0b1220", 0.75));
                let q = at(89.0, 53.0);
                self.ui.icon(Icon::Deal, q.x, q.y, 22.0 * k, GILT2);
                card(self, c(D, 3), 154.0, 32.0, 46.0, true);
            }
            (GameKind::Pyramid, _) => {
                card(self, c(S, 11), 100.0, 8.0, 40.0, true);
                for (x, id) in [(56.0, c(H, 9)), (144.0, c(C, 4))] {
                    card(self, id, x, 44.0, 40.0, true);
                    glow(self, x, 44.0, 40.0);
                }
                say(self, "+", 100.0, 72.0, 22.0);
            }
            (GameKind::Tripeaks, 0) => {
                let ids = [c(S, 6), c(H, 9), c(C, 2), c(D, 12), c(S, 10), c(H, 3), c(C, 7), c(D, 5), c(S, 13)];
                for peak in 0..3 {
                    let x = 38.0 + peak as f32 * 62.0;
                    card(self, 0, x, 18.0, 27.0, false);
                    card(self, 0, x - 15.0, 38.0, 27.0, false);
                    card(self, 0, x + 15.0, 38.0, 27.0, false);
                }
                for (i, id) in ids[..6].iter().enumerate() {
                    card(self, *id, 23.0 + i as f32 * 30.8, 64.0, 27.0, true);
                }
            }
            (GameKind::Tripeaks, 1) => {
                card(self, c(H, 6), 40.0, 30.0, 42.0, true);
                card(self, c(S, 7), 100.0, 30.0, 42.0, true);
                glow(self, 100.0, 30.0, 42.0);
                card(self, c(D, 8), 160.0, 30.0, 42.0, true);
                say(self, "one lower", 40.0, 96.0, 12.0);
                say(self, "one higher", 160.0, 96.0, 12.0);
            }
            (GameKind::Tripeaks, 2) => {
                card(self, 0, 58.0, 32.0, 46.0, false);
                arrow(self, 97.0, 64.0, 20.0);
                card(self, c(H, 12), 136.0, 32.0, 46.0, true);
            }
            (GameKind::Tripeaks, _) => {
                for (i, id) in [c(C, 5), c(H, 6), c(S, 7), c(D, 8), c(C, 9)].into_iter().enumerate() {
                    let x = 28.0 + i as f32 * 36.0;
                    card(self, id, x, 46.0 - i as f32 * 5.0, 33.0, true);
                    say(self, &format!("+{}", 50 * (i + 1)), x, 97.0 - i as f32 * 5.0, 11.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words follow the rules, and stay short enough for a phone.
    #[test]
    fn words_follow_the_rules() {
        let r = Rules { draw: 1, vegas: false, passes: 0, wrap: true, guided: true };
        let deck = |k, r| words(k, 2, r).1;
        assert!(deck(GameKind::Klondike, r).contains("as often as you like"));
        let vegas = deck(GameKind::Klondike, Rules { draw: 3, vegas: true, passes: 3, ..r });
        assert!(vegas.contains("three cards") && vegas.contains("3 times") && vegas.contains("$52"));
        assert!(deck(GameKind::Pyramid, Rules { passes: 2, ..r }).contains("2 times"));
        assert!(words(GameKind::Tripeaks, 1, Rules { wrap: false, ..r }).1.contains("don't connect"));
        assert!(!words(GameKind::Klondike, 3, Rules { guided: false, ..r }).1.contains("Hint"));
        for k in GameKind::ALL {
            for p in 0..PAGES {
                assert!(words(k, p, r).1.len() < 190, "{k:?} {p}");
            }
        }
        assert_eq!((klondike::VEGAS_ANTE, klondike::VEGAS_PER_CARD), (52, 5));
    }
}
