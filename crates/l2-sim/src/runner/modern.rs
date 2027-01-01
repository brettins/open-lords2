//! Modern battle controls, the simulation half. C272, `docs/battle-controls.md` §3, §4 Tier 2.
//! `[I]` ours: the original has one seat and one scheme. Each verb composes the original's own
//! order primitives and names them; what has no equivalent cites C272.

use super::*;
use crate::ai::World;
use crate::Resume;

/// Orders a unit holds behind the one it is carrying out. `[I]` ours, C272.
pub const QUEUE_MAX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Move,
    AttackMove,
    Stop,
    Hold,
    Line,
    Column,
    Merge,
}

impl Verb {
    const ALL: [Verb; 7] =
        [Verb::Move, Verb::AttackMove, Verb::Stop, Verb::Hold, Verb::Line, Verb::Column, Verb::Merge];

    pub fn tag(self) -> u8 {
        Verb::ALL.iter().position(|&v| v == self).unwrap_or(0) as u8
    }

    pub fn from_tag(tag: u8) -> Option<Verb> {
        Verb::ALL.get(tag as usize).copied()
    }
}

/// An order waiting behind the current one, its destination already worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Queued {
    pub verb: Verb,
    pub at: (u8, u8),
    pub target: Option<usize>,
}

/// One unit's modern state. The default is the stance of a unit never commanded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnitMode {
    /// Move and Hold: the original's player behaviour, no engagement (Q271 `sc2`).
    pub passive: bool,
    /// Attack-move's destination, re-issued when nothing is left to fight.
    pub attack_move: Option<(u8, u8)>,
    /// The sweep has this unit in a fight and will release it when it is clear.
    pub engaged: bool,
    /// The runner tick of the last order. A queued order waits for the reform that order's `reTarg`
    /// (`0x14`) brings (`Battle_UpdateAllUnits` 0x00489401), or the men would look arrived at once.
    pub issued: u32,
    pub queue: Vec<Queued>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modern {
    /// Realms whose seat plays Modern: set by that seat's first command.
    pub(super) realms: u16,
    pub(super) modes: Vec<UnitMode>,
}

impl Default for Modern {
    fn default() -> Modern {
        Modern { realms: 0, modes: vec![UnitMode::default(); MAX_UNITS + 1] }
    }
}

fn bit(realm: u8) -> u16 {
    1 << (realm & 15)
}

impl Modern {
    fn is_idle(&self) -> bool {
        self.realms == 0
    }

    pub(super) fn is_default(&self) -> bool {
        *self == Modern::default()
    }

    pub fn mode(&self, unit: usize) -> &UnitMode {
        &self.modes[unit]
    }

    /// This realm's seat has commanded in the Modern scheme.
    pub fn plays(&self, realm: u8) -> bool {
        self.realms & bit(realm) != 0
    }
}

impl BattleRunner {
    /// The unit's men answer a touch, a hit or a near enemy: `Enemy_NearestUnit`'s side of Q271.
    pub(crate) fn engages(&self, unit: usize) -> bool {
        self.is_modern(unit) && !self.modern.modes[unit].passive
    }

    /// The unit's player plays Modern.
    pub(crate) fn is_modern(&self, unit: usize) -> bool {
        // The bound: a damaged save's unit number (`ordered_target_tests.rs`).
        unit <= MAX_UNITS && {
            let u = self.units.get(unit);
            u.human && self.modern.plays(u.owner)
        }
    }

    /// Battle unit `unit` is `realm`'s.
    pub fn owns_unit(&self, realm: u8, unit: usize) -> bool {
        (1..=MAX_UNITS).contains(&unit) && self.units.get(unit).owner == realm
    }

    /// Figure `t` is a fighter of a realm other than `realm`.
    pub fn is_enemy(&self, realm: u8, t: usize) -> bool {
        self.fighters.get(t).is_some_and(|f| {
            let o = self.sim.figures[f.sim].owner;
            o != realm && o != 0
        })
    }

    /// One modern order for `men`, fighter indices. Refused whole when one is another realm's
    /// (`turn::concerns`, per man); the dead are dropped. Men who are part of a unit leave it first.
    /// `Some(unit)` is the unit a Merge made, else `Some(0)`. `docs/battle-controls.md` §3.
    pub fn command(
        &mut self,
        realm: u8,
        men: &[u8],
        verb: Verb,
        at: (u8, u8),
        target: Option<usize>,
        queue: bool,
    ) -> Option<usize> {
        let mut men: Vec<usize> = men.iter().map(|&m| m as usize).collect();
        men.sort_unstable();
        men.dedup();
        let owner = |m: &usize| self.fighters.get(*m).map(|f| self.sim.figures[f.sim].owner);
        if realm == 0 || !men.iter().all(|m| matches!(owner(m), Some(o) if o == realm || o == 0)) {
            return None;
        }
        men.retain(|&m| {
            let f = &self.sim.figures[self.fighters[m].sim];
            f.is_alive() && f.owner == realm && (1..=MAX_UNITS).contains(&(f.unit as usize))
        });
        if target.is_some_and(|t| !self.is_enemy(realm, t)) {
            return None;
        }
        self.modern.realms |= bit(realm);
        let at = (at.0.min(DIM as u8 - 1), at.1.min(DIM as u8 - 1));
        if verb == Verb::Merge {
            let made = self.regroup_men(realm, &men);
            self.forget_hut(made);
            return Some(made);
        }
        let ids = self.units_of_men(realm, &men);
        let mut dests = self.group_dests(&ids, at, target);
        self.off_the_huts(at, &mut dests);
        // [I] ours, C437: Line, Column, Stop and Hold keep the chosen units in one block, round their middle.
        let places: Vec<Option<(i16, i16)>> = ids.iter().map(|&u| self.place_kept(u, &ids, verb)).collect();
        for ((&unit, &dest), place) in ids.iter().zip(&dests).zip(places) {
            let mode = &self.modern.modes[unit];
            let busy = !mode.queue.is_empty() || !self.arrived(unit);
            let moves = matches!(verb, Verb::Move | Verb::AttackMove);
            if queue && moves && busy {
                let q = &mut self.modern.modes[unit].queue;
                if q.len() < QUEUE_MAX {
                    q.push(Queued { verb, at: dest, target });
                }
                continue;
            }
            self.modern.modes[unit].queue.clear();
            self.run_verb(unit, verb, dest, target);
            if let Some(place) = place {
                let u = self.units.get_mut(unit);
                (u.target_x, u.target_y) = place;
            }
        }
        if !matches!(verb, Verb::Move | Verb::AttackMove) {
            let dests: Vec<(i16, i16)> = ids.iter().map(|&u| self.unit_dest(u)).collect();
            for (&unit, &dest) in ids.iter().zip(&dests) {
                let block: Vec<usize> = ids.iter().zip(&dests).filter(|(_, d)| **d == dest).map(|(&u, _)| u).collect();
                let place = self.stop_inside(unit, &block, dest);
                let u = self.units.get_mut(unit);
                (u.target_x, u.target_y) = place;
            }
        }
        Some(0)
    }

    fn run_verb(&mut self, unit: usize, verb: Verb, dest: (u8, u8), target: Option<usize>) {
        // `BattleUnit_Order` 0x00479E90 never writes `halted` (+0x2A; 00470000.c:4297-4413): it is a
        // charge's, the Charge button's (`FUN_0047A76D`, one shot) or this sweep's. Only a charge the
        // sweep made (`engaged`) is undone by a new order. [I] ours, C272.
        if self.modern.modes[unit].engaged || !self.ai.quirks.reproduces(Quirk::MopUpIgnoresOrders) {
            self.units.get_mut(unit).halted = false;
        }
        let issued = self.tick;
        // [I] ours, C442: an order at a hut is kept as an attack-move's point is, `ordered_hut`
        let hut = self.is_hut(dest.1 as usize * DIM + dest.0 as usize);
        let mode = &mut self.modern.modes[unit];
        mode.engaged = false;
        mode.attack_move = None;
        mode.issued = issued;
        match verb {
            Verb::Move | Verb::AttackMove => {
                mode.passive = verb == Verb::Move;
                mode.attack_move = (verb == Verb::AttackMove || hut).then_some(dest);
                // `Battle_OrderSelection` 00430000.c:7318 passes `DAT_0053E874`: the ordered cell's
                // surface is 15 (`update_hover`). Here the unit's own destination cell.
                let woodland = self.field.at(dest.0 as usize, dest.1 as usize).surface == 15;
                // [I] ours: a Modern move, attack-move, stop or hold lets the last enemy go; the original keeps him, except onto a wood.
                self.units.get_mut(unit).ordered_target = None;
                self.order_with(unit, dest.0, dest.1, target, woodland, Formation::Keep, false);
                if self.has_men(unit, true) && !self.may_stand(unit, dest.0 as i32, dest.1 as i32) {
                    // [I] ours, C458: the fight over, a garrison's bows stay at the place inside, not on to the enemy's cell.
                    let place = self.unit_dest(unit);
                    self.modern.modes[unit].attack_move = (verb == Verb::AttackMove).then_some((place.0 as u8, place.1 as u8));
                }
            }
            Verb::Stop | Verb::Hold => {
                mode.passive = verb == Verb::Hold;
                self.units.get_mut(unit).ordered_target = None;
                self.hold(unit);
            }
            Verb::Line => self.order_formation(unit, Formation::Line), // FUN_0043C77A 0x0043C77A per unit
            Verb::Column => self.order_formation(unit, Formation::Column),
            Verb::Merge => {}
        }
        // No reform here: `BattleUnit_Reform` has one caller, `Battle_UpdateAllUnits` when `reTarg`
        // (set to 0x14 by the order) runs out, behind `BattleUnit_NeedsReform` (00480000.c:3651-3656).
    }

    /// `Order_HoldPosition` (`0x0048B386`): the AI's own stop, through its `World`.
    fn hold(&mut self, unit: usize) {
        let mut w = World {
            units: &mut self.units,
            figures: &mut self.sim.figures,
            positions: &self.positions,
            field: &self.ai_field,
            ai: &mut self.ai,
        };
        w.hold_position(unit);
        for (u, x, y) in std::mem::take(&mut self.ai.orders) {
            self.pour_on_order(u, x, y);
        }
    }

    /// The units that are exactly `men`: a unit all of whose men are listed is itself; the listed
    /// part of any other leaves it for a new unit with its stance. `[I]` ours, C272, issue 201: the
    /// original splits on the selection's release, this on the order, and into one unit where this
    /// makes one per unit left: each regroup's `BattleUnits_RebuildFromFigures` counts the unit
    /// timers down once more (00480000.c:3511-3528, every call).
    fn units_of_men(&mut self, realm: u8, men: &[usize]) -> Vec<usize> {
        let mut from: Vec<usize> = men.iter().map(|&m| self.unit_of(m)).collect();
        from.sort_unstable();
        from.dedup();
        let mut ids = Vec::new();
        for unit in from {
            let part: Vec<usize> = men.iter().copied().filter(|&m| self.unit_of(m) == unit).collect();
            let made = if part.len() == self.members(unit).len() { unit } else { self.regroup_men(realm, &part) };
            if made != unit {
                // `BattleUnit_Recentre` 0x004891AD: the order below reads the unit's place this frame.
                self.sync_positions();
                self.units.recentre(made, &self.sim.figures, &self.positions);
                // [I] ours, C437: the men who leave a unit do not leave its block.
                let (x, y) = self.unit_dest(unit);
                let u = self.units.get_mut(made);
                (u.target_x, u.target_y) = (x, y);
                let stance = self.modern.modes[unit].clone();
                self.modern.modes[made] = UnitMode { queue: Vec::new(), engaged: false, ..stance };
            }
            ids.push(made);
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// `BattleUnits_RegroupSelection` (`0x00478987`) over `men`. Its quirks come with it
    /// (`docs/battle-controls.md` §3): the last man decides the category, and with no free slot it
    /// answers the first man's unit. `figure.selected` is put back as found, selection staying
    /// presentation.
    fn regroup_men(&mut self, realm: u8, men: &[usize]) -> usize {
        let before: Vec<u8> = self.sim.figures.iter().map(|f| f.selected).collect();
        for f in self.sim.figures.iter_mut() {
            f.selected = 0;
        }
        for &m in men {
            self.sim.figures[self.fighters[m].sim].selected = realm;
        }
        let made = self.regroup_selection(realm);
        for (f, s) in self.sim.figures.iter_mut().zip(before) {
            f.selected = s;
        }
        made
    }

    /// Every man stands on the cell he was sent to, none walking, and the unit is out of the fight.
    fn arrived(&self, unit: usize) -> bool {
        self.units.get(unit).figures > 0
            && !self.units.get(unit).in_melee
            && !self.modern.modes[unit].engaged
            && self.tick > self.modern.modes[unit].issued + crate::unit::REFORM_ON_ORDER as u32
            && self.members(unit).into_iter().all(|m| {
                let f = &self.fighters[m];
                // [D] ours: a catapult in state 12 (`00480000.c:3910-3917`) stands where `Idle` did (#19)
                let state = self.sim.figures[f.sim].state;
                // [I] ours: a man whose chase is over counts as arrived, so the queued order is taken (#497)
                state == State::Standing || matches!(state, State::Idle | State::EngineFire) && (f.x, f.y) == f.target
            })
    }

    /// Once per frame, after the AI's sweep (`Battle_UpdateAllUnits` `0x00489401`): the engaging
    /// stances, then the queues. A no-op until a seat plays Modern, so Classic's frame is untouched.
    pub(crate) fn modern_sweep(&mut self) {
        if self.modern.is_idle() {
            return;
        }
        for unit in 1..=MAX_UNITS {
            if !self.units.get(unit).is_live() {
                self.modern.modes[unit] = UnitMode::default();
                continue;
            }
            if self.engages(unit) {
                self.engage(unit);
            }
            if !self.modern.modes[unit].queue.is_empty() && self.arrived(unit) {
                let q = self.modern.modes[unit].queue.remove(0);
                self.run_verb(unit, q.verb, q.at, q.target);
            }
        }
        self.burn_ordered_huts();
        self.keep_men_on_the_flag();
    }

    /// A man's chase is over and no man still chases or fights: near an enemy the unit charges again. `[I]` ours, C352.
    fn chase_is_over(&self, unit: usize) -> bool {
        // A man at an engine is no reason for the rest to stand. [D] C354
        let men: Vec<usize> = self.members(unit).into_iter().filter(|&m| !self.fights_an_engine(m)).collect();
        let states: Vec<State> = men.iter().map(|&m| self.sim.figures[self.fighters[m].sim].state).collect();
        men.iter().any(|&m| self.at_rest(m))
            && !states.iter().any(|s| matches!(s, State::Chasing | State::Melee | State::AttackingWall(_)))
    }

    /// Q271 `sc2`: touched (`BattleUnit_JoinMelee` `0x0048F079` without the `human` skip, in `join_melee`),
    /// hit (unit `+0x0A`/`+0x0C`) or near an enemy (melee `foe_near`, C430; bows `Enemy_NearestUnit` `0x0048EF45`),
    /// the men go: melee `Order_ChargeNearest`
    /// (`0x0048C8AF`), bows `Order_ShootAtUnit` (`0x0048C974`) held in place by `straffed`.
    /// Clear again, the unit stops and reforms: `[I]` ours, C272 (a charged chase has no range limit,
    /// `Melee_ChooseChaseTarget` `0x004954DD`).
    pub(super) fn engage(&mut self, unit: usize) {
        // `[I]` ours, C373: a charge takes an engine off its gate or wall, and `BattleMan_StateChase` (`0x00483E55`) halts it
        // where it is (`00480000.c:1658`), so engines keep their work.
        let members = self.members(unit);
        let sims = members.iter().filter(|&&m| self.fighters[m].troop.is_siege()).map(|&m| self.fighters[m].sim);
        let engines: Vec<(usize, State, Option<usize>)> = sims.map(|s| (s, self.sim.figures[s].state, self.sim.figures[s].target)).collect();
        let engines_only = engines.len() == members.len();
        let u = *self.units.get(unit);
        let missile = self.is_bow_unit(unit);
        // `[I]` ours, C352: a charge with nobody to chase would leave every man `Standing`.
        let foes = missile || self.living_foes(unit).next().is_some();
        let in_melee = foes && u.in_melee && !self.fights_engines_alone(unit);
        // Ordered at the castle and hitting it, only a fight takes the unit off. `[I]` ours, #442.
        let at_castle = !missile && self.is_at_the_castle(unit);
        // Radius: the AI's charge radius, 8 (foot) / 9 (melee), `Enemy_NearestUnit(unit, 8|9, 3)`
        // 00480000.c:4410, :4498 [V]. A bow's is `range - 2`, state 17's in-range test
        // `range >> 3 < Dist_Chebyshev + 2` (`docs/battle.md` §14.2a, `closing.rs:72`): an idle Modern bow
        // shoots what is in range, where the AI's field missile handler searches 80 cells
        // (`Enemy_NearestUnit(unit, 80, 1)`, 00480000.c:4290) and walks. [I] ours, C272.
        let radius = match (missile, u.category) {
            (true, _) => self.members(unit).first().and_then(|&m| self.bow_reach(m)).unwrap_or(9),
            (_, 2) => 8,
            _ => 9,
        };
        // [I] ours, C376: a charge never picks an engine (`chase_target`), so men without missiles do not charge at a unit of engines alone.
        let foe_near = !missile && self.foe_near(unit, radius);
        let stood = foe_near && self.chase_is_over(unit);
        // [I] ours, C376: a charge repeated for the men at rest leaves the others at the engine they attack; bows' shooting leaves the men in a fight (C441).
        let keep = if missile { self.men_fighting(unit) } else if u.halted { self.men_at_engines(unit) } else { Vec::new() };
        let mut w = World {
            units: &mut self.units,
            figures: &mut self.sim.figures,
            positions: &self.positions,
            field: &self.ai_field,
            ai: &mut self.ai,
        };
        let target = if missile { w.nearest_enemy_unit(unit, radius, 1) } else { 0 };
        let near = foe_near && !at_castle || target != 0;
        let hit = !at_castle && foes && u.hit_memory > 0 && w.units.get(u.last_attacker as usize).is_live();
        let engaged = self.modern.modes[unit].engaged;
        if engines_only {
            // An engine that was struck is sent on by the release below.
            self.modern.modes[unit].engaged |= in_melee;
        } else if missile {
            // Not while a man is already shooting: `Order_ShootAtUnit` re-aims every figure, and the AI
            // issues it once per 200-frame think, not every frame. [I] ours, C272.
            let firing = w.figures.iter().any(|f| {
                f.unit as usize == unit
                    && matches!(f.state, State::Shooting | State::AttackingWall(Resume::Shooting))
            });
            if near && !firing {
                // [I] ours, #530: the unit of the enemy they were ordered onto, once in range.
                let ordered = w.units.ordered_by(unit).filter(|&t| {
                    let at = w.positions.get(t).filter(|_| w.figures[t].is_alive());
                    at.is_some_and(|&(x, y)| crate::unit::chebyshev(u.x, u.y, x as i16, y as i16) <= radius)
                });
                w.shoot_at_unit(unit, ordered.map_or(target, |t| w.figures[t].unit as usize));
                // So the unit does not walk to its range: state 17 sets `straffed` only once in range
                // (`closing.rs:108`, 00480000.c:2050-2057, the one original writer). [I] ours, C272.
                for f in w.figures.iter_mut().filter(|f| f.unit as usize == unit) {
                    f.straffed = true;
                }
                for &(s, state, target) in &engines {
                    (w.figures[s].state, w.figures[s].target, w.figures[s].straffed) = (state, target, false);
                }
                self.carry_on(keep);
                self.modern.modes[unit].engaged = true;
            } else if firing && u.target_cell == 0 {
                self.aim_within(unit);
            }
        // One charge per engagement; the release below ends it. The AI re-charges on its 200-frame
        // think (00480000.c:4360, :4449); this sweep runs every frame. A unit whose `chase_is_over` charges again (C352). [I] ours, C272.
        } else if (near || hit || in_melee) && (!u.halted || stood) {
            w.charge_nearest(unit);
            for (s, state, target) in engines {
                (w.figures[s].state, w.figures[s].target) = (state, target);
            }
            self.drop_charged_routes();
            self.carry_on(keep);
            self.modern.modes[unit].engaged = true;
        }
        let clear = (engines_only || !near && !hit) && !in_melee;
        if engaged && clear && !(missile && self.units.get(unit).firing != 0) {
            // [I] ours, C437: men who stood in a block go back to it; not to a hut whose order a charge ended (C442).
            let back = self.unit_dest(unit);
            let hut = self.is_hut(back.1 as usize * DIM + back.0 as usize);
            let own = if !hut && self.block_units(unit).is_some() { back } else { self.stop_inside(unit, &[unit], (u.x, u.y)) };
            let dest = self.modern.modes[unit].attack_move.unwrap_or((own.0 as u8, own.1 as u8));
            self.modern.modes[unit].engaged = false;
            self.units.get_mut(unit).halted = false;
            // [I] ours, C272: at once, not when `reTarg` runs out, or the men chase on and the queue moves on.
            let at_engines = self.men_at_engines(unit);
            self.order_unit(unit, dest.0, dest.1);
            // `[I]` ours, C384: with no attack-move point, its siege engines stay at their work. `Formation_SendFigure`
            // (`0x00489B8D`, `00480000.c:3897`) passes over a player's at the 500-frame reform [V]
            self.units.get_mut(unit).reform_gate = self.modern.modes[unit].attack_move.is_some();
            self.units.get_mut(unit).reform = u.reform;
            self.reform_unit(unit);
            self.carry_on(at_engines);
        }
    }

    /// The farthest a man in state 17 (`0x00484BF9`) shoots without walking: `range >> 3 < Dist_Chebyshev + 2` is out (`00480000.c:2025`).
    fn bow_reach(&self, i: usize) -> Option<i32> {
        WeaponClass::for_troop(self.fighters[i].troop).map(|c| c.stats().range as i32 - 2)
    }

    /// Each shooting man of a unit held in place takes the ordered enemy while he is in range (`[I]` ours, #530), else the
    /// nearest, chosen again before each shot: `[D]` ours, C452, `BattleMan_FireMissile`'s choice (`0x00483337`,
    /// `00480000.c:1455-1466`) in state 17 (`0x00484BF9`), which holds one target until its slot is freed (`:1999`) and walks
    /// after it `[V]`. `[I]` ours: another at once when his own dies or leaves his range; with nobody in range he keeps target and counter.
    /// `straffed` keeps these men where they stand. A man whose fight is over, whom `BattleMan_StateMelee` (`0x004831D8`)
    /// sends on a chase, shoots again: `[I]` ours, C441.
    fn aim_within(&mut self, unit: usize) {
        let ordered = self.units.ordered_by(unit);
        for i in self.members(unit) {
            let sim = self.fighters[i].sim;
            let state = self.sim.figures[sim].state;
            let back = matches!(state, State::Chasing | State::Standing);
            let Some(radius) = self.bow_reach(i).filter(|_| back || state == State::Shooting) else {
                continue;
            };
            let (x, y) = (self.fighters[i].x as i16, self.fighters[i].y as i16);
            let near = |t: usize| {
                let at = self.positions.get(t).filter(|_| self.sim.figures[t].is_alive());
                at.is_some_and(|&(tx, ty)| crate::unit::chebyshev(x, y, tx as i16, ty as i16) <= radius)
            };
            let class = WeaponClass::for_troop(self.fighters[i].troop);
            let aims = class.is_some_and(|c| c.stats().aims_at(self.sim.figures[sim].reload_counter));
            let held = self.sim.figures[sim].target.filter(|_| !aims);
            let next = ordered.filter(|&t| near(t)).or_else(|| held.filter(|&t| near(t)));
            if let Some(t) = next.or_else(|| self.missile_target(i, radius)) {
                let f = &mut self.sim.figures[sim];
                f.target = Some(t);
                if back {
                    (f.state, f.straffed) = (State::Shooting, true);
                    self.fighters[i].drop_route();
                }
            }
        }
    }
}
