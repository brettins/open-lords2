//! B344 (#519): the cry of an order given on the overview, with Classic controls.

use super::pan_tests::{feed, game, hold_a_man, live, press};
use super::*;
use crate::battlefield::{cry, TILE, VIEW};
use crate::game::BattleControls;
use l2_sim::terrain::DIM;

/// `Battle_UpdateHover` (`0x0047ED9B`) keeps the surface off the field (`00470000.c:6425-6451`), `Battle_OrderSelection`
/// (`0x0043C634`) reads it (`00430000.c:7296`). Ablation: `forget_surface` in `update_hover`, either way, or in `refit`.
#[test]
fn an_overview_order_after_the_moat_cries_the_moat_unless_fixed() {
    for (fixed, class) in [(false, cry::MOAT), (true, cry::ORDERED)] {
        let mut g = game(BattleControls::Classic);
        g.presentation_quirks.overview_order_forgets_the_moat = fixed;
        let mut s = BattlefieldScreen::new();
        hold_a_man(&mut s, &mut g);
        let b = live(&mut g);
        b.deferred = false;
        let cell = (b.cam.0 as usize, b.cam.1 as usize);
        b.runner.field.cells[cell.1 * DIM + cell.0].surface = cry::MOAT_SURFACE;
        feed(&mut s, &mut g, &[Event::Pointer { x: VIEW.x + TILE / 2, y: VIEW.y + TILE / 2 }]);
        assert_eq!(live(&mut g).hover.surface, cry::MOAT_SURFACE);
        live(&mut g).cries.clear();
        feed(&mut s, &mut g, &[press((20, 20))]);
        assert_eq!(live(&mut g).cries.last().map(|c| c.class), Some(class), "fixed: {fixed}");
    }
}
