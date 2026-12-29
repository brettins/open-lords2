//! The battlefield of pages 12 and 13, for *Go* and for the picture beside the list.

use super::SetupScreen;
use crate::screen::Ctx;
use crate::screens::setup::skirmish::Skirmish;
use l2_sim::siege::{skirmish_row, stone_level, STONE_SKIRMISH};
use l2_sim::terrain::DIM;
use l2_sim::{Battlefield, CastleTables};
use l2_view::scene::{draw_overview_rows, Ground, OVERVIEW_SIDE, SETUP_OVERVIEW_ORIGIN};
use l2_view::Canvas;

pub(crate) struct RaisedField {
    pub(crate) field: Battlefield,
    /// `None` for an open field, and for the stand-in castle when `stnfiel2.pl8` has no such row.
    pub(crate) tables: Option<CastleTables>,
    pub(crate) ground: Ground,
}

pub(crate) struct FieldPicture {
    kind: usize,
    row: usize,
    file: Option<String>,
    /// `None` when the install lacks the sheets.
    raster: Option<Canvas>,
}

impl FieldPicture {
    fn shows(&self, s: &Skirmish) -> bool {
        (self.kind, self.row, &self.file) == (s.kind, s.row, &s.file)
    }
}

impl SetupScreen {
    /// **`FUN_0042B9C4` (`0x0042B9C4`, `00420000.c:4614-4630`)**: categories 0 and 1 are
    /// `Battlefield_BuildRandom`, 2 is `Battlefield_BuildCastle(DAT_0056D590)`, 3 is
    /// `Battlefield_BuildFromSkr`. **[V]**
    ///
    /// The list row **is** the castle level: `g_castleLevel = DAT_0056D590` (`00470000.c:5130`),
    /// read from that row of `stnfiel2.pl8` (`:5135`). **[V]**
    ///
    /// **[D]** Not carried: `Siege_RestoreCastleDamage` (`:5344`) laying the cells of the last
    /// campaign county's damaged castle over it (`Castle_LoadRuins`, `0x004AEA70`). C348.
    pub(crate) fn raise_field(&self, ctx: &Ctx) -> RaisedField {
        let Some(level) = self.skirmish.castle_level() else {
            return RaisedField {
                field: self.skirmish_field(ctx, self.skirmish.field_seed()),
                tables: None,
                ground: Ground::Field,
            };
        };
        let (field, tables, stone) = match crate::castle::skirmish_sheet(level) {
            Some(sheet) => (
                l2_sim::castle::build_skirmish(level, sheet),
                Some(l2_sim::castle::tables(sheet)),
                skirmish_row(&STONE_SKIRMISH, level),
            ),
            // [D] ours, for an install with no such row.
            None => (l2_sim::siege::our_castle(level), None, stone_level(level)),
        };
        RaisedField { field, tables, ground: Ground::for_battle(Some(stone)) }
    }

    /// `Overview_Step(0x50)` in `FUN_0042051C` (`0x0042051C`, `00420000.c:119`) and
    /// `FUN_0042150B` (`0x0042150B`, `:510`): all eighty rows, after the background and under
    /// everything else either page puts there. No men: `FUN_0042B9C4`'s builders clear cell `+5`
    /// (`FUN_0046C7FC(5)`, `00470000.c:4547`) and *Go* is what raises them. **[V]**
    ///
    /// **[D]** The sheets follow the category shown. `FUN_00434174` (`0x00434174`,
    /// `00430000.c:1391-1398`) builds the picked file's field without calling `FUN_00498DCB`, so
    /// the original draws it from a castle's sheets when the category was castles **[V]**. C348.
    pub(crate) fn draw_field_picture(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        if !self.field_picture.as_ref().is_some_and(|p| p.shows(&self.skirmish)) {
            let Skirmish { kind, row, file, .. } = self.skirmish.clone();
            let raster = self.paint_field_picture(ctx);
            self.field_picture = Some(FieldPicture { kind, row, file, raster });
        }
        if let Some(raster) = self.field_picture.as_ref().and_then(|p| p.raster.as_ref()) {
            let (x, y) = SETUP_OVERVIEW_ORIGIN;
            canvas.blit_raster(&raster.pixels, OVERVIEW_SIDE, x, y, 1);
        }
    }

    fn paint_field_picture(&self, ctx: &Ctx) -> Option<Canvas> {
        let art = ctx.assets.battle.as_ref()?;
        let raised = self.raise_field(ctx);
        let sheets = art.ground(raised.ground).setup_overview.as_ref()?;
        let mut raster = Canvas::new(OVERVIEW_SIDE, OVERVIEW_SIDE);
        draw_overview_rows(&mut raster, &raised.field, &[], sheets, 0, DIM);
        Some(raster)
    }
}
