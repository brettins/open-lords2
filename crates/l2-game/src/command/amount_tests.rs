//! #160: the amounts a rule checks itself — Trade's `qty`, a levy's basket, cost and
//! band, a split's basket.

use super::*;
use l2_kingdom::divide::{SplitBasket, SplitInto};
use l2_kingdom::levy::{set_percent, LevyBasket};
use l2_kingdom::trade::Good;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

fn realm_one() -> Game {
    let mut g = Game::new(5);
    g.kingdom.set_county_count(3);
    g.kingdom.counties[1].owner = 1;
    g.kingdom.counties[1].population = 600;
    g.kingdom.counties[1].happiness = 60;
    g.kingdom.realms[1].gold = 10_000;
    g.kingdom.realms[1].weapons = [40; 6];
    g.player = 1;
    g
}

/// The issue's case: a `qty` whose price wraps (12 x 357,830,608 is -1,000,000) passed the
/// gold test. Ablation: the `checked_mul` guard in `trade::trade`.
#[test]
fn a_trade_whose_price_overflows_moves_nothing() {
    let mut g = realm_one();
    let merchant = g.kingdom.campaign.units.spawn(Unit::new(UnitKind::Merchant, 0, 10, 10)).unwrap();
    let grain = g.kingdom.counties[1].grain;
    let _ = Trade { qty: i32::MAX, good: Good::Grain, merchant, county: 1 }.run(&mut g);
    assert_eq!((g.kingdom.realms[1].gold, g.kingdom.counties[1].grain), (10_000, grain));
    let _ = Trade { qty: i32::MIN, good: Good::Grain, merchant, county: 1 }.run(&mut g);
    assert_eq!(g.kingdom.realms[1].gold, 10_000, "i32::MIN has no absolute value");
}

fn honest(g: &Game) -> (LevyBasket, i32) {
    let levy = set_percent(&g.kingdom.tables, &g.kingdom.counties[1], 20);
    let mut basket = LevyBasket::seed(&g.kingdom.realms[1], levy.men);
    basket.equip(TroopType::Knight, 30);
    (basket, levy.happiness_cost)
}

/// Ablations: `basket.fits`, `slider_gives` and the band test in `levy_offered`.
#[test]
fn a_levy_is_only_what_the_screen_could_offer() {
    let g = realm_one();
    let (basket, cost) = honest(&g);
    assert!(g.levy_offered(1, &basket, cost, None), "the screen's own basket");
    let mut knights = basket;
    knights.slots[TroopType::Knight.index()].chosen = 1_000;
    knights.slots[0].chosen -= 970;
    assert!(!g.levy_offered(1, &knights, cost, None), "knights past the armoury's stock");
    let mut extra = basket;
    extra.slots[0].chosen += 500;
    assert!(!g.levy_offered(1, &extra, cost, None), "men the basket's total does not count");
    assert!(!g.levy_offered(1, &basket, -50, None), "a cost that raises happiness");
    assert!(!g.levy_offered(1, &basket, cost, Some(3)), "a band the county does not offer");
    let mut raised = g.clone();
    let order = RaiseArmy { county: 1, basket: knights, happiness_cost: cost, hire: None };
    assert!(order.run(&mut raised).is_err() && raised.kingdom.counties[1].population == 600, "refused, unchanged");
}

/// Ablation: `basket.holds` in `SplitArmy`'s run.
#[test]
fn a_split_moves_only_the_armys_own_men() {
    let mut g = realm_one();
    let mut army = Unit::new(UnitKind::Army, 1, 10, 10);
    army.troops[0] = 100;
    army.men = 100;
    let id = g.kingdom.campaign.units.spawn(army).unwrap();
    let mut basket = SplitBasket::seed(g.kingdom.campaign.units.get(id).unwrap());
    basket.parent[0] = 50;
    basket.daughter[0] = 50;
    assert!(basket.holds(g.kingdom.campaign.units.get(id).unwrap()), "the screen's split");
    basket.daughter[TroopType::Knight.index()] = 400;
    let before = g.kingdom.campaign.units.clone();
    let order = SplitArmy { army: id, basket, into: SplitInto::Field };
    assert_eq!(order.run(&mut g), Err(l2_kingdom::SplitRefusal::Empty));
    assert_eq!(g.kingdom.campaign.units, before, "no men made");
}
