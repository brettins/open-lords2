//! The Modern scheme's input (C272, `docs/battle-controls.md` §3, §4, §6). `[I]` ours: the original
//! has one scheme, `Screen_FrameInput`'s `0x29` arms, which Classic still runs untouched. Selection is
//! a list of the seat's men (fighter indices): presentation, never sent, `figure.selected` never written.
//! Every order is one canonical [`BattleOp::Command`].

#![allow(unused_imports)]
use super::*;
use super::view::*;
use super::commands::*;
use super::field::*;
use super::groups::*;
use super::super::*;
use super::super::view::*;
use tests::*;
use l2_sim::runner::{BattleRunner, Conclusion, Formation};
use l2_sim::terrain::DIM;
use crate::game::BattleControls;
use crate::input::{Key, Rect};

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

    /// One tile per picked figure (Classic), or per unit with a man held and those men (Modern):
    /// `(a figure to draw, men)`. `FUN_0043C2A9`'s column.
    pub fn banner_tiles(&self) -> Vec<(usize, u32)> {
        let men = |f: usize| self.men_at(f);
        if !self.is_modern() {
            return self.runner.selected_fighters(self.owner).into_iter().map(|f| (f, men(f))).collect();
        }
        let held = self.picked_fighters();
        let mut tiles: Vec<(usize, u32)> = Vec::new();
        for &f in &held {
            let unit = self.runner.unit_of(f);
            match tiles.iter_mut().find(|t| self.runner.unit_of(t.0) == unit) {
                Some(t) => t.1 += men(f),
                None => tiles.push((f, men(f))),
            }
        }
        // SC2 keeps a type's icons together; `FUN_0043C2A9` goes by figure index. `[I]` ours, issue 205.
        tiles.sort_by_key(|t| self.runner.fighters[t.0].troop.index());
        tiles
    }

    /// `(held, all)` living figures of a Modern icon's unit; `None` for Classic, whose tile is one
    /// figure. `[I]` ours, issue 205.
    pub fn tile_figures(&self, f: usize) -> Option<(usize, usize)> {
        if !self.is_modern() {
            return None;
        }
        let of = |m: usize| self.runner.unit_of(m) == self.runner.unit_of(f);
        Some((self.live_sel().iter().filter(|&&m| of(m as usize)).count(), self.my_men(of).len()))
    }

    fn men_at(&self, f: usize) -> u32 {
        u32::from(self.runner.sim.figures[self.runner.fighters[f].sim].men)
    }

    /// `A` is armed and can still fire: the cursor, the clicks and Escape all read this. [I] ours, C272.
    pub fn is_armed(&self) -> bool {
        self.armed && self.mode == Mode::Field && !self.live_sel().is_empty()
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
            let cell = self.cell_at(x, y);
            return self.issue(Verb::AttackMove, cell, None, shift);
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

    /// Double-click: the clicked man's whole unit; armed, the order. `[I]` ours, C272, issue 201.
    pub fn m_double_click(&mut self, shift: bool) -> bool {
        // Armed, the second press of a quick pair is still the order's click. [I] ours, C272.
        if self.is_armed() {
            let (x, y) = self.pointer;
            return self.m_press(x, y, shift);
        }
        let Some(f) = self.under_pointer() else { return false };
        let unit = self.runner.unit_of(f);
        let unit_men = self.my_men(|m| self.runner.unit_of(m) == unit);
        self.take(unit_men, shift, false);
        true
    }

    /// F2: the whole army.
    pub fn select_all(&mut self) -> bool {
        self.sel = self.my_men(|_| true);
        self.redraw = true;
        true
    }

    /// An icon in the right column is its whole unit, however few of its men are held: a click holds
    /// that unit, Ctrl + click every held unit of its troop type, Shift drops them instead (SC2).
    /// `[I]` ours, issue 205: the original's click, `FUN_0043C2A9`, drops the one figure (`FUN_0043C4C6`).
    pub fn m_click_banner(&mut self, x: i32, y: i32, shift: bool, ctrl: bool) -> bool {
        let tiles = self.banner_tiles();
        let layout = BannerLayout::for_count(tiles.len());
        let Some(slot) = (0..tiles.len().min(layout.slots)).find(|&s| layout.rect(s).contains(x, y)) else {
            return false;
        };
        let troop = |f: usize| self.runner.fighters[f].troop;
        let icon = tiles[slot].0;
        let units: Vec<_> = tiles
            .iter()
            .filter(|t| t.0 == icon || ctrl && troop(t.0) == troop(icon))
            .map(|t| self.runner.unit_of(t.0))
            .collect();
        self.last_group = None;
        let picked = |m: usize| units.contains(&self.runner.unit_of(m));
        self.sel = if shift {
            self.live_sel().into_iter().filter(|&m| !picked(m as usize)).collect()
        } else {
            self.my_men(picked)
        };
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
        let (cell, target) = (self.cell_at(x, y), self.hover.enemy);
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
