//! `Transport_Spawn` (`0x004292AF`) puts a `kind == 4` unit on the map with the
//! cargo in its troop counters; phase 3 walks it (`crate::units_tick`); and
//! `Transport_Deliver` (`0x004296B5`) unloads it into the destination county
//! and destroys it.
//!
//! | field | on an army | on a transport |
//! |---|---|---|
//! | `troops[0]` | peasants | **sacks of grain** |
//! | `troops[1]` | crossbowmen | *sheep* — written by nothing, added back by nothing |
//! | `troops[2]` | macemen | **head of cattle** |
//! | `morale` | morale | **the county it left** |
//! | `cargo_county` (`+0x167`) | the unit's role | **the county it is going to** |
//!
//! The unit panel is what settles the first and third of those: it draws
//! `Ui_DrawCount(troops[0], 0x44)` beside `Misc_cty` frame `0x21`, the grain
//! sack, and `Ui_DrawCount(troops[2], 0x46)` beside frame `0x26`, the cattle —
//! and group 8's noun `0x44` is *"Grain"* and `0x46` is *"Cow."*/*"Cows."*
//! **[V]**

use crate::conquest::Restore;
use crate::county::County;
use crate::map::CampaignMap;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use crate::unit::{Unit, UnitKind, Units};
use crate::MAX_COUNTIES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    Unit(usize),
    Nowhere,
}

/// `Transport_Spawn` (`0x004292AF`).
///
/// The tile search is [`crate::free_tile::county_tile`] — the same
/// `County_FindFreeRoadTile` then `County_FindFreeOpenTile` box walk around the
/// county's **anchor**, radius 1 then 2 then 3, that an army is raised on
/// (`docs/decisions.md` C47).
///
/// The cargo is clamped to what the county
/// does not need to do because the screen's own arithmetic conserves the sum —
/// see `screens/supplies.rs`. It is done here so that a caller that is not that
/// screen (the AI's abandon-a-county path, `FUN_0049F431`, which ships
/// *everything*) cannot drive a county negative.
pub fn spawn(
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    units: &mut Units,
    owner: u8,
    from: u8,
    to: u8,
    grain: i32,
    cattle: i32,
) -> Sent {
    let anchor = counties.get(from as usize).map_or((0, 0), |c| (c.anchor_x, c.anchor_y));
    let Some((x, y)) = crate::free_tile::county_tile(map, units, anchor) else {
        return Sent::Nowhere;
    };
    let Some(c) = counties.get_mut(from as usize) else { return Sent::Nowhere };
    // [D] the original stores each as a short (`00420000.c:3473-3475`), so a load over 32,767 wraps; ours
    // keeps the whole load, so no goods are lost.
    let grain = grain.clamp(0, c.grain);
    let cattle = cattle.clamp(0, c.herd);

    let mut unit = Unit::new(UnitKind::Transport, owner, x, y);
    unit.needs_destination = false;
    unit.county = from;
    unit.morale = from as i32;
    unit.cargo_county = to;
    unit.troops[0] = grain;
    unit.troops[1] = 0;
    unit.troops[2] = cattle;
    unit.men = grain + cattle;

    let Some(slot) = units.spawn(unit) else { return Sent::Nowhere };
    c.grain -= grain;
    c.herd -= cattle;
    Sent::Unit(slot)
}

/// `Transport_Deliver` (`0x004296B5`, `00420000.c:3546-3556`): the cargo, a pasture when the county now has any
/// cattle (`:3548`, the herd and not the cargo), and [`crate::labour::settle`]. `[V]`
pub fn deliver(
    t: &Tables,
    counties: &mut [County; MAX_COUNTIES],
    realms: &[Realm; MAX_REALMS],
    map: &mut CampaignMap,
    unit: &Unit,
    r: Restore,
) {
    let id = unit.cargo_county as usize;
    let Some(c) = counties.get_mut(id) else { return };
    c.grain += unit.troops[0];
    c.herd += unit.troops[2];
    if c.herd > 0 {
        crate::field::ensure_pasture(c, map);
    }
    crate::labour::settle(t, counties, realms, map, id, r);
}
