//! Original vector card art (faces, court cards, backs, felts, icons) as SVG,
//! rasterised with resvg at the exact pixel size the cards are drawn at.

use tstrio_core::cards::{rank, suit, Card, RANK_LABEL};
use macroquad::prelude::*;
use resvg::{tiny_skia, usvg};
use std::sync::{Arc, OnceLock};

const SUIT_KEYS: [char; 4] = ['S', 'H', 'D', 'C'];

fn suit_path(s: char) -> &'static str {
    match s {
        'H' => "M50 90C22 68 4 50 4 31 4 15 16 5 29 5c10 0 17 6 21 14 4-8 11-14 21-14 13 0 25 10 25 26 0 19-18 37-46 59z",
        'D' => "M50 3Q66 28 90 50 66 72 50 97 34 72 10 50 34 28 50 3z",
        'S' => "M50 3C60 21 95 38 95 60c0 14-11 23-23 23-8 0-15-4-19-10 1 11 5 18 13 24H34c8-6 12-13 13-24-4 6-11 10-19 10C16 83 5 74 5 60 5 38 40 21 50 3z",
        _ => "M50 6a20 20 0 0 1 17 30 20 20 0 1 1-8 36c1 9 5 16 12 22H29c7-6 11-13 12-22a20 20 0 1 1-8-36A20 20 0 0 1 50 6z",
    }
}

pub struct Back {
    pub key: &'static str,
    pub name: &'static str,
}
pub const BACKS: [Back; 5] = [
    Back { key: "midnight", name: "Midnight" },
    Back { key: "crimson", name: "Crimson" },
    Back { key: "emerald", name: "Emerald" },
    Back { key: "trio", name: "Trio" },
    Back { key: "ember", name: "Ember" },
];

pub struct Felt {
    pub key: &'static str,
    pub name: &'static str,
    pub stops: [&'static str; 3],
}
pub const FELTS: [Felt; 5] = [
    Felt { key: "emerald", name: "Emerald", stops: ["#23955a", "#157041", "#0b4727"] },
    Felt { key: "ocean", name: "Ocean", stops: ["#2585c4", "#145d96", "#0a335c"] },
    Felt { key: "royal", name: "Royal", stops: ["#6c3aa0", "#4a2378", "#240c40"] },
    Felt { key: "claret", name: "Claret", stops: ["#a3283a", "#741826", "#3e0a13"] },
    Felt { key: "slate", name: "Slate", stops: ["#3d4a5c", "#283240", "#121820"] },
];

pub fn back_by_key(k: &str) -> &'static Back {
    BACKS.iter().find(|b| b.key == k).unwrap_or(&BACKS[0])
}
pub fn felt_by_key(k: &str) -> &'static Felt {
    FELTS.iter().find(|f| f.key == k).unwrap_or(&FELTS[0])
}

/// Which drawing of the card faces to use.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Face {
    Classic,
    /// bigger index for small windows and phones
    Small,
    /// Settings > Large, easy-read cards
    Easy,
}

impl Face {
    /// This card's name in the pack of pictures.
    pub fn name(self, c: Card) -> String {
        let style = match self {
            Face::Classic => "classic",
            Face::Small => "small",
            Face::Easy => "easy",
        };
        format!("{style}-{}{}", RANK_LABEL[rank(c) as usize], SUIT_KEYS[suit(c)])
    }
}

// The cards are pictures of 3D models (packaging/art/cards.py), made ahead of time so
// that a finer look costs nothing while playing.
/// Every card picture: name length (u8), name, JPEG length (u32), JPEG.
#[cfg(any(not(target_arch = "wasm32"), test))]
const CARD_PACK: &[u8] = include_bytes!("../assets/cards.pack");
/// How big they are stored.
const CARD_PIC: (u32, u32) = (300, 420);

#[cfg(any(not(target_arch = "wasm32"), test))]
pub fn card_pack() -> &'static std::collections::HashMap<&'static str, &'static [u8]> {
    static PACK: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static [u8]>> = std::sync::OnceLock::new();
    PACK.get_or_init(|| {
        let (mut all, mut b) = (std::collections::HashMap::new(), CARD_PACK);
        while let Some((&n, rest)) = b.split_first() {
            let (name, rest) = rest.split_at(n as usize);
            let (len, rest) = rest.split_at(4);
            let (pic, rest) = rest.split_at(u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize);
            all.insert(std::str::from_utf8(name).expect("plain names"), pic);
            b = rest;
        }
        all
    })
}

/// The corners' see-through mask at the stored size.
fn card_corners() -> &'static [u8] {
    static MASK: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    MASK.get_or_init(|| {
        let (w, h, r) = (CARD_PIC.0 as f32, CARD_PIC.1 as f32, 17.4 * 1.2);
        let at = |x: f32, y: f32| {
            let (dx, dy) = ((x - w / 2.0).abs() - (w / 2.0 - 0.8 - r), (y - h / 2.0).abs() - (h / 2.0 - 0.8 - r));
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
            ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8
        };
        (0..CARD_PIC.0 * CARD_PIC.1).map(|i| at((i % CARD_PIC.0) as f32 + 0.5, (i / CARD_PIC.0) as f32 + 0.5)).collect()
    })
}

/// This face's pictures have arrived (always, except on the web just after starting).
pub fn face_ready(face: Face) -> bool {
    #[cfg(target_arch = "wasm32")]
    return prebuilt::has(&face.name(0));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = face;
        true
    }
}

/// A card picture (`classic-7H`, `back-trio`) at w x h.
pub fn card_picture(name: &str, w: u32, h: u32) -> Vec<u8> {
    #[cfg(not(target_arch = "wasm32"))]
    let pic = card_pack().get(name).copied();
    #[cfg(target_arch = "wasm32")]
    let stored = prebuilt::raw(name).or_else(|| {
        // the big faces come a moment after the rest: until then, the usual ones
        prebuilt::raw(&format!("classic-{}", name.split_once('-').map_or("", |n| n.1)))
    });
    #[cfg(target_arch = "wasm32")]
    let pic = stored.as_deref();
    let Some(pic) = pic else { return vec![255; (w * h * 4) as usize] };
    let (px, sw, sh) = jpeg(pic);
    resample_masked(&px, card_corners(), sw, sh, w, h)
}
pub fn back_name(key: &str) -> String {
    format!("back-{}", back_by_key(key).key)
}

pub fn felt_svg(key: &str) -> String {
    let [a, b, c] = felt_by_key(key).stops;
    format!(
        r##"<svg viewBox="0 0 400 400" xmlns="http://www.w3.org/2000/svg"><defs><radialGradient id="f" cx=".5" cy=".36" r=".82"><stop offset="0" stop-color="{a}"/><stop offset=".5" stop-color="{b}"/><stop offset="1" stop-color="{c}"/></radialGradient><radialGradient id="l" cx=".5" cy=".22" r=".55"><stop offset="0" stop-color="#fff3cf" stop-opacity=".17"/><stop offset="1" stop-color="#fff3cf" stop-opacity="0"/></radialGradient><radialGradient id="v" cx=".5" cy=".45" r=".78"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".5"/></radialGradient></defs><rect width="400" height="400" fill="url(#f)"/><rect width="400" height="400" fill="url(#l)"/><rect width="400" height="400" fill="url(#v)"/></svg>"##
    )
}

/// Soft drop shadow for one card, drawn larger than the card itself.
pub fn shadow_svg() -> String {
    r##"<svg viewBox="-40 -40 330 430" xmlns="http://www.w3.org/2000/svg"><defs><filter id="b" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="10"/></filter></defs><rect x="4" y="10" width="242" height="338" rx="18" fill="#000" fill-opacity=".42" filter="url(#b)"/></svg>"##.to_string()
}

// The logo, the loading screen's cards and the app icon are pictures too, rendered from the
// same 3D models as the home cards (packaging/art/logo.py).
const LOGO_CARDS: [&[u8]; 3] = [include_bytes!("../assets/logo/klondike.jpg"), include_bytes!("../assets/logo/pyramid.jpg"), include_bytes!("../assets/logo/tripeaks.jpg")];
/// "T&S" for the loading screen, 856 x 320.
pub const MARK: &[u8] = include_bytes!("../assets/logo/mark.png");
/// The cards, "T&S" and "SOLITAIRE TRIO" in a row for the home header, 870 x 278.
const LOCKUP: &[u8] = include_bytes!("../assets/logo/lockup.png");

/// A built-in PNG as straight-alpha RGBA pixels, with its size.
pub fn png(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let img = macroquad::texture::Image::from_file_with_format(bytes, Some(macroquad::prelude::ImageFormat::Png)).expect("valid built-in picture");
    (img.bytes, img.width as u32, img.height as u32)
}
pub fn png_texture(bytes: &[u8]) -> Texture2D {
    let (px, w, h) = png(bytes);
    texture_of(&px, w, h)
}

/// The header logo, shrunk to about twice the size it is shown at: a big picture drawn
/// tiny would look jagged.
pub fn lockup(dpi: f32) -> Texture2D {
    let (px, w, h) = png(LOCKUP);
    let to = ((350.0 * dpi) as u32).clamp(350, w);
    let th = (h as f32 * to as f32 / w as f32).round() as u32;
    texture_of(&resample(&px, w, h, to, th), to, th)
}

/// The sheet of buttons, panels and slots, no bigger than this screen can show.
pub fn kit(dpi: f32) -> Texture2D {
    let (px, w, h) = png(include_bytes!("../assets/ui.png"));
    if dpi >= 2.0 {
        return texture_of(&px, w, h);
    }
    let k = (dpi / 2.0).max(0.6);
    let (tw, th) = ((w as f32 * k) as u32, (h as f32 * k) as u32);
    texture_of(&resample(&px, w, h, tw, th), tw, th)
}

/// Gives a flat icon a carved look: lit along its upper left edges, shaded on the lower right.
pub fn carve(px: &mut [u8], w: usize) {
    let a: Vec<i32> = px.chunks_exact(4).map(|p| p[3] as i32).collect();
    let d = (w / 24).max(1);
    let at = |x: isize, y: isize| if x < 0 || y < 0 || x >= w as isize || y >= w as isize { 0 } else { a[y as usize * w + x as usize] };
    for (i, p) in px.chunks_exact_mut(4).enumerate().filter(|(_, p)| p[3] > 0) {
        let (x, y, d) = ((i % w) as isize, (i / w) as isize, d as isize);
        let v = at(x + d, y + d) - at(x - d, y - d);
        for c in &mut p[..3] {
            *c = (*c as i32 + if v > 0 { v * 70 / 255 } else { v * 80 / 255 }).clamp(0, 255) as u8;
        }
    }
}

/// The three loading-screen cards (Klondike, Pyramid, TriPeaks), 300 x 400.
pub fn logo_cards() -> [Texture2D; 3] {
    // (the corners are cut with the home cards' edge, shrunk to fit)
    LOGO_CARDS.map(|bytes| {
        let (px, w, h) = jpeg(bytes);
        let (mw, mh) = HOME_PIC;
        // the mask at this size: the middle of each group of its pixels
        let mask: Vec<u8> = (0..w * h).map(|i| home_edge()[(((i / w) * mh / h + mh / h / 2) * mw + (i % w) * mw / w + mw / w / 2) as usize]).collect();
        texture_of(&resample_masked(&px, &mask, w, h, w, h), w, h)
    })
}

/// A built-in JPEG as RGB pixels, with its size.
/// The celebration's prize, 512 x 512: the trophy for an event, the crowned medal for a
/// day's challenges (rendered by packaging/art/grand.py).
pub fn prize(event: bool) -> Texture2D {
    let (pic, mask): (&[u8], &[u8]) = if event {
        (include_bytes!("../assets/grand/event.jpg"), include_bytes!("../assets/grand/event-mask.png"))
    } else {
        (include_bytes!("../assets/grand/day.jpg"), include_bytes!("../assets/grand/day-mask.png"))
    };
    let (rgb, w, h) = jpeg(pic);
    let mask = png(mask).0;
    let px: Vec<u8> = rgb.chunks_exact(3).zip(mask.chunks_exact(4)).flat_map(|(c, m)| [c[0], c[1], c[2], m[0]]).collect();
    texture_of(&px, w, h)
}

/// A fan of soft white rays fading outwards, to tint and turn behind the prize.
pub fn rays() -> Texture2D {
    const N: usize = 256;
    let mut px = Vec::with_capacity(N * N * 4);
    for i in 0..N * N {
        let (x, y) = ((i % N) as f32 + 0.5 - N as f32 / 2.0, (i / N) as f32 + 0.5 - N as f32 / 2.0);
        let r = x.hypot(y) / (N as f32 / 2.0);
        let ray = ((y.atan2(x) * 14.0).cos() * 0.5 + 0.5).powf(1.6);
        let a = (1.0 - r).clamp(0.0, 1.0).powf(1.5) * (0.16 + 0.84 * ray);
        px.extend([255, 255, 255, (a * 255.0) as u8]);
    }
    texture_of(&px, N as u32, N as u32)
}

fn jpeg(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut jpeg = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let px = jpeg.decode().expect("valid built-in picture");
    let (w, h) = jpeg.dimensions().expect("a decoded picture has a size");
    (px, w as u32, h as u32)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Grid,
    Gear,
    Undo,
    /// a question mark (how to play)
    Help,
    /// two cards, one behind the other
    Cards,
    Hint,
    Plus,
    Calendar,
    Trophy,
    Chart,
    Play,
    Close,
    Expand,
    /// an arrow into a tray (install)
    Download,
    Sound,
    Mute,
    Crown,
    Lock,
    Recycle,
    None,
    ChevL,
    ChevR,
    ChevD,
    Medal,
    Check,
    Suit(u8),
    /// arrow pointing left (back to the menu)
    Back,
    /// solver key
    Key,
    /// three dots (more)
    Dots,
    /// a person
    Player,
    Pencil,
    /// three lines (menu)
    Menu,
    /// bold plus (new game)
    Add,
    Pyramid,
    Peaks,
    /// a card with an arrow: turn the next card over
    Deal,
}

pub fn icon_svg(i: Icon, color: &str) -> String {
    let d = match i {
        Icon::Grid => r#"<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>"#,
        Icon::Gear => r#"<circle cx="12" cy="12" r="3.2"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#,
        Icon::Undo => r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"#,
        Icon::Cards => r#"<rect x="9" y="6.5" width="11.5" height="15" rx="2.2"/><path d="M5.6 17.6 3.3 6.2a2.2 2.2 0 0 1 1.7-2.6l7.7-1.5a2.2 2.2 0 0 1 2.3 1"/>"#,
        Icon::Help => r#"<circle cx="12" cy="12" r="9.2"/><path d="M9.3 9.4a2.8 2.8 0 1 1 4.3 2.4c-1 .65-1.6 1.2-1.6 2.3"/><path d="M12 17.1v.01"/>"#,
        Icon::Hint => r#"<path d="M9 18h6M10 21h4"/><path d="M12 3a6 6 0 0 0-3.6 10.8c.6.5 1 1.2 1.1 2V16h5v-.2c.1-.8.5-1.5 1.1-2A6 6 0 0 0 12 3z"/>"#,
        Icon::Plus => r#"<rect x="4" y="3" width="11" height="15" rx="2"/><path d="M9 21h9a2 2 0 0 0 2-2V8"/><path d="M9.5 8v5M7 10.5h5"/>"#,
        Icon::Calendar => r#"<rect x="3.5" y="5" width="17" height="15.5" rx="2.5"/><path d="M3.5 10h17M8 3v4M16 3v4"/>"#,
        Icon::Trophy => r#"<path d="M8 21h8M12 17v4M7 4h10v5a5 5 0 0 1-10 0z"/><path d="M17 5h3v2a3 3 0 0 1-3 3M7 5H4v2a3 3 0 0 0 3 3"/>"#,
        Icon::Chart => r#"<path d="M4 20V10M10 20V4M16 20v-7M21 20H3"/>"#,
        Icon::Play => r#"<path d="M7 4.5v15l12.5-7.5z" fill="currentColor" stroke="none"/>"#,
        Icon::Close => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        Icon::Download => r#"<path d="M12 4v11M7.5 11 12 15.5 16.5 11M5 19.5h14"/>"#,
        Icon::Expand => r#"<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>"#,
        Icon::Sound => r#"<path d="M4 9.5h3.5L12 5v14l-4.5-4.5H4z"/><path d="M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11"/>"#,
        Icon::Mute => r#"<path d="M4 9.5h3.5L12 5v14l-4.5-4.5H4z"/><path d="M16.5 9.5l5 5M21.5 9.5l-5 5"/>"#,
        Icon::Crown => r#"<path d="M3 8l4.5 4L12 5l4.5 7L21 8l-2 11H5z" fill="currentColor" stroke="none"/>"#,
        Icon::Lock => r#"<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#,
        Icon::Recycle => r#"<path d="M20 12a8 8 0 1 1-2.3-5.6"/><path d="M20 4v5h-5"/>"#,
        Icon::None => r#"<circle cx="12" cy="12" r="7"/><path d="M7 17 17 7"/>"#,
        Icon::ChevL => r#"<path d="M15 5l-7 7 7 7"/>"#,
        Icon::ChevR => r#"<path d="M9 5l7 7-7 7"/>"#,
        Icon::ChevD => r#"<path d="M5 9l7 7 7-7"/>"#,
        Icon::Medal => r#"<circle cx="12" cy="14" r="6"/><path d="M8.5 9 6 3h4l2 4 2-4h4l-2.5 6"/><path d="M12 11.5l.9 1.8 2 .3-1.4 1.4.3 2-1.8-1-1.8 1 .3-2-1.4-1.4 2-.3z" fill="currentColor"/>"#,
        Icon::Check => r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#,
        Icon::Back => r#"<path d="M20 12H5M11 5l-7 7 7 7" stroke-width="2.6"/>"#,
        Icon::Key => r#"<circle cx="7.5" cy="15.5" r="4"/><path d="M10.5 12.5 20 3M16.5 6.5l2.5 2.5M14 9l2 2"/>"#,
        Icon::Pencil => r#"<path d="M4 20l1-4.500L16.500 4a2 2 0 0 1 3 0l.500.500a2 2 0 0 1 0 3L8.500 19z"/><path d="M14.500 6l3.500 3.500"/>"#.into(),
        Icon::Player => r#"<circle cx="12" cy="8" r="4"/><path d="M4 21c.6-4.6 3.9-7 8-7s7.400 2.400 8 7"/>"#.into(),
        Icon::Dots => r#"<circle cx="5" cy="12" r="2.2" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="2.2" fill="currentColor" stroke="none"/><circle cx="19" cy="12" r="2.2" fill="currentColor" stroke="none"/>"#,
        Icon::Menu => r#"<path d="M4 6.5h16M4 12h16M4 17.5h16" stroke-width="2.4"/>"#,
        Icon::Deal => r#"<rect x="3" y="4" width="10" height="16" rx="1.6"/><path d="M15 12h6.5M18.5 8.8l3.2 3.2-3.2 3.2" stroke-width="2.4"/>"#,
        Icon::Add => r#"<path d="M12 4v16M4 12h16" stroke-width="4.2"/>"#,
        Icon::Pyramid => r#"<path d="M12 3 2.5 20h19z" fill="currentColor" stroke="none"/><path d="M12 3v17" stroke="black" stroke-opacity="0.3"/>"#,
        Icon::Peaks => r#"<path d="M1.5 20 8 8l3.5 6L15 6l7.5 14z" fill="currentColor" stroke="none"/>"#,
        Icon::Suit(k) => {
            let d = suit_path(SUIT_KEYS[k as usize % 4]);
            return format!(r#"<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg"><path d="{d}" fill="{color}"/></svg>"#);
        }
    };
    format!(
        r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="{color}" color="{color}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{d}</svg>"#
    )
}

// ---------- rasterising ----------

pub static FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/ReadexPro-Regular.ttf");
pub static FONT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/ReadexPro-Medium.ttf");
pub static FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/ReadexPro-SemiBold.ttf");

fn options() -> &'static usvg::Options<'static> {
    static O: OnceLock<usvg::Options<'static>> = OnceLock::new();
    O.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        for f in [FONT_REGULAR, FONT_MEDIUM, FONT_SEMIBOLD] {
            db.load_font_data(f.to_vec());
        }
        db.set_sans_serif_family("Readex Pro");
        db.set_serif_family("Readex Pro");
        let mut o = usvg::Options { font_family: "Readex Pro".into(), ..Default::default() };
        o.fontdb = Arc::new(db);
        o
    })
}

/// Rasterises an SVG to RGBA pixels at exactly `w` x `h`.
pub fn rasterize(svg: &str, w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w.max(1), h.max(1));
    #[cfg(target_arch = "wasm32")]
    if let Some(px) = prebuilt::get(svg, w, h) {
        return px;
    }
    draw_svg(svg, w, h)
}

/// Draws an SVG into straight-alpha RGBA pixels.
fn draw_svg(svg: &str, w: u32, h: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_str(svg, options()).expect("valid built-in SVG");
    let size = tree.size();
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    let t = tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
    resvg::render(&tree, t, &mut pm.as_mut());
    // tiny-skia stores premultiplied alpha; GPU blending here expects straight alpha.
    let mut px = pm.take();
    for p in px.chunks_exact_mut(4) {
        let a = p[3];
        if a != 0 && a != 255 {
            let f = 255.0 / a as f32;
            p[0] = (p[0] as f32 * f).round().min(255.0) as u8;
            p[1] = (p[1] as f32 * f).round().min(255.0) as u8;
            p[2] = (p[2] as f32 * f).round().min(255.0) as u8;
        }
    }
    px
}

pub fn texture(svg: &str, w: u32, h: u32) -> Texture2D {
    texture_of(&rasterize(svg, w, h), w, h)
}

pub fn texture_of(px: &[u8], w: u32, h: u32) -> Texture2D {
    let t = Texture2D::from_rgba8(w.max(1) as u16, h.max(1) as u16, px);
    t.set_filter(FilterMode::Linear);
    t
}

/// Every card face plus the back and shadow, rasterised for one on-screen card size.
pub struct CardSet {
    pub px_w: u32,
    pub face: Face,
    pub back_key: String,
    /// every picture on one sheet, so a whole table is drawn in one go
    pub sheet: Texture2D,
    /// where each is: 52 faces, the back, the shadow
    spots: Vec<Rect>,
}

/// A card set's pictures as plain pixels: made on any thread, uploaded on the main one.
pub struct CardPixels {
    px_w: u32,
    face: Face,
    back_key: String,
    sheet: (u32, u32, Vec<u8>),
    spots: Vec<Rect>,
}

impl CardPixels {
    /// As plain bytes, for the trip out of the web worker (little-endian).
    #[cfg(any(target_arch = "wasm32", test))]
    pub fn to_bytes(&self) -> Vec<u8> {
        let face = [Face::Classic, Face::Small, Face::Easy].iter().position(|f| *f == self.face).unwrap_or(0) as u32;
        let mut out = Vec::with_capacity(self.sheet.2.len() + 1024);
        for v in [self.px_w, face, self.sheet.0, self.sheet.1, self.spots.len() as u32, self.back_key.len() as u32] {
            out.extend(v.to_le_bytes());
        }
        for r in &self.spots {
            for v in [r.x, r.y, r.w, r.h] {
                out.extend(v.to_le_bytes());
            }
        }
        out.extend(self.back_key.as_bytes());
        out.extend(&self.sheet.2);
        out
    }
    pub fn from_bytes(mut b: Vec<u8>) -> Option<CardPixels> {
        let n = |i: usize| b.get(i * 4..i * 4 + 4).map(|v| [v[0], v[1], v[2], v[3]]);
        let u = |i: usize| n(i).map(u32::from_le_bytes);
        let (px_w, face, w, h, count, key) = (u(0)?, u(1)?, u(2)?, u(3)?, u(4)? as usize, u(5)? as usize);
        let f = |i: usize| n(i).map(f32::from_le_bytes);
        let spots = (0..count.min(100)).map(|k| Some(Rect::new(f(6 + k * 4)?, f(7 + k * 4)?, f(8 + k * 4)?, f(9 + k * 4)?))).collect::<Option<Vec<_>>>()?;
        let at = 24 + count * 16;
        let back_key = String::from_utf8(b.get(at..at + key)?.to_vec()).ok()?;
        if b.len() != at + key + (w as usize) * (h as usize) * 4 {
            return None;
        }
        b.drain(..at + key);
        Some(CardPixels { px_w, face: *[Face::Classic, Face::Small, Face::Easy].get(face as usize)?, back_key, sheet: (w, h, b), spots })
    }
}

impl CardSet {
    pub fn is(&self, px_w: u32, face: Face, back_key: &str) -> bool {
        self.px_w == px_w && self.face == face && self.back_key == back_key
    }
    pub fn build(px_w: u32, face: Face, back_key: &str) -> CardSet {
        CardSet::upload(CardSet::raster(px_w, face, back_key))
    }

    /// Get the 52 faces (in parallel), the back and the shadow ready. No GPU work,
    /// so it can run on a worker thread while the old set stays on screen.
    pub fn raster(px_w: u32, face: Face, back_key: &str) -> CardPixels {
        let px_h = (px_w as f32 * 1.4).round() as u32;
        let mut pixels: Vec<Vec<u8>> = vec![vec![]; 52];
        // the web has no threads: one after another
        #[cfg(target_arch = "wasm32")]
        for (c, slot) in pixels.iter_mut().enumerate() {
            *slot = card_picture(&face.name(c as Card), px_w, px_h);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::scope(|sc| {
            let chunks: Vec<_> = pixels.chunks_mut(52usize.div_ceil(threads)).enumerate().collect();
            for (ci, chunk) in chunks {
                let per = 52usize.div_ceil(threads);
                sc.spawn(move || {
                    for (k, slot) in chunk.iter_mut().enumerate() {
                        let c = (ci * per + k) as Card;
                        *slot = card_picture(&face.name(c), px_w, px_h);
                    }
                });
            }
        });
        let sw = (px_w as f32 * 330.0 / 250.0).round() as u32;
        let sh = (px_h as f32 * 430.0 / 350.0).round() as u32;
        let back = card_picture(&back_name(back_key), px_w, px_h);
        let shadow = rasterize(&shadow_svg(), sw, sh);
        let mut pics: Vec<(u32, u32, &[u8])> = pixels.iter().map(|f| (px_w, px_h, f.as_slice())).collect();
        pics.push((px_w, px_h, &back));
        pics.push((sw, sh, &shadow));
        let (sheet, spots) = pack(&pics, 9);
        CardPixels { px_w, face, back_key: back_key.to_string(), sheet, spots }
    }

    pub fn face_at(&self, c: usize) -> Rect {
        self.spots[c]
    }
    pub fn back_at(&self) -> Rect {
        self.spots[52]
    }
    pub fn shadow_at(&self) -> Rect {
        self.spots[53]
    }

    /// Turn rasterised pixels into textures (main thread).
    pub fn upload(p: CardPixels) -> CardSet {
        let CardPixels { px_w, face, back_key, sheet, spots, .. } = p;
        let t = Texture2D::from_rgba8(sheet.0 as u16, sheet.1 as u16, &sheet.2);
        t.set_filter(FilterMode::Linear);
        CardSet { px_w, face, back_key, sheet: t, spots }
    }
}

/// Lays pictures out in rows on one sheet, each with an edge of its own colour round
/// it so nothing bleeds in from a neighbour. Returns the sheet and where each went.
fn pack(pics: &[(u32, u32, &[u8])], cols: usize) -> ((u32, u32, Vec<u8>), Vec<Rect>) {
    const GAP: u32 = 2;
    let (cw, ch) = pics.iter().fold((0, 0), |(w, h), p| (w.max(p.0), h.max(p.1)));
    let (cw, ch) = (cw + 2 * GAP, ch + 2 * GAP);
    let (w, h) = (cw * cols as u32, ch * pics.len().div_ceil(cols) as u32);
    let mut out = vec![0u8; (w * h * 4) as usize];
    let mut spots = vec![];
    for (i, (pw, ph, px)) in pics.iter().enumerate() {
        let (x0, y0) = ((i % cols) as u32 * cw + GAP, (i / cols) as u32 * ch + GAP);
        for y in 0..*ph {
            let from = (y * pw * 4) as usize;
            let to = (((y0 + y) * w + x0) * 4) as usize;
            out[to..to + (pw * 4) as usize].copy_from_slice(&px[from..from + (pw * 4) as usize]);
        }
        spots.push(Rect::new(x0 as f32, y0 as f32, *pw as f32, *ph as f32));
    }
    ((w, h, out), spots)
}


/// The three home cards (Klondike, Pyramid, TriPeaks), 900 x 1200: modelled and lit in 3D
/// ahead of time by packaging/art/home_cards.py, so the game only shows a picture.
/// They share one edge mask, as JPEG has no transparency.
const HOME_CARDS: [&[u8]; 3] = [include_bytes!("../assets/home/klondike.jpg"), include_bytes!("../assets/home/pyramid.jpg"), include_bytes!("../assets/home/tripeaks.jpg")];
const HOME_EDGE: &[u8] = include_bytes!("../assets/home/edge.png");
const HOME_PIC: (u32, u32) = (900, 1200);

/// The home cards' see-through mask, one byte a pixel, read once for all of them.
fn home_edge() -> &'static [u8] {
    static EDGE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    EDGE.get_or_init(|| png(HOME_EDGE).0.chunks_exact(4).map(|p| p[0]).collect())
}

/// The three home cards at the size asked for (side by side on the desktop; the web has
/// no threads).
pub fn home_cards(w: u32, h: u32) -> Vec<Vec<u8>> {
    // one after the other: together they would need three times the memory for a moment
    (0..3).map(|k| home_card(k, w, h)).collect()
}

/// A home card's level plate with its gold frame, on a card picture `w` wide: x, y, width,
/// height.
pub fn plate_at(w: u32) -> [u32; 4] {
    let f = |v: f32| (w as f32 * v).round() as u32;
    [f(0.27), f(0.2325), f(0.46), f(0.133)]
}

/// The letters of the level plates, drawn ahead of time (packaging/art/level_letters.py):
/// each with its width in the strip, which is 64 high for a font size of 80. Setting them
/// as text would load the whole SVG font engine, which a phone never needs otherwise.
const LETTERS: &[u8] = include_bytes!("../assets/home/letters.png");
const LETTER_W: [(char, usize); 13] = [('L', 49), ('E', 51), ('V', 57), ('0', 52), ('1', 43), ('2', 44), ('3', 46), ('4', 52), ('5', 47), ('6', 46), ('7', 44), ('8', 47), ('9', 45)];
const LETTER_H: usize = 64;

/// Writes a level across the middle of a plate (RGBA, `w` x `h`) cut from a card picture, at
/// font size `size`. If "LEVEL 100" doesn't fit it is "LV 100", smaller still if need be.
pub fn engrave(plate: &[u8], w: u32, h: u32, level: u32, size: f32) -> Vec<u8> {
    use macroquad::texture::Image;
    let strip = Image::from_file_with_format(LETTERS, Some(macroquad::prelude::ImageFormat::Png)).expect("valid built-in picture");
    let width = |t: &str| t.chars().map(|c| LETTER_W.iter().find(|l| l.0 == c).map_or(24, |l| l.1)).sum::<usize>();
    let room = w as f32 * 0.76 - 1.0;
    let (mut text, mut k) = (format!("LEVEL {level}"), size / 80.0);
    if width(&text) as f32 * k > room {
        text = format!("LV {level}");
        k = k.min(room / width(&text) as f32);
    }
    // the letters side by side at full size, then all shrunk together
    let tw = width(&text);
    let mut line = vec![255u8; tw * LETTER_H * 4];
    line.iter_mut().skip(3).step_by(4).for_each(|a| *a = 0);
    let mut x = 0;
    for c in text.chars() {
        if let Some(i) = LETTER_W.iter().position(|l| l.0 == c) {
            let from: usize = LETTER_W[..i].iter().map(|l| l.1).sum();
            for y in 0..LETTER_H {
                for dx in 0..LETTER_W[i].1 {
                    line[(y * tw + x + dx) * 4 + 3] = strip.bytes[(y * strip.width as usize + from + dx) * 4];
                }
            }
        }
        x += width(&c.to_string());
    }
    let (lw, lh) = (((tw as f32 * k).round() as u32).clamp(1, w), ((LETTER_H as f32 * k).round() as u32).clamp(1, h));
    let line = resample(&line, tw as u32, LETTER_H as u32, lw, lh);
    let (x0, y0) = ((w - lw) / 2, (h - lh) / 2);
    let mut out = plate.to_vec();
    for y in 0..lh {
        // pale gold at the top of the letters, deeper at their foot
        let t = y as f32 / lh as f32;
        let gold = [255.0 - 15.0 * t, 244.0 - 53.0 * t, 207.0 - 115.0 * t];
        for x in 0..lw {
            let a = line[((y * lw + x) * 4 + 3) as usize] as f32 / 255.0;
            let o = (((y0 + y) * w + x0 + x) * 4) as usize;
            for c in 0..3 {
                out[o + c] = (gold[c] * a + out[o + c] as f32 * (1.0 - a)) as u8;
            }
        }
    }
    out
}

/// The way to the next level, on the level plate (`plate`, cut out at `at`): a channel cut
/// into its gold frame (darker gold), filled with light from the top centre clockwise up to `done` (0-1).
/// `card` is the card picture's width, `thin` the least half-width of the channel in pixels.
pub fn light_frame(plate: &[u8], at: [u32; 4], card: u32, done: f32, colour: [f32; 3], thin: f32) -> Vec<u8> {
    use std::f32::consts::FRAC_PI_2;
    let k = card as f32 / 300.0;
    // the middle of the frame (the level plate in home_cards.py), as a rounded rectangle
    let (cx, cy) = (150.0 * k, 89.8 * k);
    let (hw, hh, rad) = (59.0 * k, 11.3 * k, 11.3 * k);
    let (sx, sy) = (hw - rad, hh - rad);
    let arc = rad * FRAC_PI_2;
    let round = 4.0 * (sx + sy + arc);
    let end = done.clamp(0.0, 1.0) * round;
    let half = (1.1 * k).max(thin);
    let reach = 3.6 * k + half;
    let [x0, y0, w, _] = at;
    let mut out = plate.to_vec();
    for (i, p) in out.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((x0 + i as u32 % w) as f32 + 0.5 - cx, (y0 + i as u32 / w) as f32 + 0.5 - cy);
        let (qx, qy) = (x.abs() - sx, y.abs() - sy);
        let d = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad).abs();
        if d > reach || p[3] == 0 {
            continue;
        }
        // the light runs under the gold bead at each end
        let bead = ((x.abs() - 61.5 * k).hypot(y) - 3.0 * k + 0.5).clamp(0.0, 1.0);
        if bead == 0.0 {
            continue;
        }
        // how far round the nearest point of the channel is
        let quarter = if qx > 0.0 && qy > 0.0 {
            sx + rad * qx.atan2(qy)
        } else if qy > qx {
            x.abs()
        } else {
            sx + arc + (sy - y.abs())
        };
        let s = match (x >= 0.0, y < 0.0) {
            (true, true) => quarter,
            (true, false) => round / 2.0 - quarter,
            (false, false) => round / 2.0 + quarter,
            (false, true) => round - quarter,
        };
        let cut = (half + 0.5 - d).clamp(0.0, 1.0);
        let mut c = [p[0] as f32, p[1] as f32, p[2] as f32];
        for v in &mut c {
            *v *= 1.0 - 0.42 * cut;
        }
        if end > 0.0 {
            // light: a pale core, its colour round it and a soft spill over the gold
            let past = if s <= end { 0.0 } else { (s - end).min(round - s) };
            let l = d.hypot(past);
            let core = (half + 0.5 - l).clamp(0.0, 1.0);
            let glow = (1.0 - l / reach).max(0.0).powi(2) * 0.75;
            // the leading point shines brightest
            let tip = (1.0 - d.hypot((s - end).abs()) / (reach * 1.15)).max(0.0).powi(2);
            for (v, g) in c.iter_mut().zip(colour) {
                *v += (g - *v) * glow;
                *v += (g + (255.0 - g) * 0.22 - *v) * core;
                *v += (255.0 - *v) * tip * 0.9;
            }
        }
        for j in 0..3 {
            p[j] = (p[j] as f32 + (c[j] - p[j] as f32) * bead) as u8;
        }
    }
    out
}

/// Home card `k` as straight-alpha RGBA pixels at the size asked for.
pub fn home_card(k: usize, w: u32, h: u32) -> Vec<u8> {
    let (px, sw, sh) = jpeg(HOME_CARDS[k]);
    resample_masked(&px, home_edge(), sw, sh, w.max(1), h.max(1))
}

#[cfg(test)]
mod art_sheet {
    /// Writes the felts as PNGs into
    /// $ART_OUT, for checking the art by eye. Run: ART_OUT=dir cargo test -- --ignored art_sheet
    #[test]
    #[ignore]
    fn art_sheet() {
        let dir = std::env::var("ART_OUT").expect("ART_OUT");
        let save = |name: &str, svg: &str, w: u32, h: u32| {
            let px = super::rasterize(svg, w, h);
            let img = image_rgba(&px, w, h);
            std::fs::write(format!("{dir}/{name}.pam"), img).unwrap();
        };
        for f in super::FELTS.iter() {
            save(&format!("felt-{}", f.key), &super::felt_svg(f.key), 400, 400);
        }
    }

    /// A PAM (portable any-map) image: no extra crates needed, ImageMagick reads it.
    fn image_rgba(px: &[u8], w: u32, h: u32) -> Vec<u8> {
        let mut v = format!("P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
        v.extend_from_slice(px);
        v
    }
}

// ---------- prebuilt art (web) ----------
//
// Drawing the card and table art takes seconds on a tablet, so the web build draws
// it once at build time (`export_prebuilt` below, run by packaging/web/build.sh)
// into art.bin, which the game loads at start-up. Anything not in it (or wanted
// at a size far from the stored one) is still drawn on the spot.

/// Names a picture in art.bin (FNV-1a of the SVG, or of the card's name).
pub fn svg_key(svg: &str) -> u64 {
    svg.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// What the web build stores, at the largest size the game asks for on a tablet.
/// `true` = art-extra.bin, fetched after the game has started (other felts); the rest is
/// in art.bin, loaded first. (The card pictures are added by `export_prebuilt`: the big
/// faces to art-extra.bin.)
pub fn prebuilt_list() -> Vec<(String, u32, u32, bool)> {
    let (cw, ch) = CARD_PIC;
    let mut v = vec![];
    v.push((shadow_svg(), (cw as f32 * 330.0 / 250.0).round() as u32, (ch as f32 * 430.0 / 350.0).round() as u32, false));
    for (i, f) in FELTS.iter().enumerate() {
        v.push((felt_svg(f.key), 512, 512, i > 0));
    }
    v.extend(crate::intro::art_list().into_iter().map(|(s, w, h)| (s, w, h, false)));
    v
}

#[cfg(target_arch = "wasm32")]
pub mod prebuilt {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        /// svg key -> (width, height, PNG or JPEG bytes)
        static ART: RefCell<HashMap<u64, (u32, u32, Vec<u8>)>> = RefCell::new(HashMap::new());
    }

    /// Takes art.bin: repeated [key u64][width u32][height u32][length u32][PNG or JPEG], little-endian.
    pub fn load(bin: &[u8]) {
        let mut i = 0;
        let rd = |b: &[u8], at: usize, n: usize| -> u64 { b[at..at + n].iter().rev().fold(0u64, |a, x| (a << 8) | *x as u64) };
        ART.with(|a| {
            let mut a = a.borrow_mut();
            while i + 20 <= bin.len() {
                let (key, w, h, len) = (rd(bin, i, 8), rd(bin, i + 8, 4) as u32, rd(bin, i + 12, 4) as u32, rd(bin, i + 16, 4) as usize);
                i += 20;
                if i + len > bin.len() {
                    break;
                }
                a.insert(key, (w, h, bin[i..i + len].to_vec()));
                i += len;
            }
        });
    }

    pub fn has(name: &str) -> bool {
        ART.with(|a| a.borrow().contains_key(&super::svg_key(name)))
    }

    /// A stored card picture as it is (JPEG).
    pub fn raw(name: &str) -> Option<Vec<u8>> {
        ART.with(|a| a.borrow().get(&super::svg_key(name)).map(|p| p.2.clone()))
    }

    /// The stored picture resized to w x h, if there is one and it isn't much
    /// smaller than wanted (blurry).
    pub fn get(svg: &str, w: u32, h: u32) -> Option<Vec<u8>> {
        let (sw, sh, png) = ART.with(|a| a.borrow().get(&super::svg_key(svg)).cloned())?;
        if w > sw * 5 / 4 || h > sh * 5 / 4 {
            return None;
        }
        let img = macroquad::texture::Image::from_file_with_format(&png, Some(macroquad::prelude::ImageFormat::Png)).ok()?;
        if (img.width as u32, img.height as u32) != (sw, sh) {
            return None;
        }
        Some(super::resample(&img.bytes, sw, sh, w, h))
    }
}

/// Resizes straight-alpha RGBA: averages every source pixel under each new one
/// (shrinking) or blends the nearest four (growing), in premultiplied alpha so
/// edges don't darken.
pub fn resample(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if (sw, sh) == (dw, dh) {
        return src.to_vec();
    }
    resample_from(|i| [src[i * 4], src[i * 4 + 1], src[i * 4 + 2], src[i * 4 + 3]], sw, sh, dw, dh)
}

/// The same for an opaque picture (RGB) with its see-through mask kept apart, so that big
/// pictures never need a second copy with the two put together.
fn resample_masked(rgb: &[u8], mask: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    resample_from(|i| [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2], mask[i]], sw, sh, dw, dh)
}

fn resample_from(px: impl Fn(usize) -> [u8; 4], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let at = |x: usize, y: usize| -> [f32; 4] {
        let p = px(y * sw as usize + x);
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
    };
    // the source pixels (and how much of each) under destination column/row d
    let spans = |s: u32, d: u32| -> Vec<Vec<(usize, f32)>> {
        let k = s as f32 / d as f32;
        (0..d)
            .map(|o| {
                if k <= 1.0 {
                    let c = ((o as f32 + 0.5) * k - 0.5).clamp(0.0, (s - 1) as f32);
                    let (i, f) = (c.floor() as usize, c.fract());
                    vec![(i, 1.0 - f), ((i + 1).min(s as usize - 1), f)]
                } else {
                    let (a, b) = (o as f32 * k, (o as f32 + 1.0) * k);
                    let mut v = vec![];
                    let mut x = a.floor();
                    while x < b {
                        let w = (b.min(x + 1.0) - a.max(x)) / k;
                        if w > 0.0 {
                            v.push(((x as usize).min(s as usize - 1), w));
                        }
                        x += 1.0;
                    }
                    v
                }
            })
            .collect()
    };
    let (xs, ys) = (spans(sw, dw), spans(sh, dh));
    // each source row is narrowed once, then the narrowed rows are blended; rows are
    // wanted in order, so only the last few are kept
    let mut rows: std::collections::VecDeque<(usize, Vec<[f32; 4]>)> = Default::default();
    let mut out = Vec::with_capacity((dw * dh * 4) as usize);
    let mut line = vec![[0f32; 4]; dw as usize];
    for yspan in &ys {
        line.fill([0.0; 4]);
        rows.retain(|(y, _)| *y >= yspan[0].0);
        for &(sy, wy) in yspan {
            if !rows.iter().any(|(y, _)| *y == sy) {
                let row = xs.iter().map(|xspan| {
                    let mut acc = [0f32; 4];
                    for &(sx, wx) in xspan {
                        let p = at(sx, sy);
                        for c in 0..4 {
                            acc[c] += p[c] * wx;
                        }
                    }
                    acc
                });
                rows.push_back((sy, row.collect()));
            }
            let row = &rows.iter().find(|(y, _)| *y == sy).expect("just added").1;
            for (l, p) in line.iter_mut().zip(row) {
                for c in 0..4 {
                    l[c] += p[c] * wy;
                }
            }
        }
        for acc in &line {
            let a = acc[3];
            if a > 0.0 {
                out.extend([(acc[0] / a).round() as u8, (acc[1] / a).round() as u8, (acc[2] / a).round() as u8, (a * 255.0).round() as u8]);
            } else {
                out.extend([0; 4]);
            }
        }
    }
    out
}

#[cfg(test)]
mod prebuilt_export {
    /// Writes art.bin and art-extra.bin for the web build into the folder $ART_DIR
    /// (see prebuilt_list).
    #[test]
    #[ignore]
    fn export_prebuilt() {
        let dir = std::path::PathBuf::from(std::env::var("ART_DIR").expect("ART_DIR"));
        let (mut core, mut extra) = (vec![], vec![]);
        let mut seen = std::collections::HashSet::new();
        for (svg, w, h, later) in super::prebuilt_list() {
            let key = super::svg_key(&svg);
            if !seen.insert(key) {
                continue;
            }
            let tree = resvg::usvg::Tree::from_str(&svg, super::options()).unwrap();
            let size = tree.size();
            let mut pm = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
            resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pm.as_mut());
            let png = pm.encode_png().unwrap();
            let bin = if later { &mut extra } else { &mut core };
            bin.extend_from_slice(&key.to_le_bytes());
            bin.extend_from_slice(&w.to_le_bytes());
            bin.extend_from_slice(&h.to_le_bytes());
            bin.extend_from_slice(&(png.len() as u32).to_le_bytes());
            bin.extend_from_slice(&png);
        }
        let mut names: Vec<_> = super::card_pack().keys().copied().collect();
        names.sort_unstable();
        for name in names {
            let pic = super::card_pack()[name];
            let bin = if name.starts_with("small") || name.starts_with("easy") { &mut extra } else { &mut core };
            bin.extend_from_slice(&super::svg_key(name).to_le_bytes());
            for v in [super::CARD_PIC.0, super::CARD_PIC.1, pic.len() as u32] {
                bin.extend_from_slice(&v.to_le_bytes());
            }
            bin.extend_from_slice(pic);
        }
        std::fs::write(dir.join("art.bin"), core).unwrap();
        std::fs::write(dir.join("art-extra.bin"), extra).unwrap();
    }

    /// Shrinking keeps a flat colour flat and its alpha.
    #[test]
    fn resample_keeps_colour() {
        let src: Vec<u8> = (0..16 * 16).flat_map(|_| [200u8, 100, 50, 128]).collect();
        for (w, h) in [(5, 7), (16, 16), (30, 20)] {
            let out = super::resample(&src, 16, 16, w, h);
            assert_eq!(out.len(), (w * h * 4) as usize);
            for p in out.chunks(4) {
                assert!((p[0] as i32 - 200).abs() <= 1 && (p[3] as i32 - 128).abs() <= 1, "{p:?}");
            }
        }
    }
}

#[cfg(test)]
mod home_cards {
    /// The pictures open, fit the size asked for and have see-through corners.
    #[test]
    fn home_cards_are_ready() {
        for (w, h) in [(255u32, 340u32), (465, 620), (900, 1200)] {
            let t = std::time::Instant::now();
            for px in super::home_cards(w, h) {
                assert_eq!(px.len(), (w * h * 4) as usize);
                assert_eq!(px[3], 0, "corner");
                assert_eq!(px[((h / 2 * w + w / 2) * 4 + 3) as usize], 255, "middle");
            }
            println!("three home cards at {w}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
    }

    /// Every level fits its plate, on the smallest card and the largest.
    #[test]
    fn levels_fit_their_plates() {
        for card in [64u32, 170, 255, 900, 1200] {
            let [_, _, w, h] = super::plate_at(card);
            let plate = [0, 0, 0, 255].repeat((w * h) as usize);
            for level in [1, 16, 137, 1234, 1_234_567] {
                let px = super::engrave(&plate, w, h, level, (card as f32 * 0.049).max(11.0));
                assert_eq!(px.len(), plate.len());
                assert!(px.chunks(4).any(|p| p[0] > 120), "level {level} shows on a card {card} wide");
                let edge = (0..h).any(|y| px[(y * w * 4) as usize] > 60);
                assert!(!edge, "level {level} stays inside on a card {card} wide");
            }
        }
    }

    /// The level's frame fills clockwise from the top centre and is dark past the end.
    #[test]
    fn frame_fills_clockwise() {
        for w in [170u32, 465, 900] {
            let at = super::plate_at(w);
            let gold = [150, 110, 40, 255].repeat((at[2] * at[3]) as usize);
            // brightness of the channel at: top right, lower right, bottom left, top left
            let look = |done: f32| {
                let k = w as f32 / 300.0;
                let px = super::light_frame(&gold, at, w, done, [80.0, 150.0, 255.0], 1.0);
                [(180.0, 78.5), (180.0, 101.1), (120.0, 101.1), (120.0, 78.5)].map(|(x, y): (f32, f32)| {
                    let (x, y) = ((x * k) as u32 - at[0], (y * k) as u32 - at[1]);
                    px[((y * at[2] + x) * 4 + 2) as usize] > 150
                })
            };
            assert_eq!(look(0.0), [false; 4]);
            assert_eq!(look(0.2), [true, false, false, false]);
            assert_eq!(look(0.48), [true, true, false, false]);
            assert_eq!(look(0.7), [true, true, true, false]);
            assert_eq!(look(1.0), [true; 4]);
        }
    }
}

#[cfg(test)]
mod card_pictures {
    use super::*;

    /// Every face in every style and every back is there, opens, and is the stored size.
    #[test]
    fn all_there() {
        let mut names: Vec<String> = [Face::Classic, Face::Small, Face::Easy].iter().flat_map(|f| (0..52).map(|c| f.name(c))).collect();
        names.extend(BACKS.iter().map(|b| back_name(b.key)));
        assert_eq!(names.len(), card_pack().len());
        for n in names {
            let (px, w, h) = jpeg(card_pack().get(n.as_str()).unwrap_or_else(|| panic!("{n} is missing")));
            assert_eq!(((w, h), px.len()), (CARD_PIC, (w * h * 3) as usize), "{n}");
        }
    }

    /// Corners see-through, middle solid, red suits red.
    #[test]
    fn look_right() {
        let px = card_picture("classic-AH", 100, 140);
        let at = |x: usize, y: usize| &px[(y * 100 + x) * 4..][..4];
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(50, 70)[3], 255);
        assert!(at(50, 70)[0] > 150 && at(50, 70)[2] < 110);
    }
}
