//! `g_battleMen` (`0x00554480`) is save block 7 — 34,992 bytes, `81 × 0x1B0` —
//! and `Save_Write` writes the whole record, path array and animation counters
//! with it. **[V]**

use l2_net::{Canonical, CodecError, Decode, Encode, Reader};

use super::{BattleRunner, Conclusion, End, Fighter, Modern};
use crate::ai::{Ai, AiField};
use crate::battle::Battle;
use crate::figure::State;
use crate::missile::Missiles;
use crate::pathfind::{chebyshev, Pos};
use crate::save::{motion_of, motion_tag, troop_of, troop_tag};
use crate::siege::SiegeState;
use crate::terrain::{Battlefield, DIM};
use crate::unit::{BattleUnit, Units};

/// `[D]`: the table at `0x004DE960` has no occupancy block — the original's
/// cell record is 8 bytes (`g_battlefield`, block 1) and carries no figure
/// index. Ours is a `Vec<Option<u16>>` beside the field, so the sentinel and
/// the length check below are this format's and not the game's.
const NO_OCCUPANT: u16 = u16::MAX;

/// `size_class` is 0 … 9; the high bit of its byte is [`Modern`]'s presence flag.
const MODERN_BIT: u8 = 0x80;

/// `[D]` ours, #378: bit 6 says an aim block follows the Modern block, naming each unit's aim point and
/// each man's `tg2`. Only a battle with a state-12 catapult sets it, so every other save and digest keeps its bytes. `[I]`
const AIM_BIT: u8 = 0x40;

/// `[D]` ours, #458: bit 5 says a block of unit starts (`+0x26`/`+0x28`) follows the aim block.
const START_BIT: u8 = 0x20;

/// `[D]` ours, #530: bit 4 says a block of units and their `orderedTarget` (`+0x2C`) follows the starts.
const ORDERED_BIT: u8 = 0x10;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::blank_field;
    use crate::Troop;

    /// **`DAT_005530E8` is in no save block** — 225 blocks,
    /// `node tools/kingdom/savedump.js layout` — because `Battle_UpdateAllMen`
    /// (`0x004822ED`) opens with `DAT_005530E8 = 0` (`00480000.c:869`) and
    /// counts the woodland figures again before its one reader
    /// (`00480000.c:1484`). Ablation: put `out.u32(self.humans_in_woods)` and
    /// its `input.u32()?` back and the first assertion fails.
    #[test]
    fn the_woodland_count_is_not_in_the_save_and_a_step_rebuilds_it() {
        let mut kept = BattleRunner::deploy(
            blank_field(),
            &[(Troop::Swordsmen, 6), (Troop::Archers, 4)],
            &[(Troop::Pikemen, 6), (Troop::Peasants, 4)],
        );
        kept.humans_in_woods = 7;

        let mut out = Canonical::recording();
        kept.encode(&mut out);
        let bytes = out.finish().bytes.expect("a recording encoder keeps its bytes");
        let mut reader = Reader::new(&bytes);
        let mut back = BattleRunner::decode(&mut reader).expect("our own bytes");
        assert_eq!(back.humans_in_woods, 0, "the file carries no DAT_005530E8");

        kept.step();
        back.step();
        assert_eq!(back.humans_in_woods, kept.humans_in_woods, "the sweep counts it again");
        assert_eq!(back.fighters, kept.fighters, "and the step agrees figure for figure");
    }

    fn reloaded(r: &BattleRunner) -> BattleRunner {
        let mut out = Canonical::recording();
        r.encode(&mut out);
        let bytes = out.finish().bytes.expect("a recording encoder keeps its bytes");
        let mut reader = Reader::new(&bytes);
        let back = BattleRunner::decode(&mut reader).expect("our own bytes");
        reader.finish().expect("nothing left over");
        back
    }

    /// `+0x2C` rides the same block 9 `[V]`. Ablation: the `ORDERED_BIT` arm of either side.
    #[test]
    fn an_ordered_enemy_is_saved_and_no_order_adds_no_bytes() {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 4)], &[(Troop::Pikemen, 6)]);
        assert!(r.units.live().all(|u| reloaded(&r).units.get(u).ordered_target.is_none()));
        let bows = r.units.live().find(|&u| r.units.get(u).category == 1).expect("the archers");
        r.units.get_mut(bows).ordered_target = Some(5);
        assert_eq!(reloaded(&r).units, r.units);
        // Ablation: the bound on the figure.
        r.units.get_mut(bows).ordered_target = Some(5000);
        assert_eq!(reloaded(&r).units.get(bows).ordered_target, None);
    }

    /// `[D]` ours. Ablation: the bound in `unit_number`; `engine_fire_tick` panics.
    #[test]
    fn a_unit_number_past_the_table_is_read_as_no_unit() {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Catapults, 1)]);
        let sim = r.fighters.iter().find(|f| f.troop == Troop::Catapults).unwrap().sim;
        r.sim.figures[sim].state = State::EngineFire;
        r.sim.figures[sim].unit = crate::unit::MAX_UNITS as u16;
        assert_eq!(usize::from(reloaded(&r).sim.figures[sim].unit), crate::unit::MAX_UNITS);
        let unit = usize::from(r.sim.figures[sim].unit);
        r.units.get_mut(unit).last_attacker = 200;
        assert_eq!(reloaded(&r).units.get(unit).last_attacker, 0);
        r.sim.figures[sim].unit = 200;
        let mut back = reloaded(&r);
        assert_eq!(back.sim.figures[sim].unit, 0);
        back.run(5);
    }

    /// `+0x26`/`+0x28` ride `Save_Write`'s unit block 9 `[V]`. Ablations: the `if started` block of the
    /// encoder; the `else` arm of the decoder, and a ram in an older save is ordered to (0, 0).
    #[test]
    fn a_units_start_is_saved_and_an_older_save_takes_its_destination() {
        let army = [(Troop::BatteringRams, 1)];
        let mut r = BattleRunner::deploy(blank_field(), &army, &[(Troop::Pikemen, 6)]);
        let ram = r.units.live().find(|&u| r.units.get(u).category == 7).expect("a ram");
        let raised = r.units.get(ram).start;
        assert_eq!(raised, (r.units.get(ram).x, r.units.get(ram).y));
        r.units.get_mut(ram).target_x = 33;
        r.units.get_mut(ram).target_y = 44;
        assert_eq!(reloaded(&r).units, r.units);

        for u in 1..=crate::unit::MAX_UNITS {
            r.units.get_mut(u).start = (0, 0);
        }
        assert_eq!(reloaded(&r).units.get(ram).start, (33, 44), "the bytes of a save before #458");
    }
}

pub fn end_tag(e: End) -> u8 {
    match e {
        End::Annihilation => 0,
        End::Withdrawal => 1,
        End::BrokeIn => 2,
        End::AssaultFailed => 3,
    }
}

pub fn end_of(tag: u8, at: usize) -> Result<End, CodecError> {
    Ok(match tag {
        0 => End::Annihilation,
        1 => End::Withdrawal,
        2 => End::BrokeIn,
        3 => End::AssaultFailed,
        _ => return Err(CodecError::BadTag { tag, expected: "battle end", at }),
    })
}

impl Encode for Conclusion {
    fn encode(&self, out: &mut Canonical) {
        out.u8(self.winner);
        out.u8(end_tag(self.cause));
    }
}

impl Decode for Conclusion {
    fn decode(input: &mut Reader<'_>) -> Result<Conclusion, CodecError> {
        let winner = input.u8()?;
        let at = input.position();
        Ok(Conclusion { winner, cause: end_of(input.u8()?, at)? })
    }
}

impl Encode for Fighter {
    fn encode(&self, out: &mut Canonical) {
        out.len32(self.sim);
        out.u8(troop_tag(self.troop));
        out.u8(self.side);
        out.u8(self.x);
        out.u8(self.y);
        out.u8(self.target.0);
        out.u8(self.target.1);
        out.u8(self.facing);
        self.progress.encode(out);
        out.u8(motion_tag(self.anim));
        out.u8(self.phase);
        out.u8(self.facing_drawn);
        out.u8(self.fidget);
        out.u8(self.fidget_period);
        out.u8(self.horse_frame);
        out.seq(&self.path, |c, p| p.encode(c));
        out.u8(self.barred);
        out.u8(self.hold);
        out.u16(self.reroutes);
        out.option(self.moat_cell.as_ref(), |c, v| c.u32(*v));
        out.u8(self.moat_load);
        // [D] ours: figure `+0x195` (`FUN_004912EC` `0x004912EC`) rides bits 4-5 and `route_spent` bit 6,
        // `just_ordered` (`+0x18D`) bit 7, so a save from before them reads back as 0
        out.u8(self.polar | self.hand << 4 | (self.route_spent as u8) << 6 | (self.just_ordered as u8) << 7);
        out.u16(self.corpse);
        out.u8(self.delay);
    }
}

impl Decode for Fighter {
    fn decode(input: &mut Reader<'_>) -> Result<Fighter, CodecError> {
        let sim = input.len32()?;
        let at = input.position();
        let troop = troop_of(input.u8()?, at)?;
        let side = input.u8()?;
        let x = input.u8()?;
        let y = input.u8()?;
        let target = (input.u8()?, input.u8()?);
        let facing = input.u8()?;
        let progress = crate::movement::Progress::decode(input)?;
        let at = input.position();
        let anim = motion_of(input.u8()?, at)?;
        let packed;
        Ok(Fighter {
            sim,
            troop,
            side,
            x,
            y,
            target,
            facing,
            progress,
            anim,
            phase: input.u8()?,
            facing_drawn: input.u8()?,
            fidget: input.u8()?,
            fidget_period: input.u8()?,
            horse_frame: input.u8()?,
            path: input.seq(Pos::decode)?,
            barred: input.u8()?,
            hold: input.u8()?,
            reroutes: input.u16()?,
            moat_cell: input.option(|r| r.u32())?,
            moat_load: input.u8()?,
            polar: {
                packed = input.u8()?;
                packed & 0x0F
            },
            hand: (packed >> 4) & 3,
            route_spent: packed & 0x40 != 0,
            just_ordered: packed & 0x80 != 0,
            corpse: input.u16()?,
            delay: input.u8()?,
            tg2: (0, 0),
        })
    }
}

fn put_points(out: &mut Canonical, points: &[(usize, (i16, i16))]) {
    out.seq(points, |c, &(u, (x, y))| {
        c.u8(u as u8);
        c.i16(x);
        c.i16(y);
    });
}

fn get_points(input: &mut Reader<'_>, mut put: impl FnMut(usize, (i16, i16))) -> Result<(), CodecError> {
    for (u, at) in input.seq(|r| Ok((r.u8()? as usize, (r.i16()?, r.i16()?))))? {
        if (1..=crate::unit::MAX_UNITS).contains(&u) {
            put(u, at);
        }
    }
    Ok(())
}

impl Encode for BattleRunner {
    fn encode(&self, out: &mut Canonical) {
        self.sim.encode(out);
        self.field.encode(out);
        out.section("fighters");
        out.seq(&self.fighters, |c, f| f.encode(c));
        out.end_section();
        self.units.encode(out);
        self.ai.encode(out);
        self.ai_field.encode(out);
        self.missiles.encode(out);
        self.siege.encode(out);
        out.section("runner");
        out.seq(&self.occupant, |c, o| c.u16(o.unwrap_or(NO_OCCUPANT)));
        out.u8(self.wall_missile_latch);
        out.option(self.withdrawn.as_ref(), |c, s| c.u8(*s));
        out.u16(self.men_per_figure[0]);
        out.u16(self.men_per_figure[1]);
        // [D] ours, C272: bit 7 says a Modern block follows `tick`. No Classic battle sets it, so
        // Classic's bytes, digest and older saves are unchanged.
        let modern = !self.modern.is_default();
        let points = |of: fn(&BattleUnit) -> (i16, i16)| -> Vec<(usize, (i16, i16))> {
            let all = (1..=crate::unit::MAX_UNITS).map(|u| (u, of(self.units.get(u))));
            all.filter(|&(_, p)| p != (0, 0)).collect()
        };
        let aims = points(|u| u.aim);
        let starts = points(|u| u.start);
        let tg2s: Vec<(usize, (u8, u8))> = self
            .fighters
            .iter()
            .enumerate()
            .map(|(i, f)| (i, f.tg2))
            .filter(|&(_, t)| t != (0, 0))
            .collect();
        let aimed = !aims.is_empty() || !tg2s.is_empty();
        let started = !starts.is_empty();
        let ordered: Vec<(usize, u16)> =
            (1..=crate::unit::MAX_UNITS).filter_map(|u| Some((u, self.units.get(u).ordered_target?))).collect();
        let bit = |on: bool, bit: u8| if on { bit } else { 0 };
        let bits = bit(modern, MODERN_BIT) | bit(aimed, AIM_BIT) | bit(started, START_BIT) | bit(!ordered.is_empty(), ORDERED_BIT);
        out.u8(self.size_class | bits);
        out.bool(self.wood_fire);
        // `humans_in_woods` is **not** here: `DAT_005530E8` is in no save block
        // (225 blocks, `node tools/kingdom/savedump.js layout`) because
        // `Battle_UpdateAllMen` (`0x004822ED`) opens with `DAT_005530E8 = 0`
        // (`00480000.c:869`) and counts it again over `g_battleMen[1..80]`.
        // [`BattleRunner::step`] does the same before its fighter loop, so a
        // decoded value is overwritten before its one reader
        // (`00480000.c:1484`, ours `BattleRunner::loose`).
        //
        // `[D]` on carrying `tick`: `DAT_0057C998` (`0x0057C998`), the `Gtime` it stands in
        // for, is in no block either, so the original resumes a load with
        // whatever the process held. Ours feeds `tick` to a missile's
        // `blocked_ticks` seed (`00480000.c:2088`), which is simulation state,
        // and `docs/netcode.md` does not let that come from process memory.
        out.u32(self.tick);
        if modern {
            self.modern.encode(out);
        }
        if aimed {
            put_points(out, &aims);
            out.seq(&tg2s, |c, &(i, (x, y))| {
                c.len32(i);
                c.u8(x);
                c.u8(y);
            });
        }
        if started {
            put_points(out, &starts);
        }
        if !ordered.is_empty() {
            out.seq(&ordered, |c, &(u, t)| {
                c.len32(u);
                c.u16(t);
            });
        }
        out.end_section();
    }
}

impl Decode for BattleRunner {
    fn decode(input: &mut Reader<'_>) -> Result<BattleRunner, CodecError> {
        let sim = Battle::decode(input)?;
        let field = Battlefield::decode(input)?;
        let mut fighters = input.seq(Fighter::decode)?;
        let mut units = Units::decode(input)?;
        let ai = Ai::decode(input)?;
        let ai_field = AiField::decode(input)?;
        let missiles = Missiles::decode(input)?;
        let siege = SiegeState::decode(input)?;
        let at = input.position();
        let occupant: Vec<Option<u16>> =
            input.seq(|r| r.u16().map(|v| (v != NO_OCCUPANT).then_some(v)))?;
        if occupant.len() != DIM * DIM {
            return Err(CodecError::LengthOverrun {
                declared: occupant.len(),
                remaining: DIM * DIM,
                at,
            });
        }
        // [D] C462: an older save's digger whose cell is not beside him forgets it. A digger's cell is the one that refused his step (`BattleMan_Step` `0x0048F1DD`,
        // `00480000.c:6508`) [V]. Other states keep theirs, so a resync leaves a sound battle unchanged
        for f in fighters.iter_mut().filter(|f| sim.figures.get(f.sim).is_some_and(|g| g.state == State::FillingMoat)) {
            let far = |c: u32| chebyshev(f.pos(), Pos::new((c as usize % DIM) as u8, (c as usize / DIM) as u8)) > 1;
            if f.moat_cell.is_some_and(far) {
                (f.moat_cell, f.moat_load) = (None, 0);
            }
        }
        // `sync_positions` and `rebuild_blocked` are the only writers of the two
        // below, and both read only state decoded above.
        let positions = fighters.iter().map(|f| (f.x, f.y)).collect();
        let blocked = field.cells.iter().map(|c| c.path_blocked()).collect();
        let wall_missile_latch = input.u8()?;
        let withdrawn = input.option(|r| r.u8())?;
        let men_per_figure = [input.u16()?, input.u16()?];
        let size_byte = input.u8()?;
        let wood_fire = input.bool()?;
        let tick = input.u32()?;
        let modern =
            if size_byte & MODERN_BIT != 0 { Modern::decode(input)? } else { Modern::default() };
        if size_byte & AIM_BIT != 0 {
            get_points(input, |u, at| units.get_mut(u).aim = at)?;
            for (i, x, y) in input.seq(|r| Ok((r.len32()?, r.u8()?, r.u8()?)))? {
                if let Some(f) = fighters.get_mut(i) {
                    f.tg2 = (x, y);
                }
            }
        } else {
            // `[D]` a save from before #378 kept no aim: a man already in state 12 aims at his unit's destination
            for f in &fighters {
                if sim.figures[f.sim].state == State::EngineFire {
                    let unit = sim.figures[f.sim].unit as usize;
                    if (1..=crate::unit::MAX_UNITS).contains(&unit) {
                        let u = units.get_mut(unit);
                        u.aim = (u.target_x, u.target_y);
                    }
                }
            }
        }
        if size_byte & START_BIT != 0 {
            get_points(input, |u, at| units.get_mut(u).start = at)?;
        } else {
            // `[D]` a save from before #458 has no start block: a unit's start is its destination
            for i in 1..=crate::unit::MAX_UNITS {
                let u = units.get_mut(i);
                u.start = (u.target_x, u.target_y);
            }
        }
        if size_byte & ORDERED_BIT != 0 {
            for (u, t) in input.seq(|r| Ok((r.len32()?, r.u16()?)))? {
                if (1..=crate::unit::MAX_UNITS).contains(&u) && (t as usize) < sim.figures.len() {
                    units.get_mut(u).ordered_target = Some(t);
                }
            }
        }
        Ok(BattleRunner {
            sim,
            field,
            fighters,
            units,
            ai,
            second_ai: None,
            ai_field,
            positions,
            occupant,
            missiles,
            blocked,
            siege,
            wall_missile_latch,
            withdrawn,
            men_per_figure,
            size_class: size_byte & !(MODERN_BIT | AIM_BIT | START_BIT | ORDERED_BIT),
            wood_fire,
            humans_in_woods: 0,
            tick,
            modern,
        })
    }
}
