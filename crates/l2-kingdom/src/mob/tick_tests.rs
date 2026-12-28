//! The wiring: `PeasantMob_Tick`'s call to `FUN_004ABD0F` from
//! [`crate::units_tick`], and the three kinds that do not make it.

use crate::kingdom::Kingdom;
use crate::map::{flags, CampaignMap, MAP_DIM, MAP_TILES};
use crate::movement;
use crate::unit::{Unit, UnitKind};
use crate::units_tick::{Encounter, Posted, OWNERLESS};
use crate::Options;

fn kingdom(happiness: i32) -> Kingdom {
    let mut k = Kingdom::new(0x2E5);
    assert!(k.set_county_count(2));
    k.year = 1268;
    k.options = Options { armies_eat: false, ..Options::default() };

    let mut map = CampaignMap::empty();
    for i in 0..MAP_TILES {
        map.county[i] = if i % MAP_DIM < 32 { 1 } else { 2 };
    }
    for x in 0..64u8 {
        map.set_flags(x, 10, flags::ROAD);
    }
    k.campaign.map = map;
    for id in 1..=2 {
        k.counties[id].population = 500;
        k.counties[id].happiness = 70;
        k.counties[id].owner = id as u8;
        k.counties[id].anchor_x = if id == 1 { 10 } else { 50 };
        k.counties[id].anchor_y = 10;
        k.realms[id].in_play = true;
    }
    k.counties[2].happiness = happiness;
    k
}

fn walk(k: &mut Kingdom, kind: UnitKind, owner: u8) -> Vec<Posted> {
    walk_with_sorties(k, kind, owner).0
}

fn walk_with_sorties(k: &mut Kingdom, kind: UnitKind, owner: u8) -> (Vec<Posted>, Vec<Encounter>) {
    let mut u = Unit::new(kind, owner, 30, 10);
    u.men = 100;
    u.troops[0] = 100;
    u.county = 1;
    let id = k.campaign.units.spawn(u).expect("a free slot");
    movement::order_move(
        &k.campaign.map,
        &mut k.campaign.units,
        id,
        (36, 10),
        movement::Routing::Direct,
    )
    .expect("a road path");
    let (mut posted, mut sorties) = (Vec::new(), Vec::new());
    for _ in 0..80 {
        let out = k.tick_units();
        posted.extend(out.posted);
        sorties.extend(out.sorties);
    }
    (posted, sorties)
}

#[test]
fn a_mob_crossing_a_border_writes_to_the_counties_owner_and_takes_ten() {
    let mut k = kingdom(70);
    let posted = walk(&mut k, UnitKind::PeasantMob, OWNERLESS);
    let letters: Vec<_> = posted
        .iter()
        .filter_map(|p| match p {
            Posted::Letter(l) => Some((l.from, l.to, l.group, l.category, l.county)),
            _ => None,
        })
        .collect();
    assert_eq!(letters, vec![(0, 2, super::GROUP_PEOPLE_TROUBLED, 3, 2)], "{posted:?}");
    assert_eq!(k.counties[2].happiness, 60);
    assert_eq!(k.counties[2].shown_events, -10);
}

#[test]
fn a_mob_entering_a_wretched_county_raises_it_and_leaves_it_independent() {
    let mut k = kingdom(4);
    k.counties[2].unrest = 3;
    let posted = walk(&mut k, UnitKind::PeasantMob, OWNERLESS);
    let groups: Vec<u16> = posted
        .iter()
        .filter_map(|p| match p {
            Posted::Letter(l) => Some(l.group),
            _ => None,
        })
        .collect();
    assert_eq!(groups, vec![super::GROUP_REVOLUTION_SPREAD], "{posted:?}");
    assert_eq!(k.counties[2].owner, 0, "County_RaiseRevolt makes it independent");
    assert_eq!(k.counties[2].population, 350, "30% of 500 left with the mob");
    assert_eq!((k.counties[2].happiness, k.counties[2].unrest), (24, 0));
}

/// Ablation: widen the kind test to `is_combatant()` and the army row goes red.
#[test]
fn an_army_and_a_merchant_crossing_the_same_border_say_none_of_this() {
    for kind in [UnitKind::Army, UnitKind::Merchant] {
        let mut k = kingdom(70);
        let posted = walk(&mut k, kind, 1);
        let mob_letters: Vec<_> = posted
            .iter()
            .filter(|p| matches!(p, Posted::Letter(l) if (0x9A..=0x9C).contains(&l.group)))
            .collect();
        assert!(mob_letters.is_empty(), "{kind:?}: {posted:?}");
        assert_eq!(k.counties[2].happiness, 70, "{kind:?} took nothing");
    }
}

/// `County_RaiseRevolt` ends in `County_MakeIndependent` (`0x004AC3C6`), whose tail sends a
/// besieged garrison out onto its besieger.
#[test]
fn a_revolt_that_a_mob_raises_hands_up_the_sortie_of_a_besieged_garrison() {
    let mut k = kingdom(4);
    k.counties[2].unrest = 3;
    let g = k.campaign.units.spawn(Unit::new(UnitKind::Army, 2, 50, 10)).unwrap();
    let b = k.campaign.units.spawn(Unit::new(UnitKind::Army, 1, 51, 10)).unwrap();
    crate::station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 2)]).unwrap();
    k.campaign.units.get_mut(g).unwrap().besieged_by = b as u8;
    k.campaign.units.get_mut(b).unwrap().besieging_county = 2;
    let (_, sorties) = walk_with_sorties(&mut k, UnitKind::PeasantMob, OWNERLESS);
    assert_eq!(k.counties[2].owner, 0);
    assert_eq!(sorties, vec![Encounter { mover: g, occupant: b, county: 2 }]);
}

fn band(k: &mut Kingdom, kind: UnitKind, men: i32, x: u8) -> usize {
    let mut u = Unit::new(kind, if kind == UnitKind::Army { 1 } else { OWNERLESS }, x, 10);
    (u.men, u.troops[0], u.county) = (men, men, 1);
    k.campaign.units.spawn(u).unwrap()
}

/// `PeasantMob_Tick` (`0x00465486`) frees a standing or walking mob at `menTotal < 0x1E`; `Army_Tick` (`0x0046521F`) has no
/// such test. Ablations: the test in `tick_units`; its `<` as `<=`; its kind test.
#[test]
fn a_mob_under_thirty_men_is_gone_on_the_next_tick() {
    let mut k = kingdom(70);
    let standing = band(&mut k, UnitKind::PeasantMob, 29, 5);
    let walking = band(&mut k, UnitKind::PeasantMob, 29, 8);
    let thirty = band(&mut k, UnitKind::PeasantMob, 30, 12);
    let army = band(&mut k, UnitKind::Army, 29, 16);
    movement::order_move(&k.campaign.map, &mut k.campaign.units, walking, (11, 10), movement::Routing::Direct).unwrap();
    k.tick_units();
    let left = [standing, walking, thirty, army].map(|id| k.campaign.units.get(id).is_some());
    assert_eq!(left, [false, false, true, true]);
}

/// `County_RaiseRevolt` (`0x004AC185`) takes 30% of 90 people, 27: they leave the county and no band stays.
/// Ablation: the men test in `tick_units`.
#[test]
fn a_revolt_in_a_county_under_a_hundred_people_leaves_no_band() {
    let mut k = kingdom(4);
    k.counties[2].population = 90;
    walk(&mut k, UnitKind::PeasantMob, OWNERLESS);
    assert_eq!((k.counties[2].owner, k.counties[2].population), (0, 63));
    let men: Vec<i32> = k.campaign.units.iter().map(|(_, u)| u.men).collect();
    assert_eq!(men, vec![100], "only the mob that walked in");
}
