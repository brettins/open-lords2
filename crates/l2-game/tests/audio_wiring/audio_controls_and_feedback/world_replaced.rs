//! #285, #178: `Save_Read` (`0x004ADFE6`) and `FUN_004976A1` (`0x004976A1`) call no
//! `Sound_RestartSlot`; slot 3's six calls are `00460000.c:4562`, `:5629`-`:5667`, `:5699`.

use super::*;
use l2_kingdom::map::flags;
use l2_kingdom::unit::{Unit, UnitKind};

const FIELD: (u8, u8) = (11, 10);

/// The player's county 1 with one farmland tile and one merchant.
fn a_world(field: u8, weapon: usize, merchant_x: u8) -> Game {
    let mut g = world();
    g.kingdom.counties[1].weapon_type = weapon;
    g.kingdom.campaign.map.set_flags(FIELD.0, FIELD.1, flags::FARMLAND);
    g.kingdom.campaign.map.set_terrain(FIELD.0, FIELD.1, field);
    let u = Unit::new(UnitKind::Merchant, 1, merchant_x, 20);
    g.kingdom.campaign.units.spawn(u).expect("a free slot");
    g
}

// Ablate: `self.meet_the_world(game)` in `Director::listen`, and all three are heard.
#[test]
fn a_world_that_replaces_another_is_met_in_silence_and_then_heard() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no dest_ind.wav");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let mut audio = Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let mut machine = Machine::new(APP_ROOT);
    machine.push(ScreenId::Campaign);

    let mut game = a_world(9, 0, 20);
    director.listen(&mut audio, &machine, &game);

    let mut loaded = a_world(0, 1, 30);
    loaded.worlds = game.worlds + 1;
    game = loaded;
    director.listen(&mut audio, &machine, &game);
    for wav in ["dest_ind.wav", "merchant.wav", "stonecut.wav"] {
        assert!(!audio.heard().contains(&wav), "{wav} on a load: {:?}", audio.heard());
    }

    game.kingdom.campaign.map.set_terrain(FIELD.0, FIELD.1, 9);
    director.listen(&mut audio, &machine, &game);
    game.kingdom.campaign.map.set_terrain(FIELD.0, FIELD.1, 0);
    director.listen(&mut audio, &machine, &game);
    assert!(audio.heard().contains(&"dest_ind.wav"), "a field wrecked after the load: {:?}", audio.heard());
}
