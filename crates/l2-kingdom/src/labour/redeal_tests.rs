use crate::conquest::Restore;
use crate::county::{County, MAX_COUNTIES};
use crate::explore::Explored;
use crate::levy::{create_army, LevyBasket, Muster};
use crate::map::{CampaignMap, MAP_TILES};
use crate::mercenary::MercenaryBands;
use crate::ration::Sowing;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::{Season, Tables, JOB_GRAIN_FARMING, JOB_IDLE_TOWNSFOLK, JOB_WOOD_CUTTING};
use crate::unit::{ArmyNames, Units};

const T: &Tables = &Tables::DEFAULT;
const R: Restore = Restore { armies_eat: true, county_count: 1, ..Restore::NEUTRAL };

struct World {
    map: CampaignMap,
    counties: [County; MAX_COUNTIES],
    realms: [Realm; MAX_REALMS],
    units: Units,
    names: ArmyNames,
    bands: MercenaryBands,
}

fn world() -> World {
    let mut map = CampaignMap::empty();
    map.county = [1; MAP_TILES].into();
    let mut counties: [County; MAX_COUNTIES] = core::array::from_fn(|_| County::new());
    let c = &mut counties[1];
    c.owner = 1;
    c.population = 500;
    c.pop_band = c.compute_pop_band();
    c.happiness = 100;
    c.herd = 100;
    c.grain = 5_000;
    c.ration_wanted = 3;
    c.ration_split = 100;
    crate::labour::allocate(c);
    let mut realms: [Realm; MAX_REALMS] = core::array::from_fn(|_| Realm::new());
    realms[1].in_play = true;
    World { map, counties, realms, units: Units::new(), names: ArmyNames::new(), bands: MercenaryBands::init(14) }
}

impl World {
    fn raise(&mut self, men: i32, band: Option<u8>) -> usize {
        self.raise_with(men, band, R)
    }

    fn raise_with(&mut self, men: i32, band: Option<u8>, r: Restore) -> usize {
        let basket = LevyBasket::seed(&self.realms[1], men);
        create_army(
            T, &self.map, &mut self.counties, &mut self.realms, &mut self.units, &mut self.names, &basket,
            Muster { realm: 1, county: 1, happiness_cost: 0, year: 1268 },
            band.map(|b| (&mut self.bands, b)),
            &mut Explored::new(),
            0,
            r,
        )
        .expect("the county raises an army")
    }

    fn disband(&mut self, army: usize, r: Restore) {
        crate::divide::disband(
            T, &mut self.counties, &mut self.realms, &mut self.units, &mut self.names, &mut self.bands, army, 0, &self.map, r,
        )
        .expect("the army goes home");
    }

    fn people_at_work(&self) -> i32 {
        self.counties[1].labour.iter().sum()
    }
}

/// `Army_Create` (`0x004A9A9A`) deals the jobs after `Levy_DebitPopulation`, twice: the first deal has no ceilings,
/// so only the second puts the 25% share of 400 on wood. `[V]` Red when ablated: the loop in `create_army`, or one round of it.
#[test]
fn raising_an_army_deals_the_jobs_to_the_people_who_stay() {
    let mut w = world();
    w.raise(100, None);
    let c = &w.counties[1];
    assert_eq!(c.population, 400);
    assert_eq!(w.people_at_work(), 400);
    assert_eq!((c.labour[JOB_WOOD_CUTTING], c.labour[JOB_IDLE_TOWNSFOLK]), (100, 300));
}

/// `Mercenary_Hire` (`0x004AC7F3`) and `Army_RecountCountyTroops` (`0x004AD6C0`) come before `Ration_Apply`
/// (`0x0044DF5F`) in `Army_Create`: 400 people and 300 troops, 100 cows' dairy feeds 500 and
/// 20 head at 10 a head feed the other 200. `[V]` Red when ablated: `recount_troops` in `create_army`.
#[test]
fn a_hired_band_is_fed_in_the_county_it_was_hired_in() {
    let mut w = world();
    w.raise(100, None);
    assert_eq!(w.counties[1].herd_eaten, 0);
    let mut w = world();
    w.raise(100, Some(2));
    assert_eq!(w.counties[1].friendly_troops, 300);
    assert_eq!(w.counties[1].herd_eaten, 20);
}

/// `Army_Disband` (`0x00438681`) adds the men to the population (`+0x24`) and to the idle, then deals the jobs again:
/// 25% of 500 on wood. `[V]` Red when ablated: the loop in `disband`.
#[test]
fn a_disbanded_army_goes_back_to_work() {
    let mut w = world();
    let army = w.raise(100, None);
    w.disband(army, R);
    let c = &w.counties[1];
    assert_eq!(c.population, 500);
    assert_eq!(w.people_at_work(), 500);
    assert_eq!((c.labour[JOB_WOOD_CUTTING], c.labour[JOB_IDLE_TOWNSFOLK]), (125, 375));
}

/// `County_MakeIndependent` (`0x004AC3C6`) calls `Ration_Apply` (`0x0044DF5F`), which leaves `+0x18C` and `+0x190`
/// alone; `Ration_ApplyAll` (`0x0044BF04`) writes those. `[V]` Red when ablated: `ration::apply` for `ration::preview` in `redeal`.
#[test]
fn a_county_going_independent_keeps_what_it_ate_last_season() {
    let mut w = world();
    w.raise(100, Some(2));
    w.counties[1].herd_eaten_shadow = 7;
    w.counties[1].grain_eaten_shadow = 9;
    crate::conquest::make_independent(T, &mut w.counties, &mut w.realms, 1, &w.map, R);
    let c = &w.counties[1];
    assert_eq!((c.herd_eaten_shadow, c.grain_eaten_shadow), (7, 9));
    assert_eq!(w.people_at_work(), 400);
    assert_eq!(c.labour[JOB_WOOD_CUTTING], 0);
}

/// `Army_RecountCountyTroops` (`0x004AD6C0`, `004a0000.c:5649-5653`) runs `Ration_Apply(c, g_seasonNext)` on every county,
/// so an army raised in autumn holds back the neighbour's seed too. `[V]`
/// Red when ablated: `recount_troops` in `create_army`, the one in `unit::destroy`, or `r.sowing` in place of the next
/// season's in `recount_troops`.
#[test]
fn an_army_raised_or_disbanded_in_autumn_holds_back_the_neighbours_seed() {
    let r = Restore { county_count: 2, season_next: Season::Winter, sowing: Sowing::new(Season::Autumn, false), ..R };
    let mut w = world();
    let n = &mut w.counties[2];
    n.owner = 1;
    n.population = 500;
    n.pop_band = n.compute_pop_band();
    n.grain = 1_000;
    n.fields_grain = 4;
    n.labour[JOB_GRAIN_FARMING] = 200;
    let seed = crate::ration::seed_reserved(T, n, Sowing::new(Season::Winter, false));
    assert!(seed > 0);
    let army = w.raise_with(100, None, r);
    assert_eq!(w.counties[2].grain_available, 1_000 - seed);
    w.counties[2].grain_available = 0;
    w.disband(army, r);
    assert_eq!(w.counties[2].grain_available, 1_000 - seed);
}

/// `Army_RecountCountyTroops` (`0x004AD6C0`) calls `Grain_LabourEstimate` (`0x0044D374`) and `Herd_LabourEstimate`
/// (`0x0044DD4D`) whole, so the neighbour's grain and cattle forecasts are worked out again too. `[V]`
/// Red when ablated: `grain_preview` in `grain_estimate`, or `herd_preview` in `herd_estimate`.
#[test]
fn an_army_raised_next_door_works_the_forecasts_out_again() {
    let r = Restore { county_count: 2, season_next: Season::Winter, ..R };
    let mut w = world();
    let n = &mut w.counties[2];
    n.owner = 1;
    n.population = 500;
    n.pop_band = n.compute_pop_band();
    n.ration_wanted = 3;
    n.grain = 5_000;
    n.herd = 20;
    n.ration_split = 0;
    (n.grain_change_expected, n.herd_change_expected, n.herd_deaths_expected) = (777, 777, 777);
    w.raise_with(100, None, r);
    let n = &w.counties[2];
    assert_eq!((n.herd_eaten, n.grain_eaten, n.grain_change_expected, n.herd_deaths_expected, n.herd_change_expected), (0, 67, -67, 10, -10));
}
