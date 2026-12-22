//! Original vector card art (faces, court cards, backs, felts, icons) as SVG,
//! rasterised with resvg at the exact pixel size the cards are drawn at.

use tstrio_core::cards::{is_red, rank, suit, Card, RANK_LABEL};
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
    Back { key: "trio", name: "Trio", base: ["#4b2c91", "#0f5d7a"], accent: "#a5f3ff" },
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
<linearGradient id="g-gloss" x1="0" y1="0" x2=".3" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".5"/><stop offset=".42" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
<linearGradient id="g-edge" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#cdbf9f"/></linearGradient>
<radialGradient id="g-paper" cx=".5" cy=".42" r=".78"><stop offset=".55" stop-color="#7a6638" stop-opacity="0"/><stop offset="1" stop-color="#7a6638" stop-opacity=".16"/></radialGradient>
<radialGradient id="g-panel" cx=".5" cy=".5" r=".72"><stop offset=".5" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".5"/></radialGradient>
<filter id="f-pip" x="-25%" y="-25%" width="150%" height="160%"><feDropShadow dx="0" dy="1.8" stdDeviation="1.4" flood-color="#2a1a05" flood-opacity=".3"/></filter>
<filter id="f-soft" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="3" stdDeviation="3" flood-color="#000" flood-opacity=".45"/></filter>
<pattern id="p-court" width="20" height="20" patternUnits="userSpaceOnUse"><path d="M10 0 20 10 10 20 0 10z" fill="none" stroke="#ffffff" stroke-opacity=".08" stroke-width="1.2"/><circle cx="10" cy="10" r="1.4" fill="#f6e08f" fill-opacity=".25"/></pattern>"##;

/// A suit glyph centred on (x, y), optionally turned upside down.
fn pip(s: char, x: f32, y: f32, size: f32, fill: &str, rot: bool) -> String {
    let k = size / 100.0;
    let (tx, ty) = (x - size / 2.0, y - size / 2.0);
    let r = if rot { format!("rotate(180 {x} {y}) ") } else { String::new() };
    let d = suit_path(s);
    format!(r#"<g transform="{r}translate({tx} {ty}) scale({k})"><path d="{d}" fill="{fill}"/><path d="{d}" fill="url(#g-gloss)"/></g>"#)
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
    // scrollwork either side of the letter
    let scroll = r##"<path d="M0 0c-8-10-2-22 8-20 8 2 7 12 0 12-5 0-5-6-1-6M0 0c-8 10-2 22 8 20 8-2 7-12 0-12-5 0-5 6-1 6" fill="none" stroke="url(#g-gold)" stroke-width="2.2" stroke-linecap="round"/>"##;
    let head = format!(r#"{head}<g transform="translate(76 128)">{scroll}</g><g transform="translate(174 128) scale(-1 1)">{scroll}</g>"#);
    format!(r##"{head}<text x="125" y="152" text-anchor="middle" font-family="Readex Pro" font-weight="700" font-size="54" fill="{gold}" stroke="#4a3208" stroke-width="1">{}</text>"##, RANK_LABEL[r as usize])
}

fn court_card(r: u8, s: char, red: bool) -> String {
    let bg = if red { "url(#g-court-red)" } else { "url(#g-court-black)" };
    let half = court_emblem(r, red);
    // gold curls in the four inner corners of the panel
    let curl = r##"<path d="M0 0c10 0 16 4 18 12M0 0c0 10 4 16 12 18" fill="none" stroke="url(#g-gold)" stroke-width="1.6" stroke-linecap="round"/><circle cx="4.5" cy="4.5" r="2.4" fill="url(#g-gold)"/>"##;
    let flourish: String = [(53.0, 53.0, 0.0), (197.0, 53.0, 90.0), (197.0, 297.0, 180.0), (53.0, 297.0, 270.0)]
        .iter()
        .map(|(x, y, a)| format!(r#"<g transform="translate({x} {y}) rotate({a})">{curl}</g>"#))
        .collect();
    format!(
        r##"<rect x="38" y="38" width="174" height="274" rx="10" fill="{bg}" filter="url(#f-soft)"/><rect x="38" y="38" width="174" height="274" rx="10" fill="url(#p-court)"/><rect x="38" y="38" width="174" height="274" rx="10" fill="url(#g-panel)"/><rect x="38" y="38" width="174" height="137" rx="10" fill="url(#g-gloss)" opacity=".35"/><rect x="44" y="44" width="162" height="262" rx="7" fill="none" stroke="url(#g-gold)" stroke-width="2.5"/><rect x="49" y="49" width="152" height="252" rx="5" fill="none" stroke="url(#g-gold)" stroke-width=".8" opacity=".7"/>{flourish}<g filter="url(#f-soft)"><g>{half}</g><g transform="rotate(180 125 175)">{half}</g></g><line x1="52" y1="175" x2="198" y2="175" stroke="url(#g-gold)" stroke-width="1.5" opacity=".7"/>{}{}<g fill="url(#g-gold)"><circle cx="97" cy="175" r="2.2"/><circle cx="153" cy="175" r="2.2"/><circle cx="56" cy="175" r="1.8"/><circle cx="194" cy="175" r="1.8"/></g><circle cx="125" cy="175" r="17" fill="{bg}" stroke="url(#g-gold)" stroke-width="2"/><circle cx="125" cy="175" r="13" fill="none" stroke="url(#g-gold)" stroke-width=".7" opacity=".7"/>{}"##,
        pip(s, 70.0, 175.0, 30.0, "#ffffff", false),
        pip(s, 180.0, 175.0, 30.0, "#ffffff", true),
        pip(s, 125.0, 175.0, 20.0, "url(#g-gold)", false)
    )
}

fn face_body(c: Card) -> String {
    let (r, s, red) = (rank(c), SUIT_KEYS[suit(c)], is_red(c));
    let fill = if red { "url(#g-red)" } else { "url(#g-black)" };
    if r == 1 {
        let big = if s == 'S' { 112.0 } else { 96.0 };
        // a gold medallion: double ring, fine dotted ring and four small diamonds
        let mut studs = String::new();
        for (x, y) in [(125.0, 95.0), (205.0, 175.0), (125.0, 255.0), (45.0, 175.0)] {
            studs += &format!(r##"<path d="M{x} {} l5 6 -5 6 -5 -6z" fill="url(#g-gold)" stroke="#7a5512" stroke-width=".6"/>"##, y - 6.0);
        }
        let rings = format!(
            r#"<circle cx="125" cy="175" r="80" fill="none" stroke="url(#g-gold)" stroke-width="3.2"/><circle cx="125" cy="175" r="74" fill="none" stroke="url(#g-gold)" stroke-width="1"/><circle cx="125" cy="175" r="67" fill="none" stroke="url(#g-gold)" stroke-width="1.2" stroke-dasharray="1.5 5" stroke-linecap="round"/>{studs}"#
        );
        return format!(r#"<circle cx="125" cy="175" r="82" fill="url(#g-ace)"/><g filter="url(#f-pip)">{rings}{}</g>"#, pip(s, 125.0, 175.0, big, fill, false));
    }
    if r >= 11 {
        return court_card(r, s, red);
    }
    let cols = [78.0, 125.0, 172.0];
    let (y0, y1) = (66.0, 284.0);
    let pips: String = PIPS[r as usize]
        .iter()
        .map(|&(c, t)| pip(s, cols[c], y0 + (y1 - y0) * t, if r >= 9 { 48.0 } else { 52.0 }, fill, t > 0.5))
        .collect();
    format!(r#"<g filter="url(#f-pip)">{pips}</g>"#)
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
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs>{DEFS}</defs><rect x="1" y="1" width="{}" height="{}" rx="16" fill="url(#g-face)" stroke="#d9d2c2" stroke-width="2"/><rect x="1" y="1" width="248" height="348" rx="16" fill="url(#g-paper)"/><rect x="3" y="3" width="244" height="344" rx="14" fill="none" stroke="url(#g-edge)" stroke-width="1.6"/>{}<g>{corner}</g><g transform="rotate(180 125 175)">{corner}</g></svg>"##,
        W - 2.0,
        H - 2.0,
        face_body(c)
    )
}

/// Which drawing of the card faces to use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    Classic,
    /// bigger index for small windows and phones
    Small,
    /// Settings > Large, easy-read cards
    Easy,
}

impl Face {
    pub fn svg(self, c: Card) -> String {
        match self {
            Face::Classic => face_svg(c),
            Face::Small => face_svg_compact(c),
            Face::Easy => face_svg_easy(c),
        }
    }
}

/// Large, easy-read faces: the number and suit fill the strip that shows when cards
/// overlap, in plain strong colours, with one big suit (or letter panel) below.
pub fn face_svg_easy(c: Card) -> String {
    let (r, s, red) = (rank(c), SUIT_KEYS[suit(c)], is_red(c));
    let fill = if red { "#c4001d" } else { "#05070c" };
    let label = RANK_LABEL[r as usize];
    let ten = label == "10";
    let flat = |x: f32, y: f32, size: f32, fill: &str| {
        format!(r#"<path transform="translate({} {}) scale({})" d="{}" fill="{fill}"/>"#, x - size / 2.0, y - size / 2.0, size / 100.0, suit_path(s))
    };
    let body = if r >= 11 {
        format!(
            r##"<rect x="36" y="134" width="178" height="190" rx="16" fill="{}"/><rect x="43" y="141" width="164" height="176" rx="11" fill="none" stroke="url(#g-gold)" stroke-width="4"/>{}"##,
            if red { "url(#g-court-red)" } else { "url(#g-court-black)" },
            flat(125.0, 230.0, 128.0, "url(#g-gold)")
        )
    } else {
        flat(125.0, 230.0, 172.0, fill)
    };
    format!(
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs>{DEFS}</defs><rect x="1.5" y="1.5" width="247" height="347" rx="19" fill="#fffefb" stroke="#8f8878" stroke-width="3"/><text x="{}" y="105" font-family="Readex Pro" font-weight="600" font-size="{}" letter-spacing="{}" fill="{fill}" stroke="{fill}" stroke-width="3">{label}</text>{}{body}</svg>"##,
        if ten { 6 } else { 16 },
        if ten { 122 } else { 130 },
        if ten { -12 } else { 0 },
        flat(196.0, 62.0, 90.0, fill),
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
            r##"<rect x="40" y="150" width="170" height="170" rx="14" fill="{}" filter="url(#f-soft)"/><rect x="40" y="150" width="170" height="170" rx="14" fill="url(#g-panel)"/><rect x="40" y="150" width="170" height="170" rx="14" fill="url(#p-court)"/><rect x="46" y="156" width="158" height="158" rx="10" fill="none" stroke="url(#g-gold)" stroke-width="4"/>{}"##,
            if red { "url(#g-court-red)" } else { "url(#g-court-black)" },
            pip(s, 125.0, 236.0, 92.0, "url(#g-gold)", false)
        )
    } else {
        format!(r#"<g filter="url(#f-pip)">{}</g>"#, pip(s, 125.0, 236.0, 150.0, fill, false))
    };
    format!(
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs>{DEFS}</defs><rect x="1" y="1" width="{}" height="{}" rx="20" fill="url(#g-face)" stroke="#d9d2c2" stroke-width="3"/><rect x="1" y="1" width="248" height="348" rx="20" fill="url(#g-paper)"/><rect x="3.5" y="3.5" width="243" height="343" rx="17.5" fill="none" stroke="url(#g-edge)" stroke-width="2"/><text x="{}" y="108" font-family="Readex Pro" font-weight="600" font-size="{}" letter-spacing="{}" fill="{fill}">{label}</text>{}{body}</svg>"##,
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
        "trio" => format!(r#"<pattern id="bp" width="40" height="14" patternUnits="userSpaceOnUse"><path d="M0 7q10-7 20 0t20 0" fill="none" stroke="{a}" stroke-opacity=".45" stroke-width="1.4"/></pattern>"#),
        _ => format!(r#"<pattern id="bp" width="22" height="22" patternUnits="userSpaceOnUse"><circle cx="11" cy="11" r="7" fill="none" stroke="{a}" stroke-opacity=".4" stroke-width="1.3"/><circle cx="0" cy="0" r="3" fill="{a}" fill-opacity=".35"/><circle cx="22" cy="22" r="3" fill="{a}" fill-opacity=".35"/></pattern>"#),
    };
    // a small rosette for each corner of the frame
    let rosette = format!(r#"<circle r="7" fill="none" stroke="{a}" stroke-opacity=".75" stroke-width="1.2"/><path d="M0-11 3-3 11 0 3 3 0 11-3 3-11 0-3-3z" fill="{a}" fill-opacity=".9"/><circle r="2" fill="url(#bg)"/>"#);
    let corners: String = [(36.0, 36.0), (214.0, 36.0), (36.0, 314.0), (214.0, 314.0)]
        .iter()
        .map(|(x, y)| format!(r#"<g transform="translate({x} {y})">{rosette}</g>"#))
        .collect();
    format!(
        r##"<svg viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{b0}"/><stop offset="1" stop-color="{b1}"/></linearGradient>{pattern}
<linearGradient id="paper" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fffdf7"/><stop offset="1" stop-color="#ece4d2"/></linearGradient>
<radialGradient id="vig" cx=".5" cy=".5" r=".7"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".45"/></radialGradient>
<radialGradient id="med" cx=".42" cy=".36" r=".7"><stop offset="0" stop-color="#ffffff" stop-opacity=".32"/><stop offset=".6" stop-color="#ffffff" stop-opacity="0"/></radialGradient>
<linearGradient id="sheen" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".16"/><stop offset=".45" stop-color="#ffffff" stop-opacity=".03"/><stop offset=".55" stop-color="#ffffff" stop-opacity="0"/></linearGradient>
<filter id="ds" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="3" stdDeviation="3.5" flood-color="#000" flood-opacity=".5"/></filter></defs>
<rect x="1" y="1" width="248" height="348" rx="16" fill="url(#paper)" stroke="#d2c8b2" stroke-width="2"/>
<rect x="12" y="12" width="226" height="326" rx="10" fill="url(#bg)"/>
<rect x="12" y="12" width="226" height="326" rx="10" fill="url(#bp)"/>
<rect x="12" y="12" width="226" height="326" rx="10" fill="url(#vig)"/>
<rect x="12.5" y="12.5" width="225" height="325" rx="9.5" fill="none" stroke="#000" stroke-opacity=".35" stroke-width="1.5"/>
<rect x="22" y="22" width="206" height="306" rx="7" fill="none" stroke="{a}" stroke-opacity=".85" stroke-width="2"/>
<rect x="28" y="28" width="194" height="294" rx="5" fill="none" stroke="{a}" stroke-opacity=".45" stroke-width=".8"/>
{corners}
<g transform="translate(125 175)"><g filter="url(#ds)"><circle r="48" fill="url(#bg)" stroke="{a}" stroke-width="2.5"/></g><circle r="48" fill="url(#bp)" opacity=".5"/><circle r="40" fill="none" stroke="{a}" stroke-opacity=".6" stroke-width="1" stroke-dasharray="3 4"/><circle r="33" fill="none" stroke="{a}" stroke-opacity=".35" stroke-width=".8"/><path d="M0-30 7-7 30 0 7 7 0 30-7 7-30 0-7-7z" fill="{a}" filter="url(#ds)"/><path d="M0-30 7-7 0 0-7-7z M30 0 7 7 0 0 7-7z" fill="#ffffff" fill-opacity=".35"/><path d="M0-18 3-3 18 0 3 3 0 18-3 3-18 0-3-3z" fill="{a}" fill-opacity=".55" transform="rotate(45)"/><circle r="5" fill="url(#bg)" stroke="{a}" stroke-width="1"/><circle r="48" fill="url(#med)"/></g>
<rect x="12" y="12" width="226" height="326" rx="10" fill="url(#sheen)"/></svg>"##,
        b0 = b.base[0],
        b1 = b.base[1]
    )
}

/// The felt: a soft radial light falling on the table, plus a vignette.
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

/// "T&S" as outlines at font size 100: "T" and "S" from Playfair Display Bold, the
/// classic "&" from Noto Serif Bold (both SIL OFL 1.1); baseline at y = 0, ink from
/// x 2.5 to 210.9 and y -72.2 to 1.4.
pub const TS_PATH: &str = "M64.2 -70.8Q63.8 -65.7 63.7 -61Q63.5 -56.3 63.5 -53.8Q63.5 -51.6 63.6 -49.6Q63.7 -47.6 63.8 -46.2H61.5Q59.9 -54.6 57.4 -59.5Q55 -64.4 51.6 -66.4Q48.2 -68.5 43.6 -68.5H41.3V-11.4Q41.3 -7.4 42.1 -5.4Q43 -3.4 45.3 -2.7Q47.6 -2.1 52 -2V0Q48.9 -0.1 43.7 -0.2Q38.6 -0.3 33 -0.3Q27.5 -0.3 22.6 -0.2Q17.7 -0.1 14.7 0V-2Q19.2 -2.1 21.5 -2.7Q23.8 -3.4 24.6 -5.4Q25.4 -7.4 25.4 -11.4V-68.5H23.2Q18.6 -68.5 15.2 -66.4Q11.8 -64.4 9.4 -59.5Q7 -54.7 5.2 -46.2H2.9Q3.1 -47.6 3.2 -49.6Q3.2 -51.6 3.2 -53.8Q3.2 -56.3 3.1 -61Q2.9 -65.7 2.5 -70.8Q7.1 -70.7 12.6 -70.6Q18 -70.5 23.5 -70.5Q29 -70.5 33.4 -70.5Q37.9 -70.5 43.4 -70.5Q48.8 -70.5 54.3 -70.6Q59.8 -70.7 64.2 -70.8ZM101.7 1Q89.7 1 83.3 -4.3Q76.8 -9.6 76.8 -19.4Q76.8 -25.1 79.2 -28.8Q81.7 -32.4 85.5 -34.7Q89.4 -37.1 93.9 -38.8Q90 -43.3 88.3 -46.9Q86.5 -50.6 86.5 -55.1Q86.5 -62.2 91.3 -66.2Q96.1 -70.2 106 -70.2Q112.6 -70.2 116.7 -68.3Q120.8 -66.4 122.7 -63.3Q124.5 -60.2 124.5 -56.5Q124.5 -50.5 121 -46.8Q117.4 -43 109.9 -39.5L124.3 -24.1Q125.1 -26.8 125.5 -30.3Q125.8 -33.9 125.8 -37.1V-41.3H146.5V-36.2H144.9Q142.8 -36.2 140.7 -35.9Q138.7 -35.6 137.1 -34.3Q135.5 -33 134.7 -30Q134 -27.3 132.9 -24.2Q131.8 -21.2 130.4 -18L140.1 -8Q141.6 -6.2 143.7 -5.7Q145.8 -5.1 148.3 -5.1H149.2V0H130L122.7 -7.6Q119.4 -4.1 114.2 -1.6Q108.9 1 101.7 1ZM105.8 -43.8Q109.8 -46.2 111.6 -49Q113.5 -51.9 113.5 -56.4Q113.5 -60 111.7 -62.2Q110 -64.4 106.5 -64.4Q103.1 -64.4 101.3 -62.3Q99.4 -60.1 99.4 -56.3Q99.4 -53 101.1 -50.1Q102.7 -47.2 105.8 -43.8ZM104.5 -5.7Q109.1 -5.7 112.7 -7.7Q116.2 -9.6 118.4 -12.3L98.1 -34Q94.7 -31.6 93.1 -28.1Q91.6 -24.5 91.6 -19.6Q91.6 -13 95.1 -9.4Q98.6 -5.7 104.5 -5.7ZM185 -72.1Q190.9 -72.1 194.1 -70.8Q197.3 -69.6 199.6 -68.2Q200.8 -67.5 201.5 -67.2Q202.3 -66.8 203 -66.8Q204 -66.8 204.4 -67.9Q204.9 -69 205.2 -71.2H207.5Q207.4 -69.3 207.2 -66.6Q207.1 -64 207 -59.7Q207 -55.4 207 -48.4H204.7Q204.3 -53.6 202.3 -58.5Q200.3 -63.4 196.6 -66.5Q193 -69.7 187.7 -69.7Q182.9 -69.7 179.8 -67Q176.7 -64.3 176.7 -59.5Q176.7 -55.5 178.7 -52.6Q180.7 -49.8 184.5 -47.1Q188.4 -44.4 193.9 -40.6Q198.7 -37.5 202.5 -34.4Q206.3 -31.3 208.6 -27.4Q210.9 -23.5 210.9 -18.1Q210.9 -11.5 207.4 -7.2Q204 -2.9 198.4 -0.7Q192.8 1.4 186.1 1.4Q179.9 1.4 176.2 0.2Q172.5 -1 170 -2.3Q167.8 -3.7 166.6 -3.7Q165.6 -3.7 165.1 -2.6Q164.7 -1.5 164.4 0.7H162.1Q162.3 -1.7 162.3 -4.9Q162.4 -8.1 162.4 -13.3Q162.5 -18.4 162.5 -26.3H164.8Q165.2 -19.7 167 -14Q168.9 -8.2 172.7 -4.7Q176.6 -1.2 183 -1.2Q186.5 -1.2 189.3 -2.4Q192 -3.7 193.7 -6.2Q195.4 -8.7 195.4 -12.4Q195.4 -16.6 193.4 -19.7Q191.5 -22.8 188.2 -25.5Q184.8 -28.2 180.4 -31Q175.7 -34.1 171.6 -37.2Q167.5 -40.3 165 -44.3Q162.6 -48.3 162.6 -53.8Q162.6 -60.1 165.7 -64.2Q168.9 -68.2 174 -70.1Q179.2 -72.1 185 -72.1Z";

/// One logo card (centred on 0,0; 92 x 130): the home screen's foil-stamped cards,
/// drawn bolder so they hold up small. 0 Klondike, 1 Pyramid, 2 TriPeaks.
fn logo_card(i: usize, shadow: bool) -> String {
    let ds = if shadow { r#" filter="url(#lg-ds)""# } else { "" };
    let bar = |x: f32, y: f32, w: f32, h: f32, a: f32| format!(r##"<rect x="{x:.1}" y="{y:.1}" width="{w}" height="{h}" rx="1.8" fill="url(#lg-foil)" fill-opacity="{a}"/>"##);
    let mut art = String::new();
    match i {
        0 => {
            art += &format!(r##"<path d="{}" transform="translate(-26 -50) scale(.52)" fill="url(#lg-foil)"/>"##, suit_path(SUIT_KEYS[0]));
            for c in 0..5 {
                for r in 0..=c {
                    art += &bar(-30.5 + c as f32 * 12.5, 9.0 + r as f32 * 6.0, 11.0, if r == c { 15.0 } else { 4.6 }, if r == c { 1.0 } else { 0.55 });
                }
            }
        }
        1 => {
            art += r##"<circle cx="0" cy="-35" r="12.5" fill="url(#lg-foil)"/>"##;
            for r in 0..4 {
                for c in 0..=r {
                    art += &bar(-(r + 1) as f32 * 8.25 + c as f32 * 16.5 + 0.75, -16.0 + r as f32 * 15.5, 15.0, 14.0, if r == 3 { 1.0 } else { 0.62 });
                }
            }
        }
        _ => {
            art += r##"<path d="M17 -51a12 12 0 1 0 10 19a14 14 0 0 1 -10 -19z" fill="url(#lg-foil)"/>"##;
            for (x, top, half) in [(-17.0, 0.0, 17.0), (17.0, 0.0, 17.0), (0.0, -24.0, 25.0)] {
                art += &format!(r##"<path d="M{x} {top}L{} 28L{} 28z" fill="url(#lg-n2)" stroke="url(#lg-gold)" stroke-width="2.6" stroke-linejoin="round"/>"##, x + half, x - half);
                let (h, w) = ((28.0 - top) * 0.36, half * 0.36);
                art += &format!(r##"<path d="M{x} {top}L{} {}L{x} {}L{} {}z" fill="url(#lg-foil)"/>"##, x + w, top + h, top + h * 0.72, x - w, top + h);
            }
            for c in 0..5 {
                art += &bar(-32.0 + c as f32 * 13.0, 35.0, 11.5, 13.0, 1.0);
            }
        }
    }
    format!(
        r##"<rect x="-46" y="-65" width="92" height="130" rx="12" fill="url(#lg-n{i})" stroke="url(#lg-gold)" stroke-width="3.6"{ds}/><rect x="-39.5" y="-58.5" width="79" height="117" rx="7" fill="none" stroke="url(#lg-gold)" stroke-width="1.3" stroke-opacity=".75"/>{art}<path d="M-44 -53a10 10 0 0 1 10 -10h52L-44 34z" fill="#fff" fill-opacity=".07"/>"##
    )
}

/// The three logo cards fanned out (in a 240 x 200 box): Klondike left,
/// TriPeaks right and Pyramid in front.
fn logo_cards() -> String {
    format!(
        r#"<g transform="translate(74 118) rotate(-17)">{}</g><g transform="translate(166 118) rotate(17)">{}</g><g transform="translate(120 100)">{}</g>"#,
        logo_card(0, true),
        logo_card(2, true),
        logo_card(1, true)
    )
}

/// One logo card on its own (viewBox -50 -69 100 138), for the intro.
pub fn logo_card_svg(i: usize) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-50 -69 100 138">{LOGO_DEFS}{}</svg>"#, logo_card(i, false))
}

/// Shading shared by the logo: card paper, gold and a soft drop shadow.
const LOGO_DEFS: &str = r##"<defs><radialGradient id="lg-n0" cx=".5" cy=".3" r=".8"><stop offset="0" stop-color="#3560bd"/><stop offset=".55" stop-color="#193477"/><stop offset="1" stop-color="#0a1638"/></radialGradient><radialGradient id="lg-n1" cx=".5" cy=".3" r=".8"><stop offset="0" stop-color="#c04545"/><stop offset=".55" stop-color="#751c2a"/><stop offset="1" stop-color="#320911"/></radialGradient><radialGradient id="lg-n2" cx=".5" cy=".3" r=".8"><stop offset="0" stop-color="#279a7a"/><stop offset=".55" stop-color="#115a49"/><stop offset="1" stop-color="#062a22"/></radialGradient><linearGradient id="lg-foil" x1="0" y1="0" x2=".5" y2="1"><stop offset="0" stop-color="#FFF6D6"/><stop offset=".5" stop-color="#F0C869"/><stop offset="1" stop-color="#C98F35"/></linearGradient><linearGradient id="lg-gold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF0BE"/><stop offset=".45" stop-color="#EBC86C"/><stop offset="1" stop-color="#B07F2A"/></linearGradient><radialGradient id="lg-bg" cx=".5" cy=".38" r=".75"><stop offset="0" stop-color="#1A5A49"/><stop offset="1" stop-color="#0A2C23"/></radialGradient><filter id="lg-ds" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="3" stdDeviation="3.5" flood-color="#000" flood-opacity=".35"/></filter><filter id="lg-ts" x="-10%" y="-20%" width="120%" height="150%"><feDropShadow dx="0" dy="2" stdDeviation="1.5" flood-color="#000" flood-opacity=".4"/></filter></defs>"##;

/// The T&S app icon (from the T&S Solitaire Trio logo project): fanned cards over a gold
/// "T&S" on a rounded deep-green square. Used for the window icon and packaging icons.
pub fn logo_svg() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240">{LOGO_DEFS}<rect width="240" height="240" rx="52" fill="url(#lg-bg)"/><rect x="3" y="3" width="234" height="234" rx="49" fill="none" stroke="#E8C468" stroke-opacity=".35" stroke-width="2"/><g transform="translate(33 14) scale(0.725)">{}</g><path transform="translate(66.6 207) scale(0.5)" fill="url(#lg-gold)" filter="url(#lg-ts)" d="{TS_PATH}"/></svg>"##,
        logo_cards()
    )
}

/// The icon for `px` pixels: at small sizes the lettering would blur, so the cards
/// fill the square instead.
pub fn logo_icon_svg(px: u32) -> String {
    if px > 48 {
        return logo_svg();
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240">{LOGO_DEFS}<rect width="240" height="240" rx="48" fill="url(#lg-bg)"/><g transform="translate(-13 9) scale(1.108)">{}</g></svg>"##,
        logo_cards()
    )
}

/// The logo laid out in a row for the home header: cards, then "T&S" over
/// "SOLITAIRE TRIO", on a transparent background (580 x 185).
pub fn logo_lockup_svg() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 10 580 185">{LOGO_DEFS}<g>{}</g><path transform="translate(244 114) scale(1.2)" fill="url(#lg-gold)" filter="url(#lg-ts)" d="{TS_PATH}"/><text x="248" y="162" font-family="Readex Pro" font-weight="600" font-size="30" letter-spacing="4.2" fill="#FBF7EE">SOLITAIRE TRIO</text></svg>"##,
        logo_cards()
    )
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
    let px = rasterize(svg, w, h);
    let t = Texture2D::from_rgba8(w.max(1) as u16, h.max(1) as u16, &px);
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

impl CardSet {
    pub fn build(px_w: u32, face: Face, back_key: &str) -> CardSet {
        CardSet::upload(CardSet::raster(px_w, face, back_key))
    }

    /// Rasterise the 52 faces (in parallel), the back and the shadow. No GPU work,
    /// so it can run on a worker thread while the old set stays on screen.
    pub fn raster(px_w: u32, face: Face, back_key: &str) -> CardPixels {
        let px_h = (px_w as f32 * 1.4).round() as u32;
        let mut pixels: Vec<Vec<u8>> = vec![vec![]; 52];
        // the web has no threads: one after another
        #[cfg(target_arch = "wasm32")]
        for (c, slot) in pixels.iter_mut().enumerate() {
            let svg = face.svg(c as Card);
            *slot = rasterize(&svg, px_w, px_h);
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
                        let svg = face.svg(c);
                        *slot = rasterize(&svg, px_w, px_h);
                    }
                });
            }
        });
        let sw = (px_w as f32 * 330.0 / 250.0).round() as u32;
        let sh = (px_h as f32 * 430.0 / 350.0).round() as u32;
        let mut back = rasterize(&back_svg(back_key), px_w, px_h);
        // linen card stock (barely there on the easy-read faces)
        let press = if face == Face::Easy { 0.012 } else { 0.034 };
        for f in &mut pixels {
            crate::tex::linen(f, px_w as usize, press);
        }
        crate::tex::linen(&mut back, px_w as usize, 0.13);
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


/// The three games as foil-stamped cards for the home screen (300×400): dark lacquer,
/// an engraved gold frame, and each game's own layout of cards drawn as its emblem.
pub fn tile_svg(k: usize) -> String {
    let (hi, mid, lo) = [("#2c4f9e", "#13265c", "#070f2b"), ("#a83a3a", "#5c1420", "#25060d"), ("#1f7d63", "#0c4438", "#041c18")][k];
    let gold = |d: &str, w: f32, a: f32| format!(r##"<path d="{d}" fill="none" stroke="url(#g)" stroke-width="{w}" stroke-opacity="{a}" stroke-linejoin="round" stroke-linecap="round"/>"##);
    // a tiny playing card, engraved or solid gold
    let card = |x: f32, y: f32, w: f32, h: f32, solid: bool| {
        let fill = if solid { "url(#g)" } else { "url(#dark)" };
        format!(r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2.6" fill="{fill}" stroke="url(#g)" stroke-width="1.3"/>"##)
    };
    // light fanning out behind the emblem
    let rays = |cx: f32, cy: f32, r0: f32, r1: f32, n: usize| {
        (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let r1 = if i % 2 == 0 { r1 } else { r1 * 0.82 };
                gold(&format!("M{:.1} {:.1}L{:.1} {:.1}", cx + a.cos() * r0, cy + a.sin() * r0, cx + a.cos() * r1, cy + a.sin() * r1), 1.0, 0.34)
            })
            .collect::<String>()
    };
    let suit = |c: usize, x: f32, y: f32, size: f32| format!(r##"<path d="{}" transform="translate({} {}) scale({})" fill="url(#gs)"/>"##, suit_path(SUIT_KEYS[c]), x - size / 2.0, y - size / 2.0, size / 100.0);
    let art = match k {
        0 => {
            // a great spade over the seven columns
            let mut v = rays(150.0, 128.0, 66.0, 116.0, 40);
            v += &format!(r##"<circle cx="150" cy="128" r="60" fill="url(#dark)"/>{}{}"##, gold("M90 128a60 60 0 1 0 120 0a60 60 0 1 0 -120 0", 2.2, 1.0), gold("M96 128a54 54 0 1 0 108 0a54 54 0 1 0 -108 0", 0.9, 0.6));
            v += &suit(0, 150.0, 128.0, 74.0);
            for c in 0..7 {
                for r in 0..=c {
                    v += &card(50.0 + c as f32 * 29.0, 224.0 + r as f32 * 11.5, 25.0, 35.0, r == c);
                }
            }
            v
        }
        1 => {
            // seven rows of cards under the sun
            let mut v = rays(150.0, 98.0, 38.0, 74.0, 32);
            v += &format!(r##"<circle cx="150" cy="98" r="31" fill="url(#gs)"/>{}"##, gold("M114 98a36 36 0 1 0 72 0a36 36 0 1 0 -72 0", 1.0, 0.7));
            for r in 0..7 {
                for c in 0..=r {
                    v += &card(150.0 - (r + 1) as f32 * 15.0 + c as f32 * 30.0 + 1.5, 150.0 + r as f32 * 24.0, 27.0, 38.0, r == 6);
                }
            }
            v
        }
        _ => {
            // three peaks, ridge behind ridge, on their row of cards
            let mut v = format!(r##"<path d="M193 72a27 27 0 1 0 18 46a31 31 0 0 1 -18 -46z" fill="url(#gs)"/>"##);
            for (x, y) in [(70.0, 84.0), (104.0, 118.0), (92.0, 62.0), (238.0, 128.0), (142.0, 74.0), (60.0, 140.0)] {
                v += &format!(r##"<path d="M{x} {}l1.8 4.2 4.2 1.8 -4.2 1.8 -1.8 4.2 -1.8 -4.2 -4.2 -1.8 4.2 -1.8z" fill="url(#gs)"/>"##, y - 6.0);
            }
            for (x, top, half) in [(84.0, 196.0, 52.0), (216.0, 196.0, 52.0), (150.0, 142.0, 74.0)] {
                let base = 282.0;
                v += &format!(r##"<path d="M{x} {top}L{} {base}L{} {base}z" fill="url(#dark)"/>"##, x + half, x - half);
                let n = 6;
                for i in 0..n {
                    let f = i as f32 / n as f32;
                    let ty = top + (base - top) * f;
                    let hw = half * (1.0 - f);
                    v += &gold(&format!("M{} {base}L{x} {ty}L{} {base}", x - hw, x + hw), if i == 0 { 2.4 } else { 1.0 }, if i == 0 { 1.0 } else { 0.62 });
                }
                // snow
                let s = (base - top) * 0.24;
                let hw = half * 0.24;
                v += &format!(r##"<path d="M{x} {top}L{} {}L{} {}L{x} {}L{} {}L{} {}z" fill="url(#gs)"/>"##, x + hw, top + s, x + hw * 0.4, top + s * 0.78, top + s * 1.12, x - hw * 0.4, top + s * 0.78, x - hw, top + s);
            }
            for c in 0..10 {
                v += &card(46.0 + c as f32 * 21.0, 292.0, 19.0, 27.0, true);
            }
            v
        }
    };
    // corners: the game's mark, right way up at both ends
    let mark = match k {
        0 => suit(0, 0.0, 0.0, 19.0),
        1 => r##"<path d="M0 -9L10 8L-10 8z" fill="url(#gs)"/>"##.to_string(),
        _ => r##"<path d="M-11 8L-5 -3L-2 1L2 -9L11 8z" fill="url(#gs)"/>"##.to_string(),
    };
    let corners: String = [(37.0, 39.0, 0), (263.0, 39.0, 0), (37.0, 361.0, 180), (263.0, 361.0, 180)].iter().map(|(x, y, r)| format!(r##"<g transform="translate({x} {y}) rotate({r})">{mark}</g>"##)).collect();
    let frame = |i: f32, n: f32| format!("M{} {i}H{}L{} {}V{}L{} {}H{}L{i} {}V{}z", i + n, 300.0 - i - n, 300.0 - i, i + n, 400.0 - i - n, 300.0 - i - n, 400.0 - i, i + n, 400.0 - i - n, i + n);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<radialGradient id="bg" cx="0.5" cy="0.32" r="0.85"><stop offset="0" stop-color="{hi}"/><stop offset="0.5" stop-color="{mid}"/><stop offset="1" stop-color="{lo}"/></radialGradient>
<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="20" y1="10" x2="280" y2="390"><stop offset="0" stop-color="#fff0be"/><stop offset="0.22" stop-color="#e2b75c"/><stop offset="0.42" stop-color="#fbe3a0"/><stop offset="0.62" stop-color="#b98230"/><stop offset="0.82" stop-color="#f6d98f"/><stop offset="1" stop-color="#a8721f"/></linearGradient>
<linearGradient id="gs" x1="0" y1="0" x2="0.6" y2="1"><stop offset="0" stop-color="#fff3c9"/><stop offset="0.5" stop-color="#e6bb60"/><stop offset="1" stop-color="#b57c28"/></linearGradient>
<linearGradient id="dark" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{mid}"/><stop offset="1" stop-color="{lo}"/></linearGradient>
<linearGradient id="sheen" x1="0" y1="0" x2="1" y2="0.9"><stop offset="0" stop-color="#fff" stop-opacity="0.20"/><stop offset="0.34" stop-color="#fff" stop-opacity="0.03"/><stop offset="0.36" stop-color="#fff" stop-opacity="0"/></linearGradient>
</defs><rect x="1" y="1" width="298" height="398" rx="20" fill="url(#bg)"/>
<rect x="2.2" y="2.2" width="295.6" height="395.6" rx="19" fill="none" stroke="url(#g)" stroke-width="3"/>{}{}{art}{corners}
<rect x="3.5" y="3.5" width="293" height="393" rx="17.5" fill="url(#sheen)"/></svg>"##,
        gold(&frame(13.0, 42.0), 1.8, 1.0),
        gold(&frame(18.0, 42.0), 0.8, 0.6),
    )
}

#[cfg(test)]
mod icon_export {
    /// Writes the app icon as SVG plus raw RGBA at each packaging size into
    /// $ICON_OUT (then converted to PNG/ICO). Run: ICON_OUT=dir cargo test -- --ignored export_icons
    #[test]
    #[ignore]
    fn export_icons() {
        let dir = std::env::var("ICON_OUT").expect("ICON_OUT");
        std::fs::write(format!("{dir}/tstrio.svg"), super::logo_svg()).unwrap();
        for s in [16u32, 32, 48, 64, 128, 256, 512] {
            std::fs::write(format!("{dir}/{s}.rgba"), super::rasterize(&super::logo_icon_svg(s), s, s)).unwrap();
        }
    }
}

#[cfg(test)]
mod art_sheet {
    /// Writes a contact sheet of card faces, backs, felts and tiles as PNGs into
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
        for c in 0..52u8 {
            save(&format!("face-{c:02}"), &super::face_svg(c), 250, 350);
        }
        for c in [0u8, 10, 11, 12, 13 + 6, 26 + 12] {
            save(&format!("compact-{c:02}"), &super::face_svg_compact(c), 250, 350);
        }
        for b in super::BACKS.iter() {
            save(&format!("back-{}", b.key), &super::back_svg(b.key), 250, 350);
        }
        for f in super::FELTS.iter() {
            save(&format!("felt-{}", f.key), &super::felt_svg(f.key), 400, 400);
        }
        for k in 0..3 {
            save(&format!("tile-{k}"), &super::tile_svg(k), 400, 500);
        }
        save("logo", &super::logo_svg(), 480, 480);
        save("lockup", &super::logo_lockup_svg(), 1160, 370);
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

/// Names an SVG in art.bin (FNV-1a).
pub fn svg_key(svg: &str) -> u64 {
    svg.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// What the web build stores, at the largest size the game asks for on a tablet.
/// `true` = art-extra.bin, fetched after the game has started (other felts, and
/// the compact faces small screens use); the rest is in art.bin, loaded first.
pub fn prebuilt_list() -> Vec<(String, u32, u32, bool)> {
    let (cw, ch) = (300, 420);
    let mut v = vec![];
    for c in 0..52 {
        v.push((face_svg(c as Card), cw, ch, false));
        v.push((face_svg_compact(c as Card), cw, ch, true));
        v.push((face_svg_easy(c as Card), cw, ch, true));
    }
    for b in BACKS.iter() {
        v.push((back_svg(b.key), cw, ch, false));
    }
    v.push((shadow_svg(), (cw as f32 * 330.0 / 250.0).round() as u32, (ch as f32 * 430.0 / 350.0).round() as u32, false));
    for (i, f) in FELTS.iter().enumerate() {
        v.push((felt_svg(f.key), 512, 512, i > 0));
    }
    for k in 0..3 {
        v.push((tile_svg(k), 900, 1200, false));
    }
    v.push((logo_svg(), 256, 256, false));
    v.push((logo_lockup_svg(), 1160, 370, false));
    v.extend(crate::intro::art_list().into_iter().map(|(s, w, h)| (s, w, h, false)));
    v
}

#[cfg(target_arch = "wasm32")]
pub mod prebuilt {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        /// svg key -> (width, height, PNG bytes)
        static ART: RefCell<HashMap<u64, (u32, u32, Vec<u8>)>> = RefCell::new(HashMap::new());
    }

    /// Takes art.bin: repeated [key u64][width u32][height u32][length u32][PNG], little-endian.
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
    let at = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * sw as usize + x) * 4;
        let a = src[i + 3] as f32 / 255.0;
        [src[i] as f32 * a, src[i + 1] as f32 * a, src[i + 2] as f32 * a, a]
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
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for (y, yspan) in ys.iter().enumerate() {
        for (x, xspan) in xs.iter().enumerate() {
            let mut acc = [0f32; 4];
            for &(sy, wy) in yspan {
                for &(sx, wx) in xspan {
                    let p = at(sx, sy);
                    for c in 0..4 {
                        acc[c] += p[c] * wx * wy;
                    }
                }
            }
            let o = (y * dw as usize + x) * 4;
            let a = acc[3].clamp(0.0, 1.0);
            for c in 0..3 {
                out[o + c] = if a > 0.0 { (acc[c] / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
            }
            out[o + 3] = (a * 255.0).round() as u8;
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
