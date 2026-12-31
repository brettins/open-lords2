//! C386: the chat line belongs to no screen, so the machine holds its keys, its clock and its place.

use super::super::*;
use super::state::is_map;
use crate::game::Game;
use crate::input::{Event, Key};
use crate::net::chat;
use l2_view::Canvas;

impl Machine {
    /// `[D]` once open the original's line keeps the keyboard under any box; ours gives it to a box
    /// the player opened. A line being typed, where it shows, keeps the keyboard
    /// under the two boxes that open by themselves (C260, C240).
    fn chat_has_keys(&self, game: &Game) -> bool {
        let net = &game.net;
        let Some(top) = self.top_screen_id() else { return false };
        if net.chat.typing.is_some() && matches!(top, ScreenId::NetWait | ScreenId::NetHalt) {
            return self.map_shown(game).is_some();
        }
        self.map_shown(game).is_some() && net.lockstep && net.halted.is_none() && is_map(top)
    }

    pub(super) fn chat_event(&mut self, event: Event, ctx: &mut Ctx) -> bool {
        if !self.chat_has_keys(ctx.game) {
            // `VK_END` is `Edit_End` and `Chat_Close` (`0x004360F2`), on every screen. [V]
            if event == Event::KeyDown(Key::End) && ctx.game.net.chat.is_up() {
                ctx.game.net.chat.close();
                self.dirty = true;
            }
            return false;
        }
        // `Chat_Toggle` (`0x0043600C`) opens the line on `g_screenId` 0 and 0x29 only; a message scroll keeps that
        // byte. [V]
        let opens = matches!(self.top_screen_byte(ctx.game), Some(0 | 0x29));
        if event == Event::KeyDown(Key::Enter) && ctx.game.net.chat.typing.is_none() && !opens {
            return false;
        }
        let took = ctx.game.net.chat.event(event, &chat::Plain(&ctx.assets.shell));
        self.dirty |= took;
        took
    }

    /// [D] #155: W, A, S and D are letters while the line is typed.
    pub(super) fn chat_typing(&self, game: &Game) -> bool {
        game.net.chat.typing.is_some() && self.chat_has_keys(game)
    }

    /// The map or battlefield in the frame, a box over it or not. `[D]` with neither the lines are hidden and their
    /// clock stands: a page and a battle's outcome window have words of their own where they are.
    /// `NetCmd_ReadChatLine` (`0x00441E1F`) drops a line on `0x0A`, `0x0D`, `0x17`, `0x2E` and `0x2F`, pages all, and
    /// the last two close it every frame (004b0000.c:7113). [V]
    /// A menu leaves the lines; `Menu_OpenDropdown` (`0x0040DECA`) runs `Chat_Close`. `[D]`
    fn map_shown(&self, game: &Game) -> Option<ScreenId> {
        let outcome = game.battle.as_ref().is_some_and(|b| b.mode == crate::battlefield::Mode::Outcome);
        let id = self.stack.get(self.base())?.id();
        (id == ScreenId::Campaign || id == ScreenId::Battlefield && !outcome).then_some(id)
    }

    pub(super) fn chat_frame(&mut self, game: &mut Game) {
        if game.net.halted.is_some() && game.net.chat.typing.is_none() {
            game.net.chat.close();
        } else if self.map_shown(game).is_some() {
            self.dirty |= game.net.chat.frame();
        }
    }

    /// `Chat_Frame` (`0x00420316`) is `Battle_Frame`'s, over whatever screen is up. [V] `[D]` ours over the
    /// map or battlefield and under a box on it, whose words can stand where the lines do.
    pub(super) fn draw_chat(&self, ctx: &Ctx, canvas: &mut Canvas) {
        let net = &ctx.game.net;
        if !net.chat.is_up() || self.map_shown(ctx.game).is_none() {
            return;
        }
        (canvas.origin, canvas.origin_y) = (0, 0);
        let paused = self.map_shown(ctx.game) == Some(ScreenId::Battlefield) && ctx.game.battle.as_ref().is_some_and(|b| b.paused);
        let foot = if paused { chat::PAUSED_FOOT } else { chat::FOOT };
        let ink = l2_view::ink::nearest(&self.set_palette(ctx.assets), chat::CREAM);
        let at = (self.shown(canvas.width as i32).0, foot);
        chat::draw_lines(canvas, &crate::shell::Pen::for_screen(ctx), &net.chat, ink, at);
    }
}
