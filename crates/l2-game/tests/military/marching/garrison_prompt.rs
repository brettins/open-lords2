use super::*;
use l2_game::screens::confirm::Ask;

/// `there` becomes a type-2 castle of county 1, owned by realm 1 (Map_HoverUnitTarget's
/// `flags & 0x80 && content > 0x14`, `004a0000.c:3759`).
fn castle_next_door(g: &mut Game) -> ((u8, u8), (u8, u8)) {
    let (here, there) = adjacent_pair(|x| x < 30);
    let t = there.1 as usize * MAP_DIM + there.0 as usize;
    let map = &mut g.kingdom.campaign.map;
    (map.flags[t], map.terrain[t], map.county[t]) = (map.flags[t] | flags::SETTLEMENT, 0x16, 1);
    g.kingdom.counties[1].owner = 1;
    g.kingdom.counties[1].castle_type = 2;
    (here, there)
}

fn ask_to_garrison(g: &mut Game, a: &Assets, m: &mut Machine, men: i32) -> usize {
    let (here, there) = castle_next_door(g);
    let id = army_at(g, 1, 1, men, here);
    click(m, g, a, pixel(here.0, here.1).unwrap());
    click(m, g, a, pixel(there.0, there.1).unwrap());
    id
}

/// Map_ConfirmMoveOrder 0x004A9252 `Ui_OpenConfirm(7, …, MoveOrder_ConfirmGarrison)`, and
/// Ui_OpenConfirm's FUN_004B36C0 speaks 10/7. Ablated by dropping the `garrison_ask` push in
/// `confirm_move_order`: the army marches with no box.
#[test]
fn a_march_onto_your_own_castle_asks_garrison_castle_and_yes_orders_it() {
    let (mut g, a, mut m) = on_the_map();
    let id = ask_to_garrison(&mut g, &a, &mut m, 50);
    assert!(matches!(m.top_id(), Some(ScreenId::Confirm(Ask::Garrison { unit, county: 1, .. })) if unit == id));
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| !u.moving), "nothing ordered yet");
    let before = g.spoken.0;
    tick(&mut m, &mut g, &a);
    assert_ne!(g.spoken.0, before);
    assert_eq!(g.spoken.1, l2_game::audio::names::speech::CONFIRM_PROMPT[7]);
    press_and_wait(&mut m, &mut g, &a, on(l2_game::screens::battlefield::CONFIRM_YES));
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| u.moving), "Unit_OrderMove");
}

/// MoveOrder_ConfirmGarrison 0x004A9372 `:3913`: more men than room raises 0xA6 with the unit,
/// category 0x11, the county and g_hoverTileOffset `(y*64+x)*8`. Ablated by ordering the
/// move in place of the `0xA6` arm.
#[test]
fn a_garrison_too_big_for_the_castle_offers_the_split_message() {
    let (mut g, a, mut m) = on_the_map();
    let cap = l2_kingdom::industry::garrison_cap(&g.kingdom.tables, 2);
    let id = ask_to_garrison(&mut g, &a, &mut m, cap + 1);
    let Some(ScreenId::Confirm(Ask::Garrison { dest, .. })) = m.top_id() else { panic!("no box") };
    press_and_wait(&mut m, &mut g, &a, on(l2_game::screens::battlefield::CONFIRM_YES));
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| !u.moving), "not ordered");
    let msg = g.messages.open().copied().or_else(|| {
        tick(&mut m, &mut g, &a);
        g.messages.open().copied()
    });
    let rec = msg.expect("a message");
    assert_eq!((rec.group, rec.category, rec.county, rec.variant as usize), (0xA6, 0x11, 1, id));
    assert_eq!(rec.payload, ((dest.1 as i32) * 64 + dest.0 as i32) * 8);
}

/// `:3916` tests `mercMen` on both sides, so a band killed to the last man stops nobody. C393. Its
/// ablation: either `mercenary_men` in `garrison_refusal` back to `mercenaries.is_some()`.
#[test]
fn a_dead_band_does_not_keep_an_army_out_of_a_castle() {
    use l2_kingdom::unit::{Mercenaries, TroopType};
    for (inside, coming, refused) in [(5, 5, true), (0, 5, false), (5, 0, false)] {
        let (mut g, a, mut m) = on_the_map();
        let (_, there) = castle_next_door(&mut g);
        let keep = army_at(&mut g, 1, 1, 20, there);
        l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 1)]).unwrap();
        let id = ask_to_garrison(&mut g, &a, &mut m, 20);
        for (unit, band, men) in [(keep, 1, inside), (id, 2, coming)] {
            let u = g.kingdom.campaign.units.get_mut(unit).unwrap();
            u.mercenaries = Some(Mercenaries { band, troop: TroopType::Pikeman, men });
        }
        press_and_wait(&mut m, &mut g, &a, on(l2_game::screens::battlefield::CONFIRM_YES));
        tick(&mut m, &mut g, &a);
        assert_eq!(g.messages.open().map(|r| r.group) == Some(0xA7), refused, "{inside} in, {coming} coming");
        assert_eq!(g.kingdom.campaign.units.get(id).is_none_or(|u| u.moving), !refused, "marching, or already merged inside");
    }
}

/// `:3933`: a garrison under siege refuses ahead of every other rung with 0x121.
#[test]
fn a_besieged_castle_refuses_with_message_289() {
    let (mut g, a, mut m) = on_the_map();
    let (_, there) = castle_next_door(&mut g);
    let keep = army_at(&mut g, 1, 1, 10, there);
    g.kingdom.campaign.units.get_mut(keep).unwrap().besieged_by = 9;
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 1)]).unwrap();
    let (here, _) = adjacent_pair(|x| x < 30);
    let id = army_at(&mut g, 1, 1, 20, here);
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    press_and_wait(&mut m, &mut g, &a, on(l2_game::screens::battlefield::CONFIRM_YES));
    tick(&mut m, &mut g, &a);
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| !u.moving));
    assert_eq!(g.messages.open().map(|r| r.group), Some(0x121));
}

/// `Panel_MoveButton` (`0x004371CE`) is only in the field table `0x004DC560`, so `Unit_OrderMove`
/// (`0x004A98FE`) never gets a garrison [V]; C311: nor does a peer's `MoveUnit`. Its ablation: the
/// `station::field_army` line in `Game::order_unit_move`.
#[test]
fn a_garrison_is_refused_a_march_order() {
    let (mut g, _, _) = on_the_map();
    let (here, there) = castle_next_door(&mut g);
    let keep = army_at(&mut g, 1, 1, 10, there);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 1)]).unwrap();
    assert_eq!(g.order_unit_move(keep, here, 0), None);
    let u = g.kingdom.campaign.units.get(keep).expect("still inside");
    assert!(u.path.is_empty() && !u.moving);
    assert_eq!((u.garrison_county(), g.kingdom.counties[1].garrison_unit()), (1, keep));
}

/// `FUN_00437002` (`0x00437002`) offers `Army_LeaveCastle` (`0x004374C4`) only in the garrisoned
/// table `0x004DC5A8` [V]. Its ablation: the `station::garrison` handle in `Game::leave_castle`.
#[test]
fn only_a_garrison_can_leave_a_castle() {
    let (mut g, _, _) = on_the_map();
    let (here, there) = castle_next_door(&mut g);
    let keep = army_at(&mut g, 1, 1, 10, there);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 1)]).unwrap();
    let field = army_at(&mut g, 1, 1, 20, here);
    assert_eq!(g.leave_castle(field), l2_kingdom::conquest::LeftCastle::NotAGarrison);
    assert_eq!(g.kingdom.campaign.units.get(field).map(|u| u.tile()), Some(here));
    assert_eq!((g.kingdom.counties[1].garrison_unit(), g.kingdom.campaign.units.get(keep).map(|u| u.garrison_county())), (keep, Some(1)));
}

/// `Map_ResolvePick` (`0x0046D5FE`) reads `g_tiles[corner].unit`, which `Unit_LinkToTile`
/// (`0x0046EDDF`) never sets for a garrison, so `Map_Click` (`0x0043CE1A`) takes the `0x80` arm and
/// throws the castle switch. C311. Its ablation: the `is_linked` test in `Units::at`.
#[test]
fn clicking_a_garrisoned_castle_throws_its_switch_and_picks_no_army() {
    let (mut g, a, mut m) = on_the_map();
    let (_, there) = castle_next_door(&mut g);
    let keep = army_at(&mut g, 1, 1, 10, there);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 1)]).unwrap();
    let before = g.kingdom.counties[1].castle_switch;
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    assert_ne!(g.kingdom.counties[1].castle_switch, before, "the castle switch");
    let u = g.kingdom.campaign.units.get(keep).expect("still inside");
    assert!(u.path.is_empty() && !u.moving, "no march");
    assert_eq!((u.garrison_county(), g.kingdom.counties[1].garrison_unit()), (1, keep));
}

/// `FUN_0043CAF4` (`0x0043CAF4`): no picked unit, so the tile panel opens on the castle. C311.
#[test]
fn right_clicking_a_garrisoned_castle_opens_the_tile_panel() {
    let (mut g, a, mut m) = on_the_map();
    let (_, there) = castle_next_door(&mut g);
    let keep = army_at(&mut g, 1, 1, 10, there);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 1)]).unwrap();
    right_click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    let corner = there.1 as usize * MAP_DIM + there.0 as usize;
    assert_eq!(m.top_id(), Some(ScreenId::Info(info::Target::Tile(corner))));
}

fn answer_split_prompt_no(fixed: bool) -> (bool, Option<ScreenId>) {
    let (mut g, a, mut m) = on_the_map();
    g.presentation_quirks.thumbs_down_closes_split_prompt = fixed;
    let cap = l2_kingdom::industry::garrison_cap(&g.kingdom.tables, 2);
    ask_to_garrison(&mut g, &a, &mut m, cap + 1);
    press_and_wait(&mut m, &mut g, &a, on(l2_game::screens::battlefield::CONFIRM_YES));
    tick(&mut m, &mut g, &a);
    assert_eq!(g.messages.open().map(|r| r.group), Some(0xA6));
    let [_, no] = l2_game::message::Prompt::Garrison.widgets();
    let side = l2_game::message::Prompt::SIDE;
    click(&mut m, &mut g, &a, (no.0 + side / 2, no.1 + side / 2));
    tick(&mut m, &mut g, &a);
    (g.messages.open().is_some(), m.top_id())
}

/// `Msg_GarrisonSplitClicked` (`0x004376BB`), B94: `Msg_Dismiss` is inside the thumb-up branch, so the
/// original's thumb-down leaves the 0xA6 prompt up. Ablation: the `if ctx.game.presentation_quirks.thumbs_down_closes_split_prompt` branch in `Prompt::Garrison`.
#[test]
fn the_split_prompts_thumb_down_leaves_it_up_as_the_original_does_unless_fixed() {
    let (still_open, _) = answer_split_prompt_no(false);
    assert!(still_open, "the original's thumb-down: the prompt stays");
    let (still_open, top) = answer_split_prompt_no(true);
    assert!(!still_open, "fixed: the thumb-down dismisses it");
    assert!(!matches!(top, Some(ScreenId::DivideCastle(..))), "and opens no divide screen");
}
