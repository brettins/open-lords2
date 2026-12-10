//! [D] ours, #133: the first Modern battle explains its controls, once, under the Tip screens
//! option. Not `Tip_Show` 0x00476DA9: `Msg_Pump` dismisses any message while `g_battlePhase == 2`,
//! so the original's battle tips (212, 214, 215) never stay up (`crate::tip`). The words are
//! ours; `docs/battle-controls.md` §6 is what they say.

use l2_view::Canvas;

use crate::screen::Ctx;
use crate::shell::{font, Pen};

/// Set 1 over the field, which is left of x 0x1E0.
const BOX: (i32, i32, i32, i32) = (0x30, 0x50, 0x18, 0x10);
const HEAD: (i32, i32) = (0x40, 0x64);
const TEXT_Y: i32 = 0x86;
/// The box's inside: its width less a cell either side.
const TEXT_W: i32 = BOX.2 * 16 - 0x20;

pub const HEADING: &str = "Modern battle controls";
pub const LINES: [&str; 8] = [
    "Left click picks a man; double click, his unit.",
    "Drag a box to pick many. F2 picks everyone.",
    "Right click moves them, or attacks an enemy.",
    "A, then left click: attack-move.",
    "S stops, H holds, G charges, Space pauses.",
    "The arrow keys move the view.",
    "Classic controls: Options, Advanced.",
    "Click to close.",
];

/// Whether this battle shows it, and if so the seat has seen it.
pub fn take(ctx: &mut Ctx, modern: bool) -> bool {
    let p = &mut ctx.game.prefs;
    if !modern || !p.tip_screens || p.modern_tip_seen {
        return false;
    }
    p.modern_tip_seen = true;
    true
}

pub fn draw(ctx: &Ctx, canvas: &mut Canvas) {
    let pen = Pen {
        assets: &ctx.assets.shell,
        ink: &ctx.assets.ink,
        chrome: ctx.assets.chrome.as_ref(),
        shadow: Some(font::SHADOW),
        caps: None,
    };
    let (x, y, cols, rows) = BOX;
    pen.window(canvas, x, y, cols, rows, 1);
    pen.heading(canvas, HEAD.0, HEAD.1, HEADING, font::TEXT);
    let mut y = TEXT_Y;
    for line in LINES {
        y += pen.body_wrapped(canvas, HEAD.0, y, TEXT_W, line, font::TEXT);
    }
}
