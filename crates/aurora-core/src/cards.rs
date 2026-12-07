//! Card ids, the seeded RNG and deck shuffling.
//!
//! These match the browser version bit for bit, so a seed deals the same cards
//! (and the same daily challenge) on the desktop and on the website.

use serde::{Deserialize, Serialize};

/// Card id 0..52: suit = id / 13 (Spades, Hearts, Diamonds, Clubs), rank = id % 13 + 1.
pub type Card = u8;

pub const SUITS: [char; 4] = ['S', 'H', 'D', 'C'];
pub const SUIT_SYMBOL: [&str; 4] = ["♠", "♥", "♦", "♣"];
pub const RANK_LABEL: [&str; 14] = ["", "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];

#[inline]
pub fn rank(c: Card) -> u8 {
    c % 13 + 1
}
#[inline]
pub fn suit(c: Card) -> usize {
    (c / 13) as usize
}
#[inline]
pub fn is_red(c: Card) -> bool {
    matches!(suit(c), 1 | 2)
}
pub fn card_name(c: Card) -> String {
    format!("{}{}", RANK_LABEL[rank(c) as usize], SUIT_SYMBOL[suit(c)])
}

/// mulberry32, identical to the JavaScript implementation.
pub struct Mulberry32(u32);

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    /// A float in [0, 1), like `Math.random()`.
    pub fn next_f64(&mut self) -> f64 {
        self.next_u32() as f64 / 4_294_967_296.0
    }
}

/// FNV-1a over UTF-16 code units, like the JavaScript `hashString`.
pub fn hash_string(s: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for unit in s.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(16_777_619);
    }
    h
}

pub fn shuffled_deck(seed: u32) -> Vec<Card> {
    let mut rnd = Mulberry32::new(seed);
    let mut deck: Vec<Card> = (0..52).collect();
    for i in (1..deck.len()).rev() {
        let j = (rnd.next_f64() * (i + 1) as f64).floor() as usize;
        deck.swap(i, j);
    }
    deck
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Medium => "Medium",
            Difficulty::Hard => "Hard",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Medium => "medium",
            Difficulty::Hard => "hard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum GameKind {
    Klondike,
    Pyramid,
    Tripeaks,
}

impl GameKind {
    pub const ALL: [GameKind; 3] = [GameKind::Klondike, GameKind::Pyramid, GameKind::Tripeaks];
    pub fn name(self) -> &'static str {
        match self {
            GameKind::Klondike => "Klondike",
            GameKind::Pyramid => "Pyramid",
            GameKind::Tripeaks => "TriPeaks",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            GameKind::Klondike => "klondike",
            GameKind::Pyramid => "pyramid",
            GameKind::Tripeaks => "tripeaks",
        }
    }
}

/// Most seeds tried before giving up on a winnable deal. Every level accepts
/// at least 1 seed in 7, so running out is practically impossible.
pub const MAX_DEAL_TRIES: u32 = 1_000;

/// Seeds tried for a deal: `base + i * 7919` (wrapping), as in the browser version.
/// With a winnable check it keeps looking (up to `MAX_DEAL_TRIES` seeds) until the
/// solver proves a deal can be won, so a dealt hand is always solvable.
pub fn find_deal<S>(base: u32, attempts: u32, make: impl Fn(u32) -> S, winnable: Option<&dyn Fn(&S) -> bool>) -> (S, u32, bool) {
    let attempts = if winnable.is_some() { attempts.max(MAX_DEAL_TRIES) } else { attempts };
    for i in 0..attempts {
        let seed = base.wrapping_add(i.wrapping_mul(7919));
        let st = make(seed);
        match winnable {
            None => return (st, seed, false),
            Some(f) if f(&st) => return (st, seed, true),
            _ => {}
        }
    }
    (make(base), base, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deck_is_permutation() {
        let mut d = shuffled_deck(12345);
        d.sort();
        assert_eq!(d, (0..52).collect::<Vec<_>>());
    }
}
