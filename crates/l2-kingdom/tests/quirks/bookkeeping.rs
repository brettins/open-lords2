//! C444: the original's sums and bills that a switch puts right.

use super::{pair, T};
use l2_kingdom::county::County;
use l2_kingdom::realm::Realm;
use l2_kingdom::siege::{record_castle_damage, SiegeScars, CASTLE_DEGRADED_DAMAGED};
use l2_kingdom::tables::{Commodity, Season};
use l2_kingdom::{industry, population, Quirk, Quirks};

/// B104. Ablation: the `WaitingLetterLosesItsNumber` test in `update_one`, either way.
#[test]
fn a_waiting_plague_letter_keeps_its_number_when_fixed() {
    let (faithful, fixed) = pair(Quirk::WaitingLetterLosesItsNumber);
    for (quirks, kept) in [(faithful, false), (fixed, true)] {
        let mut c = County::new();
        (c.population, c.happiness, c.health_band) = (1000, 50, 2);
        (c.event_population_pct, c.event_fired) = (-20, true);
        population::update_one(T, &mut c, Season::Winter, quirks);
        let told = c.event_population_swing;
        assert!(told > 0);
        // A county that has shrunk since does not cut the old figure.
        c.population = 10;
        population::update_one(T, &mut c, Season::Spring, quirks);
        assert_eq!(c.event_population_swing, if kept { told } else { 0 });
        c.event_fired = false;
        population::update_one(T, &mut c, Season::Summer, quirks);
        assert_eq!(c.event_population_swing, 0, "the letter was read");
    }
}

/// B97. Ablation: the `ForecastAtFullStaffing` test in `industry::preview`, either way.
#[test]
fn a_part_staffed_mine_forecasts_what_it_makes_when_fixed() {
    let forecast = |quirks: Quirks| {
        let mut c = County::new();
        (c.owner, c.population, c.pop_band) = (1, 1000, 20);
        let job = T.commodity[Commodity::Stone.index()].job;
        c.labour[job] = 200;
        let i = &mut c.industry[Commodity::Stone.index()];
        (i.enabled, i.has_resource, i.capacity, i.last_efficiency) = (true, true, 200, 40);
        let share = industry::WeaponShare::single_smith(T, c.weapon_type);
        let mut r = Realm::new();
        industry::preview(T, &mut c, Commodity::Stone, &r, share, true, quirks);
        let said = c.industry[Commodity::Stone.index()].next_season;
        industry::produce(T, &mut c, &mut r, Commodity::Stone, true);
        (said, r.stone)
    };
    let (faithful, fixed) = pair(Quirk::ForecastAtFullStaffing);
    let ((low, made), (right, same)) = (forecast(faithful), forecast(fixed));
    assert_eq!((right, same), (made, made));
    assert!(low < made, "{low} forecast, {made} made");
}

/// B347. Ablation: the `RealmHealthOverflows` test in `update_realm_totals`, either way.
#[test]
fn four_healthy_counties_average_ninety_when_fixed() {
    let (faithful, fixed) = pair(Quirk::RealmHealthOverflows);
    for (quirks, mean) in [(faithful, 26), (fixed, 90)] {
        let mut counties = vec![County::new(); 5];
        counties.iter_mut().skip(1).for_each(|c| (c.owner, c.health_meter) = (1, 90));
        let mut r = Realm::new();
        l2_kingdom::ai::update_realm_totals(&mut r, &counties, 4, 1, 0, 0, quirks);
        assert_eq!(r.mean_health, mean);
    }
}

fn hurt(moat: u16, wall: u16) -> SiegeScars {
    SiegeScars { moat_filled: moat, wall_damage: wall, ..Default::default() }
}

/// B84: 10 stone cells down, half paid and half built, then an assault that adds `wall` more.
fn second_assault(quirks: Quirks, wall: u16) -> County {
    let mut c = County::new();
    assert!(record_castle_damage(&mut c, 3, hurt(4, 10), quirks));
    assert_eq!((c.castle_stone_owed, c.castle_work_left), (150, 170));
    (c.castle_stone_owed, c.castle_work_left, c.castle_percent) = (75, 85, 50);
    assert!(record_castle_damage(&mut c, 3, hurt(4, 10 + wall), quirks), "the ruins are kept either way");
    assert_eq!((c.castle_degraded, c.siege_scars), (CASTLE_DEGRADED_DAMAGED, hurt(4, 10 + wall)));
    c
}

/// Ablation: the `RepairIsBilledAgain` test in `record_castle_damage`, either way.
#[test]
fn a_second_assault_bills_only_its_own_damage_when_fixed() {
    let (faithful, fixed) = pair(Quirk::RepairIsBilledAgain);
    let bill = |c: &County| (c.castle_stone_owed, c.castle_stone_total, c.castle_work_left, c.castle_work_total);
    assert_eq!(bill(&second_assault(faithful, 0)), (150, 150, 170, 170));
    let quiet = second_assault(fixed, 0);
    assert_eq!((bill(&quiet), quiet.castle_percent), ((75, 150, 85, 170), 50), "a quiet assault leaves the repair alone");
    assert_eq!(bill(&second_assault(faithful, 2)), (180, 180, 200, 200));
    assert_eq!(bill(&second_assault(fixed, 2)), (105, 180, 115, 200));
}
