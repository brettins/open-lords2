//! The castle a split may enter, shared by the map's move order and admit (#160).

use crate::game::Game;
use l2_kingdom::industry::garrison_cap;
use l2_kingdom::map::{self, flags, terrain};

/// `Map_HoverUnitTarget` (`0x004A8E0B`, `004a0000.c:3759`): a settlement tile past the castle
/// plot is a castle; its county.
pub(crate) fn castle_county(m: &map::CampaignMap, dest: (u8, u8)) -> Option<u8> {
    let tile = map::index(dest.0, dest.1);
    let castle = m.flags[tile] & flags::SETTLEMENT != 0 && m.terrain[tile] > terrain::CASTLE_PLOT;
    castle.then_some(m.county[tile])
}

/// Why MoveOrder_ConfirmGarrison 0x004A9372 refuses, as its `Msg_Enqueue` group; `None` orders.
pub(crate) fn garrison_refusal(game: &Game, unit: usize, county: u8) -> Option<u16> {
    let units = &game.kingdom.campaign.units;
    let u = units.get(unit)?;
    let c = game.kingdom.counties.get(county as usize)?;
    // `DAT_004d8a0c[castleType]` is g_castleGarrisonCap for types 1..5 (job/castle.rs castle_word).
    let mut room = garrison_cap(&game.kingdom.tables, c.castle_type);
    let garrison = (c.garrison_unit() != 0).then(|| units.get(c.garrison_unit())).flatten();
    if let Some(g) = garrison {
        room -= g.men;
        if g.besieged_by != 0 {
            return Some(0x121); // `:3933`
        }
    }
    if c.castle_degraded == 1 && c.castle_building == 0 {
        Some(0xA4) // `:3906`
    } else if c.castle_ruined {
        Some(0xA5) // `:3929`, county +0x1C2
    } else if room < 1 {
        Some(0x11B) // `:3910`
    } else if room < u.men {
        Some(0xA6) // `:3913`
    } else if u.mercenaries.is_some() && garrison.is_some_and(|g| g.mercenaries.is_some()) {
        Some(0xA7) // `:3925`
    } else {
        None
    }
}
