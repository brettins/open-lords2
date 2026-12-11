#![allow(unused_imports)]
use super::*;
use super::super::*;
use super::super::reselect::busiest_county;

fn loaded(view: (i32, i32)) -> Option<crate::Game> {
    let save = l2_testkit::fixture_save("battle-before.sav").ok()?;
    let mut game = crate::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT).unwrap();
    game.loaded_view = Some(view);
    Some(game)
}

/// Map_DrawFrame 0x004050F6 00400000.c:2844 runs on the first campaign frame after a load at
/// zoom 0. battle-before.sav saves county 3; at (88, 29) county 4 fills the view.
/// Ablation: drop `self.reselect_busiest(ctx)` in `animate` and county 3 stays.
#[test]
fn a_load_whose_county_is_off_screen_reselects_on_the_first_frame() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    assert_eq!(game.selected, 3);
    let assets = crate::game::Assets::placeholder();
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut s = MapScreen::new();
    s.update(&mut ctx);
    s.animate(&mut ctx);
    assert_eq!(ctx.game.selected, 4);
}

/// 00400000.c:2828 `g_countyTileTally[g_selectedCounty] = 0x1e`: at (10, 20) county 1 outdraws
/// county 3 by fewer than 30. Ablation: drop the `0x1e` head start and county 1 wins.
#[test]
fn the_selected_county_keeps_a_thirty_tile_head_start() {
    let Some(game) = loaded((10, 20)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let m = &game.kingdom.campaign.map;
    assert_eq!(busiest_county(m, Viewport::new(10, 20), &NEAR, 0), 1, "county 1 has more tiles");
    assert_eq!(busiest_county(m, Viewport::new(10, 20), &NEAR, 3), 3);
}

/// `if (... && g_mapZoom == 0)`: the far view never reselects.
/// Ablation: drop the `self.zoom.id != NEAR.id` return and county 3 is replaced.
#[test]
fn the_far_view_keeps_the_selection() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let assets = crate::game::Assets::placeholder();
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut s = MapScreen::new();
    s.opened = true;
    s.zoom = FAR;
    s.view = Viewport::new(0, 0);
    s.update(&mut ctx);
    s.animate(&mut ctx);
    assert_eq!(ctx.game.selected, 3);
}

/// Map_RenderIso 0x0040526E reads `g_screenLattice`; `cell_to_tile` inverts `tile_to_cell`.
#[test]
fn cell_to_tile_inverts_tile_to_cell() {
    for y in 0..64 {
        for x in 0..64 {
            let (r, c) = campaign::tile_to_cell(x, y);
            assert_eq!(campaign::cell_to_tile(r, c), Some((x, y)));
        }
    }
    assert_eq!(campaign::cell_to_tile(0, 0), None);
}

/// Map_Click 00430000.c:7688-7690: select, Map_CentreOnTile, FUN_004050c0 (reselect), then
/// Village_Draw on g_selectedCounty. Every tile but the town handed to another county.
/// Ablation: drop `self.reselect_busiest(ctx)` in `open_village` and the village is `c`'s.
#[test]
fn a_village_click_reselects_before_the_village_opens() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let assets = crate::game::Assets::placeholder();
    let c = (1..0x20u8).find(|&c| game.is_players(c)).unwrap();
    let d = if c == 1 { 2 } else { 1 };
    let town = MapScreen::town(&Ctx { game: &mut game, assets: &assets }, c);
    let map = &mut game.kingdom.campaign.map;
    for t in 0..map.county.len() {
        if !town.contains(&t) {
            map.county[t] = d;
        }
    }
    let mut s = MapScreen::new();
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let t = s.open_village(&mut ctx, c, town[0]);
    assert_eq!(t, Transition::Push(ScreenId::Village(d)));
    assert_eq!(ctx.game.selected, d);
}

/// Battle_Frame 004b0000.c:6718-6721 runs FUN_004050c0 on g_screenId 0 while a letter is up.
/// Ablation: drop the `animate` call in `Machine::update_screens` and county 3 stays.
#[test]
fn the_map_reselects_under_a_letter() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let assets = crate::game::Assets::placeholder();
    let mut m = crate::screen::Machine::new(ScreenId::Campaign);
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(game.selected, 4);
    game.selected = 3;
    let p = game.player;
    game.messages.enqueue(crate::message::Record { to: 0, group: 0x92, ..Default::default() }, p);
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.top_id(), Some(ScreenId::Message));
    assert_eq!(game.selected, 4);
}

/// Map_Click 0x0043CE1A 00430000.c:7689 centres on townTile +0x70, not the tile clicked.
/// Ablation: centre on `clicked` in `open_village` and the two views differ.
#[test]
fn a_village_click_centres_on_the_county_town_tile_whichever_tile_was_clicked() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let assets = crate::game::Assets::placeholder();
    let c = (1..0x20u8).find(|&c| game.is_players(c)).unwrap();
    let town = MapScreen::town(&Ctx { game: &mut game, assets: &assets }, c);
    let mut views = Vec::new();
    for &t in [town[0], *town.last().unwrap()].iter() {
        let mut s = MapScreen::new();
        let _ = s.open_village(&mut Ctx { game: &mut game, assets: &assets }, c, t);
        views.push((s.view.row, s.view.col));
    }
    assert_eq!(views[0], views[1]);
}

/// Battle_Frame 0x004B99C0 004b0000.c:6720: no Map_DrawFrame on the fade's screens 0x23/0x24.
/// Ablation: drop the mode gate in `MapScreen::animate` and county 4 wins.
#[test]
fn the_map_does_not_reselect_during_the_end_of_turn_fade() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let assets = crate::game::Assets::placeholder();
    let mut s = MapScreen::new();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    s.animate(&mut Ctx { game: &mut game, assets: &assets });
    game.selected = 3;
    s.fading = Some(Fading { phase: 0, status: String::new(), over: false });
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    s.animate(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(game.selected, 3);
}
