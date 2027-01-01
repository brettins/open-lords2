//! The Modern scheme's input (C272, `docs/battle-controls.md` §3, §4, §6). `[I]` ours: the original
//! has one scheme, `Screen_FrameInput`'s `0x29` arms, which Classic still runs untouched. Selection is
//! a list of the seat's men (fighter indices): presentation, never sent, `figure.selected` never written.
//! Every order is one canonical [`BattleOp::Command`].

use super::super::*;
use crate::game::BattleControls;
use l2_sim::pathfind::Pos;

impl LiveBattle {
    pub fn is_modern(&self) -> bool {
        self.controls == BattleControls::Modern
    }

    /// The scheme is read once, when the battle opens, and a Modern seat tells the sim so.
    pub fn latch_controls(&mut self, controls: BattleControls) {
        if !self.latched {
            self.latched = true;
            self.controls = controls;
        }
    }

    /// An empty `Command`: this realm's units answer a touch, a hit or a near enemy (Q271 `sc2`).
    pub(crate) fn announce_modern(&mut self) {
        if self.is_modern() && !self.announced {
            self.announced = true;
            self.act(BattleOp::Command { men: vec![], verb: Verb::Stop, at: (0, 0), target: None, queue: false });
        }
    }

    /// The men this seat holds: Classic's picked figures, or Modern's own list.
    pub fn picked_fighters(&self) -> Vec<usize> {
        if !self.is_modern() {
            return self.runner.selected_fighters(self.owner);
        }
        self.live_sel().into_iter().map(usize::from).collect()
    }

    pub fn picked_count(&self) -> usize {
        if self.is_modern() { self.live_sel().len() } else { self.runner.selected_count(self.owner) }
    }

    /// One tile per held figure: `(figure, men)`, `FUN_0043C2A9`'s column. Classic: figure order.
    /// Modern (SC2): troop type, then unit. `[I]` ours, issue 205.
    pub fn banner_tiles(&self) -> Vec<(usize, u32)> {
        let mut held = self.picked_fighters();
        if self.is_modern() {
            held.sort_by_key(|&f| (self.runner.fighters[f].troop.index(), self.runner.unit_of(f), f));
        }
        held.into_iter().map(|f| (f, self.men_at(f))).collect()
    }

    pub fn banner_layout(&self, tiles: usize) -> &'static BannerLayout {
        if self.is_modern() { BannerLayout::for_modern(tiles) } else { BannerLayout::for_count(tiles) }
    }

    fn men_at(&self, f: usize) -> u32 {
        u32::from(self.runner.sim.figures[self.runner.fighters[f].sim].men)
    }

    /// `A` is armed and can still fire: the cursor, the clicks and Escape all read this. [I] ours, C272.
    pub fn is_armed(&self) -> bool {
        self.armed && self.mode == Mode::Field && !self.live_sel().is_empty()
    }

    /// Figure `fig` is this seat's, or picked by it: `Battle_UpdateHover`'s `owner == g_localPlayer`.
    pub(super) fn is_ours(&self, fig: usize) -> bool {
        self.runner.selected_by(fig) == self.owner || self.runner.sim.figures[self.runner.fighters[fig].sim].owner == self.owner
    }

    /// A living enemy engine, for [`Self::drawn_engine`].
    pub(crate) fn is_enemy_engine(&self, fig: usize) -> bool {
        let f = &self.runner.fighters[fig];
        l2_sim::fire::is_engine(f.troop) && self.runner.sim.figures[f.sim].is_alive() && !self.is_ours(fig)
    }

    /// The enemy engine drawn at the pointer, or standing on `cell`. `[I]` ours, B399: an engine's figure is on its middle cell alone
    /// (`FUN_00491B1F` `0x00491B1F`), the one `Battle_UpdateHover` reads (`00470000.c:6452`) `[V]`.
    pub(super) fn engine_round(&self, cell: (u8, u8)) -> Option<usize> {
        let over = |f: &usize| {
            let m = &self.runner.fighters[*f];
            self.is_enemy_engine(*f) && l2_sim::pathfind::chebyshev(Pos::new(m.x, m.y), Pos::new(cell.0, cell.1)) < 2
        };
        if !self.is_modern() {
            return None;
        }
        self.drawn_engine.filter(|&f| self.is_enemy_engine(f)).or_else(|| (0..self.runner.fighters.len()).find(over))
    }

    /// Where a click at `(x, y)` sends the men: an engine's middle from any part of it. `[I]` ours, B399.
    fn aim_at(&self, x: i32, y: i32) -> ((u8, u8), Option<usize>) {
        let target = self.hover.enemy.filter(|_| self.hover.on_field);
        let middle = target.filter(|&t| self.is_enemy_engine(t)).map(|t| (self.runner.fighters[t].x, self.runner.fighters[t].y));
        (middle.unwrap_or_else(|| self.cell_at(x, y)), target)
    }

    /// A right click here sends the held men to burn a hut. [I] ours, C442.
    pub(super) fn aims_at_hut(&self) -> bool {
        self.is_modern() && self.live_sel().iter().any(|&m| self.runner.may_burn(m as usize, self.hover.cell))
    }

    /// Ends the arm; true only when it could still have fired.
    pub(super) fn disarm(&mut self) -> bool {
        let was = self.is_armed();
        self.armed = false;
        was
    }

    /// The held men still alive and this seat's.
    pub(super) fn live_sel(&self) -> Vec<u8> {
        self.sel.iter().copied().filter(|&m| self.is_mine(m as usize)).collect()
    }

    pub(crate) fn is_mine(&self, f: usize) -> bool {
        self.runner.fighters.get(f).is_some_and(|m| {
            let fig = &self.runner.sim.figures[m.sim];
            fig.is_alive() && fig.owner == self.owner && (1..=80).contains(&fig.unit)
        })
    }

    /// Every man of this seat's that `keep` passes, low index first.
    fn my_men(&self, keep: impl Fn(usize) -> bool) -> Vec<u8> {
        (0..self.runner.fighters.len()).filter(|&f| self.is_mine(f) && keep(f)).map(|f| f as u8).collect()
    }

    /// The man standing on each cell of the box: the occupant, as `BattleMen_SelectInBox` 0x00479B58.
    fn men_in(&self, lo: (u8, u8), hi: (u8, u8)) -> Vec<u8> {
        self.my_men(|f| {
            let m = &self.runner.fighters[f];
            (lo.0..=hi.0).contains(&m.x) && (lo.1..=hi.1).contains(&m.y) && self.runner.occupant_of(m.x, m.y) == Some(f)
        })
    }

    /// Every man of the pointed man's troop type in the view.
    fn kind_in_view(&self, f: usize) -> Vec<u8> {
        let (troop, cam, w) = (self.runner.fighters[f].troop, self.cam, self.placed());
        self.my_men(|fi| {
            let m = &self.runner.fighters[fi];
            m.troop == troop
                && (cam.0 + w.first()..=cam.0 + w.last()).contains(&(m.x as i32))
                && (cam.1 + w.first_row()..=cam.1 + w.last_drawn_row()).contains(&(m.y as i32))
        })
    }

    fn under_pointer(&self) -> Option<usize> {
        self.hover.friendly.or(self.hover.friendly_picked).filter(|&f| self.is_mine(f))
    }

    /// `LeftPress`: attack-move when armed, else the start of a click or a box. Classic's drag record.
    pub fn m_press(&mut self, x: i32, y: i32, shift: bool) -> bool {
        if self.mode != Mode::Field || !self.view().contains(x, y) {
            return false;
        }
        self.last_group = None;
        if self.disarm() {
            // [I] ours, C459: on an enemy, archers shoot him; the others attack-move to the place.
            let (cell, target) = self.aim_at(x, y);
            return self.issue(Verb::AttackMove, cell, target, shift);
        }
        self.press_field(x, y)
    }

    /// The box only follows the pointer; nothing is sent while it is drawn.
    pub fn m_drag_to(&mut self, x: i32, y: i32) -> bool {
        let Some(d) = self.drag.as_mut() else { return false };
        d.px = (x, y);
        self.redraw = true;
        true
    }

    /// A click picks the man under the pointer, Ctrl + click every man of his kind in view, a box
    /// the men standing in it. Shift adds, and a Shift click on a held man drops him. Empty ground
    /// deselects (SC2). `[I]` ours, C272, issue 201.
    pub fn m_release(&mut self, x: i32, y: i32, shift: bool, ctrl: bool) -> bool {
        let Some(d) = self.drag.take() else { return false };
        self.mode = Mode::Field;
        self.redraw = true;
        let boxed = (d.anchor_px.0 - x).abs() >= DRAG_SLOP || (d.anchor_px.1 - y).abs() >= DRAG_SLOP;
        let found = if boxed {
            let (lo, hi) = self.box_corners(d.anchor_px, (x, y));
            self.men_in(lo, hi)
        } else {
            match self.under_pointer() {
                Some(f) if ctrl => self.kind_in_view(f),
                Some(f) => vec![f as u8],
                None => Vec::new(),
            }
        };
        let toggle = shift && !boxed && !ctrl;
        self.take(found.clone(), shift, toggle);
        if !found.is_empty() && !self.deferred {
            self.cry(cry::SELECTED);
        }
        true
    }

    /// `found` replaces the selection, or with `add` joins it; `toggle` drops a man already held.
    fn take(&mut self, found: Vec<u8>, add: bool, toggle: bool) {
        let mut sel = if add { self.live_sel() } else { Vec::new() };
        for m in found {
            match sel.iter().position(|&s| s == m) {
                Some(i) if toggle => {
                    sel.remove(i);
                }
                Some(_) => {}
                None => sel.push(m),
            }
        }
        self.sel = sel;
        self.redraw = true;
    }

    /// Double-click: every man of his kind in view (SC2); armed, the order. `[I]` ours, C272, issue 205.
    pub fn m_double_click(&mut self, shift: bool) -> bool {
        // Armed, the second press of a quick pair is still the order's click. [I] ours, C272.
        if self.is_armed() {
            let (x, y) = self.pointer;
            return self.m_press(x, y, shift);
        }
        let Some(f) = self.under_pointer() else { return false };
        self.take(self.kind_in_view(f), shift, false);
        true
    }

    /// F2: the whole army.
    pub fn select_all(&mut self) -> bool {
        self.sel = self.my_men(|_| true);
        self.redraw = true;
        true
    }

    /// An icon in the right column: a click holds that man alone, Ctrl + click every held man of his
    /// kind, Shift drops them instead (SC2). `[I]` ours, issue 205: the original's click,
    /// `FUN_0043C2A9`, drops the one figure (`FUN_0043C4C6`).
    pub fn m_click_banner(&mut self, x: i32, y: i32, shift: bool, ctrl: bool) -> bool {
        let tiles = self.banner_tiles();
        let layout = self.banner_layout(tiles.len());
        let Some(slot) = (0..tiles.len().min(layout.slots)).find(|&s| layout.rect(s).contains(x, y)) else {
            return false;
        };
        let troop = |f: usize| self.runner.fighters[f].troop;
        let icon = tiles[slot].0;
        let picked = |f: usize| f == icon || ctrl && troop(f) == troop(icon);
        self.sel = self.live_sel().into_iter().filter(|&m| picked(m as usize) != shift).collect();
        self.last_group = None;
        self.redraw = true;
        true
    }

    /// The overview: left looks (or attack-moves when armed), right commands.
    pub fn m_overview(&mut self, x: i32, y: i32, right: bool, shift: bool) -> bool {
        if !OVERVIEW.contains(x, y) {
            return false;
        }
        let cell = (((x - OVERVIEW.x) / 2) as u8, ((y - OVERVIEW.y) / 2) as u8);
        if right {
            // [I] ours, C272: armed, a right click only disarms, as on the field.
            if !self.disarm() {
                self.issue(Verb::Move, cell, None, shift);
            }
        } else if self.disarm() {
            self.issue(Verb::AttackMove, cell, None, shift);
        } else {
            self.look_at(cell);
        }
        self.redraw = true;
        true
    }

    /// Right on the field: move, or attack the enemy under the pointer. Armed, it only disarms.
    pub fn m_right_click(&mut self, x: i32, y: i32, shift: bool) -> bool {
        self.last_group = None;
        if self.m_overview(x, y, true, shift) {
            return true;
        }
        if !self.view().contains(x, y) || !self.hover.on_field {
            return false;
        }
        if self.disarm() {
            return true;
        }
        let (cell, target) = self.aim_at(x, y);
        self.issue(Verb::Move, cell, target, shift)
    }

    /// One `BattleOp::Command` for the selection. `false` when nothing is held.
    pub(super) fn issue(&mut self, verb: Verb, at: (u8, u8), target: Option<usize>, queue: bool) -> bool {
        let men = self.live_sel();
        if men.is_empty() {
            return false;
        }
        // `Battle_OrderSelection` 0x0043C634, 00430000.c:7296-7297: an enemy under the pointer cries attack, an order
        // onto surface 2 (the moat) cries `_M`, else the plain order cry. The ordered cell's own surface.
        let moat = matches!(verb, Verb::Move | Verb::AttackMove)
            && self.runner.field.at(at.0 as usize, at.1 as usize).surface == cry::MOAT_SURFACE;
        let class = match (target.is_some(), moat) {
            (true, _) => cry::ATTACK,
            (false, true) => cry::MOAT,
            (false, false) => cry::ORDERED,
        };
        if !self.deferred {
            self.cry(class);
        }
        if matches!(verb, Verb::Move | Verb::AttackMove) {
            self.mark_order(at);
        }
        self.act_then(BattleOp::Command { men, verb, at, target, queue }, Follow::Cry { class, if_held: false });
        self.redraw = true;
        true
    }
}
