//! #161: `Unit_StepOnce` (`0x0046634D`) returns code 6 before `Unit_MoveInFacing`,
//! so `Army_GarrisonApply` (`0x004A79A3`) puts the army in its castle in silence;
//! `FUN_00437535` takes it out by `Unit_UnlinkFromTile`/`Unit_LinkToTile`, also silent.

use super::*;
use l2_kingdom::station;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

fn heard_after(platform: &l2_mods::Platform, garrison: bool, leave: bool) -> Vec<String> {
    let mut g = Game::new(11);
    g.kingdom.set_county_count(1);
    let c = &mut g.kingdom.counties[1];
    (c.owner, c.castle_type, c.anchor_x, c.anchor_y) = (2, 1, 22, 20);
    g.kingdom.realms[2].in_play = true;
    g.player = 1;
    let mut u = Unit::new(UnitKind::Army, 2, 21, 20);
    (u.men, u.county, u.home_county) = (50, 1, 1);
    u.troops[TroopType::Peasant.index()] = 50;
    let army = g.kingdom.campaign.units.spawn(u).expect("a free slot");

    let mut audio = Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let machine = Machine::new(ScreenId::Campaign);
    director.listen(&mut audio, &machine, &g);
    if garrison {
        let k = &mut g.kingdom;
        let field = station::field_army(&k.campaign.units, army).expect("a field army");
        let (units, names, bands) = (&mut k.campaign.units, &mut k.campaign.names, &mut k.campaign.mercenaries);
        let map = &k.campaign.map;
        let (difficulty, quirks) = (k.options.difficulty, k.options.quirks);
        let arrival =
            station::enter(&k.tables, map, &mut k.counties, &mut k.realms, units, names, bands, field, 1, difficulty, quirks);
        assert!(matches!(arrival, l2_kingdom::conquest::CastleArrival::Garrisoned(_)), "{arrival:?}");
        assert_eq!(g.kingdom.campaign.units.get(army).unwrap().tile(), (22, 20), "garrisoning moved it");
    } else {
        g.kingdom.campaign.units.get_mut(army).unwrap().x = 22;
    }
    director.listen(&mut audio, &machine, &g);
    if leave {
        let inside = station::garrison(&g.kingdom.campaign.units, army).expect("a garrison");
        let left = g.kingdom.leave_castle(inside);
        assert!(matches!(left, l2_kingdom::conquest::LeftCastle::Marched { tile, .. } if tile != (22, 20)), "{left:?}");
        director.listen(&mut audio, &machine, &g);
    }
    audio.heard().into_iter().map(str::to_owned).collect()
}

/// Ablation: `*inside` in `Director::hear_the_march`'s skip.
#[test]
fn an_ai_army_steps_with_army_wav_and_garrisons_in_silence() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let step = heard_after(&platform, false, false);
    assert!(step.iter().any(|n| n == "army.wav"), "Unit_MoveInFacing#4: a step sounds; heard {step:?}");
    let garrisoned = heard_after(&platform, true, false);
    assert!(!garrisoned.iter().any(|n| n == "army.wav"), "the jump onto the castle sounded: {garrisoned:?}");
}

/// Ablation: `*was_inside` in `Director::hear_the_march`'s skip.
#[test]
fn a_garrison_leaving_its_castle_makes_no_march_sound() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let left = heard_after(&platform, true, true);
    assert!(!left.iter().any(|n| n == "army.wav"), "leaving the castle sounded: {left:?}");
}

/// CNEW-garrison-lifecycle: `Unit_MoveInFacing` (`0x00466D84`) moves one neighbour tile, so a
/// field army two tiles on in one frame took `FUN_00437535`'s silent jump (`step_out`'s repeat
/// exit). Ablation: the distance clause in `Director::hear_the_march`'s skip.
#[test]
fn a_jump_of_more_than_one_tile_is_silent() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let mut g = Game::new(11);
    g.kingdom.set_county_count(1);
    g.player = 1;
    let army = g.kingdom.campaign.units.spawn(Unit::new(UnitKind::Army, 2, 20, 20)).expect("a free slot");
    let mut audio = Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let machine = Machine::new(ScreenId::Campaign);
    director.listen(&mut audio, &machine, &g);
    g.kingdom.campaign.units.get_mut(army).unwrap().x = 22;
    director.listen(&mut audio, &machine, &g);
    let heard: Vec<String> = audio.heard().into_iter().map(str::to_owned).collect();
    assert!(!heard.iter().any(|n| n == "army.wav"), "the two-tile jump sounded: {heard:?}");
}
