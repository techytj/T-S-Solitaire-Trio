//! Original vector card art (faces, court cards, backs, felts, icons) as SVG,
//! rasterised with resvg at the exact pixel size the cards are drawn at.

use aurora_core::cards::{is_red, rank, suit, Card, RANK_LABEL};
use macroquad::prelude::*;
use resvg::{tiny_skia, usvg};
use std::sync::{Arc, OnceLock};

const W: f32 = 250.0;
const H: f32 = 350.0;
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
    base: [&'static str; 2],
    accent: &'static str,
}
pub const BACKS: [Back; 5] = [
    Back { key: "midnight", name: "Midnight", base: ["#14254f", "#070d24"], accent: "#d6b25a" },
    Back { key: "crimson", name: "Crimson", base: ["#a0182e", "#4d0612"], accent: "#ffd9a0" },
    Back { key: "emerald", name: "Emerald", base: ["#11704a", "#04301e"], accent: "#c9f2d8" },
    Back { key: "aurora", name: "Aurora", base: ["#4b2c91", "#0f5d7a"], accent: "#a5f3ff" },
    Back { key: "ember", name: "Ember", base: ["#c2571a", "#5a1a08"], accent: "#ffe2a8" },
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

const DEFS: &str = r##"<linearGradient id="g-face" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f3efe6"/></linearGradient>
<linearGradient id="g-red" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e0344a"/><stop offset="1" stop-color="#a8142a"/></linearGradient>
<linearGradient id="g-black" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2e3442"/><stop offset="1" stop-color="#0d1017"/></linearGradient>
<linearGradient id="g-gold" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6e08f"/><stop offset=".5" stop-color="#d1a640"/><stop offset="1" stop-color="#9c7221"/></linearGradient>
<linearGradient id="g-court-red" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7d1426"/><stop offset="1" stop-color="#3d0712"/></linearGradient>
<linearGradient id="g-court-black" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1d2b4f"/><stop offset="1" stop-color="#0a1024"/></linearGradient>
<radialGradient id="g-ace" cx=".5" cy=".45" r=".6"><stop offset="0" stop-color="#fff9e6"/><stop offset="1" stop-color="#f3efe6" stop-opacity="0"/></radialGradient>
<pattern id="p-court" width="20" height="20" patternUnits="userSpaceOnUse"><path d="M10 0 20 10 10 20 0 10z" fill="none" stroke="#ffffff" stroke-opacity=".08" stroke-width="1.2"/><circle cx="10" cy="10" r="1.4" fill="#f6e08f" fill-opacity=".25"/></pattern>"##;

/// A suit glyph centred on (x, y), optionally turned upside down.
fn pip(s: char, x: f32, y: f32, size: f32, fill: &str, rot: bool) -> String {
    let k = size / 100.0;
    let (tx, ty) = (x - size / 2.0, y - size / 2.0);
    let r = if rot { format!("rotate(180 {x} {y}) ") } else { String::new() };
    format!(r#"<path transform="{r}translate({tx} {ty}) scale({k})" d="{}" fill="{fill}"/>"#, suit_path(s))
}

const PIPS: [&[(usize, f32)]; 11] = [
    &[],
    &[],
    &[(1, 0.0), (1, 1.0)],
    &[(1, 0.0), (1, 0.5), (1, 1.0)],
    &[(0, 0.0), (2, 0.0), (0, 1.0), (2, 1.0)],
    &[(0, 0.0), (2, 0.0), (1, 0.5), (0, 1.0), (2, 1.0)],
    &[(0, 0.0), (2, 0.0), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
    &[(0, 0.0), (2, 0.0), (1, 0.25), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
    &[(0, 0.0), (2, 0.0), (1, 0.25), (0, 0.5), (2, 0.5), (1, 0.75), (0, 1.0), (2, 1.0)],
    &[(0, 0.0), (2, 0.0), (0, 1.0 / 3.0), (2, 1.0 / 3.0), (1, 0.5), (0, 2.0 / 3.0), (2, 2.0 / 3.0), (0, 1.0), (2, 1.0)],
    &[(0, 0.0), (2, 0.0), (1, 1.0 / 6.0), (0, 1.0 / 3.0), (2, 1.0 / 3.0), (0, 2.0 / 3.0), (2, 2.0 / 3.0), (1, 5.0 / 6.0), (0, 1.0), (2, 1.0)],
];

fn court_emblem(r: u8, red: bool) -> String {
    let gold = "url(#g-gold)";
    let head = match r {
        13 => format!(r##"<path d="M88 92l10-34 17 22 10-30 10 30 17-22 10 34z" fill="{gold}" stroke="#6b4a10" stroke-width="2"/><circle cx="98" cy="56" r="5" fill="{gold}"/><circle cx="125" cy="47" r="6" fill="{gold}"/><circle cx="152" cy="56" r="5" fill="{gold}"/><rect x="88" y="90" width="74" height="9" rx="3" fill="{gold}"/>"##),
        12 => format!(r##"<path d="M92 96c6-22 18-36 33-42 15 6 27 20 33 42z" fill="{gold}" stroke="#6b4a10" stroke-width="2"/><circle cx="125" cy="50" r="7" fill="{gold}"/><circle cx="125" cy="76" r="6" fill="{}"/><path d="M102 96q23-12 46 0" fill="none" stroke="#6b4a10" stroke-width="2"/>"##, if red { "#e0344a" } else { "#3f6fd8" }),
        _ => format!(r##"<path d="M90 98c4-26 18-42 40-44 14 0 26 6 30 14-12-2-22 2-26 10l18 4c-6 6-16 8-24 6l2 10z" fill="{gold}" stroke="#6b4a10" stroke-width="2"/><path d="M150 66c10-14 22-18 34-14-8 4-14 10-18 20z" fill="{}" opacity=".9"/>"##, if red { "#e0344a" } else { "#7aa2ff" }),
    };
    format!(r##"{head}<text x="125" y="152" text-anchor="middle" font-family="Readex Pro" font-weight="700" font-size="54" fill="{gold}" stroke="#4a3208" stroke-width="1">{}</text>"##, RANK_LABEL[r as usize])
}

fn court_card(r: u8, s: char, red: bool) -> String {
    let bg = if red { "url(#g-court-red)" } else { "url(#g-court-black)" };
    let half = court_emblem(r, red);
    format!(
        r##"<rect x="38" y="38" width="174" height="274" rx="10" fill="{bg}"/><rect x="38" y="38" width="174" height="274" rx="10" fill="url(#p-court)"/><rect x="44" y="44" width="162" height="262" rx="7" fill="none" stroke="url(#g-gold)" stroke-width="2.5"/><g>{half}</g><g transform="rotate(180 125 175)">{half}</g><line x1="52" y1="175" x2="198" y2="175" stroke="url(#g-gold)" stroke-width="1.5" opacity=".7"/>{}{}<circle cx="125" cy="175" r="17" fill="{bg}" stroke="url(#g-gold)" stroke-width="2"/>{}"##,
        pip(s, 70.0, 175.0, 30.0, "#ffffff", false),
        pip(s, 180.0, 175.0, 30.0, "#ffffff", true),
        pip(s, 125.0, 175.0, 20.0, "url(#g-gold)", false)
    )
}

fn face_body(c: Card) -> String {
    let (r, s, red) = (rank(c), SUIT_KEYS[suit(c)], is_red(c));
    let fill = if red { "url(#g-red)" } else { "url(#g-black)" };
    if r == 1 {
        let big = if s == 'S' { 120.0 } else { 100.0 };
        let rings = if s == 'S' {
            r#"<circle cx="125" cy="175" r="78" fill="none" stroke="url(#g-gold)" stroke-width="3"/><circle cx="125" cy="175" r="70" fill="none" stroke="url(#g-gold)" stroke-width="1" stroke-dasharray="2 5"/>"#
        } else {
            ""
        };
        return format!(r#"<circle cx="125" cy="175" r="82" fill="url(#g-ace)"/>{rings}{}"#, pip(s, 125.0, 175.0, big, fill, false));
    }
    if r >= 11 {
        return court_card(r, s, red);
    }
    let cols = [78.0, 125.0, 172.0];
    let (y0, y1) = (66.0, 284.0);
    PIPS[r as usize]
        .iter()
        .map(|&(c, t)| pip(s, cols[c], y0 + (y1 - y0) * t, if r >= 9 { 48.0 } else { 52.0 }, fill, t > 0.5))
        .collect()
}

pub fn face_svg(c: Card) -> String {
    let (r, s, red) = (rank(c), SUIT_KEYS[suit(c)], is_red(c));
    let fill = if red { "url(#g-red)" } else { "url(#g-black)" };
    let label = RANK_LABEL[r as usize];
    let ten = label == "10";
    let corner = format!(
        r#"<text x="24" y="58" text-anchor="middle" font-family="Readex Pro" font-weight="600" font-size="{}" letter-spacing="{}" fill="{fill}">{label}</text>{}"#,
        if ten { 40 } else { 46 },
        if ten { -3 } else { 0 },
        pip(s, 24.0, 84.0, 28.0, fill, false)
    );
    format!(
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs>{DEFS}</defs><rect x="1" y="1" width="{}" height="{}" rx="16" fill="url(#g-face)" stroke="#d9d2c2" stroke-width="2"/>{}<g>{corner}</g><g transform="rotate(180 125 175)">{corner}</g></svg>"##,
        W - 2.0,
        H - 2.0,
        face_body(c)
    )
}

/// Oversized index for small cards, so they stay readable in a small window.
pub fn face_svg_compact(c: Card) -> String {
    let (r, s, red) = (rank(c), SUIT_KEYS[suit(c)], is_red(c));
    let fill = if red { "url(#g-red)" } else { "url(#g-black)" };
    let label = RANK_LABEL[r as usize];
    let ten = label == "10";
    let body = if r >= 11 {
        format!(
            r##"<rect x="40" y="150" width="170" height="170" rx="14" fill="{}"/><rect x="40" y="150" width="170" height="170" rx="14" fill="url(#p-court)"/><rect x="46" y="156" width="158" height="158" rx="10" fill="none" stroke="url(#g-gold)" stroke-width="4"/>{}"##,
            if red { "url(#g-court-red)" } else { "url(#g-court-black)" },
            pip(s, 125.0, 236.0, 92.0, "url(#g-gold)", false)
        )
    } else {
        pip(s, 125.0, 236.0, 150.0, fill, false)
    };
    format!(
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs>{DEFS}</defs><rect x="1" y="1" width="{}" height="{}" rx="20" fill="url(#g-face)" stroke="#d9d2c2" stroke-width="3"/><text x="{}" y="108" font-family="Readex Pro" font-weight="600" font-size="{}" letter-spacing="{}" fill="{fill}">{label}</text>{}{body}</svg>"##,
        W - 2.0,
        H - 2.0,
        if ten { 14 } else { 22 },
        if ten { 98 } else { 112 },
        if ten { -8 } else { 0 },
        pip(s, 196.0, 66.0, 70.0, fill, false)
    )
}

pub fn back_svg(key: &str) -> String {
    let b = back_by_key(key);
    let a = b.accent;
    let pattern = match b.key {
        "midnight" => format!(r#"<pattern id="bp" width="24" height="24" patternUnits="userSpaceOnUse"><path d="M12 0 24 12 12 24 0 12z" fill="none" stroke="{a}" stroke-opacity=".55" stroke-width="1.2"/><circle cx="12" cy="12" r="2" fill="{a}" fill-opacity=".6"/></pattern>"#),
        "crimson" => format!(r#"<pattern id="bp" width="18" height="18" patternUnits="userSpaceOnUse"><path d="M0 0 18 18M18 0 0 18" stroke="{a}" stroke-opacity=".35" stroke-width="1.4"/></pattern>"#),
        "emerald" => format!(r#"<pattern id="bp" width="30" height="16" patternUnits="userSpaceOnUse"><path d="M0 16a15 15 0 0 1 30 0M7 16a8 8 0 0 1 16 0" fill="none" stroke="{a}" stroke-opacity=".45" stroke-width="1.3"/></pattern>"#),
        "aurora" => format!(r#"<pattern id="bp" width="40" height="14" patternUnits="userSpaceOnUse"><path d="M0 7q10-7 20 0t20 0" fill="none" stroke="{a}" stroke-opacity=".45" stroke-width="1.4"/></pattern>"#),
        _ => format!(r#"<pattern id="bp" width="22" height="22" patternUnits="userSpaceOnUse"><circle cx="11" cy="11" r="7" fill="none" stroke="{a}" stroke-opacity=".4" stroke-width="1.3"/><circle cx="0" cy="0" r="3" fill="{a}" fill-opacity=".35"/><circle cx="22" cy="22" r="3" fill="{a}" fill-opacity=".35"/></pattern>"#),
    };
    format!(
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{b0}"/><stop offset="1" stop-color="{b1}"/></linearGradient>{pattern}</defs>
<rect x="1" y="1" width="248" height="348" rx="16" fill="#fbf8f1" stroke="#d9d2c2" stroke-width="2"/>
<rect x="12" y="12" width="226" height="326" rx="10" fill="url(#bg)"/>
<rect x="12" y="12" width="226" height="326" rx="10" fill="url(#bp)"/>
<rect x="22" y="22" width="206" height="306" rx="7" fill="none" stroke="{a}" stroke-opacity=".8" stroke-width="2"/>
<g transform="translate(125 175)"><circle r="46" fill="url(#bg)" stroke="{a}" stroke-width="2.5"/><circle r="38" fill="none" stroke="{a}" stroke-opacity=".6" stroke-width="1" stroke-dasharray="3 4"/><path d="M0-30 7-7 30 0 7 7 0 30-7 7-30 0-7-7z" fill="{a}"/><circle r="5" fill="url(#bg)"/></g>
<rect x="12" y="12" width="226" height="163" rx="10" fill="#ffffff" fill-opacity=".06"/></svg>"##,
        b0 = b.base[0],
        b1 = b.base[1]
    )
}

/// The felt: a soft radial light falling on the table, plus a vignette.
pub fn felt_svg(key: &str) -> String {
    let f = felt_by_key(key);
    format!(
        r##"<svg viewBox="0 0 400 400" xmlns="http://www.w3.org/2000/svg"><defs><radialGradient id="f" cx="200" cy="120" r="400" gradientTransform="translate(200 120) scale(1.2 .9) translate(-200 -120)" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="{}"/><stop offset=".45" stop-color="{}"/><stop offset="1" stop-color="{}"/></radialGradient><radialGradient id="v" cx=".5" cy=".5" r=".75"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".38"/></radialGradient></defs><rect width="400" height="400" fill="url(#f)"/><rect width="400" height="400" fill="url(#v)"/></svg>"##,
        f.stops[0], f.stops[1], f.stops[2]
    )
}

/// Soft drop shadow for one card, drawn larger than the card itself.
pub fn shadow_svg() -> String {
    r##"<svg viewBox="-40 -40 330 430" xmlns="http://www.w3.org/2000/svg"><defs><filter id="b" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="10"/></filter></defs><rect x="4" y="10" width="242" height="338" rx="18" fill="#000" fill-opacity=".42" filter="url(#b)"/></svg>"##.to_string()
}

pub fn logo_svg() -> String {
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffe08a"/><stop offset="1" stop-color="#d9a441"/></linearGradient><linearGradient id="b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1d3a8a"/><stop offset="1" stop-color="#08113a"/></linearGradient></defs><rect width="64" height="64" rx="14" fill="url(#b)"/><g transform="rotate(-12 32 34)"><rect x="12" y="14" width="26" height="36" rx="4" fill="#fbf8f1" stroke="#d9d2c2"/></g><g transform="rotate(10 32 34)"><rect x="24" y="12" width="26" height="36" rx="4" fill="#fff" stroke="#d9d2c2"/><path d="M37 21c3 5 9 9 9 14 0 3-2.5 5-5 5-2 0-3.4-1-4-2.3.2 2.6 1.2 4.3 3 5.6h-6c1.8-1.3 2.8-3 3-5.6-.6 1.3-2 2.3-4 2.3-2.5 0-5-2-5-5 0-5 6-9 9-14z" fill="url(#g)"/></g></svg>"##.to_string()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Grid,
    Gear,
    Undo,
    Hint,
    Plus,
    Calendar,
    Trophy,
    Chart,
    Play,
    Close,
    Expand,
    Sound,
    Mute,
    Crown,
    Lock,
    Recycle,
    None,
    ChevL,
    ChevR,
    Medal,
    Check,
    Suit(u8),
    /// arrow pointing left (back to the menu)
    Back,
    /// solver key
    Key,
    /// three dots (more)
    Dots,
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
        Icon::Hint => r#"<path d="M9 18h6M10 21h4"/><path d="M12 3a6 6 0 0 0-3.6 10.8c.6.5 1 1.2 1.1 2V16h5v-.2c.1-.8.5-1.5 1.1-2A6 6 0 0 0 12 3z"/>"#,
        Icon::Plus => r#"<rect x="4" y="3" width="11" height="15" rx="2"/><path d="M9 21h9a2 2 0 0 0 2-2V8"/><path d="M9.5 8v5M7 10.5h5"/>"#,
        Icon::Calendar => r#"<rect x="3.5" y="5" width="17" height="15.5" rx="2.5"/><path d="M3.5 10h17M8 3v4M16 3v4"/>"#,
        Icon::Trophy => r#"<path d="M8 21h8M12 17v4M7 4h10v5a5 5 0 0 1-10 0z"/><path d="M17 5h3v2a3 3 0 0 1-3 3M7 5H4v2a3 3 0 0 0 3 3"/>"#,
        Icon::Chart => r#"<path d="M4 20V10M10 20V4M16 20v-7M21 20H3"/>"#,
        Icon::Play => r#"<path d="M7 4.5v15l12.5-7.5z" fill="currentColor" stroke="none"/>"#,
        Icon::Close => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        Icon::Expand => r#"<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>"#,
        Icon::Sound => r#"<path d="M4 9.5h3.5L12 5v14l-4.5-4.5H4z"/><path d="M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11"/>"#,
        Icon::Mute => r#"<path d="M4 9.5h3.5L12 5v14l-4.5-4.5H4z"/><path d="M16.5 9.5l5 5M21.5 9.5l-5 5"/>"#,
        Icon::Crown => r#"<path d="M3 8l4.5 4L12 5l4.5 7L21 8l-2 11H5z" fill="currentColor" stroke="none"/>"#,
        Icon::Lock => r#"<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#,
        Icon::Recycle => r#"<path d="M20 12a8 8 0 1 1-2.3-5.6"/><path d="M20 4v5h-5"/>"#,
        Icon::None => r#"<circle cx="12" cy="12" r="7"/><path d="M7 17 17 7"/>"#,
        Icon::ChevL => r#"<path d="M15 5l-7 7 7 7"/>"#,
        Icon::ChevR => r#"<path d="M9 5l7 7-7 7"/>"#,
        Icon::Medal => r#"<circle cx="12" cy="14" r="6"/><path d="M8.5 9 6 3h4l2 4 2-4h4l-2.5 6"/><path d="M12 11.5l.9 1.8 2 .3-1.4 1.4.3 2-1.8-1-1.8 1 .3-2-1.4-1.4 2-.3z" fill="currentColor"/>"#,
        Icon::Check => r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#,
        Icon::Back => r#"<path d="M20 12H5M11 5l-7 7 7 7" stroke-width="2.6"/>"#,
        Icon::Key => r#"<circle cx="7.5" cy="15.5" r="4"/><path d="M10.5 12.5 20 3M16.5 6.5l2.5 2.5M14 9l2 2"/>"#,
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
    let px = rasterize(svg, w, h);
    let t = Texture2D::from_rgba8(w.max(1) as u16, h.max(1) as u16, &px);
    t.set_filter(FilterMode::Linear);
    t
}

/// Every card face plus the back and shadow, rasterised for one on-screen card size.
pub struct CardSet {
    pub px_w: u32,
    pub compact: bool,
    pub back_key: String,
    pub faces: Vec<Texture2D>,
    pub back: Texture2D,
    pub shadow: Texture2D,
}

impl CardSet {
    pub fn build(px_w: u32, compact: bool, back_key: &str) -> CardSet {
        let px_h = (px_w as f32 * 1.4).round() as u32;
        // Rasterise the 52 faces in parallel; upload on this thread.
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
        let mut pixels: Vec<Vec<u8>> = vec![vec![]; 52];
        std::thread::scope(|sc| {
            let chunks: Vec<_> = pixels.chunks_mut(52usize.div_ceil(threads)).enumerate().collect();
            for (ci, chunk) in chunks {
                let per = 52usize.div_ceil(threads);
                sc.spawn(move || {
                    for (k, slot) in chunk.iter_mut().enumerate() {
                        let c = (ci * per + k) as Card;
                        let svg = if compact { face_svg_compact(c) } else { face_svg(c) };
                        *slot = rasterize(&svg, px_w, px_h);
                    }
                });
            }
        });
        let faces = pixels
            .iter()
            .map(|px| {
                let t = Texture2D::from_rgba8(px_w as u16, px_h as u16, px);
                t.set_filter(FilterMode::Linear);
                t
            })
            .collect();
        let sw = (px_w as f32 * 330.0 / 250.0).round() as u32;
        let sh = (px_h as f32 * 430.0 / 350.0).round() as u32;
        CardSet {
            px_w,
            compact,
            back_key: back_key.to_string(),
            faces,
            back: texture(&back_svg(back_key), px_w, px_h),
            shadow: texture(&shadow_svg(), sw, sh),
        }
    }
}


/// Menu tile illustrations (original art, 300×400): 0 Klondike, 1 Pyramid, 2 TriPeaks.
/// The important part sits in the middle band, so the tile may crop top and bottom.
pub fn tile_svg(k: usize) -> String {
    let card = |x: f32, y: f32, rot: f32, suit: usize, red: bool| -> String {
        let d = suit_path(SUIT_KEYS[suit]);
        let col = if red { "#d4213d" } else { "#1b2233" };
        format!(
            r##"<g transform="translate({x} {y}) rotate({rot})"><rect x="-34" y="-96" width="68" height="96" rx="7" fill="#fdfbf6" stroke="#c9d3df" stroke-width="1.5"/><g transform="translate(-17 -66) scale(0.34)"><path d="{d}" fill="{col}"/></g><g transform="translate(-27 -90) scale(0.12)"><path d="{d}" fill="{col}"/></g></g>"##
        )
    };
    match k {
        0 => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#06245e"/><stop offset="0.5" stop-color="#1d6fc4"/><stop offset="1" stop-color="#9fdcff"/></linearGradient>
<linearGradient id="a" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#6dffd2" stop-opacity="0"/><stop offset="0.5" stop-color="#6dffd2" stop-opacity="0.55"/><stop offset="1" stop-color="#9b8cff" stop-opacity="0"/></linearGradient>
<linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#a9d6f3"/></linearGradient>
<linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7cc6ee"/><stop offset="1" stop-color="#2b7fc0"/></linearGradient></defs>
<rect width="300" height="400" fill="url(#s)"/>
<g fill="#fff" opacity="0.8"><circle cx="30" cy="40" r="1.6"/><circle cx="80" cy="22" r="1.2"/><circle cx="140" cy="48" r="1.5"/><circle cx="210" cy="30" r="1.3"/><circle cx="262" cy="58" r="1.7"/><circle cx="180" cy="80" r="1"/></g>
<path d="M-20 120 C 60 60 150 160 320 80 L320 120 C 170 190 70 100 -20 160Z" fill="url(#a)"/>
<path d="M-20 150 C 90 110 180 190 320 130 L320 150 C 180 205 90 140 -20 180Z" fill="url(#a)" opacity="0.6"/>
<path d="M0 270 L60 170 L95 220 L150 130 L205 215 L240 175 L300 250 L300 400 L0 400Z" fill="url(#m)"/>
<path d="M150 130 L205 215 L175 205 L160 240 L150 200Z M60 170 L95 220 L75 215Z M240 175 L300 250 L265 230Z" fill="#8cc4ea" opacity="0.7"/>
<rect y="285" width="300" height="115" fill="url(#l)"/>
<path d="M20 305h90M150 318h120M40 340h70M170 352h90" stroke="#d8f1ff" stroke-width="3" stroke-linecap="round" opacity="0.6"/>
{}{}{}</svg>"##,
            card(118.0, 330.0, -20.0, 0, false),
            card(150.0, 322.0, 0.0, 1, true),
            card(182.0, 330.0, 20.0, 2, true)
        ),
        1 => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b8361a"/><stop offset="0.45" stop-color="#f27a1f"/><stop offset="1" stop-color="#ffd98a"/></linearGradient>
<linearGradient id="p" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffe08a"/><stop offset="1" stop-color="#d98a1c"/></linearGradient>
<clipPath id="c"><path d="M150 95 L268 300 L32 300Z"/></clipPath></defs>
<rect width="300" height="400" fill="url(#s)"/>
<circle cx="225" cy="105" r="34" fill="#fff1c4" opacity="0.85"/>
<path d="M0 255 C 70 225 120 250 180 238 C 230 228 270 240 300 232 L300 400 L0 400Z" fill="#e8913a"/>
<path d="M150 95 L268 300 L32 300Z" fill="url(#p)"/>
<path d="M150 95 L268 300 L150 300Z" fill="#a85a12" opacity="0.45"/>
<g clip-path="url(#c)" stroke="#9a5410" stroke-width="2" opacity="0.45"><path d="M0 130h300M0 160h300M0 190h300M0 220h300M0 250h300M0 280h300"/><path d="M120 130v30M180 130v30M100 160v30M150 160v30M200 160v30M80 190v30M130 190v30M175 190v30M225 190v30M60 220v30M110 220v30M160 220v30M210 220v30M245 220v30M90 250v30M140 250v30M190 250v30M235 250v30"/></g>
<path d="M0 295 C 80 280 150 300 220 288 C 260 282 285 290 300 286 L300 400 L0 400Z" fill="#c8661c"/>
<path d="M0 340 C 90 322 170 345 300 330 L300 400 L0 400Z" fill="#9c4a14"/>
<g fill="#5a2a0c"><path d="M40 300 q4 -40 -2 -70 l5 0 q6 30 2 70z"/><path d="M41 232 q-22 -2 -34 12 q18 -6 34 -6z M43 232 q22 -4 34 10 q-18 -4 -34 -4z M42 230 q-8 -18 -26 -22 q14 10 24 24z M44 230 q8 -18 26 -20 q-14 10 -24 22z"/></g>
</svg>"##
            .to_string(),
        _ => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0a3d3a"/><stop offset="0.5" stop-color="#1f9c7a"/><stop offset="1" stop-color="#b9f0c9"/></linearGradient>
<linearGradient id="a" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#b8ff7a" stop-opacity="0"/><stop offset="0.5" stop-color="#b8ff7a" stop-opacity="0.5"/><stop offset="1" stop-color="#b8ff7a" stop-opacity="0"/></linearGradient>
<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4fc463"/><stop offset="1" stop-color="#1c6e33"/></linearGradient></defs>
<rect width="300" height="400" fill="url(#s)"/>
<path d="M-20 90 C 80 40 170 120 320 60 L320 90 C 170 150 80 80 -20 125Z" fill="url(#a)"/>
<path d="M-10 290 L70 160 L130 290Z" fill="url(#g)"/><path d="M70 160 L130 290 L85 290Z" fill="#145a28" opacity="0.5"/>
<path d="M190 290 L245 175 L310 290Z" fill="url(#g)"/><path d="M245 175 L310 290 L262 290Z" fill="#145a28" opacity="0.5"/>
<path d="M60 300 L150 110 L240 300Z" fill="url(#g)"/><path d="M150 110 L240 300 L170 300Z" fill="#145a28" opacity="0.5"/>
<path d="M150 110 L174 160 L160 152 L150 170 L140 150 L127 158Z" fill="#fff"/>
<path d="M70 160 L86 188 L76 183 L68 194 L62 181 L55 185Z M245 175 L258 200 L249 196 L242 206 L236 195 L231 199Z" fill="#fff"/>
<rect y="290" width="300" height="110" fill="#1d7a37"/>
<path d="M120 400 C 140 360 110 330 160 300 L180 300 C 140 330 175 360 160 400Z" fill="#5cc3ea"/>
<g fill="#0f4a22"><path d="M20 330 l14 -40 l14 40z"/><path d="M45 345 l12 -34 l12 34z"/><path d="M230 335 l14 -42 l14 42z"/><path d="M258 350 l12 -34 l12 34z"/><path d="M200 360 l10 -28 l10 28z"/></g>
</svg>"##
            .to_string(),
    }
}
