use super::{Order, Trade};
use crate::Game;
use l2_kingdom::trade::{quote, Good};
use l2_kingdom::unit::{Unit, UnitKind};

fn stall(kind: UnitKind, morale: i32) -> (Game, usize) {
    let mut g = Game::new(5);
    g.kingdom.set_county_count(3);
    g.kingdom.counties[1].owner = 1;
    g.kingdom.realms[1].gold = 10_000;
    g.player = 1;
    let mut u = Unit::new(kind, 0, 10, 10);
    u.morale = morale;
    let id = g.kingdom.campaign.units.spawn(u).unwrap();
    (g, id)
}

/// #18, `Trade_BeginGood` (`0x00428DAF`). Ablation: quote at a fixed morale of
/// 100 in `Trade::run` and the 40-morale merchant charges the 100 price.
#[test]
fn a_trade_is_charged_the_named_merchants_quote() {
    for morale in [100, 40] {
        let (mut g, m) = stall(UnitKind::Merchant, morale);
        let q = quote(&g.kingdom.tables, Good::Grain, morale);
        let r = Trade { qty: 10, good: Good::Grain, merchant: m, county: 1 }.run(&mut g).unwrap();
        assert_eq!(r.crowns, q.buy * 10, "morale {morale}");
        assert_eq!(g.kingdom.realms[1].gold, 10_000 - q.buy * 10);
        let r = Trade { qty: -10, good: Good::Grain, merchant: m, county: 1 }.run(&mut g).unwrap();
        assert_eq!(r.crowns, q.sell * 10);
        assert!(g.kingdom.realms[1].gold < 10_000, "a buy and sell-back never pays");
    }
}

/// #18. Ablation: drop the `UnitKind::Merchant` guard in `Trade::run` and a
/// 0-morale army buys grain at `sell + 1`.
#[test]
fn a_trade_naming_no_merchant_moves_nothing() {
    for (kind, merchant) in [(UnitKind::Army, 0), (UnitKind::Merchant, 999)] {
        let (mut g, m) = stall(kind, 0);
        let grain = g.kingdom.counties[1].grain;
        let order = Trade { qty: 10, good: Good::Grain, merchant: m + merchant, county: 1 };
        assert_eq!(order.run(&mut g).unwrap().crowns, 0, "{kind:?}");
        assert_eq!((g.kingdom.realms[1].gold, g.kingdom.counties[1].grain), (10_000, grain));
    }
}

/// B403, C480, [D] ours. Ablation: `pay_other_castles` in `Trade::run`; the `Receipt::default` test before it.
#[test]
fn a_persons_trade_pays_their_castle_in_another_county() {
    let (mut g, m) = stall(UnitKind::Merchant, 100);
    let c = &mut g.kingdom.counties[2];
    (c.owner, c.castle_degraded, c.castle_wood_owed, c.castle_wood_total) = (1, 1, 64, 400);
    g.kingdom.realms[1].wood = 60;
    for qty in [0, i32::MAX] {
        Trade { qty, good: Good::Timber, merchant: m, county: 1 }.run(&mut g).unwrap();
        assert_eq!((g.kingdom.counties[2].castle_wood_owed, g.kingdom.realms[1].wood), (64, 60), "{qty}");
    }
    Trade { qty: 10, good: Good::Timber, merchant: m, county: 1 }.run(&mut g).unwrap();
    assert_eq!((g.kingdom.counties[2].castle_wood_owed, g.kingdom.realms[1].wood), (0, 6));
}

/// C480: `Castle_Order` (`0x00436D02`) ends in `Castle_BuildEstimate` and `Labour_Allocate` (`00430000.c:3907-3908`).
/// Ablations: `refresh_castle`, `allocate`, then `refresh_estimates` in `OrderCastle::run`.
#[test]
fn a_castle_paid_at_the_order_gets_its_builders_at_once_and_a_short_one_gets_none() {
    for (wood, built) in [(400, true), (300, false)] {
        let (mut g, _) = stall(UnitKind::Merchant, 100);
        let c = &mut g.kingdom.counties[1];
        (c.population, c.industry_share, c.industry[0].next_season) = (500, 50, 999);
        (g.kingdom.realms[1].wood, g.kingdom.realms[1].stone) = (wood, 40);
        crate::command::OrderCastle { county: 1, castle: 1 }.run(&mut g);
        let c = &g.kingdom.counties[1];
        let job = l2_kingdom::tables::JOB_CASTLE_BUILDING;
        assert_eq!((c.labour[job] > 0, c.labour_useful[job] > 0), (built, built), "{wood}");
        assert_ne!(c.industry[0].next_season, 999, "the forecasts follow the new deal");
    }
}
