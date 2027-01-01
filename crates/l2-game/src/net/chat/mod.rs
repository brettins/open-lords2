//! C386: players typing to each other, on the map, in a battle and in the room. Presentation (C210):
//! not in the save, not in `encode_state`.
//!
//! In a game the original has one line and one countdown, `DAT_0057A0CC`: `Chat_Toggle` (`0x0043600C`) opens
//! and sends, `Chat_Close` (`0x004360F2`) closes, `NetCmd_ReadChatLine` (`0x00441E1F`) receives and
//! `Chat_Frame` (`0x00420316`) counts and draws. [V]

mod draw;
pub use draw::{draw_lines, edged, last, newest_from_its_start, rows, swatch, Place, Plain, Row, CREAM, FOOT, OPEN_ROWS, OVER_BOX, PAUSED_FOOT, ROW, ROWS, TYPED_W, WIDTH};
mod fight;
pub use fight::draw_fight;
mod typed;
pub use typed::{typed_rows, Typed};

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
/// The same call's `0x40`. [V] `[D]` C472: ours is the room's limit; a game's is `MAX_CHAT`.
pub const ROOM_MAX: usize = 0x40;
/// `DAT_0055CD80` wraps after 7: the ring of the setup pages' chat, `NetCmd_WriteChatLine` (`0x00441D2A`). [V]
pub const RING: usize = 8;

/// A line as it is shown: who, their shield, what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub shield: u8,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub line: Line,
    /// `DAT_0057A0CC`, `[D]` one for each line; at 0 it shows only while this seat types (C472).
    pub left: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Talk {
    /// The room's last [`RING`] lines, this seat's own among them.
    pub log: Vec<Line>,
    /// Typed here and not yet sent.
    pub say: Vec<String>,
    /// The lines of a game, this seat's own among them; the original keeps one, `DAT_00565440`. `[D]`
    pub heard: Vec<Heard>,
    /// `DAT_00553E80`, while this seat types.
    pub typing: Option<TextField>,
    /// `DAT_0057A0CC` for the line typed.
    pub left: u32,
    /// `[D]` C472: a line whose time ran out unsent. The original's stays in its edit buffer, `DAT_005CD550`. [V]
    pub draft: Option<TextField>,
    /// `heard` changed since the last frame.
    fresh: bool,
}

pub fn field() -> TextField {
    TextField::begin("", ROOM_MAX, MAX_PIXELS, Kind::Text)
}

/// `[D]` C472: no pixel limit, the line wraps.
pub fn game_field() -> TextField {
    TextField::begin("", MAX_CHAT, i32::MAX, Kind::Text)
}

impl Talk {
    pub fn is_up(&self) -> bool {
        self.typing.is_some() || self.heard.iter().any(|h| h.left > 0)
    }

    /// The messages on screen: `[D]` C472, every one while this seat types. In the original the last line heard
    /// comes back when Enter opens the chat. [V]
    pub fn shown(&self) -> impl Iterator<Item = &Line> {
        self.heard.iter().filter(|h| h.left > 0 || self.typing.is_some()).map(|h| &h.line)
    }

    /// `Chat_Close` (`0x004360F2`) clears `DAT_0057A0CC`. [V] `[D]` the typed line is dropped; the original's
    /// draft comes back when a line next arrives.
    pub fn close(&mut self) {
        (self.typing, self.draft, self.left) = (None, None, 0);
        self.heard.iter_mut().for_each(|h| h.left = 0);
    }

    /// `[D]` a blank line is not sent; `Chat_Toggle` (`0x0043600C`) sends its seed, `0x004D5790`, one space.
    pub fn send(&mut self, text: &str) {
        self.say.extend(Chat::trimmed(text).map(str::to_string));
    }

    // arm: 0x0043600C/chat-toggle key
    fn toggle(&mut self) {
        match self.typing.take() {
            // `[D]` the messages stay; the original's plate goes.
            Some(field) => {
                self.left = 0;
                self.send(&field.commit(MAX_CHAT));
            }
            // `[D]` #155: over a line just heard, Enter answers it. The original's field is open from the
            // moment one arrives, and its Enter sends; ours would take W, A, S and D from the map unasked.
            None => {
                self.typing = Some(self.draft.take().unwrap_or_else(game_field));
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
        let up = (self.shown().count(), self.typing.is_some());
        self.heard.iter_mut().for_each(|h| h.left = h.left.saturating_sub(1));
        self.left = self.left.saturating_sub(1);
        if let Some(field) = self.typing.take_if(|_| self.left == 0) {
            self.draft = Some(field).filter(|f| Chat::trimmed(&f.text()).is_some());
        }
        std::mem::take(&mut self.fresh) | (up != (self.shown().count(), self.typing.is_some()))
    }

    /// `NetCmd_ReadChatLine` (`0x00441E1F`) outside screen 0x1F: the line and its frames. [V]
    pub fn hear(&mut self, line: Line) {
        self.heard.push(Heard { line, left: HEARD_LIFE });
        let over = self.heard.len().saturating_sub(RING);
        self.heard.drain(..over);
        self.fresh = true;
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

/// A line under a session. `[D]` this seat's own is shown too; `NetCmd_WriteChatLine` (`0x00441D2A`)
/// clears it once sent.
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
