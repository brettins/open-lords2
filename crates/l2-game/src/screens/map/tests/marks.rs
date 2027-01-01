use super::super::*;
use l2_kingdom::map::{flags, index};

/// C460, B390: the mark on the last square before a castle (`Map_DrawPathMarker`, `0x004081A6`)
/// shows what the march there costs. Three bare fields and two road squares: 20, past the 15 an
/// army has. Its ablation: `army_cost_map` in `begin_move_selection`.
#[test]
fn the_marks_over_bare_fields_show_what_the_march_costs() {
    let assets = crate::game::Assets::placeholder();
    let mut game = crate::Game::new(1);
    game.player = 1;
    let m = &mut game.kingdom.campaign.map;
    m.flags.fill(flags::IMPASSABLE);
    m.county.fill(1);
    for x in 10..16 {
        m.flags[index(x, 10)] = if x < 14 { flags::FARMLAND } else { flags::ROAD };
    }
    let mut army = l2_kingdom::Unit::new(l2_kingdom::UnitKind::Army, 1, 10, 10);
    army.men = 47;
    let army = game.kingdom.campaign.units.spawn(army).expect("a free slot");
    let mut s = MapScreen::new();
    let ctx = Ctx { game: &mut game, assets: &assets };
    s.begin_move_selection(&ctx, army);
    let sel = s.move_order.as_ref().expect("choosing where to go");
    let shown: Vec<_> = (11..16).map(|x| sel.field.cost_to(x, 10)).collect();
    assert_eq!(shown, [Some(6), Some(12), Some(18), Some(19), Some(20)]);
}
