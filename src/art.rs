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
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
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
    UndoAll,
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
        Icon::UndoAll => r#"<path d="M7 14 2 9l5-5"/><path d="M12.5 14l-5-5 5-5"/><path d="M7.5 9H16a5.5 5.5 0 0 1 0 11h-4"/>"#,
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


/// The games' names as outlines at font size 100, in the logo's lettering (Playfair
/// Display Bold, SIL OFL 1.1): baseline at y = 0, each with the x of its middle.
const NAME_PATHS: [(&str, f32); 3] = [
    ("M68.9 -70.8V-68.9Q65.7 -68.2 62 -66.1Q58.4 -64 54.4 -59.3L35.6 -36.9L41.4 -45.2L65.2 -8.1Q66.6 -5.8 68.2 -4.4Q69.8 -3 72.4 -2V0Q68.9 -0.2 64.6 -0.2Q60.3 -0.3 56.8 -0.3Q54.7 -0.3 51.7 -0.2Q48.7 -0.2 44.1 0V-2Q48.2 -2.2 49 -3.1Q49.9 -4.1 48.3 -6.5L33.8 -30Q32.4 -32.3 31.3 -33.5Q30.2 -34.6 29.1 -35.1Q28 -35.5 26.2 -35.6V-37.7Q30.6 -37.8 34 -40.1Q37.5 -42.4 41.6 -47.1L47.5 -54.2Q51.3 -58.7 51.9 -62Q52.6 -65.2 50.6 -67Q48.7 -68.8 44.7 -68.9V-70.8Q47.2 -70.7 49.4 -70.7Q51.7 -70.6 54.1 -70.6Q56.6 -70.5 59.5 -70.5Q62.4 -70.5 64.8 -70.6Q67.1 -70.7 68.9 -70.8ZM34.3 -70.8V-68.8Q31.1 -68.7 29.5 -68.1Q27.8 -67.4 27.3 -65.7Q26.8 -63.9 26.8 -60.2V-10.6Q26.8 -7 27.3 -5.2Q27.9 -3.4 29.5 -2.8Q31.1 -2.2 34.3 -2V0Q31.6 -0.2 27.5 -0.2Q23.4 -0.3 19.2 -0.3Q14.4 -0.3 10.1 -0.2Q5.9 -0.2 3.4 0V-2Q6.6 -2.2 8.2 -2.8Q9.8 -3.4 10.3 -5.2Q10.9 -7 10.9 -10.6V-60.2Q10.9 -63.9 10.3 -65.7Q9.8 -67.4 8.2 -68.1Q6.5 -68.7 3.4 -68.8V-70.8Q5.9 -70.7 10.1 -70.6Q14.4 -70.5 19.2 -70.5Q23.4 -70.5 27.5 -70.6Q31.6 -70.7 34.3 -70.8ZM95.4 -78.3V-9.3Q95.4 -5.1 96.8 -3.6Q98.3 -2.1 101.8 -2.1V0Q99.9 -0.1 96.1 -0.2Q92.3 -0.4 88.4 -0.4Q84.5 -0.4 80.5 -0.2Q76.6 -0.1 74.6 0V-2.1Q78.1 -2.1 79.5 -3.6Q81 -5.1 81 -9.3V-66.3Q81 -70.8 79.6 -72.9Q78.3 -75.1 74.6 -75.1V-77.2Q77.8 -76.9 80.8 -76.9Q84.9 -76.9 88.6 -77.2Q92.3 -77.6 95.4 -78.3ZM132.1 -53.1Q139.4 -53.1 144.9 -50.4Q150.4 -47.7 153.5 -41.7Q156.6 -35.7 156.6 -25.8Q156.6 -15.9 153.5 -9.9Q150.4 -4 144.9 -1.3Q139.4 1.4 132.1 1.4Q125 1.4 119.5 -1.3Q113.9 -4 110.8 -9.9Q107.6 -15.9 107.6 -25.8Q107.6 -35.7 110.8 -41.7Q113.9 -47.7 119.5 -50.4Q125 -53.1 132.1 -53.1ZM132.1 -51.1Q128.1 -51.1 125.4 -45.2Q122.7 -39.2 122.7 -25.8Q122.7 -12.4 125.4 -6.5Q128.1 -0.6 132.1 -0.6Q136.2 -0.6 138.9 -6.5Q141.5 -12.4 141.5 -25.8Q141.5 -39.2 138.9 -45.2Q136.2 -51.1 132.1 -51.1ZM201.2 -53.1Q205.4 -53.1 208 -52Q210.7 -51 212.2 -49.2Q213.8 -47.3 214.6 -44.3Q215.3 -41.3 215.3 -36.2V-9.3Q215.3 -5.1 216.8 -3.6Q218.2 -2.1 221.7 -2.1V0Q219.8 -0.1 216 -0.2Q212.2 -0.4 208.5 -0.4Q204.7 -0.4 201 -0.2Q197.4 -0.1 195.5 0V-2.1Q198.5 -2.1 199.7 -3.6Q200.9 -5.1 200.9 -9.3V-40.4Q200.9 -42.9 200.4 -44.7Q199.9 -46.6 198.6 -47.7Q197.3 -48.7 194.7 -48.7Q192 -48.7 189.7 -47.2Q187.5 -45.7 186.1 -43.1Q184.8 -40.4 184.8 -37.1V-9.3Q184.8 -5.1 186 -3.6Q187.3 -2.1 190.2 -2.1V0Q188.4 -0.1 185 -0.2Q181.5 -0.4 177.8 -0.4Q174 -0.4 170 -0.2Q166 -0.1 164 0V-2.1Q167.5 -2.1 169 -3.6Q170.4 -5.1 170.4 -9.3V-40.8Q170.4 -45.3 169.1 -47.5Q167.7 -49.6 164 -49.6V-51.7Q167.2 -51.4 170.2 -51.4Q174.4 -51.4 178 -51.8Q181.7 -52.1 184.8 -52.8V-43.8Q187.3 -48.9 191.6 -51Q195.9 -53.1 201.2 -53.1ZM275.8 -78.3V-11Q275.8 -6.5 277.2 -4.3Q278.6 -2.2 282.2 -2.2V-0.1Q279.1 -0.4 276 -0.4Q271.8 -0.4 268.2 -0.1Q264.5 0.2 261.4 1V-66.3Q261.4 -70.8 260 -72.9Q258.7 -75.1 255 -75.1V-77.2Q258.2 -76.9 261.2 -76.9Q265.3 -76.9 269 -77.2Q272.7 -77.6 275.8 -78.3ZM250.3 -53.1Q254.7 -53.1 258.1 -51.7Q261.4 -50.2 263.3 -46.8L262.1 -45.7Q260.8 -48.1 258.7 -49.1Q256.5 -50.2 254.1 -50.2Q249 -50.2 246 -44.3Q243 -38.3 243.1 -25.9Q243.1 -17.4 244.2 -12.3Q245.4 -7.3 247.5 -5.1Q249.7 -2.9 252.5 -2.9Q255.9 -2.9 258.6 -5.6Q261.3 -8.3 261.5 -12.9L262 -9.4Q260.5 -4.1 257.1 -1.4Q253.8 1.4 248.4 1.4Q242.5 1.4 237.8 -1.5Q233.2 -4.4 230.6 -10.5Q228 -16.5 228 -26.1Q228 -35.2 230.9 -41.1Q233.8 -47.1 238.9 -50.1Q243.9 -53.1 250.3 -53.1ZM300.6 -77.5Q304.7 -77.5 307.2 -75.5Q309.7 -73.4 309.7 -69.8Q309.7 -66.2 307.2 -64.1Q304.7 -62.1 300.6 -62.1Q296.4 -62.1 294 -64.1Q291.5 -66.2 291.5 -69.8Q291.5 -73.4 294 -75.5Q296.4 -77.5 300.6 -77.5ZM308.4 -52.8V-9.3Q308.4 -5.1 309.9 -3.6Q311.3 -2.1 314.8 -2.1V0Q313 -0.1 309.2 -0.2Q305.4 -0.4 301.5 -0.4Q297.6 -0.4 293.6 -0.2Q289.6 -0.1 287.6 0V-2.1Q291.1 -2.1 292.6 -3.6Q294 -5.1 294 -9.3V-40.8Q294 -45.3 292.7 -47.5Q291.3 -49.6 287.6 -49.6V-51.7Q290.8 -51.4 293.8 -51.4Q298 -51.4 301.6 -51.8Q305.3 -52.1 308.4 -52.8ZM340.6 -78.3V-9.3Q340.6 -5.1 341.9 -3.6Q343.3 -2.1 346.6 -2.1V0Q344.7 -0.1 341.1 -0.2Q337.4 -0.4 333.6 -0.4Q329.7 -0.4 325.8 -0.2Q321.8 -0.1 319.8 0V-2.1Q323.3 -2.1 324.7 -3.6Q326.2 -5.1 326.2 -9.3V-66.3Q326.2 -70.8 324.8 -72.9Q323.5 -75.1 319.8 -75.1V-77.2Q323 -76.9 326 -76.9Q330.1 -76.9 333.8 -77.2Q337.5 -77.6 340.6 -78.3ZM373.2 -51.7V-49.7Q370.1 -49.1 367 -47.1Q363.9 -45.1 360.7 -42L353 -34L354 -35.9L371.1 -7.3Q372.2 -5.5 373.4 -4.1Q374.6 -2.7 376.3 -2.1V0Q374.8 -0.1 371.8 -0.2Q368.8 -0.4 365.8 -0.4Q362.1 -0.4 358.4 -0.2Q354.7 -0.1 352.9 0V-2.1Q354.9 -2.1 355.6 -3Q356.3 -4 355.4 -5.5L345.5 -23.4Q344.3 -25.3 343.2 -25.9Q342 -26.4 340.1 -26.5V-28.4Q342.2 -28.6 343.8 -29.1Q345.3 -29.6 346.6 -31L354.2 -38.4Q357.6 -41.6 357.6 -44.1Q357.6 -46.6 355.4 -48.1Q353.3 -49.6 349.8 -49.7V-51.7Q352.6 -51.6 355.9 -51.5Q359.2 -51.4 361.5 -51.4Q363.5 -51.4 365.7 -51.4Q368 -51.5 370 -51.6Q372 -51.6 373.2 -51.7ZM403.5 -53.1Q412.3 -53.1 417.3 -47.9Q422.3 -42.7 422.3 -30.9H389.4L389.2 -32.8H409.7Q409.8 -37.7 409.1 -41.9Q408.4 -46 406.9 -48.5Q405.4 -51 402.9 -51Q399.4 -51 397 -46.6Q394.5 -42.2 394 -32L394.3 -31.4Q394.2 -30.2 394.1 -28.9Q394.1 -27.6 394.1 -26.2Q394.1 -19.3 396 -15Q398 -10.7 401 -8.7Q404 -6.8 407.1 -6.8Q409.2 -6.8 411.4 -7.4Q413.7 -8.1 416 -9.8Q418.3 -11.6 420.3 -14.8L422.1 -14.2Q420.9 -10.4 418.3 -6.8Q415.7 -3.2 411.7 -0.9Q407.7 1.4 402.1 1.4Q395.3 1.4 390.1 -1.5Q384.9 -4.4 382 -10.3Q379 -16.2 379 -25.3Q379 -34.6 382.2 -40.8Q385.3 -47 390.9 -50Q396.4 -53.1 403.5 -53.1Z", 212.9),
    ("M3.4 -70.8Q5.9 -70.7 10.1 -70.6Q14.4 -70.5 18.6 -70.5Q23.4 -70.5 27.9 -70.6Q32.4 -70.7 34.3 -70.7Q48.2 -70.7 55.1 -65.2Q62 -59.7 62 -51Q62 -47.4 60.6 -43.5Q59.2 -39.5 55.9 -36.2Q52.5 -32.8 46.7 -30.7Q40.9 -28.6 32.1 -28.6H21.9V-30.6H31.1Q37 -30.6 40 -33.3Q43.1 -36 44.2 -40.4Q45.4 -44.8 45.4 -49.9Q45.4 -59.4 42.6 -64.1Q39.8 -68.8 33 -68.8Q29.1 -68.8 27.9 -67.1Q26.8 -65.4 26.8 -60.2V-11.2Q26.8 -7.3 27.6 -5.4Q28.4 -3.5 30.7 -2.9Q33 -2.3 37.5 -2.2V0Q34.4 -0.1 29.5 -0.2Q24.6 -0.3 19.2 -0.3Q14.9 -0.3 10.8 -0.2Q6.7 -0.1 3.4 0V-2Q6.6 -2.2 8.2 -2.8Q9.8 -3.4 10.3 -5.2Q10.9 -7 10.9 -10.6V-60.2Q10.9 -63.9 10.3 -65.7Q9.8 -67.4 8.2 -68.1Q6.5 -68.7 3.4 -68.8ZM116.6 -51.7V-49.7Q114.7 -49.2 113 -47.4Q111.3 -45.5 109.7 -41.1L95.6 -1.5L91.9 5.5L70.1 -44Q68.4 -47.9 66.7 -48.8Q65.1 -49.6 63.9 -49.6V-51.7Q67.2 -51.4 70.8 -51.3Q74.3 -51.1 77.6 -51.1Q81.7 -51.1 85.1 -51.3Q88.5 -51.5 91.5 -51.7V-49.6Q89.5 -49.6 87.7 -49.4Q86 -49.1 85.4 -48Q84.7 -46.8 85.9 -44L98.5 -13.6L97.6 -13L105 -33.7Q106.9 -39.1 106.6 -42.6Q106.3 -46 104.4 -47.7Q102.5 -49.5 99.2 -49.7V-51.7Q100.8 -51.6 102.5 -51.6Q104.2 -51.5 105.9 -51.4Q107.6 -51.4 108.9 -51.4Q110.9 -51.4 113.1 -51.5Q115.3 -51.6 116.6 -51.7ZM95.6 -1.5 91.8 9.2Q90.8 11.7 89.8 13.5Q88.7 15.2 87.4 16.3Q86 17.5 83.8 18.2Q81.6 18.8 78.7 18.8Q76.3 18.8 73.7 18Q71.2 17.2 69.5 15.4Q67.8 13.6 67.8 10.8Q67.8 7.7 70 5.9Q72.2 4 75.8 4Q79.1 4 81.2 5.6Q83.3 7.2 83.3 10.3Q83.3 12.3 82 14.1Q80.8 15.9 78.3 16.8Q78.8 16.9 79.5 16.9Q80.2 16.9 80.6 16.9Q83.6 16.9 85.9 15Q88.2 13.1 89.7 9L93.2 -1.3ZM155.2 -53.1Q158.4 -53.1 160.4 -51.8Q162.4 -50.4 163.4 -48.3Q164.3 -46.2 164.3 -43.9Q164.3 -40.2 162.2 -37.9Q160 -35.5 156.5 -35.5Q153 -35.5 151.1 -37.3Q149.1 -39 149.1 -41.9Q149.1 -44.7 150.4 -46.6Q151.6 -48.4 153.5 -49.7Q152.1 -50.1 150.7 -49.6Q148.8 -49.3 147.1 -48.1Q145.4 -46.8 144.2 -44.9Q143 -43.1 142.3 -40.9Q141.6 -38.8 141.6 -36.8V-10.3Q141.6 -5.5 144 -3.8Q146.3 -2.1 151 -2.1V0Q148.7 -0.1 144.3 -0.2Q139.9 -0.4 135.1 -0.4Q131.1 -0.4 127 -0.2Q122.9 -0.1 120.8 0V-2.1Q124.3 -2.1 125.8 -3.6Q127.2 -5.1 127.2 -9.3V-40.8Q127.2 -45.3 125.9 -47.5Q124.5 -49.6 120.8 -49.6V-51.7Q124 -51.4 127 -51.4Q131.2 -51.4 134.8 -51.8Q138.5 -52.1 141.6 -52.8V-43.5Q142.8 -46.2 144.8 -48.4Q146.8 -50.6 149.4 -51.9Q152 -53.1 155.2 -53.1ZM182.5 0.7Q178 0.7 175 -1Q172 -2.7 170.6 -5.6Q169.2 -8.4 169.2 -11.8Q169.2 -16.1 171.1 -18.8Q173.1 -21.5 176.2 -23.2Q179.3 -24.9 182.8 -26Q186.2 -27.1 189.4 -28.2Q192.5 -29.2 194.4 -30.6Q196.4 -32.1 196.4 -34.4V-42.2Q196.4 -44.8 195.6 -46.8Q194.7 -48.9 193 -50Q191.2 -51.1 188.4 -51.1Q186.4 -51.1 184.4 -50.6Q182.4 -50 181.1 -48.7Q183.9 -47.7 185.5 -45.7Q187 -43.6 187 -41Q187 -37.6 184.7 -35.6Q182.3 -33.6 179.1 -33.6Q175.5 -33.6 173.6 -35.9Q171.8 -38.1 171.8 -41.3Q171.8 -44.2 173.2 -46.1Q174.7 -48 177.3 -49.7Q180.1 -51.3 184 -52.2Q188 -53.1 192.6 -53.1Q197.2 -53.1 200.9 -52.2Q204.6 -51.2 207.1 -48.7Q209.4 -46.4 210.1 -43Q210.8 -39.7 210.8 -34.6V-7.4Q210.8 -4.9 211.3 -3.9Q211.8 -3 213 -3Q213.9 -3 214.7 -3.5Q215.6 -4 216.6 -4.7L217.6 -3Q215.5 -1.2 212.7 -0.3Q210 0.7 206.6 0.7Q202.9 0.7 200.7 -0.3Q198.5 -1.4 197.6 -3.2Q196.6 -5 196.6 -7.4Q194.2 -3.6 190.8 -1.5Q187.4 0.7 182.5 0.7ZM189.6 -5.7Q191.6 -5.7 193.3 -6.7Q194.9 -7.6 196.4 -9.8V-30.3Q195.5 -28.8 193.9 -27.6Q192.3 -26.4 190.5 -25.1Q188.7 -23.9 187 -22.4Q185.4 -20.9 184.4 -18.7Q183.4 -16.5 183.4 -13.4Q183.4 -9.5 185.1 -7.6Q186.8 -5.7 189.6 -5.7ZM258 -53.1Q262.2 -53.1 264.8 -52Q267.4 -51 269 -49.2Q270.6 -47.3 271.3 -44.3Q272 -41.2 272 -36.2V-9.3Q272 -5.1 273.3 -3.6Q274.6 -2.1 277.8 -2.1V0Q276 -0.1 272.3 -0.2Q268.7 -0.4 265.2 -0.4Q261.6 -0.4 258.1 -0.2Q254.6 -0.1 252.8 0V-2.1Q255.5 -2.1 256.5 -3.6Q257.6 -5.1 257.6 -9.3V-40.4Q257.6 -42.9 257.2 -44.7Q256.8 -46.6 255.7 -47.7Q254.5 -48.7 252.2 -48.7Q249.6 -48.7 247.4 -47.2Q245.2 -45.7 243.8 -43.1Q242.5 -40.4 242.5 -37.1V-9.3Q242.5 -5.1 243.6 -3.6Q244.7 -2.1 247.3 -2.1V0Q245.7 -0.1 242.3 -0.2Q239 -0.4 235.5 -0.4Q231.7 -0.4 227.7 -0.2Q223.7 -0.1 221.7 0V-2.1Q225.2 -2.1 226.7 -3.6Q228.1 -5.1 228.1 -9.3V-40.8Q228.1 -45.3 226.8 -47.5Q225.4 -49.6 221.7 -49.6V-51.7Q224.9 -51.4 227.9 -51.4Q232.1 -51.4 235.7 -51.8Q239.4 -52.1 242.5 -52.8V-43.8Q244.9 -48.8 249 -51Q253.1 -53.1 258 -53.1ZM288.1 -53.1Q292.3 -53.1 294.9 -52Q297.5 -51 299.1 -49.2Q300.7 -47.3 301.4 -44.3Q302.1 -41.2 302.1 -36.2V-9.3Q302.1 -5.1 303.6 -3.6Q305 -2.1 308.5 -2.1V0Q306.6 -0.1 302.8 -0.2Q299 -0.4 295.3 -0.4Q291.7 -0.4 288.2 -0.2Q284.7 -0.1 282.9 0V-2.1Q285.6 -2.1 286.6 -3.6Q287.7 -5.1 287.7 -9.3V-40.4Q287.7 -42.9 287.3 -44.7Q286.8 -46.6 285.5 -47.7Q284.3 -48.7 281.7 -48.7Q279.1 -48.7 276.9 -47.1Q274.7 -45.5 273.3 -42.8Q272 -40.1 271.9 -36.8L271.4 -42.9Q274.1 -48.9 278.5 -51Q283 -53.1 288.1 -53.1ZM326.4 -77.5Q330.5 -77.5 333 -75.5Q335.5 -73.4 335.5 -69.8Q335.5 -66.2 333 -64.1Q330.5 -62.1 326.4 -62.1Q322.2 -62.1 319.8 -64.1Q317.3 -66.2 317.3 -69.8Q317.3 -73.4 319.8 -75.5Q322.2 -77.5 326.4 -77.5ZM334.2 -52.8V-9.3Q334.2 -5.1 335.7 -3.6Q337.1 -2.1 340.6 -2.1V0Q338.8 -0.1 335 -0.2Q331.2 -0.4 327.3 -0.4Q323.4 -0.4 319.4 -0.2Q315.4 -0.1 313.4 0V-2.1Q316.9 -2.1 318.4 -3.6Q319.8 -5.1 319.8 -9.3V-40.8Q319.8 -45.3 318.5 -47.5Q317.1 -49.6 313.4 -49.6V-51.7Q316.6 -51.4 319.6 -51.4Q323.8 -51.4 327.4 -51.8Q331.1 -52.1 334.2 -52.8ZM395.3 -78.3V-11Q395.3 -6.5 396.7 -4.3Q398.1 -2.2 401.7 -2.2V-0.1Q398.6 -0.4 395.5 -0.4Q391.3 -0.4 387.7 -0.1Q384 0.2 380.9 1V-66.3Q380.9 -70.8 379.5 -72.9Q378.2 -75.1 374.5 -75.1V-77.2Q377.7 -76.9 380.7 -76.9Q384.8 -76.9 388.5 -77.2Q392.2 -77.6 395.3 -78.3ZM369.8 -53.1Q374.2 -53.1 377.6 -51.7Q380.9 -50.2 382.8 -46.8L381.6 -45.7Q380.3 -48.1 378.2 -49.1Q376 -50.2 373.6 -50.2Q368.5 -50.2 365.5 -44.3Q362.5 -38.3 362.6 -25.9Q362.6 -17.4 363.7 -12.3Q364.9 -7.3 367 -5.1Q369.2 -2.9 372 -2.9Q375.4 -2.9 378.1 -5.6Q380.8 -8.3 381 -12.9L381.5 -9.4Q380 -4.1 376.6 -1.4Q373.3 1.4 367.9 1.4Q362 1.4 357.3 -1.5Q352.7 -4.4 350.1 -10.5Q347.5 -16.5 347.5 -26.1Q347.5 -35.2 350.4 -41.1Q353.3 -47.1 358.4 -50.1Q363.4 -53.1 369.8 -53.1Z", 202.6),
    ("M64.2 -70.8Q63.8 -65.7 63.7 -61Q63.5 -56.3 63.5 -53.8Q63.5 -51.6 63.6 -49.6Q63.7 -47.6 63.8 -46.2H61.5Q59.9 -54.6 57.4 -59.5Q55 -64.4 51.6 -66.4Q48.2 -68.5 43.6 -68.5H41.3V-11.4Q41.3 -7.4 42.1 -5.4Q43 -3.4 45.3 -2.7Q47.6 -2.1 52 -2V0Q48.9 -0.1 43.7 -0.2Q38.6 -0.3 33 -0.3Q27.5 -0.3 22.6 -0.2Q17.7 -0.1 14.7 0V-2Q19.2 -2.1 21.5 -2.7Q23.8 -3.4 24.6 -5.4Q25.4 -7.4 25.4 -11.4V-68.5H23.2Q18.6 -68.5 15.2 -66.4Q11.8 -64.4 9.4 -59.5Q7 -54.7 5.2 -46.2H2.9Q3.1 -47.6 3.2 -49.6Q3.2 -51.6 3.2 -53.8Q3.2 -56.3 3.1 -61Q2.9 -65.7 2.5 -70.8Q7.1 -70.7 12.6 -70.6Q18 -70.5 23.5 -70.5Q29 -70.5 33.4 -70.5Q37.9 -70.5 43.4 -70.5Q48.8 -70.5 54.3 -70.6Q59.8 -70.7 64.2 -70.8ZM104.8 -53.1Q108 -53.1 110 -51.8Q112 -50.4 113 -48.3Q113.9 -46.2 113.9 -43.9Q113.9 -40.2 111.8 -37.9Q109.6 -35.5 106.1 -35.5Q102.6 -35.5 100.7 -37.3Q98.7 -39 98.7 -41.9Q98.7 -44.7 100 -46.6Q101.2 -48.4 103.1 -49.7Q101.7 -50.1 100.3 -49.6Q98.4 -49.3 96.7 -48.1Q95 -46.8 93.8 -44.9Q92.6 -43.1 91.9 -40.9Q91.2 -38.8 91.2 -36.8V-10.3Q91.2 -5.5 93.6 -3.8Q95.9 -2.1 100.6 -2.1V0Q98.3 -0.1 93.9 -0.2Q89.5 -0.4 84.7 -0.4Q80.7 -0.4 76.6 -0.2Q72.5 -0.1 70.4 0V-2.1Q73.9 -2.1 75.4 -3.6Q76.8 -5.1 76.8 -9.3V-40.8Q76.8 -45.3 75.5 -47.5Q74.1 -49.6 70.4 -49.6V-51.7Q73.6 -51.4 76.6 -51.4Q80.8 -51.4 84.4 -51.8Q88.1 -52.1 91.2 -52.8V-43.5Q92.4 -46.2 94.4 -48.4Q96.4 -50.6 99 -51.9Q101.6 -53.1 104.8 -53.1ZM131.3 -77.5Q135.4 -77.5 137.9 -75.5Q140.4 -73.4 140.4 -69.8Q140.4 -66.2 137.9 -64.1Q135.4 -62.1 131.3 -62.1Q127.1 -62.1 124.7 -64.1Q122.2 -66.2 122.2 -69.8Q122.2 -73.4 124.7 -75.5Q127.1 -77.5 131.3 -77.5ZM139.1 -52.8V-9.3Q139.1 -5.1 140.6 -3.6Q142 -2.1 145.5 -2.1V0Q143.7 -0.1 139.9 -0.2Q136.1 -0.4 132.2 -0.4Q128.3 -0.4 124.3 -0.2Q120.3 -0.1 118.3 0V-2.1Q121.8 -2.1 123.3 -3.6Q124.7 -5.1 124.7 -9.3V-40.8Q124.7 -45.3 123.4 -47.5Q122 -49.6 118.3 -49.6V-51.7Q121.5 -51.4 124.5 -51.4Q128.7 -51.4 132.3 -51.8Q136 -52.1 139.1 -52.8ZM152 -70.8Q154.5 -70.7 158.7 -70.6Q163 -70.5 167.2 -70.5Q172 -70.5 176.5 -70.6Q181 -70.7 182.9 -70.7Q196.8 -70.7 203.7 -65.2Q210.6 -59.7 210.6 -51Q210.6 -47.4 209.2 -43.5Q207.8 -39.5 204.5 -36.2Q201.1 -32.8 195.3 -30.7Q189.5 -28.6 180.7 -28.6H170.5V-30.6H179.7Q185.6 -30.6 188.6 -33.3Q191.7 -36 192.8 -40.4Q194 -44.8 194 -49.9Q194 -59.4 191.2 -64.1Q188.4 -68.8 181.6 -68.8Q177.7 -68.8 176.5 -67.1Q175.4 -65.4 175.4 -60.2V-11.2Q175.4 -7.3 176.2 -5.4Q177 -3.5 179.3 -2.9Q181.6 -2.3 186.1 -2.2V0Q183 -0.1 178.1 -0.2Q173.2 -0.3 167.8 -0.3Q163.5 -0.3 159.4 -0.2Q155.3 -0.1 152 0V-2Q155.2 -2.2 156.8 -2.8Q158.4 -3.4 158.9 -5.2Q159.5 -7 159.5 -10.6V-60.2Q159.5 -63.9 158.9 -65.7Q158.4 -67.4 156.8 -68.1Q155.1 -68.7 152 -68.8ZM240.5 -53.1Q249.3 -53.1 254.3 -47.9Q259.3 -42.7 259.3 -30.9H226.4L226.2 -32.8H246.7Q246.8 -37.7 246.1 -41.9Q245.4 -46 243.9 -48.5Q242.4 -51 239.9 -51Q236.4 -51 234 -46.6Q231.5 -42.2 231 -32L231.3 -31.4Q231.2 -30.2 231.1 -28.9Q231.1 -27.6 231.1 -26.2Q231.1 -19.3 233 -15Q235 -10.7 238 -8.7Q241 -6.8 244.1 -6.8Q246.2 -6.8 248.4 -7.4Q250.7 -8.1 253 -9.8Q255.3 -11.6 257.3 -14.8L259.1 -14.2Q257.9 -10.4 255.3 -6.8Q252.7 -3.2 248.7 -0.9Q244.7 1.4 239.1 1.4Q232.3 1.4 227.1 -1.5Q221.9 -4.4 219 -10.3Q216 -16.2 216 -25.3Q216 -34.6 219.2 -40.8Q222.3 -47 227.9 -50Q233.4 -53.1 240.5 -53.1ZM280.1 0.7Q275.6 0.7 272.6 -1Q269.6 -2.7 268.2 -5.6Q266.8 -8.4 266.8 -11.8Q266.8 -16.1 268.7 -18.8Q270.7 -21.5 273.8 -23.2Q276.9 -24.9 280.4 -26Q283.8 -27.1 287 -28.2Q290.1 -29.2 292 -30.6Q294 -32.1 294 -34.4V-42.2Q294 -44.8 293.2 -46.8Q292.3 -48.9 290.6 -50Q288.8 -51.1 286 -51.1Q284 -51.1 282 -50.6Q280 -50 278.7 -48.7Q281.5 -47.7 283.1 -45.7Q284.6 -43.6 284.6 -41Q284.6 -37.6 282.3 -35.6Q279.9 -33.6 276.7 -33.6Q273.1 -33.6 271.2 -35.9Q269.4 -38.1 269.4 -41.3Q269.4 -44.2 270.8 -46.1Q272.3 -48 274.9 -49.7Q277.7 -51.3 281.6 -52.2Q285.6 -53.1 290.2 -53.1Q294.8 -53.1 298.5 -52.2Q302.2 -51.2 304.7 -48.7Q307 -46.4 307.7 -43Q308.4 -39.7 308.4 -34.6V-7.4Q308.4 -4.9 308.9 -3.9Q309.4 -3 310.6 -3Q311.5 -3 312.3 -3.5Q313.2 -4 314.2 -4.7L315.2 -3Q313.1 -1.2 310.3 -0.3Q307.6 0.7 304.2 0.7Q300.5 0.7 298.3 -0.3Q296.1 -1.4 295.2 -3.2Q294.2 -5 294.2 -7.4Q291.8 -3.6 288.4 -1.5Q285 0.7 280.1 0.7ZM287.2 -5.7Q289.2 -5.7 290.9 -6.7Q292.5 -7.6 294 -9.8V-30.3Q293.1 -28.8 291.5 -27.6Q289.9 -26.4 288.1 -25.1Q286.3 -23.9 284.6 -22.4Q283 -20.9 282 -18.7Q281 -16.5 281 -13.4Q281 -9.5 282.7 -7.6Q284.4 -5.7 287.2 -5.7ZM339.6 -78.3V-9.3Q339.6 -5.1 340.9 -3.6Q342.3 -2.1 345.6 -2.1V0Q343.7 -0.1 340.1 -0.2Q336.4 -0.4 332.6 -0.4Q328.7 -0.4 324.8 -0.2Q320.8 -0.1 318.8 0V-2.1Q322.3 -2.1 323.7 -3.6Q325.2 -5.1 325.2 -9.3V-66.3Q325.2 -70.8 323.8 -72.9Q322.5 -75.1 318.8 -75.1V-77.2Q322 -76.9 325 -76.9Q329.1 -76.9 332.8 -77.2Q336.5 -77.6 339.6 -78.3ZM372.2 -51.7V-49.7Q369.1 -49.1 366 -47.1Q362.9 -45.1 359.7 -42L352 -34L353 -35.9L370.1 -7.3Q371.2 -5.5 372.4 -4.1Q373.6 -2.7 375.3 -2.1V0Q373.8 -0.1 370.8 -0.2Q367.8 -0.4 364.8 -0.4Q361.1 -0.4 357.4 -0.2Q353.7 -0.1 351.9 0V-2.1Q353.9 -2.1 354.6 -3Q355.3 -4 354.4 -5.5L344.5 -23.4Q343.3 -25.3 342.2 -25.9Q341 -26.4 339.1 -26.5V-28.4Q341.2 -28.6 342.8 -29.1Q344.3 -29.6 345.6 -31L353.2 -38.4Q356.6 -41.6 356.6 -44.1Q356.6 -46.6 354.4 -48.1Q352.3 -49.6 348.8 -49.7V-51.7Q351.6 -51.6 354.9 -51.5Q358.2 -51.4 360.5 -51.4Q362.5 -51.4 364.7 -51.4Q367 -51.5 369 -51.6Q371 -51.6 372.2 -51.7ZM398.8 -53.1Q403 -53.1 406.1 -52Q409.3 -51 410.7 -50Q414.1 -47.7 414.9 -53H417Q416.8 -50.2 416.7 -46.2Q416.6 -42.1 416.6 -35.4H414.5Q414 -39.1 412.6 -42.7Q411.2 -46.3 408.6 -48.6Q405.9 -50.9 401.7 -50.9Q398.8 -50.9 396.8 -49.3Q394.8 -47.6 394.8 -44.5Q394.8 -41.5 396.6 -39.2Q398.4 -37 401.3 -34.9Q404.1 -32.9 407.2 -30.6Q410.5 -28.1 413.2 -25.7Q415.9 -23.2 417.5 -20.3Q419.1 -17.4 419.1 -13.4Q419.1 -8.9 416.5 -5.6Q413.9 -2.2 409.6 -0.4Q405.4 1.4 400.2 1.4Q397.2 1.4 394.8 0.8Q392.5 0.2 390.8 -0.7Q389.5 -1.3 388.4 -1.9Q387.2 -2.4 386.2 -2.8Q385.2 -3.1 384.4 -2.1Q383.7 -1.1 383.3 0.7H381.2Q381.4 -2.5 381.5 -7.1Q381.6 -11.7 381.6 -19.3H383.7Q384.3 -13.9 385.9 -9.7Q387.5 -5.6 390.3 -3.2Q393 -0.9 397.2 -0.9Q398.9 -0.9 400.5 -1.6Q402.1 -2.3 403.2 -3.9Q404.2 -5.5 404.2 -8Q404.2 -12.4 401.4 -15.3Q398.5 -18.2 394.1 -21.6Q390.9 -24.2 388 -26.8Q385.2 -29.3 383.4 -32.3Q381.6 -35.4 381.6 -39.3Q381.6 -43.8 384 -46.9Q386.4 -50 390.3 -51.6Q394.3 -53.1 398.8 -53.1Z", 210.8),
];

/// The three games as foil-stamped cards for the home screen (300×400): dark lacquer,
/// an engraved gold frame, the game's name, and each game's own layout of cards drawn as its emblem.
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
            let mut v = rays(150.0, 128.0, 66.0, 98.0, 40);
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
    // the name across the top, with the emblem drawn a little smaller below it
    let (name, mid_x) = NAME_PATHS[k];
    let name = format!(r##"<path d="{name}" transform="translate({} 59) scale(0.44)" fill="url(#gs)"/>"##, 150.0 - mid_x * 0.44);
    let art = format!(r##"<g transform="translate(12 42) scale(0.92)">{art}</g>{name}"##);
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
