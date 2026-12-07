//! Skill feats for the APK-style skill awards, worked out move by move:
//! - Klondike: the Jack, Queen and King of one suit played to a foundation back to back.
//! - Pyramid: 3 or more cards removed in a row using only the stock and waste.
//! - TriPeaks: a board won with the three peak tips as the last three cards cleared.

use crate::cards::{rank, suit, Card};
use crate::{pyramid, tripeaks, Game, Move};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Feats {
    /// Klondike: (suit, next rank wanted) of a J-Q-K run in progress
    royal_run: Option<(usize, u8)>,
    pub royal: bool,
    /// Pyramid: cards removed in a row from the stock/waste only
    stock_run: u32,
    pub best_stock_run: u32,
    /// TriPeaks: the last three tableau slots cleared, oldest first
    last_slots: Vec<usize>,
}

impl Feats {
    /// Call after every move with the position before and after it.
    pub fn observe(&mut self, before: &Game, mv: &Move, after: &Game) {
        match (before, after) {
            (Game::Klondike(b), Game::Klondike(a)) => {
                let played: Option<Card> = (0..4).find(|&i| a.foundations[i].len() == b.foundations[i].len() + 1).and_then(|i| a.foundations[i].last().copied());
                self.royal_run = match (played, self.royal_run) {
                    (Some(c), _) if rank(c) == 11 => Some((suit(c), 12)),
                    (Some(c), Some((s, want))) if suit(c) == s && rank(c) == want => {
                        if want == 13 {
                            self.royal = true;
                            None
                        } else {
                            Some((s, want + 1))
                        }
                    }
                    _ => None,
                };
            }
            (Game::Pyramid(_), Game::Pyramid(_)) => {
                let off_board = |r: &pyramid::Ref| !matches!(r, pyramid::Ref::Pyr(_));
                match mv {
                    Move::P(pyramid::Move::Draw) => {}
                    Move::P(pyramid::Move::King(r)) if off_board(r) => self.stock_run += 1,
                    Move::P(pyramid::Move::Pair(x, y)) if off_board(x) && off_board(y) => self.stock_run += 2,
                    _ => self.stock_run = 0,
                }
                self.best_stock_run = self.best_stock_run.max(self.stock_run);
            }
            (Game::Tripeaks(_), Game::Tripeaks(_)) => {
                if let Move::T(tripeaks::Move::Play(i)) = mv {
                    self.last_slots.push(*i);
                    if self.last_slots.len() > 3 {
                        self.last_slots.remove(0);
                    }
                }
            }
            _ => {}
        }
    }

    /// TriPeaks: the last three cards cleared were the three peak tips.
    pub fn tips_last(&self) -> bool {
        let mut s = self.last_slots.clone();
        s.sort_unstable();
        s == [0, 1, 2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Difficulty, GameKind};

    #[test]
    fn tripeaks_tips_last_needs_all_three_tips() {
        let (g, _) = Game::new(GameKind::Tripeaks, 7, Difficulty::Easy);
        let mut f = Feats::default();
        for i in [5, 2, 0, 1] {
            f.observe(&g, &Move::T(tripeaks::Move::Play(i)), &g);
        }
        assert!(f.tips_last());
        f.observe(&g, &Move::T(tripeaks::Move::Play(9)), &g);
        assert!(!f.tips_last());
    }

    #[test]
    fn pyramid_stock_run_resets_on_a_board_card() {
        let (g, _) = Game::new(GameKind::Pyramid, 7, Difficulty::Easy);
        let mut f = Feats::default();
        f.observe(&g, &Move::P(pyramid::Move::Pair(pyramid::Ref::Waste, pyramid::Ref::Stock)), &g);
        f.observe(&g, &Move::P(pyramid::Move::Draw), &g);
        f.observe(&g, &Move::P(pyramid::Move::King(pyramid::Ref::Waste)), &g);
        assert_eq!(f.best_stock_run, 3);
        f.observe(&g, &Move::P(pyramid::Move::King(pyramid::Ref::Pyr(0))), &g);
        f.observe(&g, &Move::P(pyramid::Move::King(pyramid::Ref::Waste)), &g);
        assert_eq!(f.best_stock_run, 3);
    }

    #[test]
    fn klondike_royal_needs_jqk_of_one_suit_back_to_back() {
        let (g, _) = Game::new(GameKind::Klondike, 7, Difficulty::Easy);
        let Game::Klondike(base) = g else { unreachable!() };
        let mut f = Feats::default();
        let mut cur = base.clone();
        cur.foundations[2] = (0..10).map(|r| 2 * 13 + r).collect();
        for r in 10..13u8 {
            let before = Game::Klondike(cur.clone());
            cur.foundations[2].push(2 * 13 + r);
            f.observe(&before, &Move::K(crate::klondike::Move::Draw), &Game::Klondike(cur.clone()));
        }
        assert!(f.royal);
        // a different suit's Queen breaks the run
        let mut f = Feats::default();
        let mut cur = base;
        cur.foundations[0] = (0..10).collect();
        cur.foundations[1] = (13..24).collect();
        let before = Game::Klondike(cur.clone());
        cur.foundations[0].push(10);
        f.observe(&before, &Move::K(crate::klondike::Move::Draw), &Game::Klondike(cur.clone()));
        let before = Game::Klondike(cur.clone());
        cur.foundations[1].push(24);
        f.observe(&before, &Move::K(crate::klondike::Move::Draw), &Game::Klondike(cur.clone()));
        assert!(!f.royal);
    }
}
