use super::*;
use std::borrow::Cow;
use l2_kingdom::battle::{self, Settlement};
use l2_kingdom::kingdom::Kingdom;
use l2_sim::runner::BattleRunner;

/// * `g_battleIsSiege` reaches [`battle::return_to_campaign`], where it decides
///   which half of the siege link is cleared, and reaches
///   [`battle::outcome`], where it picks four of the seven `L2.eng` group 82
///   banners.
pub fn resolve_siege(
    kingdom: &mut Kingdom,
    assault: l2_kingdom::siege::Assault,
    answer: Answer,
    seed: u64,
) -> Option<BattleReport> {
    let l2_kingdom::siege::Assault::Battle { attacker, defender, castle_level } = assault else {
        return None;
    };
    let county = kingdom.campaign.units.get(attacker)?.besieging_county;
    resolve_battle(kingdom, attacker, defender, county, Some(castle_level), answer, seed, None)
}

pub fn run_siege_phase(kingdom: &mut Kingdom, answer: Answer, seed: u64) -> Vec<BattleReport> {
    let mut phase = SiegePhase::begin(kingdom);
    let mut reports = Vec::new();
    while let Some(assault) = phase.next(kingdom) {
        if let Some(report) = phase.settle(kingdom, assault, answer, seed) {
            reports.push(report);
        }
    }
    reports
}

impl SiegePhase {
    pub fn begin(kingdom: &mut Kingdom) -> SiegePhase {
        let Kingdom { counties, campaign, .. } = kingdom;
        SiegePhase { cursor: l2_kingdom::siege::start_phase(counties, &mut campaign.units), round: 0 }
    }

    /// `Siege_TickPhase` picks up at `g_siegeCursor` (`0x0057CAD4`); `g_siegeCount` (`0x0052AFAC`) is in no save block [V].
    pub fn resume(at: usize) -> SiegePhase {
        SiegePhase { cursor: l2_kingdom::siege::SiegeCursor { at, count: 0 }, round: 0 }
    }

    pub fn count(&self) -> u32 {
        self.cursor.count
    }

    pub fn next(&mut self, kingdom: &mut Kingdom) -> Option<l2_kingdom::siege::Assault> {
        if self.round > l2_kingdom::MAX_UNITS {
            return None;
        }
        let army = {
            let Kingdom { campaign, .. } = kingdom;
            l2_kingdom::siege::tick_phase(&mut self.cursor, &mut campaign.units)?
        };
        let Kingdom { counties, campaign, .. } = kingdom;
        Some(l2_kingdom::siege::assault(counties, &mut campaign.units, army))
    }

    pub fn settle(
        &mut self,
        kingdom: &mut Kingdom,
        assault: l2_kingdom::siege::Assault,
        answer: Answer,
        seed: u64,
    ) -> Option<BattleReport> {
        let report = resolve_siege(kingdom, assault, answer, seed.wrapping_add(self.round as u64));
        self.cursor.at += 1;
        self.round += 1;
        report
    }

    pub fn settlement(
        kingdom: &Kingdom,
        assault: l2_kingdom::siege::Assault,
    ) -> Option<(usize, usize, Settlement)> {
        let l2_kingdom::siege::Assault::Battle { attacker, defender, .. } = assault else {
            return None;
        };
        let s = battle::settlement(
            &kingdom.campaign.units,
            attacker,
            defender,
            kingdom.options.fight_humans_only_byte,
        );
        Some((attacker, defender, s))
    }
}

pub(super) fn to_scars(d: l2_sim::CastleDamage) -> l2_kingdom::siege::SiegeScars {
    l2_kingdom::siege::SiegeScars {
        moat_filled: d.moat_filled,
        wall_damage: d.wall_damage,
        breach_score: d.breach_score,
        approach_score: d.approach_score,
        ramparts_breached: d.ramparts_breached,
        gate_open: d.gate_open,
    }
}

/// Siege_RestoreCastleDamage 0x004787A4, last but one in Battlefield_BuildCastle 0x0047C4BA
/// (00470000.c:5344): `g_counties[g_battleCounty]`'s scars, only when `castleDegraded == 2` [V]. Its cells are
/// [`ruins_of`]'s, laid before the armies stand on them.
pub fn restore_last_siege(kingdom: &mut Kingdom, county: u8, runner: &mut BattleRunner) {
    let Some(c) = kingdom.counties.get_mut(county as usize) else { return };
    if let Some(scars) = l2_kingdom::siege::scars_for_assault(c) {
        runner.restore_castle_damage(from_scars(scars));
    }
}

/// The cells `Siege_RestoreCastleDamage` lays with `Castle_LoadRuins(g_battleCounty)` (`00470000.c:3618`), under the
/// same `castleDegraded == 2`; empty lays none. [V]
pub(super) fn ruins_of(kingdom: &Kingdom, county: u8) -> Cow<'_, [u8]> {
    match kingdom.counties.get(county as usize) {
        Some(c) if c.castle_degraded == l2_kingdom::siege::CASTLE_DEGRADED_DAMAGED => {
            match kingdom.options.quirks.reproduces(l2_net::Quirk::EngineMarksOutliveTheSiege) {
                true => Cow::Borrowed(&c.castle_ruins),
                false => Cow::Owned(l2_sim::siege::without_engine_marks(&c.castle_ruins)),
            }
        }
        _ => Cow::Borrowed(&[]),
    }
}

pub(super) fn from_scars(s: l2_kingdom::siege::SiegeScars) -> l2_sim::CastleDamage {
    l2_sim::CastleDamage {
        moat_filled: s.moat_filled,
        wall_damage: s.wall_damage,
        breach_score: s.breach_score,
        approach_score: s.approach_score,
        ramparts_breached: s.ramparts_breached,
        gate_open: s.gate_open,
    }
}

