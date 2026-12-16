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
    let f = felt_by_key(key);
    format!(
        r##"<svg viewBox="0 0 400 400" xmlns="http://www.w3.org/2000/svg"><defs><radialGradient id="f" cx="200" cy="120" r="400" gradientTransform="translate(200 120) scale(1.2 .9) translate(-200 -120)" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="{}"/><stop offset=".45" stop-color="{}"/><stop offset="1" stop-color="{}"/></radialGradient><radialGradient id="v" cx=".5" cy=".5" r=".75"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".44"/></radialGradient><filter id="n" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="1.1" numOctaves="2" seed="7" stitchTiles="stitch"/><feColorMatrix type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 .09 0"/></filter><filter id="n2" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="1.1" numOctaves="2" seed="3" stitchTiles="stitch"/><feColorMatrix type="matrix" values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 .06 0"/></filter></defs><rect width="400" height="400" fill="url(#f)"/><rect width="400" height="400" filter="url(#n)"/><rect width="400" height="400" filter="url(#n2)"/><rect width="400" height="400" fill="url(#v)"/></svg>"##,
        f.stops[0], f.stops[1], f.stops[2]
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

/// The three fanned cards of the T&S logo (spade, diamond, heart), in a 240 x 200 box.
/// The three game scenes inside the logo's cards, drawn for a window at
/// x -37..37, y -55..41: Klondike's icy peaks, Pyramid's desert, TriPeaks' hills.
const LOGO_SCENES: [&str; 3] = [
    r##"<rect x="-40" y="-58" width="80" height="102" fill="url(#lg-sk0)"/><path d="M-40 -30C-15 -44 10 -20 40 -36L40 -26C10 -10 -15 -34 -40 -20Z" fill="#6dffd2" opacity=".45"/><g fill="#fff"><circle cx="-26" cy="-46" r="1"/><circle cx="-6" cy="-50" r=".8"/><circle cx="22" cy="-46" r="1.1"/><circle cx="30" cy="-20" r=".7"/></g><path d="M-40 16L-22 -10L-12 2L2 -24L18 0L26 -8L40 10L40 44L-40 44Z" fill="url(#lg-snow)"/><path d="M2 -24L18 0L10 -2L6 8L2 -2ZM-22 -10L-12 2L-17 1ZM26 -8L40 10L32 6Z" fill="#7fb6e2" opacity=".75"/><path d="M2 -24L-4 -12L0 -14L2 -8Z" fill="#fff"/><rect x="-40" y="16" width="80" height="28" fill="url(#lg-ice)"/><rect x="-40" y="16" width="80" height="1.5" fill="#fff" opacity=".5"/><path d="M-30 24h20M6 28h22M-20 35h14" stroke="#e0f4ff" stroke-width="1.6" stroke-linecap="round" opacity=".7"/>"##,
    r##"<rect x="-40" y="-58" width="80" height="102" fill="url(#lg-sk1)"/><circle cx="18" cy="-34" r="16" fill="#fff1c4" opacity=".3"/><circle cx="18" cy="-34" r="8.5" fill="#fff4d0"/><path d="M-40 10C-20 4 0 12 20 6C30 3 36 6 40 4L40 44L-40 44Z" fill="#e8913a"/><path d="M0 -26L30 22L-30 22Z" fill="url(#lg-py)"/><path d="M0 -26L30 22L0 22Z" fill="#a85a12" opacity=".45"/><path d="M0 -26L-30 22L-26 22L0 -21Z" fill="#fff4cf" opacity=".5"/><g stroke="#9a5410" stroke-width=".9" opacity=".55"><path d="M-8.8 -12H8.8M-16.2 0H16.2M-23.7 12H23.7M-4 -12V0M5 0V12M-11 0V12M-2 12V22M12 12V22M-17 12V22"/></g><path d="M-40 22C-15 16 10 26 40 18L40 44L-40 44Z" fill="#c8661c"/><path d="M-40 34C-10 28 15 38 40 30L40 44L-40 44Z" fill="#9c4a14"/><path d="M-27 23q2 -14 -1 -24" stroke="#5a2a0c" stroke-width="2.2" fill="none"/><path d="M-28 -1q-8 0 -12 5q6 -3 12 -3zM-28 -1q8 -1 12 4q-6 -2 -12 -2zM-28 -2q-3 -7 -10 -8q5 4 9 9zM-27 -2q3 -7 10 -7q-5 4 -9 8z" fill="#5a2a0c"/>"##,
    r##"<rect x="-40" y="-58" width="80" height="102" fill="url(#lg-sk2)"/><path d="M-40 -38C-12 -52 12 -28 40 -44L40 -36C12 -20 -12 -44 -40 -30Z" fill="#b8ff7a" opacity=".4"/><path d="M-44 20L-21 -12L2 20Z" fill="url(#lg-gr)"/><path d="M-21 -12L2 20L-14 20Z" fill="#145a28" opacity=".5"/><path d="M-2 20L21 -8L44 20Z" fill="url(#lg-gr)"/><path d="M21 -8L44 20L28 20Z" fill="#145a28" opacity=".5"/><path d="M-25 24L0 -34L25 24Z" fill="url(#lg-gr)"/><path d="M0 -34L25 24L7 24Z" fill="#145a28" opacity=".5"/><path d="M0 -34L7 -18L3 -20L0 -14L-3 -21L-7 -18Z" fill="#fff"/><path d="M-21 -12L-16 -5L-19 -6L-22 -3L-24 -7L-26 -6ZM21 -8L25 -2L22 -3L20 0L18 -3L16 -2Z" fill="#fff"/><rect x="-40" y="20" width="80" height="24" fill="#1d7a37"/><path d="M-6 44C0 36 -8 30 3 21L9 21C0 30 8 36 2 44Z" fill="#5cc3ea"/><g fill="#0f4a22"><path d="M-31 34l4 -12l4 12z"/><path d="M22 36l4 -12l4 12z"/><path d="M-19 40l3 -9l3 9z"/><path d="M14 42l3 -9l3 9z"/></g>"##,
];

/// Small suit marks under each logo scene: spade, diamond, heart.
const LOGO_SUITS: [&str; 3] = [
    r##"<path d="M0 -8 C-10 0 -8 6 -2 4 L-4 9 L4 9 L2 4 C8 6 10 0 0 -8 Z" fill="#1b2233"/>"##,
    r##"<path d="M0 -9 L7 0 L0 9 L-7 0 Z" fill="#C8453B"/>"##,
    r##"<path d="M0 6 C-10 -2 -8 -10 0 -4 C8 -10 10 -2 0 6 Z" fill="#C8453B"/>"##,
];

/// One logo card (centred on 0,0; 92 x 130): paper, a game's scene in a
/// gold-framed window and its suit below. 0 Klondike, 1 Pyramid, 2 TriPeaks.
fn logo_card(i: usize, shadow: bool) -> String {
    let ds = if shadow { r#" filter="url(#lg-ds)""# } else { "" };
    format!(
        r##"<rect x="-46" y="-65" width="92" height="130" rx="12" fill="url(#lg-card)" stroke="url(#lg-gold)" stroke-width="3"{ds}/><g clip-path="url(#lg-win)">{}<rect x="-40" y="-58" width="80" height="50" fill="url(#lg-gloss)"/></g><rect x="-37" y="-55" width="74" height="96" rx="7" fill="none" stroke="url(#lg-gold)" stroke-width="2"/><g transform="translate(0 53) scale(.62)">{}</g>"##,
        LOGO_SCENES[i], LOGO_SUITS[[0, 2, 1][i]]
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
const LOGO_DEFS: &str = r##"<defs><linearGradient id="lg-card" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFDF8"/><stop offset="1" stop-color="#EDE3CC"/></linearGradient><linearGradient id="lg-gold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF0BE"/><stop offset=".45" stop-color="#EBC86C"/><stop offset="1" stop-color="#B07F2A"/></linearGradient><radialGradient id="lg-bg" cx=".5" cy=".38" r=".75"><stop offset="0" stop-color="#1A5A49"/><stop offset="1" stop-color="#0A2C23"/></radialGradient><clipPath id="lg-win"><rect x="-37" y="-55" width="74" height="96" rx="7"/></clipPath><linearGradient id="lg-gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><linearGradient id="lg-sk0" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0b2a66"/><stop offset=".55" stop-color="#2f7fd0"/><stop offset="1" stop-color="#a9dcff"/></linearGradient><linearGradient id="lg-snow" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#a9d6f3"/></linearGradient><linearGradient id="lg-ice" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7cc6ee"/><stop offset="1" stop-color="#2b7fc0"/></linearGradient><linearGradient id="lg-sk1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b8361a"/><stop offset=".5" stop-color="#f27a1f"/><stop offset="1" stop-color="#ffd98a"/></linearGradient><linearGradient id="lg-py" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffe08a"/><stop offset="1" stop-color="#d98a1c"/></linearGradient><linearGradient id="lg-sk2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0a3d3a"/><stop offset=".5" stop-color="#1f9c7a"/><stop offset="1" stop-color="#b9f0c9"/></linearGradient><linearGradient id="lg-gr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4fc463"/><stop offset="1" stop-color="#1c6e33"/></linearGradient><filter id="lg-ds" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="3" stdDeviation="3.5" flood-color="#000" flood-opacity=".35"/></filter><filter id="lg-ts" x="-10%" y="-20%" width="120%" height="150%"><feDropShadow dx="0" dy="2" stdDeviation="1.5" flood-color="#000" flood-opacity=".4"/></filter></defs>"##;

/// The T&S app icon (from the T&S Solitaire Trio logo project): fanned cards over a gold
/// "T&S" on a rounded deep-green square. Used for the window icon and packaging icons.
pub fn logo_svg() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240">{LOGO_DEFS}<rect width="240" height="240" rx="52" fill="url(#lg-bg)"/><rect x="3" y="3" width="234" height="234" rx="49" fill="none" stroke="#E8C468" stroke-opacity=".35" stroke-width="2"/><g transform="translate(45 34) scale(0.625)">{}</g><path transform="translate(77.3 197) scale(0.4)" fill="url(#lg-gold)" filter="url(#lg-ts)" d="{TS_PATH}"/></svg>"##,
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
        Icon::ChevD => r#"<path d="M5 9l7 7 7-7"/>"#,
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

/// A card set's pictures as plain pixels: made on any thread, uploaded on the main one.
pub struct CardPixels {
    px_w: u32,
    px_h: u32,
    compact: bool,
    back_key: String,
    faces: Vec<Vec<u8>>,
    back: Vec<u8>,
    shadow: (u32, u32, Vec<u8>),
}

impl CardSet {
    pub fn build(px_w: u32, compact: bool, back_key: &str) -> CardSet {
        CardSet::upload(CardSet::raster(px_w, compact, back_key))
    }

    /// Rasterise the 52 faces (in parallel), the back and the shadow. No GPU work,
    /// so it can run on a worker thread while the old set stays on screen.
    pub fn raster(px_w: u32, compact: bool, back_key: &str) -> CardPixels {
        let px_h = (px_w as f32 * 1.4).round() as u32;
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
        let sw = (px_w as f32 * 330.0 / 250.0).round() as u32;
        let sh = (px_h as f32 * 430.0 / 350.0).round() as u32;
        CardPixels {
            px_w,
            px_h,
            compact,
            back_key: back_key.to_string(),
            faces: pixels,
            back: rasterize(&back_svg(back_key), px_w, px_h),
            shadow: (sw, sh, rasterize(&shadow_svg(), sw, sh)),
        }
    }

    /// Turn rasterised pixels into textures (main thread).
    pub fn upload(p: CardPixels) -> CardSet {
        let tex = |w: u32, h: u32, px: &[u8]| {
            let t = Texture2D::from_rgba8(w.max(1) as u16, h.max(1) as u16, px);
            t.set_filter(FilterMode::Linear);
            t
        };
        CardSet {
            px_w: p.px_w,
            compact: p.compact,
            faces: p.faces.iter().map(|f| tex(p.px_w, p.px_h, f)).collect(),
            back: tex(p.px_w, p.px_h, &p.back),
            shadow: tex(p.shadow.0, p.shadow.1, &p.shadow.2),
            back_key: p.back_key,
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
            r##"<g transform="translate({x} {y}) rotate({rot})"><rect x="-34" y="-96" width="68" height="96" rx="7" fill="url(#tc)" stroke="#c9bfa8" stroke-width="1.5" filter="url(#tds)"/><rect x="-31" y="-93" width="62" height="90" rx="5" fill="none" stroke="#d9b65e" stroke-opacity=".6" stroke-width=".8"/><g transform="translate(-17 -66) scale(0.34)"><path d="{d}" fill="{col}"/></g><g transform="translate(-27 -90) scale(0.12)"><path d="{d}" fill="{col}"/></g></g>"##
        )
    };
    match k {
        0 => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#06245e"/><stop offset="0.5" stop-color="#1d6fc4"/><stop offset="1" stop-color="#9fdcff"/></linearGradient>
<linearGradient id="a" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#6dffd2" stop-opacity="0"/><stop offset="0.5" stop-color="#6dffd2" stop-opacity="0.55"/><stop offset="1" stop-color="#9b8cff" stop-opacity="0"/></linearGradient>
<linearGradient id="m" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#a9d6f3"/></linearGradient>
<linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7cc6ee"/><stop offset="1" stop-color="#2b7fc0"/></linearGradient><linearGradient id="tc" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ece4d2"/></linearGradient><filter id="tds" x="-40%" y="-40%" width="180%" height="180%"><feDropShadow dx="2" dy="4" stdDeviation="4" flood-color="#04163a" flood-opacity=".45"/></filter><filter id="blur6" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter><filter id="blur2" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="2"/></filter><radialGradient id="vg" cx=".5" cy=".45" r=".8"><stop offset=".6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".35"/></radialGradient><linearGradient id="far" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8fb6e6"/><stop offset="1" stop-color="#4f86c6"/></linearGradient></defs>
<rect width="300" height="400" fill="url(#s)"/>
<g fill="#fff" opacity="0.8"><circle cx="30" cy="40" r="1.6"/><circle cx="80" cy="22" r="1.2"/><circle cx="140" cy="48" r="1.5"/><circle cx="210" cy="30" r="1.3"/><circle cx="262" cy="58" r="1.7"/><circle cx="180" cy="80" r="1"/></g>
<path d="M-20 120 C 60 60 150 160 320 80 L320 120 C 170 190 70 100 -20 160Z" fill="url(#a)" filter="url(#blur6)"/><path d="M-20 120 C 60 60 150 160 320 80 L320 120 C 170 190 70 100 -20 160Z" fill="url(#a)" opacity=".7"/>
<g fill="#fff"><path d="M210 30l1.2 4 4 1.2-4 1.2-1.2 4-1.2-4-4-1.2 4-1.2z"/><path d="M62 70l1 3 3 1-3 1-1 3-1-3-3-1 3-1z"/></g>
<path d="M0 230 L40 190 L70 215 L110 175 L140 205 L190 160 L230 200 L270 170 L300 195 L300 300 L0 300Z" fill="url(#far)" opacity=".75"/>
<path d="M-20 150 C 90 110 180 190 320 130 L320 150 C 180 205 90 140 -20 180Z" fill="url(#a)" opacity="0.6"/>
<path d="M0 270 L60 170 L95 220 L150 130 L205 215 L240 175 L300 250 L300 400 L0 400Z" fill="url(#m)"/>
<path d="M150 130 L205 215 L175 205 L160 240 L150 200Z M60 170 L95 220 L75 215Z M240 175 L300 250 L265 230Z" fill="#8cc4ea" opacity="0.7"/>
<path d="M150 130 L132 168 L141 163 L146 178 L152 160 L162 166Z M60 170 L50 188 L58 185 L62 194Z M240 175 L231 190 L238 188 L242 196Z" fill="#ffffff"/>
<path d="M150 130 L118 192 M150 130 L170 182 M60 170 L42 205 M240 175 L258 205" stroke="#6fa6d6" stroke-width="1.2" opacity=".5" fill="none"/>
<path d="M0 270 L60 170 L95 220 L150 130 L205 215 L240 175 L300 250" fill="none" stroke="#ffffff" stroke-width="1.5" stroke-opacity=".8"/>
<rect y="285" width="300" height="115" fill="url(#l)"/>
<path d="M0 285 L60 200 L95 245 L150 170 L205 240 L240 205 L300 275 L300 285Z" fill="#cfeaff" opacity=".25" transform="matrix(1 0 0 -0.45 0 413)"/>
<rect y="285" width="300" height="5" fill="#ffffff" opacity=".35"/>
<path d="M20 305h90M150 318h120M40 340h70M170 352h90" stroke="#d8f1ff" stroke-width="3" stroke-linecap="round" opacity="0.6"/>
<ellipse cx="150" cy="345" rx="95" ry="12" fill="#0b3d73" opacity=".35" filter="url(#blur6)"/>
{}{}{}<rect width="300" height="400" fill="url(#vg)"/></svg>"##,
            card(118.0, 330.0, -20.0, 0, false),
            card(150.0, 322.0, 0.0, 1, true),
            card(182.0, 330.0, 20.0, 2, true)
        ),
        1 => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b8361a"/><stop offset="0.45" stop-color="#f27a1f"/><stop offset="1" stop-color="#ffd98a"/></linearGradient>
<linearGradient id="p" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffe08a"/><stop offset="1" stop-color="#d98a1c"/></linearGradient>
<clipPath id="c"><path d="M150 95 L268 300 L32 300Z"/></clipPath><linearGradient id="tc" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ece4d2"/></linearGradient><filter id="tds" x="-40%" y="-40%" width="180%" height="180%"><feDropShadow dx="2" dy="4" stdDeviation="4" flood-color="#04163a" flood-opacity=".45"/></filter><filter id="blur6" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter><filter id="blur2" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="2"/></filter><radialGradient id="vg" cx=".5" cy=".45" r=".8"><stop offset=".6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".35"/></radialGradient><radialGradient id="sun" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="#fff8dc"/><stop offset=".7" stop-color="#ffe7a3"/><stop offset="1" stop-color="#ffd27a"/></radialGradient><radialGradient id="halo" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="#fff1c4" stop-opacity=".7"/><stop offset="1" stop-color="#fff1c4" stop-opacity="0"/></radialGradient><linearGradient id="dune" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f4a24c"/><stop offset="1" stop-color="#d9782a"/></linearGradient></defs>
<rect width="300" height="400" fill="url(#s)"/>
<circle cx="225" cy="105" r="90" fill="url(#halo)"/>
<circle cx="225" cy="105" r="34" fill="url(#sun)"/>
<g fill="none" stroke="#7a2e10" stroke-width="2" stroke-linecap="round" opacity=".55"><path d="M70 70q6-5 12 0q6-5 12 0"/><path d="M100 52q4-4 8 0q4-4 8 0"/></g>
<path d="M232 252 L262 200 L292 252Z" fill="#c9762a" opacity=".55"/><path d="M262 200 L292 252 L270 252Z" fill="#8f4a14" opacity=".35"/>
<path d="M10 250 L32 214 L54 250Z" fill="#c9762a" opacity=".45"/>
<path d="M0 255 C 70 225 120 250 180 238 C 230 228 270 240 300 232 L300 400 L0 400Z" fill="url(#dune)"/>
<path d="M150 300 L268 300 L330 318 L180 318Z" fill="#7a3a0e" opacity=".35" filter="url(#blur2)"/>
<path d="M150 95 L268 300 L32 300Z" fill="url(#p)"/>
<path d="M150 95 L268 300 L150 300Z" fill="#a85a12" opacity="0.45"/>
<path d="M150 95 L32 300 L48 300 L150 118Z" fill="#fff4cf" opacity=".45"/>
<path d="M150 95 L141 111 L159 111Z" fill="#fff1b0"/>
<g clip-path="url(#c)" stroke="#9a5410" stroke-width="2" opacity="0.45"><path d="M0 130h300M0 160h300M0 190h300M0 220h300M0 250h300M0 280h300"/><path d="M120 130v30M180 130v30M100 160v30M150 160v30M200 160v30M80 190v30M130 190v30M175 190v30M225 190v30M60 220v30M110 220v30M160 220v30M210 220v30M245 220v30M90 250v30M140 250v30M190 250v30M235 250v30"/></g>
<path d="M0 295 C 80 280 150 300 220 288 C 260 282 285 290 300 286 L300 400 L0 400Z" fill="#c8661c"/>
<path d="M0 340 C 90 322 170 345 300 330 L300 400 L0 400Z" fill="#9c4a14"/>
<path d="M0 295 C 80 280 150 300 220 288 C 260 282 285 290 300 286" fill="none" stroke="#ffd59a" stroke-width="2" opacity=".5"/>
<path d="M0 340 C 90 322 170 345 300 330" fill="none" stroke="#e08a44" stroke-width="2" opacity=".6"/>
<rect width="300" height="400" fill="url(#vg)"/>
<ellipse cx="46" cy="301" rx="22" ry="4" fill="#5a2a0c" opacity=".35"/>
<g fill="#5a2a0c"><path d="M40 300 q4 -40 -2 -70 l5 0 q6 30 2 70z"/><path d="M38 290h8M39 278h7M39 266h7M38 254h7M38 242h7" stroke="#3a1a06" stroke-width="1.2"/><path d="M41 232 q-22 -2 -34 12 q18 -6 34 -6z M43 232 q22 -4 34 10 q-18 -4 -34 -4z M42 230 q-8 -18 -26 -22 q14 10 24 24z M44 230 q8 -18 26 -20 q-14 10 -24 22z"/></g>
</svg>"##
            .to_string(),
        _ => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 400"><defs>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0a3d3a"/><stop offset="0.5" stop-color="#1f9c7a"/><stop offset="1" stop-color="#b9f0c9"/></linearGradient>
<linearGradient id="a" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#b8ff7a" stop-opacity="0"/><stop offset="0.5" stop-color="#b8ff7a" stop-opacity="0.5"/><stop offset="1" stop-color="#b8ff7a" stop-opacity="0"/></linearGradient>
<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4fc463"/><stop offset="1" stop-color="#1c6e33"/></linearGradient><linearGradient id="tc" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ece4d2"/></linearGradient><filter id="tds" x="-40%" y="-40%" width="180%" height="180%"><feDropShadow dx="2" dy="4" stdDeviation="4" flood-color="#04163a" flood-opacity=".45"/></filter><filter id="blur6" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter><filter id="blur2" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="2"/></filter><radialGradient id="vg" cx=".5" cy=".45" r=".8"><stop offset=".6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".35"/></radialGradient><linearGradient id="far2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5fb7a0"/><stop offset="1" stop-color="#3c9a7e"/></linearGradient><linearGradient id="riv" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#bff0ff"/><stop offset="1" stop-color="#3fa9dc"/></linearGradient><linearGradient id="mist" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e8fff1" stop-opacity="0"/><stop offset=".5" stop-color="#e8fff1" stop-opacity=".35"/><stop offset="1" stop-color="#e8fff1" stop-opacity="0"/></linearGradient></defs>
<rect width="300" height="400" fill="url(#s)"/>
<g fill="#fff" opacity=".75"><circle cx="40" cy="30" r="1.3"/><circle cx="120" cy="18" r="1"/><circle cx="250" cy="26" r="1.4"/><circle cx="200" cy="50" r="1"/></g>
<path d="M0 250 L50 200 L95 235 L150 185 L205 230 L255 190 L300 220 L300 300 L0 300Z" fill="url(#far2)" opacity=".7"/>
<path d="M-20 90 C 80 40 170 120 320 60 L320 90 C 170 150 80 80 -20 125Z" fill="url(#a)" filter="url(#blur6)"/><path d="M-20 90 C 80 40 170 120 320 60 L320 90 C 170 150 80 80 -20 125Z" fill="url(#a)" opacity=".7"/>
<path d="M-10 290 L70 160 L130 290Z" fill="url(#g)"/><path d="M70 160 L130 290 L85 290Z" fill="#145a28" opacity="0.5"/>
<path d="M190 290 L245 175 L310 290Z" fill="url(#g)"/><path d="M245 175 L310 290 L262 290Z" fill="#145a28" opacity="0.5"/>
<path d="M60 300 L150 110 L240 300Z" fill="url(#g)"/><path d="M150 110 L240 300 L170 300Z" fill="#145a28" opacity="0.5"/>
<path d="M150 110 L60 300 L80 300 L150 128Z M70 160 L-10 290 L4 290 L70 176Z M245 175 L190 290 L202 290 L245 190Z" fill="#9be08a" opacity=".35"/>
<path d="M150 150 L128 205 M150 175 L176 235 M150 200 L120 260" stroke="#145a28" stroke-width="1.5" opacity=".35" fill="none"/>
<path d="M150 110 L174 160 L160 152 L150 170 L140 150 L127 158Z" fill="#fff"/><path d="M150 110 L174 160 L160 152 L150 170Z" fill="#cfe8f0"/>
<path d="M70 160 L86 188 L76 183 L68 194 L62 181 L55 185Z M245 175 L258 200 L249 196 L242 206 L236 195 L231 199Z" fill="#fff"/>
<rect y="270" width="300" height="40" fill="url(#mist)"/>
<rect y="290" width="300" height="110" fill="#1d7a37"/>
<rect y="290" width="300" height="110" fill="url(#g)" opacity=".35"/>
<path d="M120 400 C 140 360 110 330 160 300 L180 300 C 140 330 175 360 160 400Z" fill="url(#riv)"/>
<path d="M150 395 C 160 360 135 335 168 305" fill="none" stroke="#ffffff" stroke-width="2" opacity=".55"/>
<g fill="#0f4a22"><path d="M20 330 l14 -40 l14 40z"/><path d="M45 345 l12 -34 l12 34z"/><path d="M230 335 l14 -42 l14 42z"/><path d="M258 350 l12 -34 l12 34z"/><path d="M200 360 l10 -28 l10 28z"/></g>
<g fill="#2e8a45"><path d="M34 290 l0 40 l-14 0z"/><path d="M57 311 l0 34 l-12 0z"/><path d="M244 293 l0 42 l-14 0z"/><path d="M270 316 l0 34 l-12 0z"/><path d="M210 332 l0 28 l-10 0z"/></g>
<g fill="#3a2410"><rect x="32" y="330" width="4" height="6"/><rect x="55" y="345" width="4" height="5"/><rect x="242" y="335" width="4" height="6"/><rect x="268" y="350" width="4" height="5"/><rect x="208" y="360" width="4" height="5"/></g>
<rect width="300" height="400" fill="url(#vg)"/>
</svg>"##
            .to_string(),
    }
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
            std::fs::write(format!("{dir}/{s}.rgba"), super::rasterize(&super::logo_svg(), s, s)).unwrap();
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
