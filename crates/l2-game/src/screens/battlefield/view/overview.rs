//! The battle overview: which rows are painted, and the view's outline. C192.
use super::*;
use crate::battlefield::{view_cells, LiveBattle};
use l2_view::scene::{draw_overview_cell, Camera, OverviewCell, OverviewSheets, OVERVIEW_ROWS_PER_FRAME, OVERVIEW_SIDE};
use l2_view::Canvas;

/// First and last column, first and last row.
type Cells = ((i32, i32), (i32, i32));

/// `FUN_004BC1D1` (`0x004BC1D1`) is the whole schedule:
///
/// ```c
/// DAT_004E5D74 += param_1;                                  /* the cursor  */
/// if (DAT_004E6570 - param_1 < DAT_004E5D74) DAT_004E5D74 = 0;   /* 80 rows */
/// if (DAT_004E5D58 == 2) FUN_004BC51A(DAT_004E5D74, param_1);
/// ```
///
/// and its two callers set the rhythm. `Screen_DrawBattlefield` (`0x004233F7`)
/// enters the screen with `g_mapRedraw = 1; FUN_004bc1d1(0x50);` — a full
/// eighty-row pass. `Battle_Frame` (`0x004B99C0`) then runs, once a frame while
/// `g_battlePhase == 2` and `0x27 < g_screenId < 0x2B`:
///
/// ```c
/// if (g_mapRedraw == 0) { FUN_004bc1d1(4);    Gfx_MarkSpriteDirty(0x1E0, 0x18, 10, 10, 1); }
/// else                  { FUN_004bc1d1(0x50); Gfx_MarkAllDirty(); }
/// FUN_004bc142(cameraX, cameraY);      /* …which ends `if (g_mapRedraw) g_mapRedraw--;` */
/// ```
///
/// So the panel is painted whole while `g_mapRedraw` stands, else four rows a frame,
/// a twenty-frame sweep. `[V]`
pub(crate) struct Overview {
    pub(crate) raster: Canvas,
    /// `DAT_004E5D74`.
    row: usize,
    entered: bool,
    /// `g_mapRedraw`, for this panel.
    redraw: u8,
    /// `None` before the first frame, else the view whose edge cells hold flag 2 of `+2`, if outlined.
    edge: Option<Option<Cells>>,
}

impl Overview {
    pub(crate) fn new() -> Overview {
        Overview { raster: Canvas::new(OVERVIEW_SIDE, OVERVIEW_SIDE), row: 0, entered: false, redraw: 1, edge: None }
    }

    /// `Screen_DrawBattlefield`'s own pass, before the first frame.
    pub(crate) fn enter(&mut self, live: &LiveBattle, occupants: &[u8], sheets: &OverviewSheets) -> bool {
        if !self.entered {
            self.entered = true;
            self.sweep(live, occupants, sheets);
        }
        self.entered
    }

    /// One `Battle_Frame`: `Overview_Step`, then `FUN_004BC142`, whose terrain painter `FUN_004BCBDC`
    /// `0x004BCBDC` (004b0000.c:8406-8492) flags the view's edge for the next pass. [V]
    ///
    /// A moved view gets two full passes: one draws the old edge a last time, one clears it. [V] An
    /// overview press and a recalled group write `g_mapRedraw` 2 (00420000.c:7711, `0x0043C910`); a
    /// scroll writes 1 and again 1 after the painter (00430000.c:102, 004b0000.c:6759). [V] [D] Our
    /// own zoom, width or *Minimap box* switch writes 2 too. The original also writes it on a
    /// pause, an order given on the overview, a changed selection and a screen redraw [V]; ours does
    /// not [D]: only the men's dots would catch up sooner.
    pub(crate) fn frame(&mut self, live: &LiveBattle, occupants: &[u8], sheets: &OverviewSheets, cam: Camera, outlined: bool) {
        let view = outlined.then(|| view_cells(cam));
        if self.edge.is_some_and(|edge| edge != view) {
            self.redraw = 2;
        }
        self.entered = true;
        self.sweep(live, occupants, sheets);
        self.edge = Some(view);
        self.redraw = self.redraw.saturating_sub(1);
    }

    /// `Overview_Step` `0x004BC1D1` and `Overview_DrawRows` `0x004BC51A`.
    fn sweep(&mut self, live: &LiveBattle, occupants: &[u8], sheets: &OverviewSheets) {
        let rows = if self.redraw > 0 { DIM } else { OVERVIEW_ROWS_PER_FRAME };
        self.row += rows;
        if DIM - rows < self.row {
            self.row = 0;
        }
        for i in self.row * DIM..(self.row + rows) * DIM {
            let (x, y) = (i % DIM, i / DIM);
            let cell = match occupants[i] {
                0 if self.on_edge(x as i32, y as i32) => OverviewCell::Chequer,
                // [V] 0x004BC78E: column 0 while `g_appPhase == 3`, which is every battle. #516.
                0 if x == 0 => OverviewCell::Chequer,
                0 => OverviewCell::Ground,
                shield => OverviewCell::Man(shield),
            };
            draw_overview_cell(&mut self.raster, &live.runner.field, sheets, (x, y), cell);
        }
    }

    fn on_edge(&self, x: i32, y: i32) -> bool {
        self.edge.flatten().is_some_and(|((x0, x1), (y0, y1))| {
            (x0..=x1).contains(&x) && (y0..=y1).contains(&y) && (x == x0 || x == x1 || y == y0 || y == y1)
        })
    }
}
