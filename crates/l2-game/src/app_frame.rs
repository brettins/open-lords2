use super::*;
use super::frame_log::Span;
use l2_game::input::{window, Event as GameEvent};
use l2_game::screen::Ctx;
use l2_view::Canvas;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Cursor, CursorIcon, CustomCursor};

impl App {
    pub(super) fn present(&mut self) {
        // #639: a zoomed-out network battle came or went.
        if self.window.as_ref().is_some_and(|w| self.scale(w.inner_size()) != self.assets.window_scale) {
            self.fit_frame();
        }
        if self.machine.take_dirty() {
            self.redraw();
            self.fit_buffer();
        }
        let Some(pixels) = self.pixels.as_mut() else { return };
        let t = self.frame_log.start();
        let size = self.window.as_ref().map_or((1, 1), |w| w.inner_size().into());
        let k = self.assets.window_scale;
        // #237: wgpu's own handler panics on a refused call; a scope hands it here.
        let scope = self.card.is_some().then(|| pixels.device().push_error_scope(pixels::wgpu::ErrorFilter::Validation));
        match self.card.as_mut() {
            Some(card) => card.upload(
                pixels.device(),
                pixels.queue(),
                &card::Shot {
                    canvas: &self.canvas,
                    palette: &self.machine.shown_palette(&self.assets),
                    k,
                    origin: window::origin_at(k, size.0, size.1, self.canvas.width as u32),
                    shown: { let (from, to) = self.machine.shown(self.canvas.width as i32); (from as u32, to as u32) },
                },
            ),
            None => self.machine.present(&self.assets, &self.canvas, pixels.frame_mut()),
        }
        self.frame_log.end(Span::Convert, t);
        let t = self.frame_log.start();
        let shown = match self.card.as_ref() {
            Some(card) => pixels.render_with(|encoder, target, _| {
                card.draw(encoder, target);
                Ok(())
            }),
            None => pixels.render(),
        };
        if let Err(e) = &shown {
            eprintln!("render failed: {e}");
        }
        // #237: a card the device refuses once is left for the processor's path.
        if let Some(e) = scope.and_then(|s| pollster::block_on(s.pop())) {
            eprintln!("display: colours go back to the processor ({e})");
            self.card = None;
            self.fit_buffer();
            self.machine.mark_dirty();
        }
        self.frame_log.end(Span::Render, t);
        self.frame_log.presented();
        if shown.is_ok() {
            self.updates.presented();
        }
        self.repaint.presented();
    }

    /// C420: true when the player asked for the new version and it waits to be started.
    pub(super) fn serve_updates(&mut self) -> bool {
        use l2_game::screen::ScreenId;
        use l2_game::screens::setup::SetupPage;
        let alone = self.net.is_none() && self.live.is_none() && !self.game.net.lockstep;
        // [D] C466: the update box waits while the question is up, so No goes back to the title as it was.
        let asked = ScreenId::Confirm(l2_game::screens::confirm::Ask::QuitSetup);
        if alone && self.machine.ids() == [ScreenId::Setup(SetupPage::Title), asked] {
            return false;
        }
        let title = alone && self.machine.ids() == [ScreenId::Setup(SetupPage::Title)];
        let before = self.game.updates.clone();
        let restart = self.updates.tick(&mut self.game.updates, title);
        if title && before != self.game.updates {
            self.machine.mark_dirty();
        }
        restart
    }

    pub(super) fn report_perf(&mut self) {
        let App { frame_log, machine, window, canvas, pixels, ticker, card, .. } = self;
        let Some(log) = frame_log.perf.as_mut() else { return };
        let new = log.report(|| perf::Shown {
            screen: format!("{:?}", machine.ids()).replace(' ', ""),
            window: window.as_ref().map_or((0, 0), |w| w.inner_size().into()),
            canvas: (canvas.width, canvas.height),
            buffer: pixels.as_ref().map_or((0, 0), |p| (p.texture().width(), p.texture().height())),
            card: card.is_some(),
            ticks: ticker.ticks(),
            dropped: ticker.dropped(),
        });
        if new {
            machine.mark_dirty();
        }
    }

    /// C282: the frame as wide as the window allows, and the buffer to match.
    pub(super) fn fit_frame(&mut self) {
        let Some(w) = self.window.clone() else { return };
        let size = w.inner_size();
        let (ww, wh) = (size.width.max(1), size.height.max(1));
        let fw = window::frame_w(ww, wh, self.game.prefs.wide) as usize;
        if fw != self.canvas.width {
            let sharp = self.canvas.is_sharp();
            self.canvas = Canvas::new(fw, l2_view::canvas::HEIGHT);
            if sharp {
                self.canvas.enable_sharp();
            }
        }
        self.assets.frame_w = fw as i32;
        self.assets.window_scale = self.scale(size);
        // #650: a press before the next mouse move is sent at `last_cursor`, which was in the old width.
        if let Some((x, y)) = self.window_cursor {
            self.last_cursor = self.to_canvas(x, y);
        }
        self.fit_buffer();
        self.machine.mark_dirty();
    }

    pub(super) fn scale(&self, size: winit::dpi::PhysicalSize<u32>) -> u32 {
        window::drawn_scale(size.width.max(1), size.height.max(1), self.machine.network_battle_zoomed_out(&self.game))
    }

    /// The buffer at [`Self::buffer_scale`]; C291's zoomed-out field changes it as it comes and goes.
    pub(super) fn fit_buffer(&mut self) {
        let Some(w) = self.window.clone() else { return };
        let size = w.inner_size();
        let k = self.buffer_scale(size.width, size.height) as usize;
        let (bw, bh) = ((self.canvas.width * k) as u32, (l2_view::canvas::HEIGHT * k) as u32);
        // #237: `Pixels::render_with` uploads its buffer whoever draws; the card's path leaves it one pixel.
        let (bw, bh) = if self.card.is_some() { (1, 1) } else { (bw, bh) };
        if let Some(p) = self.pixels.as_mut().filter(|p| (p.texture().width(), p.texture().height()) != (bw, bh)) {
            if let Err(e) = p.resize_buffer(bw, bh) {
                eprintln!("resize failed: {e}");
            }
        }
    }

    /// C259: a sharp canvas presents at the window's whole scale; a plain one at 1.
    /// C291: so does one showing the zoomed-out field.
    pub(super) fn buffer_scale(&self, w: u32, h: u32) -> u32 {
        let k = self.scale((w, h).into());
        // #639: `Pixels` enlarges a buffer at 1 by the window's own scale.
        if self.canvas.is_sharp() || self.canvas.has_fine() || k != window::scale(w.max(1), h.max(1)) { k } else { 1 }
    }

    pub(crate) fn redraw(&mut self) {
        self.assets.quirks = self.game.presentation_quirks;
        self.sample_wall_clock();
        let t = self.frame_log.start();
        let App { game, assets, machine, canvas, .. } = self;
        let ctx = Ctx { game, assets };
        machine.draw(&ctx, canvas);
        self.frame_log.end(Span::Draw, t);
        perf_box::over(self.frame_log.perf.as_ref(), &self.machine, &self.assets, &mut self.canvas);
        let App { game, assets, machine, window, .. } = self;
        let ctx = Ctx { game, assets };
        let title = machine.title(&ctx);
        l2_game::crash::note_screen(&format!("{:?}", machine.top_id()));
        if let Some(w) = window {
            w.set_title(&title);
        }
        self.apply_pointer();
    }

    /// **`Cursor_Set` (`0x004B1CF3`)**, the binary's only caller of
    /// `SetCursor`, driven from where its only caller `Battle_Frame`
    /// (`0x004B99C0`) drives it: the frame. The choice is
    /// [`l2_game::screen::Machine::pointer`] and is entirely in the library;
    /// what is here is the one thing that cannot be, the window call.
    ///
    /// **The pictures are the original's** — the seven `RT_GROUP_CURSOR`
    /// resources `App_InitWindow` (`0x004B2258`) loads from the player's own
    /// `Lords2.exe`, at [`App::cursor_scale`], which is the scale the canvas
    /// itself is drawn at. A system cursor keeps the size the desktop gives it
    /// however far the 640 × 480 picture is blown up, so against a 3× canvas
    /// the pointer is a third of the size the original drew — the town
    /// square's question mark, resource 110, being where a player noticed it.
    fn apply_pointer(&mut self) {
        let want = self.machine.pointer(&self.game);
        if want == self.pointer {
            return;
        }
        self.pointer = want;
        let Some(w) = &self.window else { return };
        use l2_game::cursor::Pointer;
        if let Some((_, c)) = self.cursors.iter().find(|(id, _)| *id == want.resource()) {
            w.set_cursor(Cursor::Custom(c.clone()));
            return;
        }
        w.set_cursor(match want {
            Pointer::Arrow | Pointer::ArrowAlt => CursorIcon::Default,
            Pointer::Question => CursorIcon::Help,
            Pointer::Cross | Pointer::CrossTarget => CursorIcon::Crosshair,
            Pointer::Ring => CursorIcon::Pointer,
            Pointer::Peasant => CursorIcon::Grabbing,
            Pointer::Scythe => CursorIcon::Move,
        });
    }

    pub(crate) fn build_cursors(&mut self, event_loop: &ActiveEventLoop) {
        let Some(w) = &self.window else { return };
        let size = w.inner_size();
        let scale = self.scale(size);
        if self.pictures.is_empty() || (scale == self.cursor_scale && !self.cursors.is_empty()) {
            return;
        }
        self.cursor_scale = scale;
        self.cursors = self
            .pictures
            .iter()
            .filter_map(|p| {
                let p = p.scaled(scale);
                let src =
                    CustomCursor::from_rgba(p.rgba, p.width, p.height, p.hot_x, p.hot_y).ok()?;
                Some((p.id, event_loop.create_custom_cursor(src)))
            })
            .collect();
        let want = self.pointer.resource();
        if let (Some(w), Some((_, c))) =
            (&self.window, self.cursors.iter().find(|(id, _)| *id == want))
        {
            w.set_cursor(Cursor::Custom(c.clone()));
        }
    }

    /// `docs/netcode.md` D-5 — *no wall clock, no scheduler* — is why it cannot
    /// live any lower: `l2-game` the library has no `SystemTime` anywhere
    /// simulation path physically has nothing to read. The same discipline
    /// [`l2_game::clock::Ticker`] holds for the monotonic clock
    /// (`docs/decisions.md` C193), for the same reason.
    fn sample_wall_clock(&mut self) {
        self.assets.wall_clock = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64);
    }

    pub(super) fn to_canvas(&self, x: f64, y: f64) -> (i32, i32) {
        match self.window.as_ref() {
            Some(w) => {
                let size = w.inner_size();
                window::to_canvas_at(self.scale(size), size.width.max(1), size.height.max(1), self.canvas.width as u32, x, y)
            }
            None => (x as i32, y as i32),
        }
    }

    pub(super) fn snap_to_whole_scale(&mut self) {
        let Some(w) = self.window.clone() else { return };
        let size = w.inner_size();
        let (ww, wh) = window::snapped(size.width.max(1), size.height.max(1), self.canvas.width as u32);
        let want = winit::dpi::PhysicalSize::new(ww, wh);
        if want == size {
            return;
        }
        let _ = w.request_inner_size(want);
    }

    pub(crate) fn deliver(&mut self, event: GameEvent) {
        let App { game, assets, machine, .. } = self;
        let mut ctx = Ctx { game, assets };
        machine.handle(event, &mut ctx);
    }

    pub(super) fn tick(&mut self) {
        let t = self.frame_log.start();
        self.sample_wall_clock();
        let App { game, assets, machine, .. } = self;
        let mut ctx = Ctx { game, assets };
        machine.update(&mut ctx);
        self.frame_log.end(Span::Tick, t);
        self.autosave();
        self.listen();
    }

    /// **`Save_RotateAndWrite` (`0x0049A453`)**, which is
    /// [`l2_game::saves::run_pending`] and nothing else.
    fn autosave(&mut self) {
        if let Some(Err(e)) = l2_game::saves::run_pending(&mut self.machine, &self.game) {
            eprintln!("autosave: {e}");
        }
        if let Some(Err(e)) = l2_game::saves::write_battle(&mut self.game) {
            eprintln!("battle autosave: {e}");
        }
    }

    /// #100: the custom-game page's picked maps join the assets outside any tick, as the host's do.
    pub(super) fn pump_imports(&mut self) {
        if self.game.map_import.picked.is_some() {
            l2_game::game::map_import::service(&mut self.game.map_import, &mut self.assets);
            self.machine.mark_dirty();
        }
    }

    /// Outside any tick: `docs/netcode.md` D-5. On Start the lobby's world replaces ours.
    pub(super) fn pump_net(&mut self) {
        let tables = self.game.kingdom.tables;
        let game = &mut self.game;
        // The lobby page shows the roster, the router's answer (C253) and the join code (C254) as they come.
        let shown = |l: &l2_game::net::Link| {
            (l.phase.clone(), l.roster.clone(), l.me, l.hosting, l.reach.clone(), l.port.clone(), l.code.clone(), l.relay.clone(), l.chat.log.clone())
        };
        let before = shown(&game.net);
        let started = l2_game::net::service_adopting(&mut self.net, game, &mut self.assets, tables);
        if shown(&game.net) != before {
            self.machine.mark_dirty();
            let l = &game.net;
            let seats: Vec<String> = l.roster.players.iter().map(|p| format!("{}{}", p.name, if p.ready { "+" } else { "" })).collect();
            eprintln!("net: {:?} hosting={} code={:?} seats=[{}]", l.phase, l.hosting, l.code, seats.join(", "));
        }
        if let Some(world) = started {
            eprintln!("net: started, seed {:#x}", world.turns_played);
            // [D] ours: a network start is a new world to `Director::meet_the_world`. Issue #285; no test.
            let worlds = self.game.next_world();
            self.game = world;
            self.game.worlds = worlds;
            self.machine.mark_dirty();
            // `[I]` the replay's seed; the world carries its own from `Start`.
            let seed = self.game.turns_played as u64;
            let session = self.net.take().and_then(|d| d.into_session());
            self.live = session.and_then(|(t, relay)| {
                // C260: a world built from the host's `Rejoin` takes up its session.
                let mut live = match self.game.net.rejoin.take() {
                    Some(r) => match l2_game::net::Live::rejoin(t, &mut self.game, &r) {
                        Ok(live) => Some(live),
                        Err(e) => {
                            self.game.net.halted = Some(l2_game::net::words::seat_lost(&e));
                            None
                        }
                    },
                    None => l2_game::net::Live::new(t, &mut self.game, seed),
                }?;
                live.keep_relay(relay);
                Some(live)
            });
            let home = l2_game::net::replay::home();
            if let (Some(live), Some(dir)) = (self.live.as_mut(), home) {
                live.record_to(dir);
            }
            l2_game::net::own_seat(&mut self.game);
        }
    }

    /// C257: the host's season save, and a seat that left or ended its game; the
    /// leave box has already put the front end up. C402's game behind the room ticks here.
    pub(super) fn end_session(&mut self) {
        let opened = l2_game::net::play_on(&mut self.net);
        if l2_game::net::end_session(&mut self.live, &mut self.net, &mut self.game) || opened {
            self.machine.mark_dirty();
        }
    }

    fn listen(&mut self) {
        self.audio.recover();
        self.director.listen(&mut self.audio, &self.machine, &self.game);
        // Save blocks 195 and 196 are written from `Game`. C381
        (self.game.battle_music, self.game.battle_music_loaded) = (self.audio.battle_music(), false);
    }
}

