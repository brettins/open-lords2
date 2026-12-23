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

fn new_game(slot: usize) -> Option<(crate::Game, crate::game::Assets)> {
    let dir = l2_testkit::install_dir()?;
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = crate::game::Assets::load(&platform.vfs).expect("assets load");
    let settings = crate::setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
    let tables = l2_kingdom::tables::Tables::DEFAULT;
    let game = crate::scenario::new_game(&assets, slot, &settings, 1, 1, crate::scenario::SEED, tables);
    Some((game.expect("the map builds"), assets))
}

/// C314: Map_Click 0x0043CE1A opens the village Map_DrawFrame 0x004050F6 picks in the original's
/// 8 by 30 view of the town, and the next frame keeps it, at 640 to 1920 wide. Maps: Scotland
/// (slot 1) and Jigsaw (slot 11, a west-edge county).
/// Ablation: tally `self.view` and `self.zoom` in `reselect_busiest` and Scotland's county 4
/// (Lothian) fails at 853; drop the `orig_col` line from `centre_on_tile` and its county 2 does.
#[test]
fn a_village_click_opens_the_same_village_on_a_wide_frame_and_keeps_it() {
    for slot in [1, 11] {
        let Some((mut game, mut assets)) = new_game(slot) else { l2_testkit::skip!("no game install") };
        for c in 1..=game.kingdom.county_count as u8 {
            let town = MapScreen::town(&Ctx { game: &mut game, assets: &assets }, c);
            for fw in [640, 853, 960, 1280, 1920] {
                assets.frame_w = fw;
                let mut s = MapScreen::new();
                s.fit(fw);
                let _ = s.open_village(&mut Ctx { game: &mut game, assets: &assets }, c, town[0]);
                assert_eq!(game.selected, c, "map {slot}, county {c}, frame {fw}");
                s.animate(&mut Ctx { game: &mut game, assets: &assets });
                assert_eq!(game.selected, c, "map {slot}, county {c}, frame {fw}, a frame later");
            }
        }
    }
}

/// C314: one scripted scroll from one town, into the map's west and east edges, selects the same
/// counties at 640, 853, 960, 1280 and 1920.
/// Ablation: drop the `orig_col` line from `scroll` and the 640 tally leaves the view drawn;
/// step it only when the widened view moves and the 853 walk differs from the 640 one.
#[test]
fn scrolling_selects_the_same_counties_on_a_wide_frame() {
    let Some((mut game, mut assets)) = new_game(1) else { l2_testkit::skip!("no game install") };
    let town = MapScreen::town(&Ctx { game: &mut game, assets: &assets }, 5);
    let (x, y) = l2_kingdom::map::coords(town[0]);
    let path = [(Dir::E, 12), (Dir::S, 10), (Dir::W, 64), (Dir::N, 20), (Dir::E, 64)];
    let walk = |fw: i32, game: &mut crate::Game, assets: &mut crate::game::Assets| {
        assets.frame_w = fw;
        game.selected = 5;
        let mut s = MapScreen::new();
        s.fit(fw);
        s.centre_on_tile(x as usize, y as usize);
        let mut seen = Vec::new();
        for (dir, n) in path {
            for _ in 0..n {
                s.scroll(dir);
                assert!(fw != 640 || s.original_view() == s.view, "at 640 the tally is the view drawn");
                s.animate(&mut Ctx { game: &mut *game, assets: &*assets });
                seen.push(game.selected);
            }
        }
        seen
    };
    let narrow = walk(640, &mut game, &mut assets);
    assert!(narrow.iter().any(|&c| c != 5), "the walk leaves Fife");
    for fw in [853, 960, 1280, 1920] {
        assert_eq!(walk(fw, &mut game, &mut assets), narrow, "frame {fw}");
    }
}

/// C314: FUN_004976A1 0x004976A1 keeps a load's g_mapStartCol, and [D] a frame that widens keeps
/// the column it had; both select what a 640 frame selects there.
/// Ablation: drop the `orig_col` line from `open_on_the_player` and view (18, 0) differs from 640's.
#[test]
fn a_loaded_view_and_a_widened_frame_select_what_a_640_frame_selects() {
    let Some(mut game) = loaded((88, 29)) else { l2_testkit::skip!("no battle-before.sav fixture") };
    let mut assets = crate::game::Assets::placeholder();
    for row in (0..=NEAR.max_row()).step_by(6) {
        for col in 0..=NEAR.max_col() {
            let mut picks = Vec::new();
            for (first, then) in [(640, 640), (960, 960), (640, 960)] {
                game.selected = 3;
                game.loaded_view = Some((row, col));
                assets.frame_w = first;
                let mut s = MapScreen::new();
                s.update(&mut Ctx { game: &mut game, assets: &assets });
                assets.frame_w = then;
                s.update(&mut Ctx { game: &mut game, assets: &assets });
                s.animate(&mut Ctx { game: &mut game, assets: &assets });
                picks.push(game.selected);
            }
            assert_eq!(picks, [picks[0]; 3], "view ({row}, {col})");
        }
    }
}
