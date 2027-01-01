//! C386: the chat line belongs to no screen, so the machine holds its keys, its clock and its place.

use super::super::*;
use super::state::is_map;
use crate::game::Game;
use crate::input::{Event, Key, Rect};
use crate::net::chat;
use crate::screens::battlefield::outcome_window;
use crate::screens::message::{window_frame, MessageScreen};
use l2_view::Canvas;

impl Machine {
    /// `[D]` once open the original's line keeps the keyboard under a box with no text field; ours gives it
    /// to a box the player opened. C472: under one that opened by itself it opens and keeps the keyboard, unless a box the player opened is under that one.
    fn chat_has_keys(&self, game: &Game) -> bool {
        let net = &game.net;
        let Some(top) = self.top_screen_id() else { return false };
        let ours = is_map(top) || opens_by_itself(top) && self.under_a_box(game);
        let goes = net.lockstep && net.halted.is_none();
        ours && self.map_shown().is_some() && (goes || net.chat.typing.is_some())
    }

    /// `[D]` C472: a box is over the map, or the battle's outcome window is up, and every box there opened by itself.
    pub(super) fn under_a_box(&self, game: &Game) -> bool {
        let over = self.stack.get(self.base() + 1..).unwrap_or_default();
        (self.outcome(game).is_some() || !over.is_empty()) && over.iter().all(|s| s.id() == ScreenId::Message || opens_by_itself(s.id()))
    }

    fn outcome(&self, game: &Game) -> Option<Rect> {
        let live = game.battle.as_deref().filter(|_| self.map_shown() == Some(ScreenId::Battlefield))?;
        outcome_window(game, live)
    }

    /// `Msg_HandleInput` (`0x0047685D`) takes a left press on the letter's buttons only; any other goes on to the map. [V]
    /// `[D]` C472: through the lines, only one beside the letter's window.
    fn beside_a_letter(&self, (x, y): (i32, i32), ctx: &Ctx) -> bool {
        let letters = self.stack.get(self.base() + 1..).unwrap_or_default().iter().all(|s| s.id() == ScreenId::Message);
        let x = x - self.placed(ctx.assets.frame_w).top();
        let on = |f: crate::message::Frame| Rect::new(f.x, f.y, f.w, f.h).contains(x, y);
        letters && self.outcome(ctx.game).is_none() && !MessageScreen::record(ctx).and_then(|r| window_frame(ctx, &r)).is_some_and(on)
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
        // byte. [V] `[D]` C472: and on a box that opened by itself.
        let opens = self.top_screen_id().is_some_and(opens_by_itself)
            || matches!(self.top_screen_byte(ctx.game), Some(0 | 0x29));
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
    /// clock stands: a page has words of its own where they are.
    /// `NetCmd_ReadChatLine` (`0x00441E1F`) drops a line on `0x0A`, `0x0D`, `0x17`, `0x2E` and `0x2F`, pages all, and
    /// the last two close it every frame (004b0000.c:7113). [V]
    /// A menu leaves the lines; `Menu_OpenDropdown` (`0x0040DECA`) runs `Chat_Close`. `[D]`
    fn map_shown(&self) -> Option<ScreenId> {
        Some(self.stack.get(self.base())?.id()).filter(|&id| is_map(id))
    }

    fn chat_place(&self, game: &Game, frame_w: i32) -> chat::Place {
        let paused = self.map_shown() == Some(ScreenId::Battlefield) && game.battle.as_ref().is_some_and(|b| b.paused);
        chat::Place { left: self.shown(frame_w).0, foot: if paused { chat::PAUSED_FOOT } else { chat::FOOT } }
    }

    fn on_chat(&self, (x, y): (i32, i32), ctx: &Ctx) -> bool {
        let talk = &ctx.game.net.chat;
        talk.is_up()
            && self.map_shown().is_some()
            && chat::area(&ctx.assets.shell, talk, self.chat_place(ctx.game, ctx.assets.frame_w)).contains(x, y)
    }

    pub(super) fn chat_frame(&mut self, ctx: &mut Ctx) {
        let talk = &mut ctx.game.net.chat;
        if ctx.game.net.halted.is_some() && talk.typing.is_none() {
            talk.close();
        } else if self.map_shown().is_some() {
            self.dirty |= talk.frame();
        }
        let was = self.chat_front;
        let pointed = self.under_a_box(ctx.game) && self.pointer_in && self.on_chat(self.pointer, ctx);
        self.chat_front = match (ctx.game.net.chat.typing.is_some() || pointed, self.under_a_box(ctx.game)) {
            (true, _) => HOLD + FADE,
            (false, true) => was.saturating_sub(1),
            (false, false) => 0,
        };
        self.dirty |= was.min(FADE) != self.chat_front.min(FADE);
    }

    /// `[D]` C472: a press on the lines does not reach the box under them.
    pub(super) fn chat_takes_press(&mut self, event: Event, ctx: &Ctx) -> bool {
        match event {
            Event::Click { x, y } | Event::DoubleClick { x, y } | Event::RightPress { x, y } => {
                let takes = self.under_a_box(ctx.game) && self.on_chat((x, y), ctx) && !self.beside_a_letter((x, y), ctx);
                if takes {
                    (self.pointer, self.pointer_in) = ((x, y), true);
                }
                let right = matches!(event, Event::RightPress { .. });
                *if right { &mut self.chat_pressed.1 } else { &mut self.chat_pressed.0 } = takes;
                takes
            }
            Event::Release { .. } => std::mem::take(&mut self.chat_pressed.0),
            Event::RightClick { .. } => std::mem::take(&mut self.chat_pressed.1),
            _ => false,
        }
    }

    /// A film shows its own palette, with no [`chat::INK`] in it.
    fn chat_ink(&mut self, assets: &crate::game::Assets) -> u8 {
        self.chat_ink = true;
        if self.live_palette().is_some() { l2_view::ink::nearest(&self.set_palette(assets), chat::CREAM) } else { chat::INK }
    }

    /// `Chat_Frame` (`0x00420316`) is `Battle_Frame`'s, over whatever screen is up. [V] `[D]` ours over the
    /// map or battlefield, and under every box on it. The battle's outcome window is the battlefield's own, so the lines go round it.
    pub(super) fn draw_chat(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        if !ctx.game.net.chat.is_up() || self.map_shown().is_none() {
            return;
        }
        let window = self.outcome(ctx.game);
        let page = Frame::page_origin(canvas.width as i32);
        self.put_chat(ctx, canvas, |(x, y), _, over| match window {
            Some(w) if w.contains(x - page, y) => None,
            _ => Some(over),
        });
    }

    /// `[D]` C472: over a box that opened by itself while this seat types or points at the lines, and a little longer.
    pub(super) fn draw_chat_in_front(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let part = self.chat_front.min(FADE);
        if part == 0 || !ctx.game.net.chat.is_up() || self.map_shown().is_none() || !self.under_a_box(ctx.game) {
            return;
        }
        self.chat_ink(ctx.assets);
        let palette = self.shown_palette(ctx.assets);
        let mut mixed = std::collections::BTreeMap::new();
        self.put_chat(ctx, canvas, |_, under, over| match part {
            FADE => Some(over),
            _ => Some(*mixed.entry((under, over)).or_insert_with(|| l2_view::ink::mix(&palette, under, over, part, FADE))),
        });
    }

    fn put_chat(&mut self, ctx: &Ctx, canvas: &mut Canvas, mut pixel: impl FnMut((i32, i32), u8, u8) -> Option<u8>) {
        let (ink, w) = (self.chat_ink(ctx.assets), canvas.width as i32);
        let mut lines = Canvas::new(canvas.width, canvas.height);
        lines.clear(NONE);
        let place = self.chat_place(ctx.game, w);
        chat::draw_lines(&mut lines, &crate::shell::Pen::for_screen(ctx), &ctx.game.net.chat, ink, place);
        (canvas.origin, canvas.origin_y) = (0, 0);
        for (i, &over) in lines.pixels.iter().enumerate().filter(|p| *p.1 != NONE) {
            let (x, y) = (i as i32 % w, i as i32 / w);
            if let Some(v) = pixel((x, y), canvas.pixels[i], over) {
                canvas.put(x, y, v);
            }
        }
    }
}

/// `[D]` frames the lines stay in front once the pointer has left them, and of their fade.
pub(super) const HOLD: u32 = 30;
pub(super) const FADE: u32 = 16;
/// No pixel of the lines: not `chat::INK`, 0 or a realm's pen.
const NONE: u8 = 0xFD;

/// `[D]` C472: a film is here so that a typed letter does not skip it; in the original any key does (`0x0042FF10`). [V]
fn opens_by_itself(id: ScreenId) -> bool {
    use ScreenId as S;
    matches!(id, S::BattlePrompt | S::BattleResult | S::NetWait | S::NetHalt | S::Tip | S::Movie(_))
}
