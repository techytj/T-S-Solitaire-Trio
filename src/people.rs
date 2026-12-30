//! Up to three players on one device, each with their own progress, settings,
//! games in progress and victories: who is playing, switching, naming, erasing.

use crate::app::*;
use crate::art::Icon;
use crate::sound::Sfx;
use crate::store::{self, PLAYERS};
use crate::ui::*;
use macroquad::prelude::*;
use tstrio_core::progress::{Progress, ACHIEVEMENTS};
use tstrio_core::GameKind;

/// Each player's colours: light, dark.
const TINT: [(&str, &str); PLAYERS] = [("#ffd45a", "#b9761a"), ("#6fc3ff", "#1e5fb0"), ("#7ee2a0", "#1d7a47")];
const NAME_MAX: usize = 12;
const KEYS: [&str; 4] = ["1234567890", "QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];

fn called(p: &Progress, slot: usize) -> String {
    if p.name.is_empty() { format!("Player {}", slot + 1) } else { p.name.clone() }
}

/// Adds a letter to a name: capitals to start a word, small letters after.
fn add(name: &mut String, c: char) {
    if name.chars().count() >= NAME_MAX || (c == ' ' && (name.is_empty() || name.ends_with(' '))) {
        return;
    }
    let start = name.is_empty() || name.ends_with(' ');
    name.push(if start { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
}

impl App {
    /// A player's coloured disc: their initial, or a figure until they pick a name.
    pub(crate) fn avatar(&self, cx: f32, cy: f32, r: f32, slot: usize, name: &str) {
        let (light, dark) = TINT[slot];
        self.ui.rrect_grad(cx - r, cy - r, 2.0 * r, 2.0 * r, r, rgba(light, 1.0), rgba(dark, 1.0));
        let ink = rgba("#0b1220", 0.92);
        match name.chars().next() {
            Some(c) => self.ui.text_c(&c.to_uppercase().to_string(), cx, cy - r * 0.68, r * 1.1, Weight::Semi, ink),
            None => {
                self.ui.circle(cx, cy - r * 0.26, r * 0.27, ink);
                self.ui.rrect(cx - r * 0.46, cy + r * 0.12, r * 0.92, r * 0.44, r * 0.22, ink);
            }
        }
    }

    pub fn player_name(&self) -> String {
        called(&self.prog, self.slot)
    }

    pub fn open_players(&mut self) {
        // (pictures and tests never read anyone's real progress)
        if self.script.is_none() {
            self.persist();
            self.others = std::array::from_fn(|i| store::exists(i).then(|| store::load(i)));
        }
        self.others[self.slot] = Some(self.prog.clone());
        self.open_modal(Modal::Players { erase: None });
    }

    /// Hands the table to another player, saving this one's game first.
    fn switch_player(&mut self, slot: usize) {
        if let Some(p) = &mut self.play {
            p.pause(self.now);
        }
        self.persist();
        self.prog = if self.script.is_none() { store::load(slot) } else { self.others[slot].clone().unwrap_or_default() };
        self.slot = slot;
        if self.script.is_none() {
            store::remember_player(slot);
        }
        self.play = None;
        // (a deal still being made was for the other player)
        self.pending = None;
        self.home = true;
        self.scroll = 0.0;
        self.events.clear();
        self.toasts.clear();
        self.confetti.clear();
        self.drag = None;
        self.celebrating_until = 0.0;
        self.selected_level = GameKind::ALL.iter().map(|&k| (k, self.prog.difficulty(k))).collect();
    }

    pub fn players_body(&mut self, erase: &mut Option<usize>) -> bool {
        let small = self.ui.w < 560.0;
        let rh = if self.ui.h < 520.0 { 76.0 } else { 104.0 };
        let (r, close) = self.dialog("Who's playing?", 560.0, 92.0 + 34.0 + PLAYERS as f32 * (rh + 12.0), true);
        self.ui.text(if small { "Everyone keeps their own progress and settings." } else { "Everyone keeps their own games, levels, victories and settings." }, r.x, r.y - 8.0, if small { 11.5 } else { 13.5 }, Weight::Regular, MUTED);
        let mut keep = !close;
        for slot in 0..PLAYERS {
            let y = r.y + 22.0 + slot as f32 * (rh + 12.0);
            let card = Rect::new(r.x, y, r.w, rh);
            let here = slot == self.slot;
            self.ui.rrect_grad(card.x, card.y, card.w, card.h, 16.0, Color::new(1.0, 1.0, 1.0, if here { 0.11 } else { 0.06 }), Color::new(1.0, 1.0, 1.0, 0.02));
            self.ui.rrect_line(card.x, card.y, card.w, card.h, 16.0, if here { 2.0 } else { 1.0 }, if here { GILT } else { Color::new(1.0, 1.0, 1.0, 0.12) });
            let orb = rh * 0.28;
            let (ox, oy) = (card.x + 18.0 + orb, y + rh / 2.0);
            let tx = ox + orb + 16.0;
            let Some(p) = self.others[slot].clone() else {
                self.ui.circle(ox, oy, orb, Color::new(1.0, 1.0, 1.0, 0.07));
                self.ui.icon(Icon::Add, ox - 11.0, oy - 11.0, 22.0, MUTED);
                self.ui.text("New player", tx, oy - 11.0, 17.0, Weight::Medium, TEXT);
                if self.ui.hover(card) {
                    self.ui.hand = true;
                }
                if self.ui.click(card) {
                    self.ui.sounds_clicked = true;
                    self.naming.clear();
                    self.open_modal(Modal::Naming { slot });
                    return true;
                }
                continue;
            };
            if *erase == Some(slot) {
                self.ui.text(&format!("Erase {}?", called(&p, slot)), card.x + 18.0, y + rh * 0.12, 16.0, Weight::Semi, TEXT);
                let bw = ((r.w - 46.0) / 2.0).min(200.0);
                if self.ui.button(Rect::new(card.x + 18.0, y + rh - 48.0, bw, 40.0), "Keep", None, Style::Gold) {
                    *erase = None;
                }
                if self.ui.button(Rect::new(card.x + 28.0 + bw, y + rh - 48.0, bw, 40.0), "Erase for good", None, Style::Glass) {
                    if self.script.is_none() {
                        store::remove(slot);
                    }
                    self.others[slot] = None;
                    *erase = None;
                    self.sfx(Sfx::Undo);
                }
                continue;
            }
            self.avatar(ox, oy, orb, slot, &p.name);
            let btn = 40.0;
            let bx = card.right() - 12.0 - btn;
            let mut tools = Rect::new(bx, oy - btn / 2.0, 0.0, btn);
            // (whoever is playing can't be erased from under themselves)
            if !here {
                if self.ui.button(Rect::new(bx, oy - btn / 2.0, btn, btn), "", Some(Icon::Close), Style::Ghost) {
                    *erase = Some(slot);
                }
                tools.x -= btn + 4.0;
            }
            if self.ui.button(Rect::new(tools.x, oy - btn / 2.0, btn, btn), "", Some(Icon::Pencil), Style::Ghost) {
                self.naming = p.name.clone();
                self.open_modal(Modal::Naming { slot });
                return true;
            }
            let tw = tools.x - tx - 6.0;
            let name = self.fit(&called(&p, slot), tw, 19.0);
            self.ui.text(&name, tx, oy - 27.0, 19.0, Weight::Semi, if here { GILT2 } else { TEXT });
            let wins: u32 = GameKind::ALL.iter().map(|&g| p.stats(g).won).sum();
            let got = ACHIEVEMENTS.iter().filter(|a| p.achievements.contains_key(a.id)).count();
            // their level in each game, then what they've won if there's room
            let levels = GameKind::ALL.map(|g| p.game_level(g).level);
            let gap = if small { 9.0 } else { 14.0 };
            let lv = |n: u32, short: bool| if short { n.to_string() } else { format!("Lv {n}") };
            let wide: f32 = levels.iter().map(|&n| 18.0 + gap + self.ui.measure(&lv(n, false), 13.0, Weight::Medium)).sum();
            let short = wide - gap > tw;
            let mut x = tx;
            for (i, icon) in [Icon::Suit(0), Icon::Pyramid, Icon::Peaks].into_iter().enumerate() {
                let c = rgba(crate::lobby::ACCENT[i], 1.0);
                let t = lv(levels[i], short);
                self.ui.icon(icon, x, oy + 2.0, 14.0, c);
                self.ui.text(&t, x + 18.0, oy + 1.0, 13.0, Weight::Medium, TEXT);
                x += 18.0 + self.ui.measure(&t, 13.0, Weight::Medium) + gap;
            }
            if !small {
                let line = self.fit(&format!("{wins} won · {got} victories"), tx + tw - x, 13.0);
                self.ui.text(&line, x, oy + 1.0, 13.0, Weight::Regular, MUTED);
            }
            if here {
                self.ui.text("Playing now", tx, oy + 19.0, 12.0, Weight::Medium, GILT);
            }
            let hit = Rect::new(card.x, card.y, tools.x - card.x, card.h);
            if self.ui.hover(hit) {
                self.ui.hand = true;
            }
            if self.ui.click(hit) {
                self.ui.sounds_clicked = true;
                keep = false;
                if !here {
                    self.switch_player(slot);
                    self.toast(Icon::Player, &format!("Hello, {}", called(&self.prog, slot)), "Your games are just as you left them.", true, true);
                }
            }
        }
        keep
    }

    /// Typing a name on a keyboard, or on the keys drawn here (touch screens).
    pub fn naming_body(&mut self, slot: usize) -> bool {
        let fresh = self.others[slot].is_none();
        let (r, close) = self.dialog(if fresh { "New player" } else { "Rename player" }, 620.0, 470.0, true);
        while let Some(c) = get_char_pressed() {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '\'' {
                add(&mut self.naming, c);
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            self.naming.pop();
        }
        // the name so far
        let fh = 54.0f32.min(r.h * 0.16);
        self.ui.rrect(r.x, r.y, r.w, fh, 14.0, Color::new(0.0, 0.0, 0.0, 0.35));
        self.ui.rrect_line(r.x, r.y, r.w, fh, 14.0, 1.5, with_alpha(GILT, 0.6));
        let hint = format!("Player {}", slot + 1);
        let empty = self.naming.is_empty();
        let shown = if empty { hint } else { self.naming.clone() };
        let fs = (fh * 0.45).min(24.0);
        let cx = r.x + r.w / 2.0;
        self.ui.text_c(&shown, cx, r.y + (fh - fs * 1.2) / 2.0, fs, Weight::Medium, if empty { with_alpha(MUTED, 0.6) } else { TEXT });
        if (self.now * 1.6).fract() < 0.55 {
            let half = self.ui.measure(&shown, fs, Weight::Medium) / 2.0;
            let x = if empty { cx - half - 5.0 } else { cx + half + 4.0 };
            self.ui.rect(x, r.y + fh * 0.22, 2.0, fh * 0.56, GILT2);
        }
        let gap = if r.w < 420.0 { 5.0 } else { 8.0 };
        let kw = (r.w - gap * 9.0) / 10.0;
        let done_h = 46.0;
        let kh = ((r.h - fh - done_h - 28.0) / 4.0 - gap).min(54.0);
        let y0 = r.y + fh + 14.0;
        for (row, keys) in KEYS.iter().enumerate() {
            let n = keys.len() as f32;
            // the last row makes room for Space and Delete
            let x0 = if row == 3 { r.x } else { r.x + (r.w - n * kw - (n - 1.0) * gap) / 2.0 };
            let y = y0 + row as f32 * (kh + gap);
            for (i, c) in keys.chars().enumerate() {
                if self.key(Rect::new(x0 + i as f32 * (kw + gap), y, kw, kh), &c.to_string()) {
                    add(&mut self.naming, c);
                }
            }
            if row == 3 {
                let x = x0 + n * (kw + gap);
                if self.key(Rect::new(x, y, kw * 1.5 + gap * 0.5, kh), "Space") {
                    add(&mut self.naming, ' ');
                }
                if self.key(Rect::new(x + kw * 1.5 + gap * 1.5, y, kw * 1.5 + gap * 0.5, kh), "Del") {
                    self.naming.pop();
                }
            }
        }
        let done = self.ui.button(Rect::new(cx - 110.0, r.bottom() - done_h, 220.0, done_h), if fresh { "Start playing" } else { "Done" }, None, Style::Gold);
        if done || is_key_pressed(KeyCode::Enter) {
            let name = self.naming.trim().to_string();
            if fresh {
                self.others[slot] = Some(Progress { name: name.clone(), system: tstrio_core::progress::SYSTEM, ..Default::default() });
                if self.script.is_none() {
                    store::save(slot, self.others[slot].as_ref().unwrap());
                }
                self.switch_player(slot);
                self.close_modal();
                self.toast(Icon::Player, &format!("Welcome, {}", self.player_name()), "Pick a game to begin.", true, true);
                return false;
            }
            if slot == self.slot {
                self.prog.name = name;
                self.persist();
            } else if let Some(p) = &mut self.others[slot] {
                p.name = name;
                if self.script.is_none() {
                    store::save(slot, p);
                }
            }
            self.open_players();
        } else if close {
            self.open_players();
        }
        true
    }

    fn key(&mut self, r: Rect, label: &str) -> bool {
        let hov = self.ui.hover(r);
        let down = hov && self.ui.down;
        let (a, b) = if down { (0.10, 0.16) } else if hov { (0.24, 0.12) } else { (0.16, 0.07) };
        self.ui.rrect_grad(r.x, r.y, r.w, r.h, 9.0, Color::new(1.0, 1.0, 1.0, a), Color::new(1.0, 1.0, 1.0, b));
        self.ui.rrect_line(r.x, r.y, r.w, r.h, 9.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.16));
        let fs = if label.len() > 1 { (r.w * 0.27).min(15.0) } else { (r.h * 0.46).min(20.0) };
        self.ui.text_c(label, r.x + r.w / 2.0, r.y + (r.h - fs * 1.2) / 2.0, fs, Weight::Medium, TEXT);
        if hov {
            self.ui.hand = true;
        }
        let c = self.ui.click(r);
        self.ui.sounds_clicked |= c;
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_tidy() {
        let mut n = String::new();
        for c in " MARY  ANN SMITHSON-LONG".chars() {
            add(&mut n, c);
        }
        assert_eq!(n, "Mary Ann Smi");
    }
}
