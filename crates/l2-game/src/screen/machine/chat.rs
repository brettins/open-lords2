//! C386: the chat line belongs to no screen, so the machine holds its keys, its clock and its plate.

use super::super::*;
use super::state::is_map;
use crate::game::Game;
use crate::input::{Event, Key};
use crate::net::chat;
use crate::text::FontMetrics;
use l2_view::Canvas;

impl Machine {
    /// `Chat_Toggle` (`0x0043600C`) opens the line on `g_screenId` 0 and 0x29 only; a message scroll keeps that
    /// byte. [V] `[D]` once open the original's line keeps the keyboard under any box; ours gives it to a box
    /// the player opened. The two that open by themselves (C260, C240) would take its Enter for their first choice.
    fn chat_has_keys(&self, game: &Game) -> bool {
        let net = &game.net;
        let Some(top) = self.top_screen_id() else { return false };
        if net.chat.typing.is_some() && matches!(top, ScreenId::NetWait | ScreenId::NetHalt) {
            return true;
        }
        let modes = [None, Some(0), Some(0x29)];
        net.lockstep && net.halted.is_none() && is_map(top) && modes.contains(&self.top_mode())
    }

    pub(super) fn top_mode(&self) -> Option<u8> {
        self.stack.iter().rev().find(|s| s.id() != ScreenId::Message)?.mode_screen_id()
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
        let took = ctx.game.net.chat.event(event, &FontMetrics::of(&ctx.assets.shell));
        self.dirty |= took;
        took
    }

    /// [D] #155: W, A, S and D are letters while the line is typed.
    pub(super) fn chat_typing(&self, game: &Game) -> bool {
        game.net.chat.typing.is_some() && self.chat_has_keys(game)
    }

    /// [`chat::HUSHED`], and `[D]` under a drop-down menu, which opens where the plate is: `Menu_OpenDropdown`
    /// (`0x0040DECA`) runs `Chat_Close`, and ours keeps the line.
    fn chat_hushed(&self, game: &Game) -> bool {
        matches!(self.top_id(), Some(ScreenId::MenuBar(_))) || self.traced_screen_byte(game).is_some_and(|b| chat::HUSHED.contains(&b))
    }

    pub(super) fn chat_frame(&mut self, game: &mut Game) {
        if game.net.halted.is_some() && game.net.chat.typing.is_none() {
            game.net.chat.close();
        } else if !self.chat_hushed(game) {
            self.dirty |= game.net.chat.frame();
        }
    }

    /// `Chat_Frame` (`0x00420316`) is `Battle_Frame`'s, over whatever screen is up. [V] `[D]` #81: across the
    /// map of a wide frame, as it is across the original's.
    pub(super) fn draw_chat(&self, ctx: &Ctx, canvas: &mut Canvas) -> i32 {
        if self.chat_hushed(ctx.game) {
            return 0;
        }
        let (from, to) = self.shown(canvas.width as i32);
        canvas.origin = 0;
        let side = l2_view::canvas::WIDTH as i32 - l2_view::campaign::NEAR.right();
        chat::draw_plate(canvas, &crate::shell::Pen::for_screen(ctx), &ctx.game.net.chat, from, to - from - side)
    }
}
