use super::*;

use l2_sim::runner::Formation;
use l2_view::Canvas;
use crate::battlefield::{
    self, Button, Mode,
};
use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::menubar;
use crate::shell::{font, Pen};

/// [D] #300: Z in a network battle; the zoom is `Roster::far_battles`.
pub const ZOOM_HELD: &str = "Zoom is the same for every player.";

impl Screen for BattlefieldScreen {
    /// C300: the field widens either side of the original window; the panel keeps
    /// the right edge.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Wide
    }

    fn id(&self) -> ScreenId {
        ScreenId::Battlefield
    }

    fn title(&self, ctx: &Ctx) -> String {
        match ctx.game.battle.as_ref().map(|b| b.mode) {
            Some(Mode::Outcome) => "The battle is over".into(),
            _ => "The battlefield".into(),
        }
    }

    /// `Screen_DrawBattlefield` (`0x004233F7`) ends every repaint of `0x28`
    /// … `0x2A` with
    ///
    /// ```c
    /// if (g_battleIsSiege == 0) Palette_Set(0x568ee0);   /* t32_bat1.256 */
    /// else                      Palette_Set(0x5675a0);   /* t32_stn1.256 */
    /// ```
    ///
    /// **[V]**, and the two buffers are records 2 and 1 of `g_preloadTable`
    /// (`0x004D9F48`) — the filenames are in the table's own bytes, and
    /// `Res_LoadStatic` (`0x00499859`) is the `local_10 == 1 →
    /// &DAT_005675A0`, `local_10 == 2 → &DAT_00568EE0` ladder that fills them.
    ///
    /// Neither is `Battle_LoadAssets`' read. `Palette_Set` (`0x004B0AB5`) is a
    /// plain copy — no remap, no shade table.
    ///
    /// The siege arm was left out because the siege *tileset* was not ported
    /// and *"one without the other would be wrong both ways"*. C200 measured
    /// it the other way round — a siege drew every wall and every man in the
/// field's colours, the whole screen wrong —
    /// and **C201 then ported the tiles**, so neither is wrong now.
    fn palette(&self) -> Option<&'static str> {
        Some(self.ground.palette())
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        if ctx.game.battle.is_none() {
            return Transition::Pop;
        }
        let mode = ctx.game.battle.as_ref().map(|b| b.mode).unwrap_or(Mode::Field);
        // [D] C476: a seat that watches only looks: of its clicks and keys, the overview's click and Z's notice get through.
        // The pointer and the release pass, and with no man of its own there (`seat_battle`) they order nothing.
        let looks = match event {
            Event::Pointer { .. } | Event::PointerLeft | Event::Release { .. } | Event::KeyDown(Key::Char('Z')) => true,
            Event::Click { x, y } => battlefield::OVERVIEW.contains(x, y),
            _ => false,
        };
        if !looks && crate::command::others_fight(ctx.game).is_some() {
            return Transition::Stay;
        }
        let (shift, ctrl) = (ctx.game.shift_held, ctx.game.ctrl_held);
        let view_box = ctx.game.prefs.minimap_view_on();
        BattlefieldScreen::refit(ctx);
        match event {
            Event::Pointer { x, y } => {
                let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                // arm: ours/overview-pan hover
                live.pan_to(x, y);
                live.point_at(x, y);
                if mode == Mode::Drag {
                    let held = if live.is_modern() {
                        live.m_drag_to(x, y);
                        live.drag_holds(x, y)
                    } else {
                        live.drag_to(x, y)
                    };
                    // // arm: 0x0042FF10/drag-leaves-field hover
                    // Reached only when `Battle_DragSelect` returns 0, 00420000.c:7426-7436 [D]: a
                    // box goes on over the panel and its release commits it. #91.
                    if !held && !live.hover.on_field {
                        live.mode = Mode::Field;
                        live.drag = None;
                    }
                }
                self.redraw = true;
                Transition::Stay
            }
            Event::PointerLeft => {
                let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                live.pointer_in = false;
                live.update_hover();
                Transition::Stay
            }
            // The `0x29` ladder in `Screen_FrameInput`'s own order: the buttons
            // (`FUN_004329A4`), then the drag (`FUN_0043BF07`), then the order
            // (`FUN_0043C57D`), then the unit panel (`FUN_0043C2A9`), then the
            // epilogue. Each `return` is one of its `goto LAB_00431F25`s.
            Event::Click { x, y } => {
                if mode == Mode::Field {
                    // `Screen_FrameInput`'s arm opens
                    // `Menu_OpenDropdown(&g_menuBarItems, 3)` *before*
                    // `Map_EdgeScroll`, `Battle_ButtonClicked`,
                    // `Battle_DragSelect`, `Battle_OrderClicked` and
                    // `Battle_UnitPanelClicked`, and **nothing gates it** — not
                    // `g_battlePhase`, not the pause word, not
                    // `g_battleChoiceOwner`. So File, Options and Help are live
                    // through a battle and all sixteen rows dispatch: a player
                    // can save, load, start a new game, quit, or open any
                    // options page from the battlefield. **[V]**
                    //
                    // arm: 0x0040DECA/battle-menu-bar left-press
                    if let Some(title) = menubar::title_at(&*ctx, x, y) {
                        return Transition::Push(ScreenId::MenuBar(title));
                    }
                    if let Some(b) = Button::at(x, y) {
                        return self.press_button(ctx, b);
                    }
                    let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                    live.point_at(x, y);
                    // [D] ours, C307: only a press that looks is held; one that orders is not.
                    live.pan = view_box && live.overview_looks(x, y);
                    // C272: Modern's left button selects, the overview looks, an icon holds its man.
                    let taken = if live.is_modern() {
                        live.m_press(x, y, shift)
                            || live.m_click_banner(x, y, shift, ctrl)
                            || live.m_overview(x, y, false, shift)
                    } else {
                        live.press_field(x, y) || live.click_banner(x, y)
                    };
                    if taken {
                        self.redraw = true;
                        return Transition::Stay;
                    }
                }
                BattlefieldScreen::epilogue(ctx, x, y, false);
                self.redraw = true;
                Transition::Stay
            }
            Event::Release { x, y } => {
                let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                live.point_at(x, y);
                // [D] ours, C307: the release that ends a pan is no order (`Battle_OrderClicked` below).
                if std::mem::take(&mut live.pan) {
                    return Transition::Stay;
                }
                if live.is_modern() {
                    self.redraw |= live.m_release(x, y, shift, ctrl);
                    return Transition::Stay;
                }
                // **The ladder short-circuits.** `FUN_0043BF07` runs first, and
                // when it consumes the release — a committed box or a picked man
                // — `Screen_FrameInput` jumps past `FUN_0043C57D`.
                if live.release_field(x, y) {
                    self.redraw = true;
                    return Transition::Stay;
                }
                // Both ladders, `0x29` and `0x2A` (`00420000.c:7428`), run
                // `Battle_OrderClicked` after `Battle_DragSelect`.
                // arm: 0x0043C57D/order-during-drag left-release
                self.redraw |= live.order_at(x, y);
                Transition::Stay
            }
            Event::DoubleClick { x, y } => {
                let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                if live.is_modern() {
                    live.point_at(x, y);
                    // [I] ours, issue 205: `FUN_0043C2A9` loses a quick second press on an icon.
                    let _ = mode == Mode::Field && live.m_click_banner(x, y, shift, ctrl) || live.m_double_click(shift);
                } else {
                    live.double_click_field(x, y);
                }
                self.redraw = true;
                Transition::Stay
            }
            Event::RightClick { x, y } => {
                let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                live.point_at(x, y);
                // [D] ours, C307: the right button does nothing while the left holds the view.
                if live.pan {
                    return Transition::Stay;
                }
                match live.mode {
                    Mode::Outcome => {
                        live.skip_outcome();
                    }
                    // // arm: 0x0042FF10/cancel-drag right-release
                    Mode::Drag => {
                        live.mode = Mode::Field;
                        live.drag = None;
                    }
                    Mode::Field if live.is_modern() => {
                        if !live.m_right_click(x, y, shift) {
                            BattlefieldScreen::epilogue(ctx, x, y, true);
                        }
                    }
                    Mode::Field => {
                        if !live.right_deselect(x, y) {
                            BattlefieldScreen::epilogue(ctx, x, y, true);
                        }
                    }
                }
                self.redraw = true;
                Transition::Stay
            }
            // C291, `[D]` ours: Z zooms the field out to 16-pixel cells and back, both schemes.
            // arm: ours/battle-zoom-key key
            Event::KeyDown(Key::Char('Z')) => {
                // [D] #300: in a network game the zoom is the host's on every seat and the key says so.
                if ctx.game.net.lockstep {
                    ctx.game.net.notice = Some((ZOOM_HELD.into(), crate::net::NOTICE));
                    return Transition::Stay;
                }
                // [D] #639: at 1 screen pixel to the frame's one there is no smaller whole size.
                if l2_view::fine::Ratio::zoomed(ctx.assets.window_scale) == l2_view::fine::Ratio::ONE {
                    return Transition::Stay;
                }
                ctx.game.prefs.battle_zoomed_out ^= true;
                let zoom = zoom(ctx.game, ctx.assets);
                if let Some(b) = ctx.game.battle.as_deref_mut() {
                    b.fit(ctx.assets.frame_w, zoom);
                    b.update_hover();
                }
                self.redraw = true;
                Transition::Stay
            }
            Event::KeyDown(key) => {
                let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
                let acted = match key {
                    _ if live.is_modern() => live.m_key(key, shift),
                    Key::Char(c @ '1'..='9') => live.recall_group(c as u8),
                    Key::CtrlChar(c @ '1'..='9') => live.store_group(c as u8),
                    Key::Char('H') => live.key_formation(Formation::Line),
                    Key::Char('V') => live.key_formation(Formation::Column),
                    _ => false,
                };
                self.redraw |= acted;
                Transition::Stay
            }
            Event::Text(_) => Transition::Stay,
            // `[V]` the epilogue reads `g_mouseRightPressed` (`0x004EABE0`) in a battle too (`00420000.c:7702`), and
            // `BattleMap_Click` looks on it. `[D]` with no box open, ours looks on the release, `RightClick` above.
            Event::RightPress { .. } | Event::Wheel(_) => Transition::Stay,
        }
    }

    // BattleBanner_Draw 0x004BD574 runs in the battle's draw pass, on g_pulse80. C284.
    fn animate(&mut self, ctx: &mut Ctx) {
        self.redraw |= self.banner.step(&ctx.game.pulses);
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        let zoom = zoom(ctx.game, ctx.assets);
        if let Some(b) = ctx.game.battle.as_deref_mut() {
            b.fit(ctx.assets.frame_w, zoom);
        }
        self.redraw |= self.note_ground(ctx);
        // Battle_GiveUp 0x0043BE65, reached from the confirm box's yes (`ConfirmScreen`).
        // FUN_00433DEB 0x00433DEB, the same box's yes to prompt 1 in a skirmish (`abandoned`).
        let watches = crate::command::others_fight(ctx.game).is_some();
        if !watches && ctx.game.battle.as_ref().is_some_and(|b| b.autocalc || b.abandoned) {
            self.redraw = true;
            return self.settle(ctx);
        }
        // `Smk_OnFinished`'s one battle line: `if (g_screenId == 0x2B)
        // DAT_00568470 = 0x1389;` — 5001, one past the banner's wait. The film
        // *was* the wait, so the banner leaves with it. A film that failed to
        // open never reaches `Smk_OnFinished`, and then the banner keeps its
        // ordinary five thousand frames.
        let after_film = matches!(ctx.game.films.finished, Some(crate::movie::Film::Battle { .. }));
        if after_film {
            ctx.game.films.finished = None;
        }
        let speed = ctx.game.prefs.scroll_speed;
        let edge = ctx.game.scroll_dir;
        let scheme = ctx.game.prefs.battle_controls;
        let steps = if ctx.game.networked() { 1 } else { ctx.game.pace.steps() };
        let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
        live.latch_controls(scheme);
        if !watches {
            live.announce_modern();
        }
        if after_film {
            live.skip_outcome();
        }
        // [D] ours, C307: a held pan owns the view; the pointer at a frame edge does not scroll it.
        live.pan &= live.mode == Mode::Field;
        // Screen_FrameInput 0x0042FF10 (00420000.c:7411, :7421) calls Map_EdgeScroll for 0x28 and 0x29; the 0x2A arm (:7427) and the 0x2B arm (:7439) never do [V]; that Mode::Outcome is 0x2B is inferred from the banner [I].
        let edge = if live.pan || matches!(live.mode, Mode::Drag | Mode::Outcome) { None } else { edge };
        live.edge_scroll(edge, speed);
        // In a network game `net::frame` steps the battle on its tick.
        // Battle_Frame 004b0000.c:6940 runs the passes ticksDue times, FUN_004BB978 [V].
        for _ in 0..(0..steps).map(|_| live.ticks_this_frame()).sum::<u32>() {
            if !live.deferred {
                live.tick();
            }
        }
        let done = live.over();
        let decides = ctx.game.battle.as_deref().is_some_and(|l| !looks_on(ctx.game, l));
        {
            let ctx = Ctx { game: &mut *ctx.game, assets: ctx.assets };
            self.step_overview(&ctx, Some(ctx.assets.frame_w));
        }
        let Some(live) = BattlefieldScreen::live(ctx) else { return Transition::Pop };
        let raised = live.mode == Mode::Outcome && !self.outcome_seen;
        self.redraw |= live.take_redraw();
        if raised {
            self.outcome_seen = true;
            // `Battle_CheckOutcome` (`0x00477DFC`), straight after it raises
            // `0x2B` and paints the banner:
            //
            // ```c
            // if (g_optAnimations != 0 && g_battleChoiceOwner != 0) {
            //     Music_Stop(0);
            //     Smk_Play((DAT_0057A0F0 == 0 ? bat_win1.smk : bat_win5.smk)
            //              + (g_battleOutcome * 4 + DAT_0053F084) * 0x10,
            //              0x27, 0x49, 0, g_screenId);
            //     if (3 < ++DAT_0053F084) DAT_0053F084 = 0;
            // }
            // ```
            //
            // `[D]` on one guard it is inside: `g_siegeCount < 2 || !siege`
            // decides whether there is a banner at all, and this engine has no
            // count of the turn's sieges to put in it.
            //
            // arm: 0x00477DFC/outcome-film frame
            //
            // `painting_the_battlefield_with_its_artwork_does_not_change_the_battle`
            // goes red at tick 620. `docs/netcode.md` — presentation state stays
            // out. The film's ground is [`crate::movie::Film::is_over_a_screen`]'s
            // to keep, not this arm's.
            if ctx.game.prefs.animations && decides {
                if let Some((banner, skirmish)) = ctx.game.battle.as_deref().map(|l| (outcome_banner(ctx.game, l), l.skirmish)) {
                    let take = ctx.game.films.next_battle() as usize;
                    let file = crate::movie::battle_films(skirmish)[banner.min(5)][take];
                    return Transition::Push(ScreenId::Movie(crate::movie::Film::Battle { file }));
                }
            }
        }
        // Battle_CheckOutcome 0x00477DFC 00470000.c:3307: only choice 1 settles (#160).
        let settles = !ctx.game.seated() || crate::command::battle_choice(ctx.game, ctx.game.player) == 1;
        if done && settles {
            return self.settle(ctx);
        }
        Transition::Stay
    }

    fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        // **The repaint opens black, and that is the bottom band's only
        // painter.** `Screen_DrawBattlefield` (`0x004233F7`) calls
        // `Gfx_ClearScreen` (`0x004B1867`) before its first blit;
        // `Gfx_ClearScreen` is `FUN_004B3E51(DAT_004EA1A8, 0x4B000)`, and
        // `FUN_004B3E51` (`0x004B3E51`) is a `memset` to **0** — 640 × 480
        // bytes, the whole frame. **[V]**
        //
        // Nothing repaints x < `0x1E0`, y ≥ `0x1D8` afterwards: every blit in
        // `Screen_DrawBattlefield` and `FUN_00423530` (`0x00423530`) starts at
        // x `0x1E0`, and every sprite is clipped to `Clip_Vertical(0x18,
        // 0x1D8)`. So the eight rows 472 … 479 left of the column are the
        // clear and nothing else — the 480-line frame's unpainted remainder,
        // not a chrome strip and not the map's last row. The one thing that
        // ever draws into them is the multiplayer heartbeat `FUN_0041A844`
        // (`0x0041A844`), a bar at (2, 476), which is not ported.
        canvas.clear(0);
        self.note_ground(ctx);
        let banner = self.banner_of(ctx);
        // `Screen_DrawBattlefield` (`0x004233F7`) opens the screen with
        // `g_mapRedraw = 1; FUN_004bc1d1(0x50);` — the panel is whole before the
        // first frame is presented, even if no frame has run yet.
        let have_sheets = self.step_overview(ctx, None);
        let Some(live) = ctx.game.battle.as_ref() else { return };
        let ink = &ctx.assets.ink;
        let p = Pen::for_screen(ctx);

        let cam = live.camera_at(canvas.width as i32, self.zoom_of(ctx));
        let chrome = ctx.assets.chrome.as_ref();
        draw_field(canvas, cam, |canvas| {
            match ctx.assets.battle.as_ref() {
                Some(art) => {
                    let (side4, side0) = side_colours(ctx.game, live);
                    art.set_sides(side4, side0);
                    art.set_bow_by_arrow(ctx.game.presentation_quirks.bow_faces_its_arrow);
                    l2_view::scene::draw(canvas, &live.runner, art, self.ground, cam, banner);
                }
                None => draw_placeholder_field(canvas, live, ink, cam),
            }
            draw_selection_markers(canvas, chrome, live, ink, cam);
            draw_order_mark(canvas, chrome, live, cam);
        });

        // **The rubber band, while one is being drawn** — `Battlefield_DrawBand`
        // (`0x0041298A`), the twin of the village's `Village_DrawBand`. Both
        // normalise the box against the live pointer and hand it to
        // `Ui_DrawRectOutline` (`0x00403CF4`) in colour `0x20`; this one clamps
        // to x < `0x1E0` and y `0x18 … 0x1D8` (00410000.c:945, 959-968: size = distance + 1).
        if let Some(d) = live.drag {
            let (x0, y0) = (d.anchor_px.0.min(d.px.0), d.anchor_px.1.min(d.px.1).max(0x18));
            let mut w = (d.px.0 - d.anchor_px.0).abs() + 1;
            let mut h = (d.px.1 - d.anchor_px.1).abs() + 1;
            if x0 + w > 0x1E0 {
                w = 0x1E0 - x0;
            }
            // [I] the y clamp mirrors the x one against 0x1D8.
            if y0 + h > 0x1D8 {
                h = 0x1D8 - y0;
            }
            let r = Rect::new(x0, y0, w.max(1), h.max(1));
            p.outline(canvas, r.x, r.y, r.w, r.h, BAND_INK);
        }

        draw_overview(canvas, &self.overview, live, ink, have_sheets);
        // [D] ours, C307: `Overview_DrawRows` 0x004BC51A draws a chequer instead (C192). `BAND_INK` is white in
        // t32_bat1.256 and t32_stn1.256, the drag band's own index.
        if ctx.game.prefs.minimap_view_on() {
            crate::widget::frame(canvas, battlefield::view_box(cam), BAND_INK);
        }
        let art_column = draw_column_chrome(
            canvas,
            &p,
            ctx.assets.chrome.as_ref(),
            side_shields(ctx.game, live),
            side_men(live),
            live.paused,
        );
        let palette = ctx.assets.shell.palette(self.ground.palette()).unwrap_or(&ctx.assets.palette);
        if !(live.is_modern() && self.icons.draw(canvas, &p, live, palette, self.ground)) {
            draw_banner_plates(canvas, &p, ctx.assets.chrome.as_ref(), live, ink);
        }
        if !art_column {
            for b in Button::ALL {
                let r = b.rect();
                crate::widget::button(
                    canvas,
                    ink,
                    r,
                    b.label(),
                    matches!(b, Button::Pause) && live.paused,
                );
            }
        }

        // C300: the banner, PAUSED and the outcome window sit where a `Centred` box
        // does, so the battle film (`MovieScreen`) lands in the window's recess.
        let own = canvas.origin;
        canvas.origin = crate::screen::Frame::page_origin(canvas.width as i32);
        let stopped = crate::screen::pace::says_paused(ctx.game);
        if (live.paused || stopped) && live.mode != Mode::Outcome {
            // `FUN_00423B4F`: group 32 index 0 in the heading font at
            // (0x10E, `PAUSED_Y`), with system frame 0x4D beside it at (400, 0x1C4).
            let s = ctx.assets.shell.text(GROUP_PAUSED, 0).to_string();
            let s = if s.is_empty() { "PAUSED".to_string() } else { s };
            p.heading(canvas, 0x10E, PAUSED_Y, &s, font::TEXT);
        }
        draw_outcome(&p, canvas, ctx, live, self.ground);
        canvas.origin = own;

        // **`Screen_DrawMenuBar` (`0x00419C78`), and it is the last thing
        // painted.** `Battle_Frame` (`0x004B99C0`) runs it *after* `Screen_Draw`
        // and `Screen_DrawWidgets`, so the bar sits over everything this
// function has just drawn — so it is here and not at the top,
        // and why the outcome banner's `canvas.remap` above does **not** dim it.
        crate::screens::map::draw_menu_bar(canvas, ctx, true);

        let _ = live.cursor();
    }
}


