use super::super::*;

impl BattleRunner {
    /// `BattleMan_StateEngineFire` (`0x004843BC`, `00480000.c:1801-1880`) for a man standing on a cell.
    /// True when the tick is spent; false while the aim point is out of range and he walks toward it. `[V]` #378
    pub(super) fn engine_fire_tick(&mut self, i: usize) -> bool {
        let sim = self.fighters[i].sim;
        let unit = self.sim.figures[sim].unit as usize;
        // :1801-1805 `if (tg2 == 0) tg2 = unit.aim`
        if self.fighters[i].tg2 == (0, 0) {
            let (ax, ay) = self.units.get(unit).aim;
            self.fighters[i].tg2 = (ax as u8, ay as u8);
        }
        let (x, y) = (self.fighters[i].x, self.fighters[i].y);
        let (tx, ty) = self.fighters[i].tg2;
        let range = missile::WeaponClass::Catapult.stats().range as i32;
        // :1808 `range >> 3 < Dist_Chebyshev(me, tg2)`: walk, `tgX = tg2X`
        if (x as i32 - tx as i32).abs().max((y as i32 - ty as i32).abs()) > range {
            self.fighters[i].target = (tx, ty);
            return false;
        }
        // [D] ours: standing in range is arrival (`Modern`'s `arrived` reads `target`)
        if self.fighters[i].target != (x, y) {
            // [V] `onRoute = 0` with a new target, `00480000.c:3925`
            self.fighters[i].drop_route();
            self.fighters[i].barred = 0;
            self.fighters[i].target = (x, y);
        }
        let f = &self.sim.figures[sim];
        if f.engaged && !f.owner_is_human {
            self.engine_withdraw(sim, unit);
            return true;
        }
        self.fighters[i].facing =
            crate::facing::facing_octant(tx as i32 - x as i32, ty as i32 - y as i32);
        self.stand(i);
        self.fighters[i].progress = Progress::default();
        let timer = {
            let f = &mut self.sim.figures[sim];
            f.reload_counter = f.reload_counter.saturating_add(1);
            f.reload_counter
        };
        if timer == ENGINE_FIRE_AT {
            self.loose(i, missile::WeaponClass::Catapult, (tx, ty));
        }
        if timer > ENGINE_WRAP_AFTER {
            self.sim.figures[sim].reload_counter = 0;
        }
        true
    }

    /// State 12 with the unit's aim at `at`, as `Formation_SendFigure` (`0x00489B8D`, `00480000.c:3910-3917`) leaves it.
    pub(crate) fn bombard(&mut self, i: usize, at: (u8, u8)) {
        let unit = self.unit_of(i);
        self.units.get_mut(unit).aim = (at.0 as i16, at.1 as i16);
        self.fighters[i].tg2 = (0, 0);
        self.sim.figures[self.fighters[i].sim].state = State::EngineFire;
    }

    /// `:1866-1876`: an engaged AI catapult (`engaged` set by `Missile_Step` or a wall shot it could not count) walks the unit back to `castle_approach[5][lane]` (`0x0055CE30`).
    fn engine_withdraw(&mut self, sim: usize, unit: usize) {
        self.sim.figures[sim].engaged = false;
        let (tx, ty) = self.ai_field.castle_approach[5][self.ai.approach_lane & 3];
        let u = self.units.get_mut(unit);
        u.withdrawing = false;
        // `BattleUnit_Order(.., 0, 0, 0)`: `destIsWoodland == 0` clears `targetCell` (`00470000.c:4330-4331`) `[V]`
        u.target_cell = 0;
        let surface = self.field.at(tx as usize, ty as usize).surface;
        self.units.order(&mut self.sim.figures, unit, (tx, ty), Some(surface));
        self.units.get_mut(unit).orders = 0x1b;
    }
}

/// `:1823` `swingTimer == 100`: the shot. `[V]`
const ENGINE_FIRE_AT: u16 = 100;
/// `:1865` `0xb3 < swingTimer` wraps the timer to 0. `[V]`
const ENGINE_WRAP_AFTER: u16 = 0xb3;
