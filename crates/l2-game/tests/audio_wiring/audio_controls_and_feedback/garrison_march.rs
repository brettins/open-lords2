//! #161: `Unit_StepOnce` (`0x0046634D`) returns code 6 before `Unit_MoveInFacing`,
//! so `Army_GarrisonApply` (`0x004A79A3`) puts the army in its castle in silence.

use super::*;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

fn heard_after(platform: &l2_mods::Platform, garrison: bool) -> Vec<String> {
    let mut g = Game::new(11);
    g.kingdom.set_county_count(1);
    let c = &mut g.kingdom.counties[1];
    (c.owner, c.castle_type, c.anchor_x, c.anchor_y) = (2, 1, 22, 20);
    g.kingdom.realms[2].in_play = true;
    g.player = 1;
    let mut u = Unit::new(UnitKind::Army, 2, 20, 20);
    (u.men, u.county, u.home_county) = (50, 1, 1);
    u.troops[TroopType::Peasant.index()] = 50;
    let army = g.kingdom.campaign.units.spawn(u).expect("a free slot");

    let mut audio = Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let machine = Machine::new(ScreenId::Campaign);
    director.listen(&mut audio, &machine, &g);
    if garrison {
        let k = &mut g.kingdom;
        l2_kingdom::conquest::garrison_apply(
            &k.tables, &k.campaign.map, &mut k.counties, &k.realms, &mut k.campaign.units, army, 1,
        )
        .expect("the castle takes it");
    } else {
        g.kingdom.campaign.units.get_mut(army).unwrap().x = 21;
    }
    director.listen(&mut audio, &machine, &g);
    audio.heard().into_iter().map(str::to_owned).collect()
}

/// Ablation: the `garrison_county != 0` skip in `Director::hear_the_march`.
#[test]
fn an_ai_army_steps_with_army_wav_and_garrisons_in_silence() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no army.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let step = heard_after(&platform, false);
    assert!(step.iter().any(|n| n == "army.wav"), "Unit_MoveInFacing#4: a step sounds; heard {step:?}");
    let garrisoned = heard_after(&platform, true);
    assert!(!garrisoned.iter().any(|n| n == "army.wav"), "the jump onto the castle sounded: {garrisoned:?}");
}
