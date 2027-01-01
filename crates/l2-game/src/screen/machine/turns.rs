use super::super::*;
use crate::game::Game;

impl Machine {
    /// `Msg_Pump` (`0x00472E46`) is not called by any screen: `Battle_Frame`
    /// (`0x004B99C0`) calls it once a frame, which makes this — our frame
    /// driver's per-tick step — the place it belongs. It is also why the screen
/// test inside it is a test of `g_screenId`
    /// message knows: see [`Machine::pump_messages`].
    pub fn update(&mut self, ctx: &mut Ctx) {
        // B299 [D], #304: ours, no counter in the original; counts frames, not Game Speed steps.
        ctx.game.films.speech_wait = ctx.game.films.speech_wait.saturating_sub(1);
        self.chat_frame(ctx.game);
        self.update_screens(ctx);
        crate::net::tell_who_took(ctx.game, ctx.assets);
        self.keep_halt_on_top(ctx.game);
    }

    /// `[D]` a stopped network game's box opens over everything and stays there:
    /// a battle prompt opened the same frame buried it (2026-10-11, `halt_box`).
    /// C260: the waiting box is held the same way, and goes when nobody is awaited (C262: dropped or silent).
    pub(crate) fn keep_halt_on_top(&mut self, game: &Game) {
        let net = &game.net;
        // [D] #233: a seat whose own game is over reads its ending under neither box.
        // [D] #241: also a seat with no opponent in play, before its victory letter shows.
        let over = game.outcome().is_over()
            || (net.lockstep && l2_kingdom::victory::opponents_in_play(&game.kingdom.realms, game.player) == 0);
        let stopped = net.halted.is_some() && net.after_halt.is_none();
        let halt = stopped && !over;
        let awaited = net.names_missing();
        let wait = !stopped && !over && net.lockstep && awaited && game.leaving.is_none();
        if halt {
            // [D] C468: with the game stopped there is no network game to leave, and played on alone it has the exit box.
            self.keep_on_top(ScreenId::Leave, false);
        }
        self.keep_on_top(ScreenId::NetWait, wait);
        self.keep_on_top(ScreenId::NetHalt, halt);
    }

    fn keep_on_top(&mut self, id: ScreenId, wanted: bool) {
        match self.stack.iter().position(|s| s.id() == id) {
            None if wanted => self.push(id),
            Some(i) if !wanted => {
                self.stack.remove(i);
                self.dirty = true;
            }
            Some(i) if i + 1 < self.stack.len() => {
                let screen = self.stack.remove(i);
                self.stack.push(screen);
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn update_screens(&mut self, ctx: &mut Ctx) {
        self.trace_screen(ctx.game);
        // Battle_Frame 0x004B99C0: Tick_Pulses 0x004BBC80 and FUN_00451F1A 0x00451F1A first, every frame [V].
        ctx.game.pulses.frame(crate::TICK_MS);
        // Map_EdgeScroll 0x00432221 runs only inside Screen_FrameInput 0x0042FF10 (6871): the top screen's update below, never wind_battle. C285.
        ctx.game.scroll_dir = None;
        // Battle_Frame 004b0000.c:6707 ticksDue, the ticks (6940), then on loop exit
        // Tip_Update/Msg_Pump (6783-6784), Event_Post (6867), Screen_FrameInput (6871) [V].
        // FUN_00476E21 0x00476E21 restored g_screenId at the dismissal, before this gate [V].
        self.seat_tip_host(ctx.game);
        let withheld = self.ticks_withheld(ctx.game);
        let net = ctx.game.networked();
        let speed = ctx.game.prefs.game_speed;
        // FUN_004BB978 004b0000.c:7638 g_optGameSpeed [V]; [D] netcode: one seat's speed cannot pace a shared world.
        // 004b0000.c:7640 `if (DAT_0053f238 == 0)`: the battle's pause word withholds, unstamped [V].
        let paused = ctx.game.battle.as_deref().is_some_and(|b| b.paused);
        let even = ctx.game.presentation_quirks.even_game_speed;
        let steps = if net {
            u32::from(!withheld)
        } else if self.pace_by_speed {
            ctx.game.pace.frame(speed, withheld || paused, even)
        } else {
            ctx.game.pace.one(withheld || paused)
        };
        let withheld = steps == 0;
        // Turn_Tick 0x0049A010 00490000.c:4787 counts DAT_005440C8 down inside the tick [V].
        // A network game's clock is `net::frame`'s, on the session's tick.
        if !ctx.game.net.lockstep {
            // [D] C451: with `season_scroll` the map moves behind a letter; the turn's time limit does not run under one.
            self.run_turn_clock(ctx, withheld || (ctx.game.messages.is_open() && !ctx.game.multiplayer));
        } else {
            // Screen_FrameInput 0x0042FF10 force_close, per seat off the shared clock [I]
            if let Some(closed) = crate::turn_clock::seat_saw_expiry(ctx.game, &mut self.clock_seen) {
                // [D] C346: `Turn_Tick` 0x0049A010 calls `Turn_End` 0x0043AC23, which puts the map back.
                self.letter_closed(ctx, closed);
                self.dirty = true;
            }
            self.dirty |= tick_gate::close_on_turn_end(&mut self.stack, ctx.game);
        }
        let mut wound = self.join_battle(ctx) || self.wind_turn(ctx, withheld);
        for step in 0..steps.max(1) {
            // [D] pace.rs: each of the original's ticks has a frame of its own, so the gate is asked again.
            if step > 0 {
                let battle = ctx.game.battle.is_some() || self.stack.iter().any(|s| s.id() == ScreenId::Battlefield);
                // Season_FinishFade 004b0000.c:6711 sits after the tick loop: once a frame.
                let fading = self.stack.iter().any(|s| s.id() == ScreenId::Campaign && s.fade().is_some());
                if wound || battle || fading || self.ticks_withheld(ctx.game) {
                    break;
                }
                wound = self.wind_turn(ctx, false);
            }
            self.run_tips(ctx);
            self.pump_messages(ctx);
            // Event_Post(g_selectedCounty) 004b0000.c:6867 after Msg_Pump: its letter leaves the ring next frame [V].
            crate::message::post_event(ctx.game);
        }
        if wound {
            self.run_tooltips(ctx);
            return;
        }
        // `Map_InitMode` (`0x00498270`) zeroes `g_mapZoom` at the map's bring-up, before any
        // `Map_EdgeScroll` (`0x00432221`): a map built again at NEAR clears the far flag. C285, #130.
        if let Some(far) = self.stack.iter().find_map(|s| s.map_zoom_far()) {
            ctx.game.map_zoom_far = far;
        }
        // `Screen_FrameInput` 00420000.c:6787-6788: `Map_EdgeScroll` follows `Msg_HandleInput` returning 0. `DAT_0052afa8` (:6789)
        // has no non-zero writer in the decompilation (`:7715` writes 0), so that gate never closes [I]. #132.
        // arm: 0x0042FF10/edge-scroll-follows-the-message-handler frame
        let msg_took_input = std::mem::take(&mut self.msg_took_input);
        ctx.game.scroll_dir = if msg_took_input { None } else { self.scroll_dir(ctx.game, ctx.assets.frame_w) };
        if let Some(top) = self.stack.last_mut() {
            let t = top.update(ctx);
            if top.take_redraw() {
                self.dirty = true;
            }
            // `Widget_Test`'s auto-repeat and its delayed fire are both silent, so
            // `Screen::update` never counts one — but if a screen ever did, the
            // count would sit in its `Press` until the *next event* drained it in
            // [`Machine::handle`], and a click from a tick would be heard on the
            // release. The ablation that added a click to `Press::tick` stayed
            // green until this line existed.
            self.clicks = self.clicks.wrapping_add(top.take_clicks() as u32);
            // `FUN_0049A3E6`'s `Save_RotateAndWrite()`, which is the bottom of
            // the end-of-turn fade and reaches here through the map screen's
            // `tick_fade`. Before the transition, because a turn that ended the
            // game leaves for screen `0x1C` on the same frame.
            self.autosave |= top.take_autosave();
            if t != Transition::Stay {
                // Screen_FrameInput 0x0042FF10 00420000.c:6941: Map_EdgeScroll 0x00432221 runs Map_ScrollStep 0x00431F59 before g_screenId = 0 [V]. #128.
                let edge = t == Transition::Pop && ctx.game.scroll_dir.is_some() && matches!(top.id(), ScreenId::Info(_));
                let depth = self.stack.len().saturating_sub(1);
                self.apply_in(ctx, depth, t);
                self.dirty = true;
                if let Some(under) = self.stack.last_mut().filter(|_| edge) {
                    under.edge_step(ctx);
                    if under.take_redraw() {
                        self.dirty = true;
                    }
                }
            }
        }
        // Battle_Frame 0x004B99C0 004b0000.c:6718-6721: a letter keeps g_screenId, so the screen
        // under it still animates [V]. After `update`, so the map opens before it reselects. C284.
        if let Some(i) = self.stack.iter().rposition(|s| s.id() != ScreenId::Message) {
            self.stack[i].animate(ctx);
            if self.stack[i].take_redraw() {
                self.dirty = true;
            }
        }
        self.trace_screen(ctx.game);
        self.run_tooltips(ctx);
    }

    /// A write to `g_screenId` (`0x004EAC50`), as the detour on it sees it. C246.
    pub(super) fn trace_screen(&self, game: &crate::Game) {
        let _ = game;
        l2_net::trace_changed!(self.traced_screen_byte(game).map_or(-1, i64::from); "screen", 0x004EAC50, "g_screenId", id = self.traced_screen_byte(game).map_or(-1, i64::from), ours = format!("{:?}", self.top_id()));
        // Sampled once a frame, as native/l2-trace watches 0x00569584 at each present (caller null).
        let phase = game.kingdom.turn.phase as u8;
        l2_net::trace_changed!(i64::from(phase); "phase", 0x00569584, "g_turnPhase", phase = phase);
    }

    /// ```c
    /// if ((g_battlePhase == 0) && (ticksDue != 0)) { FUN_0040490d(); Turn_Tick(); Units_Tick(); }
    /// else if ((g_battlePhase == 2) && (ticksDue != 0)) { …the battle's passes… }
    /// ```
    ///
    /// `[V]` `0x004B99C0`; `ticksDue` is FUN_004BB978 (0x004BB978), which is 0 under
    /// `DAT_004E31B0[g_screenId] != 0` or an open letter: [`tick_gate`]. C197 missed it.
    ///
    // arm: 0x004B99C0/frame-winds-the-turn frame
    /// A network game: a battle this seat's realm is in comes to it, whoever
    /// took the field. `docs/netcode.md` §4.
    fn join_battle(&mut self, ctx: &mut Ctx) -> bool {
        let me = ctx.game.player;
        let mine = crate::command::battle_sides(ctx.game).is_some_and(|(a, d)| a == me || d == me);
        if !ctx.game.net.lockstep || !mine || self.stack.iter().any(|s| s.id() == ScreenId::Battlefield) {
            return false;
        }
        let Some(depth) = self.stack.iter().position(|s| s.id() == ScreenId::Campaign) else {
            return false;
        };
        self.apply_in(ctx, depth, Transition::Push(ScreenId::Battlefield));
        self.dirty = true;
        true
    }

    /// FUN_004BB978 0x004BB978: no ticks under DAT_004E31B0[g_screenId] or a letter.
    fn ticks_withheld(&self, game: &crate::Game) -> bool {
        let byte = self.stack.iter().rev().find(|s| s.id() != ScreenId::Message).and_then(|s| {
            s.mode_screen_id().or_else(|| crate::turn_clock::screen_byte(s.id()))
        });
        tick_gate::withheld(byte, tick_gate::holds_the_world(game), game.multiplayer)
    }

    fn wind_turn(&mut self, ctx: &mut Ctx, withheld: bool) -> bool {
        // Battle_Frame 004b0000.c:6711 Season_FinishFade() sits after the tick loop: the fade
        // finishes whatever FUN_004BB978 returns.
        let fading = self.stack.iter().any(|s| s.id() == ScreenId::Campaign && s.fade().is_some());
        if withheld && !fading && !crate::turn::fade_due(ctx.game) {
            return false;
        }
        if !withheld && (ctx.game.battle.is_some() || self.stack.iter().any(|s| s.id() == ScreenId::Battlefield)) {
            // arm: 0x004B99C0/frame-winds-the-battle frame
            if let Some(depth) = self.stack.iter().position(|s| s.id() == ScreenId::Battlefield) {
                if depth + 1 < self.stack.len() {
                    self.wind_battle(ctx, depth);
                }
            }
            return false;
        }
        let Some(depth) = self.stack.iter().position(|s| s.id() == ScreenId::Campaign) else {
            return false;
        };
        let t = self.stack[depth].wind_turn(ctx);
        // arm: 0x0043AD25/film-skip-season-end frame
        if !fading && self.stack[depth].fade().is_some() {
            if let Some(film) = tick_gate::season_skips_film(&self.ids(), depth) {
                // Smk_Skip 0x0042DF30 -> Smk_OnFinished
                ctx.game.films.finished = Some(film);
            }
            // FUN_0043AD25 00430000.c:6185 `g_screenId = 0;` under every screen [V]. [D] after
            // Season_Advance, not before (00490000.c:4716): the stack is presentation and
            // closes the frame phase 7 runs, before any screen that step pushes [I].
            let mut at = 0;
            let before = self.stack.len();
            self.stack.retain(|s| {
                at += 1;
                at <= depth + 1 || tick_gate::season_keeps(s.id())
            });
            self.dirty |= self.stack.len() != before;
        }
        if self.stack[depth].take_redraw() {
            self.dirty = true;
        }
        self.autosave |= self.stack[depth].take_autosave();
        if let Transition::Push(id) = t {
            if self.stack.iter().any(|s| s.id() == id) {
                return false;
            }
            // [D] C431: a report the world does not wait for closes no screen this seat has open.
            if id == ScreenId::BattleResult && ctx.game.net.lockstep && depth + 1 < self.stack.len() {
                return false;
            }
        }
        // [D] C346: a lockstep battle's prompt or report does not cover the letter, film or 0x1C that
        // ends this seat's game. FUN_004BB978 0x004BB978 stops the original's ticks under all three [V].
        let ending = (ctx.game.messages.is_open() && ctx.game.outcome().is_over())
            || self.stack[depth + 1..].iter().any(|s| tick_gate::ends_the_game(s.id()));
        if t == Transition::Stay || ending {
            return false;
        }
        self.apply_in(ctx, depth, t);
        self.dirty = true;
        true
    }

    /// `0x004B99C0`'s battle arm, at the battlefield's depth; withheld with the turn's
    /// by [`tick_gate`] (FUN_004BB978 0x004BB978).
    fn wind_battle(&mut self, ctx: &mut Ctx, depth: usize) {
        let t = self.stack[depth].update(ctx);
        if self.stack[depth].take_redraw() {
            self.dirty = true;
        }
        self.clicks = self.clicks.wrapping_add(self.stack[depth].take_clicks() as u32);
        self.autosave |= self.stack[depth].take_autosave();
        if let Transition::Push(id) = t {
            if self.stack.iter().any(|s| s.id() == id) {
                return;
            }
        }
        if t != Transition::Stay {
            self.apply_in(ctx, depth, t);
            self.dirty = true;
        }
    }

}
