use super::*;
use super::destroy_part::*;
use crate::county::{County, MAX_COUNTIES};
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombineRefusal {
    TooMany,
    /// Both carry a mercenary band. `L2.eng` **167**: *"Cannot combine armies.
    TwoMercenaryBands,
    NotSoldiers,
}

/// `Army_Combine` (`0x004AA181`) — merge `from` into `into` and destroy `from`.
///
/// ```c
/// /* 0x004AA181 */
/// if (men[into] + men[from] < 0x5DD) {          /* 1501: at most 1500 merged; else nothing */
///   if (merc[into] == 0 || merc[from] == 0) {   /* +0x196; two bands refuse */
///     movesUsed[into] = max(movesUsed[into], movesUsed[from]);
///     b = besieging[into] ? besieging[into] : besieging[from];
///     besieging[into] = b;  besieging[from] = 0;
///     if (b) besiegedBy[counties[b].garrisonUnit] = into;
///     besiegedBy[into] = besiegedBy[into] ? besiegedBy[into] : besiegedBy[from];
///     if (merc[from]) merc[into] = merc[from];   /* +0x195..+0x197 */
///     men[into] += men[from];  troops[into][0..7] += troops[from][0..7];
///     engines[into][0..3].{ordered, percent, workDone} += engines[from][...];
///     if (besieging[into]) Siege_RecomputeBuildTime(into);
///     Army_Destroy(from);
///   } else Msg_Enqueue(0, owner[into], 0xA7, …);   /* the caller posts it here */
/// }
/// ```
///
/// `merc[from]` is not cleared, so `Army_Destroy(from)`'s `Mercenary_Release` (`0x004AC6FE`) frees
/// the band the survivor now carries: `Quirk::MergeFreesMercenaryBand`. Fixed, the hire record
/// follows the survivor.
///
/// **`[V]` 1500 is exact**, and it is the player's *"maximum army size is about
/// 1500"*. `Army_Combine` has no kind test; `Unit_EnterOccupiedTile` (`0x004658C1`)
/// merges two mobs of angry peasants too [V]. C397.
#[allow(clippy::too_many_arguments)]
pub fn combine(
    t: &Tables,
    counties: &mut [County; MAX_COUNTIES],
    units: &mut Units,
    realms: &mut [Realm; MAX_REALMS],
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    into: usize,
    from: usize,
    difficulty: u8,
    restore: crate::conquest::Restore,
) -> Result<i32, CombineRefusal> {
    l2_net::trace!("call", 0x004AA181, "Army_Combine", into = into as i64, from = from as i64);
    let (a, b) = match (units.get(into), units.get(from)) {
        (Some(a), Some(b)) if a.kind.is_combatant() && b.kind.is_combatant() => (a, b),
        _ => return Err(CombineRefusal::NotSoldiers),
    };
    if a.men + b.men > crate::tables::ARMY_MAX_MEN {
        return Err(CombineRefusal::TooMany);
    }
    // `+0x196`, the men: a band killed to the last man keeps its id and refuses nothing [V] C393
    if a.mercenary_men() != 0 && b.mercenary_men() != 0 {
        return Err(CombineRefusal::TwoMercenaryBands);
    }
    let absorbed = b.clone();
    let fixed = restore.quirks.is_fixed(l2_net::Quirk::MergeFreesMercenaryBand);
    let besieging = if a.besieging_county != 0 { a.besieging_county } else { absorbed.besieging_county };
    if let Some(f) = units.get_mut(from) {
        f.besieging_county = 0;
    }
    if besieging != 0 {
        let keep = counties.get(besieging as usize).map_or(0, |c| c.garrison_unit());
        if let Some(g) = units.get_mut(keep) {
            g.besieged_by = into as u8;
        }
    }
    // [D] C393: `0x004AA181` writes over a dead band's id, so nobody can hire that band again.
    if absorbed.mercenary_men() != 0 && fixed {
        bands.release(units, into);
    }
    let into_unit = units.get_mut(into).expect("checked just above");
    // `0x004AA181` keeps the larger `+0x153` in both arms: a fresh army merged into a spent one is spent.
    into_unit.moves_used = into_unit.moves_used.max(absorbed.moves_used);
    into_unit.besieging_county = besieging;
    if into_unit.besieged_by == 0 {
        into_unit.besieged_by = absorbed.besieged_by;
    }
    if absorbed.mercenary_men() != 0 {
        into_unit.mercenaries = absorbed.mercenaries;
    }
    into_unit.men += absorbed.men;
    for t in 0..TROOP_TYPES {
        into_unit.troops[t] += absorbed.troops[t];
    }
    // `+0x182 + e*6`: the three engine records add field by field, as shorts.
    for (mine, theirs) in into_unit.engines.iter_mut().zip(absorbed.engines) {
        mine.ordered = mine.ordered.wrapping_add(theirs.ordered);
        mine.percent = mine.percent.wrapping_add(theirs.percent);
        mine.work_done = mine.work_done.wrapping_add(theirs.work_done);
    }
    let men = into_unit.men;
    if besieging != 0 {
        crate::siege::recompute_build_time(units, into);
    }
    if let Some(m) = absorbed.mercenaries.filter(|m| fixed && m.men != 0) {
        if let Some(f) = units.get_mut(from) {
            f.mercenaries = None;
        }
        bands.rehire(m.band, into);
    }
    destroy(t, units, counties, realms, names, bands, from, difficulty, restore);
    Ok(men)
}
