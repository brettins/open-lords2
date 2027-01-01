use super::super::*;

impl BattleRunner {
    /// Our state 5 (`BattleMan_StateIdle`, `0x004832EA`). `[I]` no state 3 of ours: an `Idle` man on his target with
    /// no route left is in state 5, any other is walking.
    pub(crate) fn at_rest(&self, i: usize) -> bool {
        let f = &self.fighters[i];
        match self.sim.figures[f.sim].state {
            State::Standing => true,
            State::Idle => f.at_target() && !f.route_spent && f.path.is_empty(),
            _ => false,
        }
    }

    /// `Order_ChargeNearest` (`0x0048C8AF`): `onRoute = 0; barred = 0` for each man (`00480000.c:5111-5112`), and
    /// `state = 8` over a blocked man's state 1 ends his wait (`:5110`) [V]
    pub(crate) fn drop_charged_routes(&mut self) {
        for unit in std::mem::take(&mut self.ai.charged) {
            for m in self.members(unit) {
                self.fighters[m].drop_route();
                self.fighters[m].barred = 0;
                self.fighters[m].delay = 0;
            }
        }
    }

    /// `BattleMan_StateChase` (`0x00483E55`, `00480000.c:1653-1681`). True when the
    /// man stood (state 5): the original returns there. [V]
    pub(crate) fn retarget(&mut self, i: usize) -> bool {
        let sim = self.fighters[i].sim;
        if self.sim.figures[sim].state != State::Chasing {
            return false;
        }
        // :1658 `if (6 < troopType) state = 0xb;`, whose handler `0x0048437E` never steps [V]. [D] no state-11 variant:
        // Idle on his own cell stands in, as in `ram_gate`, without the one step `:1675` still takes
        if self.fighters[i].troop.is_siege() {
            self.sim.figures[sim].state = State::Idle;
            // [D] C354, B340 fixed: an engine whose attacker is gone goes on where it was sent; `:1673` aims it at the nearest enemy
            if fire::is_engine(self.fighters[i].troop) && !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached) {
                return false;
            }
            self.fighters[i].drop_route();
            self.fighters[i].target = (self.fighters[i].x, self.fighters[i].y);
            return false;
        }
        // :1661 `if (target == 0 || target.owner == 0) target = Melee_ChooseChaseTarget();`
        // B277 (#23): [D] the original keeps a corpse still holding its owner; fixed, a dead target is re-chosen.
        let reproduce = self.ai.quirks.reproduces(Quirk::MopUpSoldierStopsAfterKill);
        let held = self.sim.figures[sim]
            .target
            .filter(|&t| self.sim.figures[t].owner != 0 && (reproduce || self.sim.figures[t].state != State::Dead));
        if held.is_none() {
            let chosen = self.chase_target(i);
            self.sim.figures[sim].target = chosen;
            if let Some(t) = chosen {
                // 00490000.c:2043 `targeted + 2`: a byte, wraps [V]
                self.sim.figures[t].targeted = self.sim.figures[t].targeted.wrapping_add(2);
            }
        }
        // :1665-1669 `if (target.state == 2) target = 0; if (target == 0) {Anim_Stand(); state = 5;}`
        let target = self.sim.figures[sim].target;
        match target.filter(|&t| self.sim.figures[t].state != State::Dead) {
            Some(t) => {
                if let Some(f) = self.fighters.iter().position(|f| f.sim == t) {
                    self.fighters[i].target = (self.fighters[f].x, self.fighters[f].y);
                }
                false
            }
            None => {
                self.sim.figures[sim].target = None;
                // tgX/tgY and `onRoute` stay as they are [V]; a swap walks him by them again (C352)
                self.sim.figures[sim].state = State::Standing;
                self.stand(i);
                true
            }
        }
    }


    /// **`BattleMan_FireMissile` (`0x00483337`)** — one tick of a figure that
    /// carries a bow, a crossbow or a catapult.
    ///
    /// Marked `[I]`; the mechanism it drives is `[V]` throughout.
    pub(super) fn fire_tick(&mut self, i: usize) {
        // `:1444` `if (troopType < 7)` holds the whole body: a catapult shoots in state 12 only [V]
        // `BattleMan_StateIdle` (`0x004832EA`, `:1417`) and `BattleMan_StateDelay` (`0x00482F91`, `:1305`) call `BattleMan_FireMissile` on `weaponClass != 0` only [V]
        let troop = self.fighters[i].troop;
        if troop.is_siege() || WEAPON_CLASS[troop.index()] == 0 {
            return;
        }
        self.reload_tick(i);
        let sim = self.fighters[i].sim;
        if self.sim.figures[sim].target.is_some() {
            self.shoot(i);
        }
    }

    /// `BattleMan_FireMissile` (`0x00483337`, `00480000.c:1445`-`1453`): each tick the man's target is his
    /// unit's `orderedTarget`, at any range, until that figure's owner is 0. `[V]`
    fn aim_at_ordered(&mut self, sim: usize) {
        let unit = self.sim.figures[sim].unit as usize;
        let Some(t) = self.units.ordered_by(unit) else { return };
        // [I] ours, C459: a Modern archer shoots his picked enemy in range only
        if self.picked_enemy(unit).is_some() && self.fighters.iter().position(|f| f.sim == sim).is_some_and(|m| !self.is_in_range(m, t)) {
            let target = &mut self.sim.figures[sim].target;
            *target = target.filter(|&held| held != t);
            return;
        }
        match self.sim.figures.get(t) {
            Some(f) if f.owner != 0 => self.sim.figures[sim].target = Some(t),
            _ => self.units.get_mut(unit).ordered_target = None,
        }
    }

    fn reload_tick(&mut self, i: usize) {
        let Some(class) = WeaponClass::for_troop(self.fighters[i].troop) else {
            return;
        };
        let stats = class.stats();
        let sim = self.fighters[i].sim;
        if self.fighters[i].troop.index() < 7 {
            self.aim_at_ordered(sim);
        }
        let counter = {
            let f = &mut self.sim.figures[sim];
            f.reload_counter = f.reload_counter.saturating_add(1);
            f.reload_counter
        };

        if stats.aims_at(counter) {
            match self.missile_target(i, stats.range as i32) {
                Some(t) => {
                    self.sim.figures[sim].target = Some(t);
                    // `BattleMan_FireMissile` (`0x00483337`) `00480000.c:1467-1470`: `dirc = Dir_FromDeltaOctant(me, target)`, in the `troopType < 7` body [V]
                    let at = self.fighters.iter().find(|f| f.sim == t).map(|f| (f.x as i32, f.y as i32));
                    if let (Some((tx, ty)), true) = (at, self.fighters[i].troop.index() < 7) {
                        let me = &mut self.fighters[i];
                        me.facing = crate::facing::facing_octant(tx - me.x as i32, ty - me.y as i32);
                    }
                }
                None => {
                    let f = &mut self.sim.figures[sim];
                    f.target = None;
                    f.reload_counter = missile::NO_TARGET_RESET;
                    // `00480000.c:1463` [V]
                    let unit = f.unit as usize;
                    // [I] ours, C459: a Modern unit's other men may still be on their way to the picked enemy
                    if unit <= MAX_UNITS && self.picked_enemy(unit).is_none() {
                        self.units.get_mut(unit).ordered_target = None;
                    }
                }
            }
            return;
        }
        if counter <= stats.reload {
            return;
        }
        self.sim.figures[sim].reload_counter = 0;
        let Some(target) = self.sim.figures[sim].target else {
            return;
        };
        // `:1477` `if (other.owner != 0)`: a man who died since he was picked is still shot at, until his body is freed [V]
        if self.sim.figures[target].owner == 0 {
            return;
        }
        let Some(t) = self.fighters.iter().position(|f| f.sim == target) else {
            return;
        };
        self.loose(i, class, (self.fighters[t].x, self.fighters[t].y));
    }

    pub(super) fn loose(&mut self, shooter: usize, class: WeaponClass, at: (u8, u8)) {
        self.loose_from(shooter, class, at, false);
    }

    /// `closing` picks `BattleMan_StateCloseToAttack`'s copy of the launch
    /// (`00480000.c:2057-2104`) over `BattleMan_FireMissile`'s. The two differ
    /// in the blocked seed — `((Gtime + figure) & 0x10) + 4` against `(figure &
    /// 0x10) + 4` — and in which occasion the sound is asked on. `[V]`
    pub(crate) fn loose_from(
        &mut self,
        shooter: usize,
        class: WeaponClass,
        at: (u8, u8),
        closing: bool,
    ) {
        let sim = self.fighters[shooter].sim;
        // `BattleMan_FireMissile` (`0x00483337`, `00480000.c:1478-1479`)
        // `g_battleMen[cur].firing = 0x78; g_battleUnits[sVar2].firing = 0x78;`
        // — **before** `Missile_Spawn`, so a shot that finds no free slot still
        // marks the unit. Read by `UnitOrder_FieldMissile` (`0x0048A9D2`,
        // `:4336`) and `UnitOrder_SiegeDefMissile` (`0x0048E097`, `:5813`).
        //
        // `[D]` the `<= MAX_UNITS` bound: `:1479` indexes `sVar2` unbounded,
        // and slot 0 is the original's unused record, which ours is too — the
        // bound is only what keeps an out-of-range `+0x178` from panicking.
        //
        // `g_battleMen[cur].firing = 0x78` stands beside each of the three
        // unit-level writes — `:1478`, `:1837`, `:2053`. Stepped down by
        // `Battle_UpdateAllMen` (`0x004822ED`, `:896-897`), its only reader.
        self.sim.figures[sim].firing = crate::unit::FIRING;
        {
            let u = self.sim.figures[sim].unit as usize;
            if u <= MAX_UNITS {
                self.units.get_mut(u).firing = crate::unit::FIRING;
            }
        }
        let (owner, band) = {
            let f = &self.sim.figures[sim];
            (f.owner, f.strength_band())
        };
        let here = (self.fighters[shooter].x, self.fighters[shooter].y);
        let elevation = self.field.cells[here.1 as usize * DIM + here.0 as usize].elevation;
        let power = missile::band_scaled(class.stats().damage, band);
        let Some(slot) = missile::spawn(
            &mut self.missiles,
            owner,
            class,
            sim,
            here,
            at,
            power,
            elevation,
        ) else {
            return;
        };
        if closing {
            // `:2088-2089`, `((char)DAT_0057c998 + (char)g_curBattleMan & 0x10) + 4`.
            // `DAT_0057C998` is the debug panel's `Gtime`, zeroed at turn phase
            // 7 and not at the start of a battle; the battle's tick stands in
            // for it. `[D]` on the stand-in — the only effect is whether a
            // blocked volley gives up after 4 frames or 20.
            self.missiles.get_mut(slot).blocked_ticks =
                ((self.tick as u8).wrapping_add(sim as u8) & 0x10) + 4;
        }
        // **A fire arrow.** `BattleMan_FireMissile` writes `+0x44 = 1` when the
        // shooter's unit is an AI's, of side 0, and more than three of a
        // human's figures are standing in woodland — the garrison sets the
        // wood alight under a player who has hidden an army in it. Before the
        // launch steps, so an arrow loosed from inside the wood lights its
        // own cell. The catapult fires from `BattleMan_StateEngineFire`, which
        // has no such write.
        let unit = self.sim.figures[sim].unit as usize;
        if closing {
            // **The player's fire arrow.** `BattleMan_StateCloseToAttack`
            // (`0x00484BF9`) copies the unit's `targetCell` (`+0x30`) onto
            // every arrow it looses, unconditionally — no woodland count and
            // no side test, because `BattleUnit_Order` has already refused to
            // write `targetCell` for anyone else.
            if (1..=MAX_UNITS).contains(&unit) {
                self.missiles.get_mut(slot).fire_arrow = self.units.get(unit).target_cell;
            }
        } else if class != WeaponClass::Catapult && self.humans_in_woods > fire::FIRE_ARROWS_ABOVE {
            if (1..=MAX_UNITS).contains(&unit)
                && !self.units.get(unit).human
                && self.units.get(unit).side == SIDE_A
            {
                self.missiles.get_mut(slot).fire_arrow = 1;
            }
        }
        // `:1516-1518` has no exit: eight `Missile_Step`s whatever a step did,
        // then `Missile_LinkToCell(g_curMissile)` at `:1519` on the record as
        // it stands. A step on a freed record is inert — `FUN_0046EB78` zeroed
        // `+0x38`, so `:1260-1265`'s range test frees it again.
        for _ in 0..missile::LAUNCH_STEPS {
            self.step_missile(slot);
        }
        // **The bow sounds after the flight, not before.**
        // `BattleMan_FireMissile` (`00480000.c:1523-1527`) tests the record's
        // class `+0x09` *after* the eight steps (`:1516-1518`); a step that
        // removed the missile ran `FUN_0046EB78`, which zeroes all `0x4C`
        // bytes, so neither `2` nor `1` matches and the shot is silent. Same
        // tail at `BattleMan_StateCloseToAttack` (`0x00484BF9`, `:2099-2104`).
        // `BattleMan_StateEngineFire` (`0x004843BC`, `:1861`) plays slot `0xE`
        // with no such test. `[V]`
        if class == WeaponClass::Catapult || self.missiles.get(slot).class == class.index() {
            if closing {
                self.sim.cues.closing_loose(class);
            } else {
                self.sim.cues.loose(class);
            }
        }
    }

    /// `Missile_FindTarget` (`0x004956CC`) with `unit` 0, on the men where they stand now
    /// (`00480000.c:1457`). `[V]`
    pub(in crate::runner) fn missile_target(&self, i: usize, range: i32) -> Option<usize> {
        let at = |sim: usize| self.fighters.get(sim).map(|f| (f.x, f.y));
        let sim = self.fighters[i].sim;
        let ordered = self.units.ordered_by(self.sim.figures[sim].unit as usize);
        crate::ai::best_target(&self.sim.figures, at, sim, range, 0, ordered, |_, score| score)
    }
}
