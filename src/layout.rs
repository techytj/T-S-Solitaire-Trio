//! Where every card sits on the table, for each game. Units are logical pixels
//! inside the table area (the HUD is above it).

use tstrio_core::{klondike, pyramid, tripeaks, Game};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardPos {
    pub x: f32,
    pub y: f32,
    pub z: i32,
    pub up: bool,
    pub rot: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    Stock,
    Waste,
    Found(Option<usize>),
    Tab(usize),
    /// Pyramid: the button between the stock and the waste that turns a card over
    DrawButton,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotIcon {
    Blank,
    Recycle,
    Empty,
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub kind: SlotKind,
    pub icon: SlotIcon,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Geo {
    pub w: f32,
    pub h: f32,
    pub gap: f32,
    pub pad: f32,
    pub width: f32,
    /// kept clear at the left and right edge (the controls of a sideways phone)
    pub side: f32,
    pub height: f32,
    pub x0: f32,
    pub top_y: f32,
    pub tab_y: f32,
    pub sx: f32,
    pub dy: f32,
    /// Klondike: Compact layout (tighter columns and fans)
    pub compact: bool,
    /// easy-read cards: wider fans, so every number and suit shows in full
    pub easy: bool,
    /// Klondike: stock on the right, foundations on the left
    pub mirror: bool,
}

impl Geo {
    pub fn col_x(&self, i: usize) -> f32 {
        self.x0 + i as f32 * (self.w + self.gap)
    }
    /// Top row (stock, waste, foundations): swapped side to side when the
    /// Klondike layout direction is Right.
    pub fn top_x(&self, i: usize) -> f32 {
        self.col_x(if self.mirror { 6 - i.min(6) } else { i })
    }
    pub fn found_col(&self, f: usize) -> usize {
        3 + f
    }
}

fn clamp(v: f32, a: f32, b: f32) -> f32 {
    v.max(a).min(b)
}

/// `side` is kept clear of cards at both the left and right edge.
/// `compact` and `mirror` are the Klondike layout options (ignored by the other games).
pub fn geometry(kind: tstrio_core::GameKind, width: f32, side: f32, height: f32, compact: bool, mirror: bool, easy: bool) -> Geo {
    let pad = clamp(width * 0.014, 6.0, 18.0);
    match kind {
        tstrio_core::GameKind::Klondike => {
            // Classic: roomy columns; Compact: tight columns, so cards can be larger
            let (gap_k, rows, row_gap) = if compact { (0.06, 3.2, 3.0) } else { (0.14, 3.6, 1.6) };
            let w = ((width - 2.0 * (pad + side)) / (7.0 + 6.0 * gap_k)).min((height - 2.0 * pad) / (1.4 * rows)).min(132.0);
            let h = w * 1.4;
            let gap = w * gap_k;
            let x0 = (width - (7.0 * w + 6.0 * gap)) / 2.0;
            Geo { w, h, gap, pad, width, side, height, x0, top_y: pad, tab_y: pad + h + gap * row_gap, compact, mirror, easy, ..Default::default() }
        }
        tstrio_core::GameKind::Pyramid => {
            let w = ((width - 2.0 * (pad + side)) / 7.75).min((height - 2.0 * pad) / (1.4 * 4.75)).min(128.0);
            let h = w * 1.4;
            Geo { w, h, pad, width, side, height, sx: w * 1.1, dy: h * 0.43, ..Default::default() }
        }
        tstrio_core::GameKind::Tripeaks => {
            let k = if width < 600.0 { 0.94 } else { 1.025 };
            let w = ((width - 2.0 * (pad + side)) / (9.0 * k + 1.05)).min((height - 2.0 * pad) / (1.4 * 3.9)).min(118.0);
            let h = w * 1.4;
            Geo { w, h, pad, width, side, height, sx: w * k, dy: h * 0.5, ..Default::default() }
        }
    }
}

pub fn layout(game: &Game, g: &Geo) -> (Vec<CardPos>, Vec<Slot>) {
    let mut pos = vec![CardPos::default(); 52];
    let mut slots = vec![];
    match game {
        Game::Klondike(st) => {
            let (w, h) = (g.w, g.h);
            let stock_x = g.top_x(0);
            let waste_x = g.top_x(1);
            let icon = if !st.stock.is_empty() {
                SlotIcon::Blank
            } else if !st.waste.is_empty() {
                SlotIcon::Recycle
            } else {
                SlotIcon::Empty
            };
            slots.push(Slot { x: stock_x, y: g.top_y, kind: SlotKind::Stock, icon, label: String::new() });
            for (i, &c) in st.stock.iter().enumerate() {
                let o = (i.min(24)) as f32 * 0.12;
                pos[c as usize] = CardPos { x: stock_x - o, y: g.top_y - o, z: 1 + i as i32, up: false, rot: 0.0 };
            }
            let fan = if st.draw_count == 3 { w * if g.easy { 0.4 } else if g.compact { 0.2 } else { 0.26 } } else { 0.0 };
            // the waste fans away from the stock
            let fan = if g.mirror { -fan } else { fan };
            let n = st.waste.len();
            for (i, &c) in st.waste.iter().enumerate() {
                let k = (i as i64 - (n as i64 - 3)).max(0) as f32;
                let x = waste_x + if n > 0 && i + 3 >= n { k * fan } else { 0.0 };
                pos[c as usize] = CardPos { x, y: g.top_y, z: 100 + i as i32, up: true, rot: 0.0 };
            }
            for f in 0..4 {
                let fx = g.top_x(g.found_col(f));
                slots.push(Slot { x: fx, y: g.top_y, kind: SlotKind::Found(Some(f)), icon: SlotIcon::Blank, label: String::new() });
                for (i, &c) in st.foundations[f].iter().enumerate() {
                    pos[c as usize] = CardPos { x: fx, y: g.top_y, z: 200 + f as i32 * 20 + i as i32, up: true, rot: 0.0 };
                }
            }
            let avail = g.height - g.tab_y - g.pad;
            for i in 0..7 {
                let p = &st.tableau[i];
                let x = g.col_x(i);
                slots.push(Slot { x, y: g.tab_y, kind: SlotKind::Tab(i), icon: SlotIcon::Blank, label: String::new() });
                let (mut down, mut up_off) = if g.easy { (h * 0.09, h * 0.33) } else if g.compact { (h * 0.08, h * if w < 66.0 { 0.29 } else { 0.22 }) } else if w < 66.0 { (h * 0.10, h * 0.33) } else { (h * 0.11, h * 0.27) };
                let n_down = p.iter().filter(|&&c| !st.up[c as usize]).count() as f32;
                let n_up = p.len() as f32 - n_down;
                let need = n_down * down + (n_up - 1.0).max(0.0) * up_off;
                if g.easy && need > avail - h && n_down > 0.0 {
                    // the face-down cards close up first: what has to be read stays in view
                    down = (down - (need - (avail - h)) / n_down).max(h * 0.035);
                }
                let need = n_down * down + (n_up - 1.0).max(0.0) * up_off;
                if need > avail - h && need > 0.0 {
                    let s = ((avail - h) / need).max(0.2);
                    down *= s;
                    up_off *= s;
                }
                let mut y = g.tab_y;
                for (k, &c) in p.iter().enumerate() {
                    let up = st.up[c as usize];
                    pos[c as usize] = CardPos { x, y, z: 300 + k as i32, up, rot: 0.0 };
                    y += if up { up_off } else { down };
                }
            }
        }
        Game::Pyramid(st) => {
            let (w, h) = (g.w, g.h);
            let pyr_h = h + 6.0 * g.dy;
            let total_h = pyr_h + h * 0.3 + h;
            let y0 = g.pad.max((g.height - total_h) / 2.0);
            for p in 0..28 {
                if st.removed[p] {
                    continue;
                }
                let (r, c) = pyramid::row_col(p);
                let (r, c) = (r as f32, c as f32);
                let x = g.width / 2.0 - ((r + 1.0) * g.sx) / 2.0 + c * g.sx + (g.sx - w) / 2.0;
                pos[st.pyr[p] as usize] = CardPos { x, y: y0 + r * g.dy, z: 10 + (r as i32) * 10 + c as i32, up: true, rot: 0.0 };
            }
            let by = y0 + pyr_h + h * 0.3;
            // stock (face up) | draw button | waste, centred; the pairs pile at the right
            let gap = w * 0.35;
            let bw = w * 0.75;
            let stock_x = g.width / 2.0 - (2.0 * w + bw + 2.0 * gap) / 2.0;
            let btn_x = stock_x + w + gap;
            let waste_x = btn_x + bw + gap;
            let icon = if !st.stock.is_empty() {
                SlotIcon::Blank
            } else if pyramid::can_draw(st) {
                SlotIcon::Recycle
            } else {
                SlotIcon::Empty
            };
            let label = if st.max_passes > 0 { format!("Pass {}/{}", st.pass.min(st.max_passes), st.max_passes) } else { String::new() };
            slots.push(Slot { x: stock_x, y: by, kind: SlotKind::Stock, icon: SlotIcon::Blank, label: String::new() });
            slots.push(Slot { x: btn_x, y: by, kind: SlotKind::DrawButton, icon, label });
            slots.push(Slot { x: waste_x, y: by, kind: SlotKind::Waste, icon: SlotIcon::Blank, label: String::new() });
            for (i, &c) in st.stock.iter().enumerate() {
                let o = (i.min(20)) as f32 * 0.15;
                pos[c as usize] = CardPos { x: stock_x - o, y: by - o, z: 200 + i as i32, up: true, rot: 0.0 };
            }
            for (i, &c) in st.waste.iter().enumerate() {
                pos[c as usize] = CardPos { x: waste_x, y: by, z: 300 + i as i32, up: true, rot: 0.0 };
            }
            // cleared cards fly off the right-hand edge of the table (no pairs pile)
            for (i, &c) in st.found.iter().enumerate() {
                pos[c as usize] = CardPos {
                    x: g.width + w * 1.5,
                    y: by - h * 0.6 - (i % 4) as f32 * h * 0.15,
                    z: 400 + i as i32,
                    up: true,
                    rot: 18.0 + ((i * 37) % 9) as f32,
                };
            }
        }
        Game::Tripeaks(st) => {
            let (w, h) = (g.w, g.h);
            let peaks_h = h + 3.0 * g.dy;
            let total_h = peaks_h + h * 0.45 + h;
            let y0 = g.pad.max((g.height - total_h) / 2.0);
            for (i, s) in tripeaks::slots().iter().enumerate() {
                if st.removed[i] {
                    continue;
                }
                let x = g.width / 2.0 - (10.0 * g.sx) / 2.0 + s.x * g.sx + (g.sx - w) / 2.0;
                pos[st.cards[i] as usize] = CardPos { x, y: y0 + s.row as f32 * g.dy, z: 10 + s.row as i32 * 20 + i as i32, up: tripeaks::is_exposed(st, i), rot: 0.0 };
            }
            let by = y0 + peaks_h + h * 0.45;
            let waste_x = g.width / 2.0 + w * 0.15;
            let n = st.stock.len();
            let off = (w * 0.13).min((g.width / 2.0 - w * 1.4 - g.pad - g.side - w) / (n.max(2) - 1) as f32).max(0.0);
            let stock_right = g.width / 2.0 - w * 1.25;
            slots.push(Slot { x: stock_right, y: by, kind: SlotKind::Stock, icon: if n > 0 { SlotIcon::Blank } else { SlotIcon::Empty }, label: format!("{n}") });
            slots.push(Slot { x: waste_x, y: by, kind: SlotKind::Waste, icon: SlotIcon::Blank, label: String::new() });
            for (i, &c) in st.stock.iter().enumerate() {
                pos[c as usize] = CardPos { x: stock_right - (n - 1 - i) as f32 * off, y: by, z: 200 + i as i32, up: false, rot: 0.0 };
            }
            let wl = st.waste.len();
            for (i, &c) in st.waste.iter().enumerate() {
                let rot = if i + 1 == wl { 0.0 } else { ((i * 53) % 7) as f32 - 3.0 };
                pos[c as usize] = CardPos { x: waste_x, y: by, z: 300 + i as i32, up: true, rot };
            }
        }
    }
    (pos, slots)
}

/// Where the deal animation starts from (the stock).
pub fn deal_origin(game: &Game, g: &Geo) -> (f32, f32) {
    match game {
        Game::Klondike(_) => (g.top_x(0), g.top_y),
        Game::Pyramid(_) => (g.width / 2.0 - g.w * 1.7, g.height - g.h - g.pad),
        Game::Tripeaks(_) => (g.width / 2.0 - g.w * 1.25, g.height - g.h - g.pad),
    }
}

/// Cards in the order they are dealt onto the table.
pub fn deal_order(game: &Game) -> Vec<u8> {
    match game {
        Game::Klondike(st) => {
            let mut v = vec![];
            for r in 0..7 {
                for i in r..7 {
                    v.push(st.tableau[i][r]);
                }
            }
            v
        }
        Game::Pyramid(st) => st.pyr.clone(),
        Game::Tripeaks(st) => st.cards.clone(),
    }
}

/// Where a card lives, for taps and drags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loc {
    Stock,
    KWaste,
    KFound(usize),
    KTab(usize, usize),
    Pyr(usize),
    PWaste,
    /// Pyramid: the face-up card on top of the stock
    PStock,
    Peak(usize),
    TWaste,
}

pub fn locate(game: &Game, id: u8) -> Option<Loc> {
    match game {
        Game::Klondike(st) => {
            if st.stock.contains(&id) {
                return Some(Loc::Stock);
            }
            if st.waste.last() == Some(&id) {
                return Some(Loc::KWaste);
            }
            for f in 0..4 {
                if st.foundations[f].last() == Some(&id) {
                    return Some(Loc::KFound(f));
                }
            }
            for i in 0..7 {
                if let Some(idx) = st.tableau[i].iter().position(|&c| c == id) {
                    return Some(Loc::KTab(i, idx));
                }
            }
            None
        }
        Game::Pyramid(st) => {
            if let Some(p) = st.pyr.iter().position(|&c| c == id) {
                if !st.removed[p] {
                    return Some(Loc::Pyr(p));
                }
            }
            if st.stock.last() == Some(&id) {
                return Some(Loc::PStock);
            }
            if st.waste.last() == Some(&id) {
                return Some(Loc::PWaste);
            }
            if st.stock.contains(&id) {
                return Some(Loc::Stock);
            }
            None
        }
        Game::Tripeaks(st) => {
            if let Some(p) = st.cards.iter().position(|&c| c == id) {
                if !st.removed[p] {
                    return Some(Loc::Peak(p));
                }
            }
            if st.stock.contains(&id) {
                return Some(Loc::Stock);
            }
            if st.waste.last() == Some(&id) {
                return Some(Loc::TWaste);
            }
            None
        }
    }
}

pub fn k_from(loc: Loc) -> Option<klondike::From> {
    match loc {
        Loc::KWaste => Some(klondike::From::Waste),
        Loc::KFound(i) => Some(klondike::From::Found { i }),
        Loc::KTab(i, idx) => Some(klondike::From::Tab { i, idx }),
        _ => None,
    }
}
