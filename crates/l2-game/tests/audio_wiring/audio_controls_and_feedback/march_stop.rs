//! #180: `Unit_Step` (`0x00465D28`) calls `Sound_StopSlot(0xc)` (`0x00426360`) when a human's army stops.

use super::*;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

/// Whether `army.wav` is still sounding once the army has marched to its destination and stopped.
fn sounding_after_march(platform: &l2_mods::Platform, human: bool) -> (bool, bool) {
    let mut g = Game::new(11);
    g.kingdom.set_county_count(1);
    g.kingdom.realms[1].in_play = true;
    g.kingdom.realms[1].is_human = human;
    g.player = 1;
    let mut u = Unit::new(UnitKind::Army, 1, 21, 20);
    (u.men, u.county, u.home_county, u.owner_is_human) = (50, 1, 1, human);
    u.troops[TroopType::Peasant.index()] = 50;
    let army = g.kingdom.campaign.units.spawn(u).expect("a free slot");
    let k = &mut g.kingdom;
    l2_kingdom::movement::order_move(&k.campaign.map, &mut k.campaign.units, army, (24, 20), l2_kingdom::movement::Routing::Direct)
        .expect("a path");

    let mut audio = Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let machine = Machine::new(ScreenId::Campaign);
    director.listen(&mut audio, &machine, &g);
    let mut marched = false;
    for _ in 0..400 {
        g.sweep_units();
        marched |= g.kingdom.campaign.units.get(army).unwrap().tile() == (24, 20);
        if !g.kingdom.campaign.units.get(army).unwrap().moving {
            break;
        }
        director.listen(&mut audio, &machine, &g);
        marched |= audio.is_playing("army.wav");
    }
    assert!(!g.kingdom.campaign.units.get(army).unwrap().moving, "the army never stopped");
    director.listen(&mut audio, &machine, &g);
    (marched, audio.is_playing("army.wav"))
}

/// Ablation: the `new_sweeps` stop in `Director::hear_the_march`, or `Game::march_stops`'s `extend` in `sweep_units`.
#[test]
fn a_human_army_coming_to_rest_cuts_its_march_sound() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let (marched, still) = sounding_after_march(&platform, true);
    assert!(marched, "the march made no sound to cut");
    assert!(!still, "Unit_Step#1,#2: army.wav played on after the stop");
}

/// Ablation: `ownerIsHuman` in `Kingdom::step_one`.
#[test]
fn an_ai_army_coming_to_rest_leaves_its_march_sound_playing() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let (marched, still) = sounding_after_march(&platform, false);
    assert!(marched, "the march made no sound");
    assert!(still, "an AI army's stop cut the sound");
}

/// Whether `army.wav` sounds right after the sweep in which the short march's army stopped, the other
/// army, 19 tiles out (21 to 40, the short one 3 tiles), still stepping. `short_first`: the short march is the lower slot.
fn sounding_when_the_short_march_stops(platform: &l2_mods::Platform, short_first: bool) -> bool {
    let mut g = Game::new(11);
    g.kingdom.set_county_count(1);
    g.kingdom.realms[1].in_play = true;
    g.kingdom.realms[1].is_human = true;
    g.player = 1;
    let mut ids = Vec::new();
    for (row, to) in [(20, 24), (22, 40)] {
        let mut u = Unit::new(UnitKind::Army, 1, 21, row);
        (u.men, u.county, u.home_county, u.owner_is_human) = (50, 1, 1, true);
        u.troops[TroopType::Peasant.index()] = 50;
        let id = g.kingdom.campaign.units.spawn(u).expect("a free slot");
        let k = &mut g.kingdom;
        l2_kingdom::movement::order_move(&k.campaign.map, &mut k.campaign.units, id, (to, row), l2_kingdom::movement::Routing::Direct)
            .expect("a path");
        ids.push(id);
    }
    let short = ids[if short_first { 0 } else { 1 }];
    let mut audio = Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let machine = Machine::new(ScreenId::Campaign);
    director.listen(&mut audio, &machine, &g);
    for _ in 0..400 {
        let was = g.kingdom.campaign.units.get(short).unwrap().moving;
        g.sweep_units();
        director.listen(&mut audio, &machine, &g);
        if was && !g.kingdom.campaign.units.get(short).unwrap().moving {
            return audio.is_playing("army.wav");
        }
    }
    panic!("the short march never stopped");
}

/// Ablation: move the stop in `Director::hear_the_march` after the per-unit loop (once per frame) and this is red.
#[test]
fn a_stop_in_a_lower_slot_is_followed_by_a_later_armys_step_and_the_march_sounds_on() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    assert!(sounding_when_the_short_march_stops(&platform, true), "Unit_Step's stop came after the later slot's march play");
}

/// Ablation: `audio.stop_effect` in `Director::hear_the_march`'s loop, or `Mixer::stop_effect`'s `paused`.
#[test]
fn a_stop_in_a_higher_slot_comes_after_the_lower_armys_step_and_the_march_goes_silent() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    assert!(!sounding_when_the_short_march_stops(&platform, false), "the later slot's stop did not cut the march");
}
