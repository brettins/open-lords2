use super::super::*;
use crate::game::Game;
use crate::input::Event;

impl Machine {
    pub fn new(root: ScreenId) -> Machine {
        Machine {
            stack: vec![root.build()],
            pace_by_speed: false,
            quit: false,
            dirty: true,
            clicks: 0,
            pointer: (0, 0),
            pointer_in: false,
            pointer_changed: false,
            tooltips: crate::tooltip::Tooltips::new(),
            tooltip_screens: Vec::new(),
            tool_tips_seen: None,
            autosave: false,
            tip_seat: None,
            clock_seen: None,
            pan_keys: Default::default(),
            msg_took_input: false,
        }
    }

    /// [D] ours, #155: a W, A, S or D going down or up; `false` for any other letter.
    pub fn hold_pan_key(&mut self, letter: char, down: bool) -> bool {
        self.pan_keys.hold(letter, down)
    }

    /// [D] ours, #155: the window lost the keyboard, so no key-up will come.
    pub fn release_pan_keys(&mut self) {
        self.pan_keys = Default::default();
    }

    /// [D] ours, #192: a pointer still on the edge scrolls nothing. App_WndProc 0x004B29BE
    /// WM_ACTIVATEAPP clears g_windowActive (004b0000.c:1844-1851) and the loop sleeps whole (00400000.c:8258).
    pub fn focus_lost(&mut self, ctx: &mut Ctx) {
        self.release_pan_keys();
        // [D] ours, C307: nor will the button's release; a pan held on the battle overview ends.
        if let Some(b) = ctx.game.battle.as_deref_mut() {
            b.pan = false;
        }
        self.handle(Event::PointerLeft, ctx);
    }

    pub fn take_autosave(&mut self) -> bool {
        core::mem::take(&mut self.autosave)
    }

    pub fn tooltips(&self) -> &crate::tooltip::Tooltips {
        &self.tooltips
    }

    pub fn clicks(&self) -> u32 {
        self.clicks
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// #639, C424: this seat is at a network battle fought zoomed out. A seat whose realm is
    /// not in the battle stays on the map (`join_battle`), at its own scale.
    pub fn network_battle_zoomed_out(&self, game: &crate::game::Game) -> bool {
        game.net.lockstep && game.battle_zoomed_out() && self.stack.iter().any(|s| s.id() == ScreenId::Battlefield)
    }

    /// C474 `[D]` ours: the window's close button in a game opens the way out, and a second press closes.
    /// `App_WndProc` (`0x004B29BE`) sets `g_quitRequest = 3` unasked `[V]`; Classic keeps that outside a network game.
    pub fn holds_close(&mut self, ctx: &Ctx) -> bool {
        let ids = self.ids();
        let asked = |id: &ScreenId| matches!(id, ScreenId::Leave | ScreenId::ExitToMenu | ScreenId::Confirm(crate::screens::confirm::Ask::ToMenu));
        let waits = matches!(self.top_id(), Some(ScreenId::NetHalt | ScreenId::NetWait));
        let held = ids.iter().any(|id| is_map(*id)) && !ids.iter().any(asked) && !waits
            && (ctx.game.net.lockstep || ctx.game.prefs.exit_to_menu);
        if held {
            self.push(crate::screens::exit_menu::ask(ctx.game));
            self.trace_screen(ctx.game);
        }
        held
    }

    pub fn ids(&self) -> Vec<ScreenId> {
        self.stack.iter().map(|s| s.id()).collect()
    }

    #[cfg(test)]
    pub(crate) fn campaign_view(&self) -> Option<l2_view::campaign::Viewport> {
        self.stack.iter().find_map(|s| s.campaign_view())
    }

    pub fn top_id(&self) -> Option<ScreenId> {
        self.stack.last().map(|s| s.id())
    }

    pub fn top_screen_id(&self) -> Option<ScreenId> {
        self.stack.iter().rev().map(|s| s.id()).find(|id| *id != ScreenId::Message)
    }

    pub fn top_screen_byte(&self, game: &Game) -> Option<u8> {
        let s = self.stack.iter().rev().find(|s| s.id() != ScreenId::Message)?;
        s.mode_screen_id().or_else(|| crate::tip::screen_byte(s.id(), game))
    }

    /// `g_screenId` (`0x004EAC50`) for the trace: the tip table, then `turn_clock::screen_byte`
    /// where the tip table has no row. C246.
    pub fn traced_screen_byte(&self, game: &Game) -> Option<u8> {
        let s = self.stack.iter().rev().find(|s| s.id() != ScreenId::Message)?;
        s.mode_screen_id()
            .or_else(|| crate::tip::screen_byte(s.id(), game))
            .or_else(|| crate::turn_clock::screen_byte(s.id()))
    }

    /// **The pointer this frame** — `Battle_Frame`'s two-way choice
    /// (`0x004B99C0`): the battlefield ids run the hover ladder, every other
    /// screen is one lookup in `g_cursorByScreen` (`0x004E3098`). See
    /// [`crate::cursor`].
    pub fn pointer(&self, game: &Game) -> crate::cursor::Pointer {
        let byte = self.top_screen_byte(game).unwrap_or(0);
        if (0x28..0x2B).contains(&byte) {
            return match game.battle.as_ref() {
                Some(b) => b.cursor().into(),
                None => crate::cursor::Pointer::Arrow,
            };
        }
        crate::cursor::by_screen(byte)
    }

    pub fn take_dirty(&mut self) -> bool {
        core::mem::replace(&mut self.dirty, false)
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn push(&mut self, id: ScreenId) {
        self.stack.push(id.build());
        self.dirty = true;
    }

    pub fn handle(&mut self, event: Event, ctx: &mut Ctx) {
        // [D] ours, C426: no other box answers the wheel; `App_WndProc` (`0x004B29BE`) has no wheel arm.
        if matches!(event, Event::Wheel(_)) && !self.top_id().is_some_and(ScreenId::takes_wheel) {
            return;
        }
        self.handle_event(event, ctx);
        self.keep_halt_on_top(ctx.game);
    }

    fn handle_event(&mut self, event: Event, ctx: &mut Ctx) {
        // Chosen because the original answers it with nothing at all: the
        // window procedure (`0x004B29BE`) has `WM_KEYDOWN` arms for Backspace,
        // Enter, Control, Escape, End, Home, the arrows, Insert, Delete, the
        // digits, two keypad keys and F1 … F9, F11 and F12 — no letter — and the
        // `WM_CHAR` it sends for Ctrl+D is `0x04`, which `Edit_TypeChar`
        // (`0x00401A20`) rejects. F5 is `main.rs`'s window snap and is not
        // delivered here. Taken before the stack so that a text field cannot
        // swallow it and a screen that reads [`Key::CtrlChar`] — only the
        // battlefield does, and only for the nine digits — never meets it.
        //
        // arm: ours/debug-overlay-toggle key
        if event == Event::KeyDown(crate::input::Key::CtrlChar('D')) {
            ctx.game.prefs.debug_overlay = !ctx.game.prefs.debug_overlay;
            self.dirty = true;
            return;
        }
        if self.chat_event(event, ctx) {
            return;
        }
        // [D] ours, C307: a screen over the battlefield takes the release, so a pan held under it ends;
        // a message scroll passes it down (`MessageScreen::handle`) and ends none.
        if self.top_screen_id() != Some(ScreenId::Battlefield) {
            if let Some(b) = ctx.game.battle.as_deref_mut() {
                b.pan = false;
            }
        }
        // [V] App_WndProc 0x004B29BE `case 0x1b: if (g_appPhase == 3) Menu_Quit();`
        // — ungated by g_screenId, so in a game Escape raises the exit box over
        // any screen and closes none. Menu_Quit 0x004343F8 = Ui_OpenConfirm(0).
        // g_appPhase == 3 is a game in play, a skirmish battlefield too (Battle_Start callers,
        // 00430000.c:7890); Ui_OpenConfirm 00400000.c:8019 has no guard for a box already up.
        // arm: 0x004B29BE/escape-quits-outside-the-game key
        // [I] ours, C272: in Modern, Escape over an armed `A` goes to the field (`m_key`), not the box.
        let armed = self.top_id() == Some(ScreenId::Battlefield)
            && ctx.game.battle.as_ref().is_some_and(|b| b.is_armed());
        // [D] ours, C410: the save list closes on Escape, as every other box of ours does.
        let listing = ctx.game.prefs.save_list && matches!(self.top_id(), Some(ScreenId::SaveLoad(_)));
        // [V] B300 watched in the original: Escape over an open drop-down puts the exit box over it,
        // No returns to the menu; Escape twice leaves a box that No does not close (`ConfirmScreen::handle`).
        // [D] ours, C313, B300, fixed: Escape closes the open menu and opens no exit box; over a yes/no box it answers No.
        let fixed = ctx.game.presentation_quirks.escape_closes_what_is_open;
        let leaving = self.ids().iter().any(|id| matches!(id, ScreenId::Leave | ScreenId::ExitToMenu | ScreenId::Confirm(_)));
        let in_game = self.ids().iter().any(|id| is_map(*id));
        if fixed
            && event == Event::KeyDown(crate::input::Key::Escape)
            && matches!(self.top_id(), Some(ScreenId::MenuBar(_)))
            && in_game
        {
            self.apply(crate::screen::Transition::Pop);
            self.dirty = true;
            return;
        }
        // [D] ours, #355, fixed: over a panel Escape is its Click Right to Exit; a screen with none keeps the exit box.
        let stands_for_right_click = fixed
            && in_game
            && event == Event::KeyDown(crate::input::Key::Escape)
            && self.top_id().is_some_and(closes_on_escape);
        let event = if stands_for_right_click {
            Event::RightClick { x: self.pointer.0, y: self.pointer.1 }
        } else {
            event
        };
        if event == Event::KeyDown(crate::input::Key::Escape)
            && !(fixed && leaving)
            && !matches!(self.top_id(), Some(ScreenId::Leave | ScreenId::ExitToMenu | ScreenId::Confirm(_)))
            && !armed
            && !listing
            && !matches!(self.top_id(), Some(ScreenId::NetHalt | ScreenId::NetWait))
            && in_game
        {
            // C257 [D]: FUN_0043441C leaves or quits on Yes; ours asks what to do with the game.
            self.push(crate::screens::exit_menu::ask(ctx.game));
            self.trace_screen(ctx.game);
            return;
        }
        if let Event::KeyDown(k) = event {
            // g_screenId: the court (0x09) is in turn_clock::screen_byte only.
            let screen = self.traced_screen_byte(ctx.game);
            crate::debug_keys::key_down(ctx.game, k, screen);
        }
        // C282: `self.pointer` stays in frame columns.
        let placed = self.placed(ctx.assets.frame_w);
        let event = placed.clamp(event);
        // `FUN_004B191E`'s `g_mouseInputChanged`: the position moved, or either
        // button went down or up. A key does not set it.
        match event {
            _ if stands_for_right_click => {}
            Event::Pointer { x, y } => {
                self.pointer_in = true;
                if (x, y) != self.pointer {
                    self.pointer = (x, y);
                    self.pointer_changed = true;
                }
            }
            Event::Click { x, y }
            | Event::Release { x, y }
            | Event::DoubleClick { x, y }
            | Event::RightClick { x, y }
            | Event::RightPress { x, y } => {
                self.pointer_in = true;
                self.pointer = (x, y);
                self.pointer_changed = true;
            }
            Event::PointerLeft => self.pointer_in = false,
            Event::KeyDown(_) | Event::Text(_) | Event::Wheel(_) => {}
        }
        if self.edge_ends_input(event, placed.shown, ctx) {
            self.trace_screen(ctx.game);
            return;
        }
        if self.minimap_press(event, &placed.origins, ctx) {
            self.trace_screen(ctx.game);
            self.dirty = true;
            return;
        }
        for depth in (0..self.stack.len()).rev() {
            let oy = self.stack[depth].origin_y();
            let t = self.stack[depth].handle(event.map_x(|x| x - placed.origins[depth]).map_y(|y| y - oy), ctx);
            let clicked = self.stack[depth].take_clicks();
            self.clicks = self.clicks.wrapping_add(clicked as u32);
            self.autosave |= self.stack[depth].take_autosave();
            if t == Transition::Pass {
                if self.letter_holds(event, &placed.origins, depth, ctx) {
                    break;
                }
                continue;
            }
            self.msg_took_input |= self.stack[depth].id() == ScreenId::Message;
            let depth = self.over_the_village(ctx, depth, &t);
            self.apply_in(ctx, depth, t);
            break;
        }
        self.trace_screen(ctx.game);
        self.dirty = true;
    }

}

pub(super) fn is_map(id: ScreenId) -> bool {
    matches!(id, ScreenId::Campaign | ScreenId::Battlefield)
}

/// [D] ours, #355: panels whose right-click closes them, so Escape may stand for it; the village first puts carried
/// peasants back and ignores it while a box is dragged. [V] diplomacy, castle and slider read in `Screen_FrameInput` (`0x0042FF10`), screens 0x0B, 0x1B, 0x21;
/// [I] the rest, from our own right-click arms.
fn closes_on_escape(id: ScreenId) -> bool {
    matches!(
        id,
        ScreenId::Diplomacy
            | ScreenId::Divide(_)
            | ScreenId::DivideCastle(..)
            | ScreenId::Job(..)
            | ScreenId::Merchant(_)
            | ScreenId::Trade(..)
            | ScreenId::Slider(_)
            | ScreenId::Armoury(_)
            | ScreenId::Rack(..)
            | ScreenId::Castle(_)
            | ScreenId::Village(_)
            | ScreenId::Options(_)
            | ScreenId::County(..)
            | ScreenId::Info(_)
            | ScreenId::About
            | ScreenId::Help
            | ScreenId::BattleKeys
            | ScreenId::Supplies(_)
            | ScreenId::Court
            | ScreenId::Message
            | ScreenId::Nobles
    )
}
