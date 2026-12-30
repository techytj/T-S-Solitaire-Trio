//! Small immediate-mode UI kit: rounded glass panels, gradient fills, text,
//! icons and buttons. All coordinates are logical pixels; `u` scales them to
//! physical pixels so everything stays sharp on HiDPI screens.

use crate::art::{self, Icon};
use macroquad::prelude::*;
use std::collections::HashMap;

pub const GILT: Color = Color::new(0.949, 0.780, 0.361, 1.0);
pub const GILT2: Color = Color::new(1.0, 0.843, 0.369, 1.0);
pub const TEXT: Color = Color::new(0.957, 0.965, 1.0, 1.0);
pub const MUTED: Color = Color::new(0.90, 0.925, 1.0, 0.66);
pub const INK: Color = Color::new(0.039, 0.071, 0.188, 1.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Regular,
    Medium,
    Semi,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Base,
    Modal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Gold,
    Glass,
    Ghost,
}

/// A modelled button, panel or groove (packaging/art/ui_kit.py) on the sheet assets/ui.png:
/// where it is, the room round it for its shadow, and the radius of its corners.
#[derive(Clone, Copy)]
pub struct Piece {
    at: (f32, f32, f32, f32),
    room: f32,
    rad: f32,
}
impl Piece {
    const SHEET: (f32, f32) = (1024.0, 948.0);
    const fn new(x: f32, y: f32, w: f32, h: f32, room: f32, rad: f32) -> Piece {
        Piece { at: (x, y, w, h), room, rad }
    }
    pub const GOLD: Piece = Piece::new(0.0, 0.0, 304.0, 176.0, 28.0, 60.0);
    pub const GOLD_LIT: Piece = Piece::new(306.0, 0.0, 304.0, 176.0, 28.0, 60.0);
    pub const DARK: Piece = Piece::new(612.0, 0.0, 304.0, 176.0, 28.0, 60.0);
    pub const DARK_LIT: Piece = Piece::new(0.0, 178.0, 304.0, 176.0, 28.0, 60.0);
    pub const GROOVE: Piece = Piece::new(306.0, 178.0, 256.0, 128.0, 4.0, 60.0);
    pub const KNOB: Piece = Piece::new(612.0, 178.0, 144.0, 144.0, 27.0, 45.0);
    pub const PANEL: Piece = Piece::new(0.0, 356.0, 304.0, 304.0, 28.0, 52.0);
}

pub struct Ui {
    /// buttons, panels, grooves and card slots, all on one sheet
    kit: Texture2D,
    pub u: f32,
    pub w: f32,
    pub h: f32,
    fonts: [Font; 3],
    /// the felt
    pub mat: crate::tex::Materials,
    pub mouse: Vec2,
    pub delta: Vec2,
    pub pressed: bool,
    pub released: bool,
    pub down: bool,
    pub press_at: Vec2,
    pub press_id: u64,
    /// a finger has been used (so this is something that can be turned)
    pub touched: bool,
    pub resized: bool,
    #[cfg(target_arch = "wasm32")]
    finger: u64,
    /// every finger that was down last frame
    #[cfg(target_arch = "wasm32")]
    fingers: Vec<u64>,
    pub wheel: f32,
    pub layer: Layer,
    pub active: Layer,
    icons: HashMap<(Icon, [u8; 4], u32), Texture2D>,
    pub hand: bool,
    pub sounds_clicked: bool,
}

/// The size a text is rendered at, and the scale it's drawn with, for a wanted size
/// (as in Horizon Breaker). The font makes a fresh set of letter images for every
/// size it's asked for, which takes a while: text that grows, shrinks or follows the
/// window size would make new ones every frame (a stutter). Sizes come from a fixed
/// ladder instead, the step at or just above the wanted size scaled down to it.
pub fn fq(size: u16) -> (u16, f32) {
    const LADDER: [u16; 39] = [6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28, 30, 32, 36, 40, 44, 48, 54, 60, 66, 72, 80, 88, 96, 108, 120, 136, 152, 176, 200, 232, 272, 320];
    let size = size.max(1);
    match LADDER.iter().find(|&&q| q >= size) {
        Some(&q) => (q, size as f32 / q as f32),
        None => (size, 1.0),
    }
}

pub fn rgba(hex: &str, a: f32) -> Color {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
    Color::new(p(0), p(2), p(4), a)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

pub fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

impl Ui {
    pub fn new() -> Ui {
        let load = |b: &[u8]| {
            let f = load_ttf_font_from_bytes(b).expect("bundled font");
            f
        };
        Ui {
            kit: art::kit(screen_dpi_scale()),
            u: 1.0,
            mat: crate::tex::Materials::new(),
            w: 800.0,
            h: 600.0,
            fonts: [load(art::FONT_REGULAR), load(art::FONT_MEDIUM), load(art::FONT_SEMIBOLD)],
            mouse: Vec2::ZERO,
            delta: Vec2::ZERO,
            pressed: false,
            released: false,
            down: false,
            press_at: Vec2::ZERO,
            press_id: 0,
            touched: false,
            resized: false,
            #[cfg(target_arch = "wasm32")]
            finger: 0,
            #[cfg(target_arch = "wasm32")]
            fingers: Vec::new(),
            wheel: 0.0,
            layer: Layer::Base,
            active: Layer::Base,
            icons: HashMap::new(),
            hand: false,
            sounds_clicked: false,
        }
    }

    pub fn begin(&mut self, modal_open: bool) {
        self.u = screen_dpi_scale().max(0.5);
        let px = screen_px();
        #[cfg(target_arch = "wasm32")]
        set_camera(&Camera2D { target: px / 2.0, zoom: vec2(2.0 / px.x, 2.0 / px.y), ..Default::default() });
        self.resized = (self.w, self.h) != (px.x / self.u, px.y / self.u);
        self.w = px.x / self.u;
        self.h = px.y / self.u;
        let (mx, my) = mouse_position();
        #[allow(unused_mut)]
        let mut m = vec2(mx, my) * (px.x / screen_width()) / self.u;
        // Web: a tap that doesn't move only presses the simulated mouse, it never moves
        // it, so take the finger's own position (already in device pixels)
        #[cfg(target_arch = "wasm32")]
        {
            // the newest finger counts, not a thumb resting on the edge
            let all = touches();
            self.touched |= !all.is_empty();
            if let Some(t) = all.iter().find(|t| !self.fingers.contains(&t.id)) {
                self.finger = t.id;
            }
            self.fingers = all.iter().map(|t| t.id).collect();
            if let Some(t) = all.iter().find(|t| t.id == self.finger) {
                m = t.position / self.u;
            }
        }
        self.delta = m - self.mouse;
        self.mouse = m;
        self.pressed = is_mouse_button_pressed(MouseButton::Left);
        self.released = is_mouse_button_released(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        if self.pressed {
            self.press_at = self.mouse;
            self.press_id += 1;
        }
        let (_, wy) = mouse_wheel();
        self.wheel = wy;
        self.active = if modal_open { Layer::Modal } else { Layer::Base };
        self.layer = Layer::Base;
        self.hand = false;
        self.sounds_clicked = false;
    }

    pub fn font(&self, w: Weight) -> &Font {
        match w {
            Weight::Regular => &self.fonts[0],
            Weight::Medium => &self.fonts[1],
            Weight::Semi => &self.fonts[2],
        }
    }

    pub fn live(&self) -> bool {
        self.layer == self.active
    }
    pub fn hover(&self, r: Rect) -> bool {
        self.live() && r.contains(self.mouse)
    }
    /// A completed click: pressed and released inside `r`.
    pub fn click(&self, r: Rect) -> bool {
        self.live() && self.released && r.contains(self.mouse) && r.contains(self.press_at) && (self.mouse - self.press_at).length() < 12.0
    }

    /// Restricts drawing to a rectangle (logical pixels); `None` lifts it.
    pub fn clip(&self, r: Option<Rect>) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_gl.scissor(r.map(|r| ((r.x * self.u) as i32, (r.y * self.u) as i32, (r.w * self.u).ceil() as i32, (r.h * self.u).ceil() as i32)));
    }

    // ---------- shapes ----------

    fn rr_points(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Vec2> {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let seg = ((r * self.u) / 2.0).clamp(3.0, 14.0) as usize;
        let mut pts = Vec::with_capacity(seg * 4 + 4);
        let corners = [(x + w - r, y + r, -90.0f32), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)];
        for (cx, cy, a0) in corners {
            for k in 0..=seg {
                let a = (a0 + 90.0 * k as f32 / seg as f32).to_radians();
                pts.push(vec2(cx + r * a.cos(), cy + r * a.sin()));
            }
        }
        pts
    }

    /// Rounded rectangle with a vertical gradient (top colour to bottom colour).
    pub fn rrect_grad(&self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let pts = self.rr_points(x, y, w, h, r);
        let col = |p: Vec2| lerp_c(top, bottom, ((p.y - y) / h).clamp(0.0, 1.0));
        let c = vec2(x + w / 2.0, y + h / 2.0);
        let mut verts = vec![Vertex::new(c.x * self.u, c.y * self.u, 0.0, 0.0, 0.0, col(c))];
        for p in &pts {
            verts.push(Vertex::new(p.x * self.u, p.y * self.u, 0.0, 0.0, 0.0, col(*p)));
        }
        let n = pts.len() as u16;
        let mut idx = Vec::with_capacity(pts.len() * 3);
        for i in 0..n {
            idx.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % n]);
        }
        draw_mesh(&Mesh { vertices: verts, indices: idx, texture: None });
    }

    /// Fills a rectangle with a square material tile repeated at `size` logical pixels.
    pub fn tile(&self, tex: &Texture2D, r: Rect, size: f32, c: Color) {
        let aspect = tex.height() / tex.width();
        let (tw, th) = (size, size * aspect);
        let mut m = Mesh { vertices: vec![], indices: vec![], texture: Some(tex.clone()) };
        let mut y = 0.0;
        while y < r.h {
            let h = th.min(r.h - y);
            let mut x = 0.0;
            while x < r.w {
                let w = tw.min(r.w - x);
                let n = m.vertices.len() as u16;
                for (a, b) in [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)] {
                    m.vertices.push(Vertex::new((r.x + x + a) * self.u, (r.y + y + b) * self.u, 0.0, a / tw, b / th, c));
                }
                m.indices.extend_from_slice(&[n, n + 1, n + 2, n, n + 2, n + 3]);
                x += tw;
            }
            y += th;
        }
        draw_mesh(&m);
    }

    /// A soft gold glow round a card-shaped rectangle.
    pub fn glow(&self, r: Rect, rad: f32, c: Color) {
        for (g, a) in [(7.0, 0.14), (5.0, 0.22), (3.5, 0.40)] {
            self.rrect_line(r.x - g, r.y - g, r.w + 2.0 * g, r.h + 2.0 * g, rad + g, g, with_alpha(c, a));
        }
        self.rrect_line(r.x - 2.5, r.y - 2.5, r.w + 5.0, r.h + 5.0, rad + 2.5, 2.5, c);
    }

    /// A bold marker for the easy-read cards: a thick amber band edged in white and
    /// near-black, so it stands out on white cards and on every felt. `a` breathes it.
    pub fn beacon(&self, r: Rect, rad: f32, t: f32, a: f32) {
        let ring = |g: f32, w: f32, c: Color| self.rrect_line(r.x - g, r.y - g, r.w + 2.0 * g, r.h + 2.0 * g, rad + g, w, c);
        for (g, k) in [(3.2, 0.10), (2.5, 0.16), (1.9, 0.26)] {
            ring(t * g, t * (g - 1.0), with_alpha(rgba("#ffd23c", 1.0), k * a));
        }
        ring(t + 2.0, 2.5, rgba("#2a1500", 0.9));
        ring(t, t, lerp_c(rgba("#ff9a00", 1.0), rgba("#ffd21f", 1.0), a));
        ring(1.5, 1.5, WHITE);
    }

    pub fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.rrect_grad(x, y, w, h, r, c, c);
    }

    /// Rounded outline of thickness `t`, drawn inside the rectangle.
    pub fn rrect_line(&self, x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, c: Color) {
        let outer = self.rr_points(x, y, w, h, r);
        let inner = self.rr_points(x + t, y + t, w - 2.0 * t, h - 2.0 * t, (r - t).max(0.0));
        if outer.len() != inner.len() {
            // radius clamped differently: fall back to straight lines
            for i in 0..outer.len() {
                let a = outer[i] * self.u;
                let b = outer[(i + 1) % outer.len()] * self.u;
                draw_line(a.x, a.y, b.x, b.y, t * self.u, c);
            }
            return;
        }
        let n = outer.len();
        let mut verts = Vec::with_capacity(n * 2);
        for i in 0..n {
            verts.push(Vertex::new(outer[i].x * self.u, outer[i].y * self.u, 0.0, 0.0, 0.0, c));
            verts.push(Vertex::new(inner[i].x * self.u, inner[i].y * self.u, 0.0, 0.0, 0.0, c));
        }
        let mut idx = Vec::with_capacity(n * 6);
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b, cc, d) = (2 * i as u16, 2 * i as u16 + 1, 2 * j as u16, 2 * j as u16 + 1);
            idx.extend_from_slice(&[a, b, cc, b, d, cc]);
        }
        draw_mesh(&Mesh { vertices: verts, indices: idx, texture: None });
    }

    /// Draws a piece over `r` with corners of `rad`, in one go: the corners keep their
    /// shape and only the middle stretches.
    pub fn piece(&self, p: Piece, r: Rect, rad: f32, c: Color) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let k = rad.min(r.w / 2.0).min(r.h / 2.0) / p.rad;
        let (room, cap) = (p.room * k, (p.room + p.rad) * k);
        let (x0, y0, x1, y1) = (r.x - room, r.y - room, r.right() + room, r.bottom() + room);
        let (sx, sy, sw, sh) = p.at;
        let cut = p.room + p.rad;
        let xs = [(x0, sx), (x0 + cap, sx + cut), (x1 - cap, sx + sw - cut), (x1, sx + sw)];
        let ys = [(y0, sy), (y0 + cap, sy + cut), (y1 - cap, sy + sh - cut), (y1, sy + sh)];
        let mut vertices = Vec::with_capacity(16);
        for (y, v) in ys {
            for (x, u) in xs {
                vertices.push(Vertex::new(x * self.u, y * self.u, 0.0, u / Piece::SHEET.0, v / Piece::SHEET.1, c));
            }
        }
        let mut indices = Vec::with_capacity(54);
        for a in [0u16, 1, 2, 4, 5, 6, 8, 9, 10] {
            indices.extend_from_slice(&[a, a + 1, a + 5, a, a + 5, a + 4]);
        }
        draw_mesh(&Mesh { vertices, indices, texture: Some(self.kit.clone()) });
    }

    /// A tray for a pile of cards: the suit inlaid in it, or none.
    pub fn slot(&self, r: Rect, suit: Option<u8>) {
        let i = suit.map_or(4, |s| s.min(3)) as f32;
        let k = self.kit.width() / Piece::SHEET.0;
        let source = Some(Rect::new(i * 204.0 * k, 664.0 * k, 200.0 * k, 280.0 * k));
        draw_texture_ex(&self.kit, r.x * self.u, r.y * self.u, WHITE, DrawTextureParams { dest_size: Some(vec2(r.w * self.u, r.h * self.u)), source, ..Default::default() });
    }

    /// A lacquered plate in a fine gold frame, `a` = how solid.
    pub fn plate(&self, r: Rect, rad: f32, a: f32, lit: bool) {
        let p = if lit {
            Piece::DARK_LIT
        } else if rad * 2.0 >= r.h - 2.0 {
            Piece::DARK
        } else {
            Piece::PANEL
        };
        self.piece(p, r, rad, Color::new(1.0, 1.0, 1.0, a));
    }

    pub fn circle(&self, x: f32, y: f32, r: f32, c: Color) {
        // draw_circle has 20 sides, which shows on big or high-density circles
        let r = r * self.u;
        draw_poly(x * self.u, y * self.u, (r.sqrt() * 7.0).clamp(20.0, 120.0) as u8, r, 0.0, c);
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(x * self.u, y * self.u, w * self.u, h * self.u, c);
    }
    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
        draw_line(x1 * self.u, y1 * self.u, x2 * self.u, y2 * self.u, t * self.u, c);
    }

    // ---------- text ----------

    pub fn measure(&self, s: &str, size: f32, w: Weight) -> f32 {
        let px = (size * self.u).round().max(1.0) as u16;
        measure_text(s, Some(self.font(w)), fq(px).0, fq(px).1).width / self.u
    }

    /// Draws text with its top-left at (x, y) (y is the top of the line box).
    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, w: Weight, c: Color) {
        let px = (size * self.u).round().max(1.0) as u16;
        // baseline ~ 0.8 of the font size below the top for Readex Pro
        draw_text_ex(s, (x * self.u).round(), ((y + size * 0.86) * self.u).round(), TextParams { font: Some(self.font(w)), font_size: fq(px).0, font_scale: fq(px).1, color: c, ..Default::default() });
    }
    pub fn text_c(&self, s: &str, cx: f32, y: f32, size: f32, w: Weight, c: Color) {
        let tw = self.measure(s, size, w);
        self.text(s, cx - tw / 2.0, y, size, w, c);
    }
    pub fn text_r(&self, s: &str, rx: f32, y: f32, size: f32, w: Weight, c: Color) {
        let tw = self.measure(s, size, w);
        self.text(s, rx - tw, y, size, w, c);
    }
    /// Word-wraps text into lines no wider than `maxw`; returns the height used.
    pub fn text_wrap(&self, s: &str, x: f32, y: f32, maxw: f32, size: f32, lh: f32, w: Weight, c: Color) -> f32 {
        let lines = self.wrap(s, maxw, size, w);
        for (i, l) in lines.iter().enumerate() {
            self.text(l, x, y + i as f32 * lh, size, w, c);
        }
        lines.len() as f32 * lh
    }
    pub fn wrap(&self, s: &str, maxw: f32, size: f32, w: Weight) -> Vec<String> {
        let mut lines = vec![];
        let mut cur = String::new();
        for word in s.split(' ') {
            let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if self.measure(&trial, size, w) > maxw && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = trial;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    // ---------- icons ----------

    /// Draws a texture stretched to the given rect (layout units).
    pub fn image(&self, tex: &Texture2D, x: f32, y: f32, w: f32, h: f32) {
        draw_texture_ex(tex, x * self.u, y * self.u, WHITE, DrawTextureParams { dest_size: Some(vec2(w * self.u, h * self.u)), ..Default::default() });
    }

    pub fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, c: Color) {
        let px = (size * self.u).round().max(4.0) as u32;
        let key = (i, [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255], px);
        let tex = self.icons.entry(key).or_insert_with(|| {
            let hex = format!("#{:02x}{:02x}{:02x}", key.1[0], key.1[1], key.1[2]);
            let mut pic = art::rasterize(&art::icon_svg(i, &hex), px, px);
            art::carve(&mut pic, px as usize);
            art::texture_of(&pic, px, px)
        });
        draw_texture_ex(tex, (x * self.u).round(), (y * self.u).round(), Color::new(1.0, 1.0, 1.0, c.a), DrawTextureParams { dest_size: Some(vec2(px as f32, px as f32)), ..Default::default() });
    }

    // ---------- widgets ----------

    /// A pill button. Returns true when clicked.
    pub fn button(&mut self, r: Rect, label: &str, icon: Option<Icon>, style: Style) -> bool {
        let hov = self.hover(r);
        if hov {
            self.hand = true;
        }
        let pressed = hov && self.down;
        let rad = r.h / 2.0;
        let y = r.y + if pressed { 1.0 } else { 0.0 };
        let fg = match style {
            Style::Gold => {
                self.piece(if hov { Piece::GOLD_LIT } else { Piece::GOLD }, Rect::new(r.x, y, r.w, r.h), rad, WHITE);
                INK
            }
            Style::Glass => {
                self.piece(if hov { Piece::DARK_LIT } else { Piece::DARK }, Rect::new(r.x, y, r.w, r.h), rad, WHITE);
                TEXT
            }
            Style::Ghost => {
                if hov {
                    self.rrect(r.x, y, r.w, r.h, rad, Color::new(1.0, 1.0, 1.0, 0.10));
                }
                TEXT
            }
        };
        let size = (r.h * 0.40).clamp(12.0, 17.0);
        let isz = (r.h * 0.5).clamp(14.0, 22.0);
        let tw = if label.is_empty() { 0.0 } else { self.measure(label, size, Weight::Medium) };
        let gap = if icon.is_some() && !label.is_empty() { 8.0 } else { 0.0 };
        let total = tw + gap + if icon.is_some() { isz } else { 0.0 };
        let mut x = r.x + (r.w - total) / 2.0;
        if let Some(i) = icon {
            self.icon(i, x, y + (r.h - isz) / 2.0, isz, fg);
            x += isz + gap;
        }
        if !label.is_empty() {
            self.text(label, x, y + (r.h - size * 1.2) / 2.0 + size * 0.06, size, Weight::Medium, fg);
        }
        let c = self.click(r);
        if c {
            self.sounds_clicked = true;
        }
        c
    }

    /// Segmented choice (e.g. Easy / Medium / Hard). Returns the clicked index.
    pub fn segmented(&mut self, r: Rect, items: &[&str], sel: usize) -> Option<usize> {
        self.piece(Piece::GROOVE, r, r.h / 2.0, WHITE);
        let n = items.len() as f32;
        // equal cells, unless a name needs more room: then each gets its share
        let mut size = ((r.h - 6.0) * 0.46).clamp(11.0, 15.0);
        let need = |u: &Ui, size: f32| items.iter().map(|it| u.measure(it, size, Weight::Medium)).collect::<Vec<f32>>();
        let mut widths = need(self, size);
        while widths.iter().sum::<f32>() + n * 9.0 > r.w - 6.0 && size > 10.0 {
            size -= 0.5;
            widths = need(self, size);
        }
        let iw = (r.w - 6.0) / n;
        let cells: Vec<f32> = if widths.iter().all(|w| w + 8.0 <= iw) {
            vec![iw; items.len()]
        } else {
            let spare = (r.w - 6.0 - widths.iter().sum::<f32>()) / n;
            widths.iter().map(|w| w + spare).collect()
        };
        let mut cx = r.x + 3.0;
        let mut out = None;
        for (i, it) in items.iter().enumerate() {
            let cell = Rect::new(cx, r.y + 3.0, cells[i], r.h - 6.0);
            cx += cells[i];
            let hov = self.hover(cell);
            if hov {
                self.hand = true;
            }
            if i == sel {
                self.piece(Piece::GOLD, cell, cell.h / 2.0, WHITE);
            } else if hov {
                self.rrect(cell.x, cell.y, cell.w, cell.h, cell.h / 2.0, Color::new(1.0, 1.0, 1.0, 0.08));
            }
            self.text_c(it, cell.x + cell.w / 2.0, cell.y + (cell.h - size * 1.2) / 2.0 + 1.0, size, Weight::Medium, if i == sel { INK } else { MUTED });
            if self.click(cell) {
                out = Some(i);
                self.sounds_clicked = true;
            }
        }
        out
    }

    /// On/off switch with a label to its left. Returns true when toggled.
    pub fn toggle(&mut self, r: Rect, label: &str, sub: &str, on: bool) -> bool {
        self.toggle_if(true, r, label, sub, on)
    }
    /// A switch that is greyed out and does nothing unless `can`.
    pub fn toggle_if(&mut self, can: bool, r: Rect, label: &str, sub: &str, on: bool) -> bool {
        let hov = can && self.hover(r);
        let a = if can { 1.0 } else { 0.4 };
        if hov {
            self.hand = true;
        }
        self.text(label, r.x, r.y + if sub.is_empty() { (r.h - 18.0) / 2.0 } else { 2.0 }, 15.0, Weight::Medium, with_alpha(TEXT, a));
        if !sub.is_empty() {
            self.text(sub, r.x, r.y + 22.0, 12.5, Weight::Regular, MUTED);
        }
        let (sw, sh) = (46.0, 26.0);
        let sx = r.x + r.w - sw;
        let sy = r.y + (r.h - sh) / 2.0;
        self.piece(if on { Piece::GOLD } else { Piece::GROOVE }, Rect::new(sx, sy, sw, sh), sh / 2.0, with_alpha(WHITE, a));
        let kx = if on { sx + sw - sh + 3.0 } else { sx + 3.0 };
        self.piece(Piece::KNOB, Rect::new(kx, sy + 3.0, sh - 6.0, sh - 6.0), (sh - 6.0) / 2.0, with_alpha(WHITE, a));
        let c = can && self.click(r);
        if c {
            self.sounds_clicked = true;
        }
        c
    }
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn fmt_num(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// The drawing area in the units everything is drawn in. Desktop: macroquad's own
/// screen size. Web: real device pixels (macroquad there reports CSS pixels, which
/// would draw everything twice the size on an iPad's 2x screen); the camera set
/// in `Ui::begin` maps them to the canvas so text and cards stay sharp.
pub fn screen_px() -> Vec2 {
    #[cfg(target_arch = "wasm32")]
    let k = screen_dpi_scale();
    #[cfg(not(target_arch = "wasm32"))]
    let k = 1.0;
    vec2(screen_width(), screen_height()) * k
}
