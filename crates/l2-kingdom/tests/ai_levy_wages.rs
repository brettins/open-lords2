//! Every AI levy is billed at `g_optDifficulty`: `Army_Create` (`0x004A9A9A`) through `Wages_ForUnit`
//! (`0x004AD52B`), men over 10 at difficulty 3. #462 [V]
//!
//! Red when ablated: `difficulty` in `raise_garrison_levy`, `raise_frontier_levy`, `raise_muster_levy` and
//! `raise_raiding_party`, each in its own test.

use l2_kingdom::map::MAP_TILES;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::Kingdom;

fn hardest() -> Kingdom {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    k.options.difficulty = 3;
    k.campaign.map.county = [1; MAP_TILES].into();
    for id in 1..=2 {
        let c = &mut k.counties[id];
        c.owner = id as u8;
        c.anchor_x = 20 * id as u8;
        c.anchor_y = 24;
        c.population = 2_000;
        c.happiness = 100;
        c.neighbour_count = 1;
        c.neighbours[0] = 3 - id as u8;
        let r = &mut k.realms[id];
        r.in_play = true;
        r.lord = id as u8;
        r.strength = 1;
        r.weapons = [500; 6];
    }
    k.realms[1].muster_county = 1;
    k
}

fn assert_billed_a_tenth(k: &Kingdom, unit: usize) {
    let u = k.campaign.units.get(unit).expect("the levy is on the map");
    assert!(u.men >= 30, "{} men", u.men);
    assert_eq!((u.wages, k.realms[1].wages), (u.men / 10, u.men / 10), "{} men", u.men);
}

#[test]
fn a_garrison_levy_is_billed_at_the_games_difficulty() {
    let mut k = hardest();
    k.counties[1].castle_type = 1;
    let raised = k.run_ai_garrisons(1);
    assert_eq!(raised.len(), 1);
    assert_billed_a_tenth(&k, raised[0]);
}

#[test]
fn a_frontier_levy_is_billed_at_the_games_difficulty() {
    let mut k = hardest();
    let mut enemy = Unit::new(UnitKind::Army, 2, 30, 24);
    enemy.men = 300;
    enemy.troops[TroopType::Peasant.index()] = 300;
    enemy.county = 1;
    k.campaign.units.spawn(enemy).expect("a free slot");
    let (raised, _) = k.run_ai_frontier(1);
    assert_eq!(raised.len(), 1);
    assert_billed_a_tenth(&k, raised[0]);
}

#[test]
fn the_main_army_is_billed_at_the_games_difficulty() {
    let mut k = hardest();
    k.realms[1].war_target = 2;
    let unit = k.run_ai_raise_army(1).expect("an army for the war");
    assert_billed_a_tenth(&k, unit);
}

#[test]
fn a_raiding_party_is_billed_at_the_games_difficulty() {
    let mut k = hardest();
    k.realms[1].pair_mut(2).standing = -50;
    let unit = k.run_ai_raid(1).expect("a raid");
    assert_billed_a_tenth(&k, unit);
}
