//! C386: players typing to each other, on the map, in a battle and in the room. Presentation (C210):
//! not in the save, not in `encode_state`.
//!
//! In a game the original has one line and one countdown, `DAT_0057A0CC`: `Chat_Toggle` (`0x0043600C`) opens
//! and sends, `Chat_Close` (`0x004360F2`) closes, `NetCmd_ReadChatLine` (`0x00441E1F`) receives and
//! `Chat_Frame` (`0x00420316`) counts and draws. [V]

mod draw;
pub use draw::{draw_lines, draw_row, metrics, rows, Row, FACE, ROW, TOP, TYPED_W};

use super::{Driver, Link};
use crate::game::Game;
use crate::input::{Event, Key};
use crate::text::{Kind, Metrics, TextField};
use l2_net::{Chat, PlayerSlot, MAX_CHAT};

/// `Chat_Toggle` (`0x0043600C`): `DAT_0057A0CC = 5000`; each character typed puts it back (004b0000.c:2075). [V]
pub const TYPING_LIFE: u32 = 5000;
/// `NetCmd_ReadChatLine` (`0x00441E1F`): `DAT_0057A0CC = 2000`. [V]
pub const HEARD_LIFE: u32 = 2000;
/// `Chat_Toggle` (`0x0043600C`): `Edit_Begin(…, 0x40, 0x1D6, 0)`. [V]
pub const MAX_PIXELS: i32 = 0x1D6;
/// `DAT_0055CD80` wraps after 7: the ring of the setup pages' chat, `NetCmd_WriteChatLine` (`0x00441D2A`). [V]
pub const RING: usize = 8;
/// `Chat_Toggle` and `NetCmd_ReadChatLine` refuse `0x0A`, `0x0D` and `0x17`; `0x2E` and `0x2F` close the line every
/// frame (004b0000.c:7113). [V] `[D]` ours hides the lines on all five and holds its clock until that screen is gone.
pub const HUSHED: [u8; 5] = [0x0A, 0x0D, 0x17, 0x2E, 0x2F];

/// A line as it is shown: who, their shield, what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub shield: u8,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Talk {
    /// The room's last [`RING`] lines, this seat's own among them.
    pub log: Vec<Line>,
    /// Typed here and not yet sent.
    pub say: Vec<String>,
    /// The other player's line in a game, `DAT_00565440`.
    pub heard: Option<Line>,
    /// `DAT_00553E80`, while this seat types.
    pub typing: Option<TextField>,
    /// `DAT_0057A0CC`.
    pub left: u32,
    /// `heard` changed since the last frame.
    fresh: bool,
    lit: bool,
}

pub fn field() -> TextField {
    TextField::begin("", MAX_CHAT, MAX_PIXELS, Kind::Text)
}

/// The line in a game; [`field`] is the room's.
pub fn game_field() -> TextField {
    TextField::begin("", MAX_CHAT, TYPED_W, Kind::Text)
}

impl Talk {
    pub fn is_up(&self) -> bool {
        self.left > 0
    }

    /// `Chat_Close` (`0x004360F2`) clears `DAT_0057A0CC`. [V] `[D]` ours clears both lines too: the original's last
    /// line heard comes back with the next line, its draft with the next line heard.
    pub fn close(&mut self) {
        (self.typing, self.heard, self.left) = (None, None, 0);
    }

    /// `[D]` a blank line is not sent; `Chat_Toggle` (`0x0043600C`) sends its seed, `0x004D5790`, one space.
    pub fn send(&mut self, text: &str) {
        self.say.extend(Chat::trimmed(text).map(str::to_string));
    }

    // arm: 0x0043600C/chat-toggle key
    fn toggle(&mut self) {
        match self.typing.take() {
            Some(field) => {
                self.close();
                self.send(&field.commit(MAX_CHAT));
            }
            // `[D]` #155: over a line just heard, Enter answers it. The original's field is open from the
            // moment one arrives, and its Enter sends; ours would take W, A, S and D from the map unasked.
            None => {
                self.typing = Some(game_field());
                self.left = TYPING_LIFE;
            }
        }
    }

    /// `App_WndProc` (`0x004B29BE`)'s keys over the map or a battle; `true` when the line took one.
    pub fn event(&mut self, event: Event, m: &dyn Metrics) -> bool {
        match event {
            Event::KeyDown(Key::Enter) => {
                self.toggle();
                true
            }
            Event::KeyDown(Key::End) if self.is_up() => {
                self.close();
                true
            }
            // arm: 0x00420316/chat-line key
            Event::Text(_) => self.typing.as_mut().is_some_and(|f| {
                self.left = TYPING_LIFE;
                f.event(event, m);
                true
            }),
            // WM_CHAR 8 puts the life back too (004b0000.c:2075). [I]
            Event::KeyDown(Key::Backspace) => self.typing.as_mut().is_some_and(|f| {
                self.left = TYPING_LIFE;
                f.event(event, m)
            }),
            // `[D]` a digit is typed; the original's also recalls a battle group (`Battle_RecallGroup`).
            // The field leaves Escape alone: it is `Menu_Quit` (`0x004B29BE` case 0x1b), over a chat line too. [V]
            Event::KeyDown(_) => self.typing.as_mut().is_some_and(|f| f.event(event, m)),
            _ => false,
        }
    }

    /// One frame of `Chat_Frame` (`0x00420316`)'s countdown; `true` when the lines must be drawn again.
    pub fn frame(&mut self) -> bool {
        if !self.is_up() {
            return false;
        }
        self.left -= 1;
        if self.left == 0 {
            self.close();
            return true;
        }
        let lit = self.typing.as_mut().is_some_and(|f| {
            f.tick();
            f.caret_lit()
        });
        std::mem::take(&mut self.fresh) | (std::mem::replace(&mut self.lit, lit) != lit)
    }

    /// `NetCmd_ReadChatLine` (`0x00441E1F`) outside screen 0x1F: the one line and its frames. [V]
    pub fn hear(&mut self, line: Line) {
        (self.heard, self.left, self.fresh) = (Some(line), HEARD_LIFE, true);
    }

    fn log(&mut self, line: Line) {
        self.log.push(line);
        let over = self.log.len().saturating_sub(RING);
        self.log.drain(..over);
    }
}

fn line(link: &Link, from: PlayerSlot, name: String, text: &str) -> Line {
    let shield = link.roster.get(from).map_or(0, |p| p.shield);
    Line { name, shield, text: text.to_string() }
}

/// A line from another player under a session.
pub(super) fn hear(game: &mut Game, chat: &Chat) {
    let name = super::live::name_of(game, chat.from);
    let heard = line(&game.net, chat.from, name, &chat.text);
    game.net.chat.hear(heard);
}

/// The room's pass: this seat's lines out, everyone's into the log.
pub(super) fn in_room(d: &mut Driver, link: &mut Link) {
    for text in std::mem::take(&mut link.chat.say) {
        // A closed connection is `Driver::pump`'s to report.
        let _ = d.say(&text);
    }
    for chat in std::mem::take(&mut d.heard) {
        let Some(p) = link.roster.get(chat.from) else { continue };
        let name = crate::text::shown_name(&p.name).to_string();
        let said = line(link, chat.from, name, &chat.text);
        link.chat.log(said);
    }
}
