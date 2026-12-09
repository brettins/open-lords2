#![allow(unused_imports)]
use super::*;
use super::minimap_and_seasons::*;
use super::*;
use super::view_tests::*;
use super::interaction_tests::*;
use super::fog_and_march_tests::*;
use common::*;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::input::Key;
use l2_game::screen::Ctx;
use l2_game::screen::Machine;
use l2_game::screen::Screen;
use l2_game::screen::ScreenId;
use l2_game::screen::Transition;
use l2_game::screens::county::Panel;
use l2_game::screens::map;
use l2_game::screens::map::MapScreen;
use l2_game::shell::font;
use l2_game::Game;
use l2_view::campaign;
use l2_view::chrome;
use l2_view::Canvas;

/// If any of the three stops being true the feature has gone, and this fails
/// instead of a person noticing weeks later. C59.
#[test]
fn the_county_town_flies_its_owners_flag_and_the_wave_advances() {
    let (mut game, assets) = world!();
    let county = (1..=game.kingdom.county_count as u8)
        .find(|&id| game.is_players(id))
        .expect("the player holds a county");
    game.select(county);

    let owner = game.kingdom.counties[county as usize].owner as usize;
    let shield = game.kingdom.realms[owner].shield_index;
    assert!(
        (1..=5).contains(&shield),
        "realm {owner} carries shield {shield}, which flies nothing"
    );

    let (mut screen, canvas) = town_view(&mut game, &assets, county);
    let sheet = assets.map.flag_sheet(screen.zoom()).expect("Flags1a.pl8 is in the install");
    let frame_of = |shield: u8, phase: u8| {
        let i = campaign::flag_frame(shield, phase).expect("a shield of 1 ..= 5 has a frame");
        sheet.frame(i).expect("Flags1a.pl8 holds forty 32 x 24 frames")
    };

    let f = frame_of(shield, 0);
    assert_eq!((f.width, f.height), (32, 24), "the first forty frames are 32 x 24");
    let (at, ink) = find_sprite(&canvas, &f)
        .expect("the county town flies its owner's flag, and it is not on the canvas");
    assert!(
        ink >= 200,
        "the flag matched on only {ink} opaque pixels, which is too few to be the flag"
    );

    assert!(at.0 < campaign::PANEL_X, "the flag is on the map, not in the sidebar");

    let other = if shield == 5 { 1 } else { shield + 1 };
    game.kingdom.realms[owner].shield_index = other;
    let (_, moved) = town_view(&mut game, &assets, county);
    assert_eq!(
        find_sprite(&moved, &frame_of(other, 0)).map(|(p, _)| p),
        Some(at),
        "with shield {other} the same pixel must fly shield {other}'s flag"
    );
    game.kingdom.realms[owner].shield_index = shield;

    for _ in 0..16 {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        screen.animate(&mut ctx);
    }
    let waved = draw(&mut screen, &mut game, &assets);
    assert_eq!(
        find_sprite(&waved, &frame_of(shield, 1)).map(|(p, _)| p),
        Some(at),
        "sixteen ticks is one phase, so the same pixel must now fly phase 1"
    );
}

/// The second half of `FUN_004071A0`, and the half that is easy to get wrong by
/// reading the county instead of the unit standing in it:
///
/// The measurement is a **count**, not a position: the town of the same county
/// is flying a flag of its own a few tiles away, so what is asserted is that
/// taking the garrison out removes **exactly one** flag and leaves the other
/// standing. C59.
#[test]
fn a_garrisoned_castle_flies_the_garrisons_shield_and_an_empty_one_flies_nothing() {
    let (mut game, assets) = world!();
    let county = game
        .kingdom
        .county_ids()
        .find(|&id| game.is_players(id as u8))
        .expect("the player holds a county");
    game.select(county as u8);

    let owner = game.kingdom.counties[county].owner as usize;
    let town_shield = game.kingdom.realms[owner].shield_index;
    let garrison_shield = if town_shield == 5 { 1 } else { town_shield + 1 };

    // CNEW-garrison-lifecycle: the garrison is an army, restored through the station.
    let (ax, ay) = (game.kingdom.counties[county].anchor_x, game.kingdom.counties[county].anchor_y);
    let army = l2_kingdom::Unit::new(l2_kingdom::UnitKind::Army, owner as u8, ax, ay);
    let unit = game.kingdom.campaign.units.spawn(army).expect("a free slot");
    game.kingdom.campaign.units.get_mut(unit).expect("the slot exists").shield = garrison_shield;
    {
        let c = &mut game.kingdom.counties[county];
        c.castle_type = c.castle_type.max(1);
    }
    l2_kingdom::station::restore(&mut game.kingdom.counties, &mut game.kingdom.campaign.units, &[(unit, county as u8)]).expect("one garrison");

    let mut screen = MapScreen::new();
    {
        let c = &game.kingdom.counties[county];
        screen.centre_on_tile(c.anchor_x as usize, c.anchor_y as usize);
    }
    let held = draw(&mut screen, &mut game, &assets);

    let sheet = assets.map.flag_sheet(screen.zoom()).expect("Flags1a.pl8 is in the install");
    let frame_of = |shield: u8| {
        sheet
            .frame(campaign::flag_frame(shield, 0).expect("a shield of 1 ..= 5 has a frame"))
            .expect("Flags1a.pl8 holds forty 32 x 24 frames")
    };
    let castle_flag = frame_of(garrison_shield);
    let town_flag = frame_of(town_shield);

    let (before, ink) = sprite_positions(&held, &castle_flag);
    assert!(
        !before.is_empty(),
        "the garrisoned castle of county {county} flies no flag: shield {garrison_shield}"
    );
    assert!(ink >= 200, "matched on {ink} opaque pixels, too few to be a flag");
    let towns_before = sprite_positions(&held, &town_flag).0.len();

    let held_unit = game.kingdom.campaign.units.remove(unit).expect("the garrison");
    l2_kingdom::station::restore(&mut game.kingdom.counties, &mut game.kingdom.campaign.units, &[]).expect("one garrison");
    let empty = draw(&mut screen, &mut game, &assets);
    assert!(
        sprite_positions(&empty, &castle_flag).0.is_empty(),
        "an empty castle must fly nothing, and shield {garrison_shield}'s flag is still there"
    );
    assert_eq!(
        sprite_positions(&empty, &town_flag).0.len(),
        towns_before,
        "and the town's own flag reads the county's owner, so it must not have moved"
    );

    game.kingdom.counties[county].castle_type = 0;
    game.kingdom.campaign.units.put(unit, held_unit);
    l2_kingdom::station::restore(&mut game.kingdom.counties, &mut game.kingdom.campaign.units, &[]).expect("one garrison");
    let bare = draw(&mut screen, &mut game, &assets);
    assert!(
        sprite_positions(&bare, &castle_flag).0.is_empty(),
        "`content <= 0x14` is the bare plot, and an unbuilt castle flies nothing"
    );
}

