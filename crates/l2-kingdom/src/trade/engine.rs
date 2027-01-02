use super::*;
use crate::conquest::Restore;
use crate::county::County;
use crate::kingdom::Kingdom;
use crate::map::CampaignMap;
use crate::realm::Realm;
use crate::tables::Tables;

pub fn stock(counties: &[County], realms: &[Realm], good: Good, realm: usize, county: usize) -> i32 {
    let Some(c) = counties.get(county) else {
        return 0;
    };
    let Some(r) = realms.get(realm) else {
        return 0;
    };
    match good {
        Good::Grain => c.grain,
        Good::Cattle => c.herd,
        Good::Iron => r.iron,
        Good::Stone => r.stone,
        Good::Timber => r.wood,
        Good::Ale | Good::Sheep | Good::Wool => 0,
        other => other.weapon_slot().map_or(0, |s| r.weapons[s]),
    }
}

/// `Merchant_Trade` (`0x004284CE`).
pub fn trade(kingdom: &mut Kingdom, order: Order) -> Result<Receipt, Refusal> {
    if order.qty == 0 {
        return Ok(Receipt::default());
    }
    if order.county >= kingdom.counties.len() || order.realm >= kingdom.realms.len() {
        return Ok(Receipt::default());
    }
    // [D] #160: `Merchant_Trade` (`0x004284CE`)'s `price * qty` wraps; a peer's `qty` that overflows trades nothing.
    let price = if order.qty < 0 { order.sell_price } else { order.buy_price };
    if order.qty.checked_abs().and_then(|q| price.checked_mul(q)).is_none() {
        return Ok(Receipt::default());
    }
    // [V] `Merchant_Trade` (`0x004284CE`): both guards sit inside `if (realm != 0)`; realm 0 arrives
    // only from `Ai_BuyGood` (`0x004A4B12`), behind `price * qty <= purse` (#299).
    let owned = order.realm != 0;
    let mut receipt = Receipt::default();

    if order.qty < 0 {
        let want = -order.qty;
        receipt.crowns = order.sell_price * want;
        if owned
            && order.good.tradeable()
            && order.good != Good::Ale
            && stock(&kingdom.counties, &kingdom.realms, order.good, order.realm, order.county) < want
        {
            return Err(Refusal::NotEnoughStock);
        }
        receipt.moved = move_stock(kingdom, order.good, order.qty, order.realm, order.county);
        if owned {
            kingdom.realms[order.realm].gold += receipt.crowns;
            kingdom.realms[order.realm].trade_received_b += receipt.crowns;
            kingdom.realms[order.realm].trade_received_a += receipt.crowns;
        } else {
            kingdom.counties[order.county].purse += receipt.crowns;
        }
    } else {
        receipt.crowns = order.buy_price * order.qty;
        let purse = if owned { kingdom.realms[order.realm].gold } else { kingdom.counties[order.county].purse };
        if owned && purse < receipt.crowns {
            return Err(Refusal::NotEnoughGold);
        }
        if order.good == Good::Ale {
            let t = kingdom.tables;
            let quirks = kingdom.options.quirks;
            receipt.ale_happiness = crate::happiness::buy_ale(
                &t,
                &mut kingdom.counties[order.county],
                receipt.crowns,
                quirks,
            );
        } else {
            receipt.moved = move_stock(kingdom, order.good, order.qty, order.realm, order.county);
        }
        if owned {
            kingdom.realms[order.realm].gold -= receipt.crowns;
            kingdom.realms[order.realm].trade_spent_b += receipt.crowns;
            kingdom.realms[order.realm].trade_spent_a += receipt.crowns;
        } else {
            kingdom.counties[order.county].purse -= receipt.crowns;
        }
    }

    let r = kingdom.restore();
    let Kingdom { tables, counties, realms, campaign, .. } = kingdom;
    let cattle_bought = order.good == Good::Cattle && order.qty >= 0;
    close(tables, counties, realms, &mut campaign.map, order.county, cattle_bought, r);
    Ok(receipt)
}

/// `Merchant_Trade`'s tail (`0x004284CE`, `00420000.c:3167-3176`), for every good, bought or sold. `[V]`
pub(crate) fn close(
    t: &Tables,
    counties: &mut [County],
    realms: &mut [Realm],
    map: &mut CampaignMap,
    county: usize,
    cattle_bought: bool,
    r: Restore,
) {
    // `:3167`: the county's owner pays, whoever trades.
    if let Some(owner) = realms.get_mut(counties[county].owner as usize) {
        crate::industry::deliver_castle_materials(&mut counties[county], owner);
    }
    if cattle_bought {
        crate::field::ensure_pasture(&mut counties[county], map);
    }
    crate::labour::settle(t, counties, realms, map, county, r);
}

/// [D] ours, B403, C480: `Merchant_Trade` (`0x004284CE`) pays the castle of the county traded in alone
/// (`00420000.c:3167`) `[V]`. A person's other castles are paid too, lowest county first as in `Castle_BuildTick`
/// (`0x004508DE`) `[V]`, and `FUN_00448648` forecasts the smithies again on the wood that is left.
pub fn pay_other_castles(kingdom: &mut Kingdom, realm: usize, traded_in: usize) {
    let r = kingdom.restore();
    let Kingdom { tables, counties, realms, campaign, county_count, .. } = kingdom;
    let mut paid = false;
    for id in (1..=*county_count).filter(|&id| id != traded_in) {
        let c = &mut counties[id];
        if usize::from(c.owner) != realm || c.castle_degraded == 0 || (c.castle_wood_owed, c.castle_stone_owed) == (0, 0) {
            continue;
        }
        crate::industry::deliver_castle_materials(c, &mut realms[realm]);
        paid = true;
        // [D] C480: dealt again while still short, workers the player put there would leave (`Castle_BuildEstimate`, `0x00450E46`).
        if crate::industry::castle_materials_percent(c) > 99 {
            crate::labour::settle(tables, counties, realms, &mut campaign.map, id, r);
        }
    }
    if paid {
        kingdom.refresh_blacksmiths(realm as u8);
    }
}

fn move_stock(kingdom: &mut Kingdom, good: Good, qty: i32, realm: usize, county: usize) -> i32 {
    match good {
        Good::Grain => kingdom.counties[county].grain += qty,
        Good::Cattle => kingdom.counties[county].herd += qty,
        Good::Iron => kingdom.realms[realm].iron += qty,
        Good::Stone => kingdom.realms[realm].stone += qty,
        Good::Timber => kingdom.realms[realm].wood += qty,
        Good::Sheep | Good::Wool | Good::Ale => return 0,
        other => match other.weapon_slot() {
            Some(s) => kingdom.realms[realm].weapons[s] += qty,
            None => return 0,
        },
    }
    qty
}
