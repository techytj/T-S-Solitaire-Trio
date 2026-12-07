//! Pyramid Kings: any free King (on the pyramid, the waste or the stock's
//! face-up top card) can be cleared on its own with one tap.

use aurora_core::cards::rank;
use aurora_core::pyramid::{self, Move, Ref};
use aurora_core::Difficulty;

fn free_king(st: &pyramid::State) -> Option<Move> {
    pyramid::available_refs(st).into_iter().map(Move::King).find(|m| pyramid::is_legal(st, m))
}

#[test]
fn free_kings_clear_from_pyramid_and_waste() {
    let (mut pyr_seen, mut waste_seen) = (false, false);
    for seed in 1..400u32 {
        let mut st = pyramid::deal(seed, Difficulty::Easy);
        // kings exposed on the bottom row at the start
        while let Some(m) = free_king(&st) {
            let before = pyramid::remaining(&st) + st.waste.len() + st.stock.len();
            if let Move::King(Ref::Pyr(p)) = m {
                assert_eq!(rank(st.pyr[p]), 13);
                pyr_seen = true;
            }
            if let Move::King(Ref::Waste) = m {
                waste_seen = true;
            }
            pyramid::apply(&mut st, &m);
            assert_eq!(pyramid::remaining(&st) + st.waste.len() + st.stock.len(), before - 1, "a King should leave the board");
        }
        // draw through the stock; every King that lands on the waste is free
        for _ in 0..24 {
            if !pyramid::can_draw(&st) {
                break;
            }
            pyramid::apply(&mut st, &Move::Draw);
            if st.waste.last().is_some_and(|&c| rank(c) == 13) {
                assert_eq!(free_king(&st), Some(Move::King(Ref::Waste)));
                pyramid::apply(&mut st, &Move::King(Ref::Waste));
                waste_seen = true;
            }
        }
    }
    assert!(pyr_seen && waste_seen);
}
