//! #160: a split into a castle names a castle the screens could have offered it.

use super::*;
use crate::net::digest;
use l2_kingdom::divide::{SplitBasket, SplitInto};
use l2_kingdom::map::{flags, index, terrain};
use l2_kingdom::unit::{Unit, UnitKind};

/// Realm 2 (slot 1) holds county 2 with a castle at (5, 5); realm 1 holds county 1's at (6, 5).
fn world() -> (Game, usize) {
    let mut g = Game::new(5);
    g.kingdom.set_county_count(3);
    g.seats = vec![(PlayerSlot::new(0), 1), (PlayerSlot::new(1), 2)];
    for (county, x) in [(1, 6), (2, 5)] {
        g.kingdom.counties[county].owner = county as u8;
        g.kingdom.counties[county].castle_type = 1;
        let m = &mut g.kingdom.campaign.map;
        let t = index(x, 5);
        (m.flags[t], m.terrain[t], m.county[t]) = (flags::SETTLEMENT, terrain::CASTLE_PLOT + 1, county as u8);
    }
    g.kingdom.campaign.map.county[index(5, 6)] = 2;
    let mut army = Unit::new(UnitKind::Army, 2, 5, 7);
    (army.troops[0], army.men) = (5_000, 5_000);
    let id = g.kingdom.campaign.units.spawn(army).unwrap();
    (g, id)
}

fn split(army: usize, county: u8, tile: (u8, u8)) -> GameCommand {
    SplitArmy { army, basket: SplitBasket::default(), into: SplitInto::Castle { county, tile } }.into()
}

/// Ablation: each test in `offers_castle_split`.
#[test]
fn a_castle_split_names_the_senders_own_castle_with_room() {
    let (mut g, army) = world();
    g.player = 2;
    assert_eq!(g.refusal(&split(army, 2, (5, 5))), None, "the 0xA6 offer");
    for cmd in [split(army, 2, (5, 6)), split(army, 1, (6, 5)), split(army, 1, (5, 5))] {
        assert!(g.refusal(&cmd).is_some(), "not a castle, a rival's, or not that county's: {cmd:?}");
        let before = (digest(&g), g.net.refused);
        g.apply(PlayerSlot::new(1), &cmd);
        assert_eq!((digest(&g), g.net.refused), (before.0, before.1 + 1));
    }
    let spoils: [fn(&mut l2_kingdom::County); 3] =
        [|c| c.castle_ruined = true, |c| c.castle_degraded = 1, |c| c.castle_type = 0];
    for spoil in spoils {
        let mut ruined = g.clone();
        spoil(&mut ruined.kingdom.counties[2]);
        ruined.player = 2;
        assert!(ruined.refusal(&split(army, 2, (5, 5))).is_some(), "ruined, under construction, or no room");
    }
    let mut besieged = g.clone();
    let mut garrison = Unit::new(UnitKind::Army, 2, 5, 5);
    (garrison.men, garrison.besieged_by) = (10, 1);
    let k = &mut besieged.kingdom;
    let id = k.campaign.units.spawn(garrison).unwrap();
    // C311: county `+0x1BC` is written only through the station.
    l2_kingdom::station::restore(&mut k.counties, &mut k.campaign.units, &[(id, 2)]).unwrap();
    assert!(besieged.refusal(&split(army, 2, (5, 5))).is_some(), "a besieged garrison");
    let mut fits = g.clone();
    let u = fits.kingdom.campaign.units.get_mut(army).unwrap();
    (u.troops[0], u.men) = (10, 10);
    assert_eq!(fits.refusal(&split(army, 2, (5, 5))), None, "an army that now fits: still a split");
}
