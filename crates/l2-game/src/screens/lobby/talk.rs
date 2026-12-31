//! C386: the room's chat, in a window of its own under the room's. The original's multiplayer setup pages 8
//! and 11 hold one (`Setup_DrawChatLog` `0x0041FF75` the log, `Setup_DrawChatField` `0x00420147` the field); the
//! room is ours, so the place is ours. `[D]`

use l2_view::Canvas;

use super::draw::{self, Pens, BUTTON_H};
use crate::input::{Event, Rect};
use crate::net::{chat, Link, Phase};
use crate::shell::{font, Face};
use crate::text::{FontMetrics, Metrics, TextField};

/// `Ui_DrawBoxStyle1` (`0x004093E0`) cells: x 16..624, y 384..480, under `draw::LOBBY_WINDOW`.
pub const WINDOW: (i32, i32, i32, i32) = (0x10, 0x180, 0x26, 6);
/// `[D]` the original shows 8 on page 8 and 2 on page 11, and its fields take 0x28 characters in 0x118 pixels
/// and 0x2C in 400 (00430000.c:804-919). [V] Ours takes `chat::field`'s 64 in 470.
pub const SHOWN: usize = 3;
const X: i32 = WINDOW.0 + 0x0C;
const W: i32 = WINDOW.2 * 16 - 0x18;
const LOG_Y: i32 = WINDOW.1 + 0x0F;
/// `[D]` `Fntl2_9.pl8`, 14 high. In `g_fontBody` a line of `MAX_CHAT` takes two of the log's three rows.
const FACE: Face = Face::Small;
const ROW: i32 = 14;
const SWATCH: i32 = 10;
const GAP: i32 = 5;
pub const FIELD: Rect = Rect { x: X, y: LOG_Y + SHOWN as i32 * ROW, w: W, h: BUTTON_H };

pub(super) struct Talking {
    field: TextField,
    /// `[D]` the caret is here until Up or Down takes it to a button: Enter sends, as on the original's pages.
    pub focused: bool,
    lit: bool,
}

/// The host has seated this player, so a line has a sender.
pub(super) fn open(link: &Link) -> bool {
    link.phase == Phase::Lobby && link.me.is_some()
}

impl Talking {
    pub(super) fn new() -> Talking {
        Talking { field: chat::field(), focused: true, lit: false }
    }

    /// `true` when the caret must be drawn again.
    pub(super) fn tick(&mut self) -> bool {
        self.field.tick();
        let lit = self.field.caret_lit();
        std::mem::replace(&mut self.lit, lit) != lit && self.focused
    }

    // arm: 0x004BA9C8/mp-custom-name key
    // arm: 0x004BA9C8/mp-skirmish-name key
    /// Any printable character brings the caret back. `[D]` `FUN_00401246` (`0x00401246`) lower-cases the original's; ours
    /// keeps what was typed, as its own line in a game does.
    pub(super) fn type_event(&mut self, event: Event, m: &dyn Metrics) {
        self.focused |= matches!(event, Event::Text(c) if c >= ' ');
        if self.focused {
            self.field.event(event, m);
        }
    }

    /// `Edit_Confirm` (`0x00401C5B`) on page 8 or 11: `Net_SendCommand(6, 0)` (00420000.c:7485-7492). [V]
    pub(super) fn send(&mut self, link: &mut Link) {
        link.chat.send(&self.field.commit(l2_net::MAX_CHAT));
        self.field = chat::field();
    }

    pub(super) fn draw(&self, canvas: &mut Canvas, pens: &Pens, link: &Link) {
        let (x, y, cols, rows) = WINDOW;
        pens.body.window(canvas, x, y, cols, rows, crate::shell::BOX_SET);
        let (m, left) = (FontMetrics(pens.body.assets.face(FACE)), SWATCH + GAP);
        let said: Vec<chat::Row> = link.chat.log.iter().flat_map(|l| chat::rows(&m, l, W - left)).collect();
        for (i, row) in chat::last(&said, SHOWN).iter().enumerate() {
            let y = LOG_Y + ROW * i as i32;
            chat::swatch(canvas, &pens.body, row.shield, (X, y + 2, SWATCH), font::TEXT);
            pens.body.text_in(FACE, canvas, X + left, y, &row.text, font::TEXT);
        }
        draw::plate(canvas, &pens.body, FIELD, &self.field, self.focused);
    }
}
