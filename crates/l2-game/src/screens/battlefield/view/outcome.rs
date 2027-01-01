//! Screen `0x2B`, `Screen_BattleOutcome` (`0x00423241`), drawn over the field.

use l2_view::Canvas;

use super::*;
use crate::battlefield::{LiveBattle, Mode};
use crate::screen::Ctx;
use crate::shell::{font, Pen};

/// `g_battleChoiceOwner` is 0 on a seat with no side [V]; ours is one number for all seats (C476).
pub(crate) fn looks_on(game: &crate::Game, live: &LiveBattle) -> bool {
    live.choice_owner == 0 || crate::command::others_fight(game).is_some()
}

pub(crate) fn outcome_window(game: &crate::Game, live: &LiveBattle) -> Option<crate::input::Rect> {
    let filmed = game.prefs.animations && !looks_on(game, live);
    (live.mode == Mode::Outcome).then(|| if filmed { FILMED } else { OUTCOME_BOX })
}

const FILMED: crate::input::Rect = crate::input::Rect::new(0x10, 0x30, 0x1C * 16, 0x16 * 16);

/// ```text
///   choice_owner == 0 || !g_optAnimations:
///   FUN_004093E0(0x10, 0x90, 0x1C, 0x0A); Ui_OkButton(0x1A0, 0x100, 0)
///   Eng_DrawString(0x52, pair*2, 0x30, 0xA8); FUN_0040328E(0x52, pair*2+1, 0x30, 0xE0, 0x180, 100, 0, 0)
///   else: FUN_0047703A(); FUN_004B1310(); FUN_004093E0(0x10, 0x30, 0x1C, 0x16)
///   Ui_DrawInsetRect(0x27, 0x48, 0x192, 0xC2); Ui_OkButton(0x1A0, 0x160, 0)
///   Eng_DrawString(0x52, pair*2, 0x30, 0x138); FUN_0040328E(…, 0x30, 0x158, 0x180, 100, 0x20, 0x1A0)
/// ```
/// [V] `00420000.c` Screen_BattleOutcome. [I] `FUN_0047703A` is unread; `FUN_0040328E`'s
/// `0x20, 0x1A0` are not modelled. [V] The neutral arm hard-codes indices `0xC`/`0xD`
/// (`00420000.c:983-984`): pair 6 through [`outcome_banner`].
pub(super) fn draw_outcome(p: &Pen, canvas: &mut Canvas, ctx: &Ctx, live: &LiveBattle, ground: l2_view::scene::Ground) {
    let Some(window) = outcome_window(ctx.game, live) else { return };
    let pair = outcome_banner(ctx.game, live);
    let head = ctx.assets.shell.text(GROUP_BANNER, pair * 2).to_string();
    let body = ctx.assets.shell.text(GROUP_BANNER, pair * 2 + 1).to_string();
    if window == FILMED {
        canvas.remap(&battle_grey(ctx.assets, ground));
        p.window(canvas, FILMED.x, FILMED.y, FILMED.w / 16, FILMED.h / 16, crate::shell::BOX_SET);
        p.inset(canvas, crate::input::Rect::new(0x27, 0x48, 0x192, 0xC2));
        p.ok_button(canvas, 0x1A0, 0x160, 0);
        p.heading(canvas, 0x30, 0x138, &head, font::TEXT);
        p.body_wrapped(canvas, 0x30, 0x158, 0x180, &body, font::TEXT);
        return;
    }
    p.window(canvas, OUTCOME_BOX.x, OUTCOME_BOX.y, OUTCOME_COLS, OUTCOME_ROWS, crate::shell::BOX_SET);
    p.ok_button(canvas, OUTCOME_OK.0, OUTCOME_OK.1, 0);
    p.heading(canvas, OUTCOME_HEAD.0, OUTCOME_HEAD.1, &head, font::TEXT);
    if !body.is_empty() {
        p.body_wrapped(canvas, OUTCOME_BODY.0, OUTCOME_BODY.1, OUTCOME_BODY.2, &body, font::TEXT);
    }
}
