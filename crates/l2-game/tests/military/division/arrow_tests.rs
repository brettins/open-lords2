use super::*;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::divide::{daughter_button, parent_button, DivideScreen, MERC_ROW};
use l2_kingdom::unit::{Mercenaries, TroopType};

/// #567, `g_splitWidgets` (`0x004DD388`): the arrow at x 288 is `SplitScreen_ToDaughter` (`0x00437E9E`), the one
/// at x 256 `SplitScreen_ToParent` (`0x00437D65`), the band's row included.
/// Ablation: `i % 2 == 1` in `DivideScreen::fire`.
#[test]
fn the_right_arrow_fills_the_new_army_and_the_left_one_gives_back() {
    let (mut g, a, _) = on_the_map();
    let (here, _) = adjacent_pair(|x| x < 30);
    let id = army_at(&mut g, 1, 1, 300, here);
    g.kingdom.campaign.units.get_mut(id).unwrap().mercenaries =
        Some(Mercenaries { band: 1, troop: TroopType::Archer, men: 50 });
    for row in [0, MERC_ROW] {
        let men = if row == MERC_ROW { 50 } else { 1 };
        let mut s = DivideScreen::new(id);
        for (at, moved) in [(on(daughter_button(row)), men), (on(parent_button(row)), 0), (on(parent_button(row)), 0)] {
            let mut ctx = Ctx { game: &mut g, assets: &a };
            s.handle(Event::Click { x: at.0, y: at.1 }, &mut ctx);
            s.handle(Event::Release { x: at.0, y: at.1 }, &mut ctx);
            assert_eq!(s.basket().daughter_total(), moved, "row {row}");
            assert_eq!(s.basket().parent_total(), 350 - moved, "row {row}");
        }
    }
}
