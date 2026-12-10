#![allow(unused_imports)]
use super::*;
use super::layout::*;
use super::items::*;
use super::launch::*;
use super::super::*;
use super::super::*;
use super::super::screen::*;
use super::super::input::*;
use super::super::*;
use super::super::helpers::*;
use super::super::constants::*;
use l2_view::Canvas;
use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::setup::SetupOptions;
use crate::shell::{self, font, Pen};
use crate::text::{self, TextField};
use crate::screens::setup::skirmish::ROWS_SHOWN;

impl SetupScreen {
    pub(crate) fn hotspots(&self) -> Vec<(Rect, Action)> {
        let mut v = Vec::new();
        match self.page {
            SetupPage::Title => {
                for (i, _) in TITLE_ITEMS.iter().enumerate() {
                    v.push((item_rect(i), Action::Item(i)));
                }
                v.push((crate::screens::style::TITLE_PLATE, Action::Style));
            }
            SetupPage::Options => {
                for (i, _) in OPTION_ITEMS.iter().enumerate() {
                    v.push((item_rect(i), Action::Item(i)));
                }
            }
            SetupPage::Shield => {
                for i in 0..5 {
                    v.push((
                        Rect::new(SHIELD_X + i * SHIELD_STEP, SHIELD_Y, SHIELD_W, SHIELD_H),
                        Action::Item(i as usize),
                    ));
                }
                for (i, (x, y, _)) in SHIELD_BUTTONS.iter().enumerate() {
                    v.push((Rect::new(*x, *y, ITEM_W, ITEM_H), Action::Item(5 + i)));
                }
            }
            SetupPage::Campaign | SetupPage::GameType => {
                for (i, x) in PAIR_X.iter().enumerate() {
                    v.push((Rect::new(*x, PAIR_Y, PAIR_W, ITEM_H), Action::Item(i)));
                }
            }
            SetupPage::Custom | SetupPage::CustomMulti => {
                for (i, &(x, y, _)) in OPTION_CELLS.iter().enumerate() {
                    v.push((Rect::new(x, y, OPTION_BOX_W, OPTION_BOX_H), Action::Open(i)));
                }
                // .data 0x4DCD88 records 0, 1: FUN_004337B4, kind 2, 603..624 x 140..160 / 209..229. [V]
                for (y, d) in [(140, -1), (209, 1)] {
                    v.push((Rect::new(603, y, 21, 20), Action::MapScroll(d)));
                }
                for row in 0..MAP_LIST_ROWS {
                    let y = MAP_LIST_Y + row as i32 * MAP_LIST_ROW;
                    v.push((
                        Rect::new(MAP_LIST_X, y, MAP_LIST_W, MAP_LIST_ROW),
                        Action::Map(row),
                    ));
                }
                let n = if self.page == SetupPage::Custom { 3 } else { 4 };
                for (i, (x, _)) in CUSTOM_BUTTONS.iter().take(n).enumerate() {
                    // .data 0x4DCD28 records 0..3: FUN_004335F0, kind 1, x..x + 76 by 181..236,
                    // tested by FUN_0040E3EE(0, 0, table, 3) with x1 <= x < x2. [V] bytes
                    v.push((
                        Rect::new(*x, CUSTOM_HIT_Y, CUSTOM_BUTTON_W, CUSTOM_HIT_H),
                        Action::Item(i),
                    ));
                }
                if self.page == SetupPage::Custom {
                    v.push((super::super::super::import::PLATE, Action::Import));
                }
            }
            SetupPage::Dropdown => {
                let n = self.rows(self.open);
                let (x, y, _) = OPTION_LIST[self.open];
                let y = self.dropdown_y(y, n);
                for i in 0..n {
                    v.push((
                        Rect::new(x, y + 16 + i as i32 * 16, OPTION_BOX_W, 16),
                        Action::Choose(i),
                    ));
                }
                // Screen_HandleInput 0x004BA9C8, 004b0000.c:7438: `Hotspot_Test(&DAT_004dce30, 0xc)`,
                // page 7's twelve boxes, so a press on another box opens its list. [V]
                for (i, &(x, y, _)) in OPTION_CELLS.iter().enumerate() {
                    v.push((Rect::new(x, y, OPTION_BOX_W, OPTION_BOX_H), Action::Open(i)));
                }
            }
            SetupPage::SkirmishFile => self.skirmish_file_arms(&mut v),
            // Screen_HandleInput 0x004BA9C8, 004b0000.c:7355-7362: page 3 is the box's table. [V]
            SetupPage::Load => {}
            SetupPage::NoCd => {
                v.push((Rect::new(0, 0, 640, 480), Action::Item(0)));
            }
            SetupPage::Skirmish | SetupPage::SkirmishMulti => self.skirmish_arms(&mut v),
        }
        v
    }

    /// `FUN_0041FDD6` shifts the *Nobles* drop-down up by one row per item so
    /// that a list opened from the bottom row of the grid still fits on the
    /// screen. It is the only option that gets the treatment.
    ///
    /// **`rows` is the item count, `DAT_00553FB4`** — the same number the
    /// painter loops over, not the geometry table's count-plus-two. That
    /// matters now that the count can be shortened: on a map that seats three
    /// lords the list is two rows and rides two rows lower
    /// original's does, because both read the one variable.
    pub(crate) fn dropdown_y(&self, y: i32, rows: usize) -> i32 {
        if self.open == crate::setup::option::NOBLES {
            y - (rows as i32 - 1) * 16
        } else {
            y
        }
    }

    pub(crate) fn at(&self, x: i32, y: i32) -> Option<(usize, Action)> {
        self.hotspots()
            .into_iter()
            .enumerate()
            .find(|(_, (r, _))| r.contains(x, y))
            .map(|(i, (_, a))| (i, a))
    }

    /// The page graph, read out of `FUN_00432B05` (page 1) and `FUN_00432CC8`
    /// (page 2).
    ///
    /// **[D], ** Those
    /// handlers branch on `g_uiHotspotId`, and the ids do not run in the order
    /// the painter draws the items: on page 1 id 3 sets the quit flag and id 4
    /// plays `lom.smk`, while the painter draws *"Lords of Magic?"* third and
    /// *"Exit game"* fourth. **The table says why** — `node
    /// tools/oracle/widgets.js widgets 4dcb48 4` gives its third record hotspot
    /// id 4 and its fourth id 3, so the records are in drawing order and the
    /// ids are not, and both readings were right. The
    /// destinations below are keyed to the **captions**, which are [V], not to
    /// the ids.
    pub(crate) fn act(&mut self, action: Action, ctx: &mut Ctx) -> Transition {
        match action {
            Action::Item(i) => self.item(i, ctx),
            Action::Open(i) => {
                // FUN_00433998 0x00433998 00430000.c:1054: `if (g_setupPage != 9) DAT_00553e5c = g_setupPage`. [V]
                if self.page != SetupPage::Dropdown {
                    self.under = self.page;
                }
                self.open = i;
                self.page = SetupPage::Dropdown;
                self.selected = self.options.get(i);
                Transition::Stay
            }
            Action::Choose(v) => {
                // `FUN_00433A23`: `Setup_SetOption(open, row - 1)`, then back to
                // the page underneath.
                self.options.set(self.open, v);
                self.page = self.under;
                self.selected = 0;
                Transition::Stay
            }
            Action::Map(row) => {
                // `FUN_00433905`: the row sets `g_scenarioIndex`, the planes are
                // loaded, and the seat count that comes out of them sets
                // *Nobles*. All three, or the lord count is left claiming a
                // number the new map cannot seat.
                // 0x00433905: DAT_0057CACC = row, slot = DAT_0050A460[row + DAT_0053E90C]. [V]
                self.map_row = row;
                self.pick_listed(ctx);
                Transition::Stay
            }
            Action::MapScroll(d) => {
                // FUN_004337B4 0x004337B4: -1 while top > 0, 1 while top < count - 5. [V]
                let count = ctx.assets.scenario_slots().len() as i32;
                let top = self.map_top as i32;
                if (d < 0 && top > 0) || (d > 0 && top < count - MAP_LIST_ROWS as i32) {
                    self.map_top = (top + d) as usize;
                    self.pick_listed(ctx);
                }
                Transition::Stay
            }
            Action::Skirmish(arm) => self.skirmish_arm(arm, ctx),
            Action::Import => {
                self.start_import();
                Transition::Stay
            }
            // arm: ours/title-style-plate left-press
            Action::Style => Transition::Push(ScreenId::Style(crate::screens::style::Mode::FrontPanel)),
        }
    }

    /// `DAT_0050A460[DAT_0057CACC + DAT_0053E90C]`, zero past the count
    /// (`FUN_0046A101` clears all sixty). [V]
    fn pick_listed(&mut self, ctx: &Ctx) {
        let slots = ctx.assets.scenario_slots();
        self.map = slots.get(self.map_top + self.map_row).copied().unwrap_or(0);
        self.read_map(ctx);
    }

    /// Page 12's five arms and page 13's one, each of which ends the same way
    /// in the original: `Skirmish_FillArmies` (`0x0042BF46`) and a redraw.
    fn skirmish_arm(&mut self, arm: SkirmishArm, ctx: &Ctx) -> Transition {
        match arm {
            SkirmishArm::Row(r) => {
                self.skirmish.pick_row(r);
            }
            SkirmishArm::Scroll(d) => self.skirmish.scroll(d),
            SkirmishArm::FileScroll(d) => self.scroll_skirmish_files(d),
            SkirmishArm::Count(col, row) => self.custom_count(col, row),
            SkirmishArm::Cycle(realm) => self.skirmish.cycle_difficulty(realm),
            SkirmishArm::Kind(k) => self.skirmish.choose_kind(k),
            // `00430000.c:8120-8126` — the move of `DAT_0053EF5C` and then
            // `Troops_Load`, which is the whole point of the arm: the table
            // the page shows comes out of a different file on each side.
            SkirmishArm::Sides => {
                self.skirmish.swap_sides();
                self.load_troops(ctx);
            }
            SkirmishArm::Handicap(h) => self.skirmish.handicap(h),
            // `FUN_0043DDF4` opens page 13 only on `0 < DAT_005653E8`
            // (`00430000.c:8140`) — the count of `.skr` files found. With
            // none, the field is not a button.
            SkirmishArm::OpenFiles => {
                if self.skirmish_files.is_empty() {
                    return Transition::Stay;
                }
                return self.go(SetupPage::SkirmishFile);
            }
            SkirmishArm::File(r) => {
                // `FUN_00434174` ignores a row past the end of the list, and
                // the row that is the name already chosen **returns 0 and
                // stays on page 13** (`00430000.c:1364-1367`) — only a new
                // name writes `g_setupPage`.
                let name = self.skirmish_files.get(self.skirmish_file_top + r).cloned();
                if let Some(name) = name {
                    if self.skirmish.choose_file(&name) {
                        // `00430000.c:1372` — `FUN_0042D4AA` on the way out.
                        self.load_skr(ctx, &name);
                        return self.go(SetupPage::Skirmish);
                    }
                }
            }
        }
        Transition::Stay
    }

}
