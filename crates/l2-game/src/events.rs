use super::*;
use super::app::*;
use std::sync::Arc;
use std::time::{Duration, Instant};
use l2_game::input::Event as GameEvent;
use l2_game::screen::repaint::Paint;
use l2_game::screen::Ctx;
use pixels::{Pixels, SurfaceTexture};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key as WinitKey, NamedKey};
use winit::window::{Window, WindowId};

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Lords of the Realm II")
            // C282: a wide frame opens 16:9; the original's window is 640 x 480.
            .with_inner_size(winit::dpi::LogicalSize::new(
                if self.game.prefs.wide { CANVAS_H as f64 * 16.0 / 9.0 } else { CANVAS_W as f64 },
                CANVAS_H as f64,
            ))
            .with_fullscreen(self.fullscreen());
        // [D] ours: app_id / WM_CLASS = `saves::APP_DIR`, so a desktop entry and a
        // compositor rule can name the window. The original has one WndClass.
        #[cfg(target_os = "linux")]
        let attrs = winit::platform::wayland::WindowAttributesExtWayland::with_name(
            attrs,
            l2_game::saves::APP_DIR,
            l2_game::saves::APP_DIR,
        );
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let size = window.inner_size();
        let surface =
            SurfaceTexture::new(size.width.max(1), size.height.max(1), Arc::clone(&window));
        let k = self.buffer_scale(size.width, size.height);
        let pixels = Pixels::new(CANVAS_W * k, CANVAS_H * k, surface).expect("create pixels");
        match card::check::checked(pixels.device(), pixels.queue(), pixels.render_texture_format()) {
            Ok(card) => self.card = Some(card),
            Err(why) => eprintln!("display: colours stay on the processor ({why})"),
        }
        grab::remember(&window);
        self.window = Some(window);
        self.pixels = Some(pixels);
        self.fit_frame();
        self.build_cursors(event_loop);
        self.redraw();
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.free_pointer();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.sync_grab();
        self.build_cursors(event_loop);
        if self.machine.should_quit() || self.remote_frame() {
            event_loop.exit();
            return;
        }
        self.pump_net();
        self.pump_imports();
        // docs/netcode.md pacing rule 1: a network game makes up at most its own debt, so its cap stays.
        let net = self.live.is_some() || self.net.is_some() || self.game.net.lockstep;
        let cap = if net { l2_game::clock::MAX_CATCH_UP } else { l2_game::clock::SOLO_CATCH_UP };
        let now = self.started.elapsed().as_nanos() as u64;
        if let Some(perf) = self.frame_log.perf.as_mut() {
            perf.woke(self.ticker.next_ns().map_or(0, |next| now.saturating_sub(next)));
        }
        self.report_perf();
        let owed = self.ticker.due_within(now, cap);
        if let Some(next) = self.ticker.next_ns() {
            let deadline = self.started + Duration::from_nanos(next);
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
        }
        for _ in 0..owed {
            if let Some(live) = &mut self.live {
                let shown = |n: &l2_game::net::Link| {
                    (n.stalled, n.halted.is_some(), n.beat.live, n.notice.is_some(), n.waiting.len(), n.quiet.len())
                };
                let before = shown(&self.game.net);
                live.pump(&mut self.game);
                if before != shown(&self.game.net) {
                    self.machine.mark_dirty();
                }
            }
            self.tick();
            self.end_session();
        }
        if owed > 0 && self.serve_updates() {
            event_loop.exit();
            return;
        }
        if owed > 0 {
            if self.game.net.after_halt == Some(l2_game::net::AfterHalt::Alone) {
                // `[D]` the halt box answered: the replay is written as `Live` drops.
                self.live = None;
                l2_game::net::continue_alone(&mut self.game);
                self.machine.mark_dirty();
            }
            self.persist_prefs();
        }
        // #223: a picture changed between ticks is asked for now, and drawn when the window redraws.
        let paint = self.repaint.wake(self.machine.is_dirty(), owed);
        if paint == Paint::Draw && self.machine.take_dirty() {
            self.redraw();
            self.fit_buffer();
        }
        if paint != Paint::Nothing {
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // [D] ours, #155: by position. App_WndProc 0x004B29BE WM_KEYDOWN has no letter case (004b0000.c:1929-1940).
        if let WindowEvent::KeyboardInput { event: k, .. } = &event {
            if let Some(c) = pan_letter(&k.physical_key) {
                self.machine.hold_pan_key(c, k.state.is_pressed() && !self.ctrl && !self.alt);
            }
        }
        match event {
            WindowEvent::Focused(on) => {
                self.grab.focus(on);
                if !on {
                    let App { game, assets, machine, .. } = self;
                    machine.focus_lost(&mut Ctx { game, assets });
                }
            }
            WindowEvent::CloseRequested => {
                let App { game, assets, machine, .. } = self;
                if !machine.holds_close(&Ctx { game, assets }) {
                    // [D] C402: a fallen host's goodbye to those who play on behind the room.
                    if let Some(d) = self.net.as_mut() {
                        d.leave_behind();
                    }
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(p) = self.pixels.as_mut() {
                    if let Err(e) = p.resize_surface(size.width.max(1), size.height.max(1)) {
                        eprintln!("resize failed: {e}");
                    }
                }
                self.fit_frame();
                self.build_cursors(event_loop);
                self.machine.mark_dirty();
            }
            WindowEvent::RedrawRequested => self.present(),
            WindowEvent::ModifiersChanged(mods) => {
                self.ctrl = mods.state().control_key();
                self.alt = mods.state().alt_key();
                self.game.shift_held = mods.state().shift_key();
                self.game.ctrl_held = self.ctrl;
            }
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                if event.logical_key == WinitKey::Named(NamedKey::F5) {
                    // App_WndProc 0x004B29BE case 0x74: `if (g_optFullScreen == 0)`.
                    if !self.game.prefs.full_screen {
                        self.snap_to_whole_scale();
                    }
                } else if event.logical_key == WinitKey::Named(NamedKey::F10) {
                    // [D] ours, #192. App_WndProc 0x004B29BE: no case 0x79 under WM_KEYDOWN (004b0000.c:2040-2050),
                    // no WM_SYSKEYDOWN arm, none under WM_SYSKEYUP (004b0000.c:2081-2102).
                    if !event.repeat {
                        self.grab.release_key();
                    }
                } else if event.logical_key == WinitKey::Named(NamedKey::F9) {
                    self.toggle_sharp_text();
                } else if self.alt && event.logical_key == WinitKey::Named(NamedKey::Enter) {
                    self.toggle_full_screen();
                } else if translate(&event.logical_key, self.ctrl) == Some(l2_game::input::Key::CtrlChar('F')) {
                    if !event.repeat {
                        self.toggle_frame_times();
                    }
                } else {
                    if let Some(key) = translate(&event.logical_key, self.ctrl) {
                        let once = self.game.prefs.save_list && self.machine.top_id().is_some_and(|id| !id.takes_repeat(key));
                        if l2_game::input::delivers(&mut self.once, key, event.repeat, once) {
                            self.deliver(GameEvent::KeyDown(key));
                        }
                    }
                    if !self.ctrl {
                        for c in event.text.iter().flat_map(|t| t.chars()) {
                            self.deliver(GameEvent::Text(c));
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = self.to_canvas(position.x, position.y);
                (self.last_cursor, self.window_cursor) = ((x, y), Some((position.x, position.y)));
                self.frame_log.moved();
                self.deliver(GameEvent::Pointer { x, y });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                use winit::event::MouseScrollDelta;
                let by = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
                };
                let by = l2_game::input::whole_notches(&mut self.wheel, by);
                if by != 0 {
                    self.deliver(GameEvent::Wheel(by));
                }
            }
            WindowEvent::CursorLeft { .. } => self.deliver(GameEvent::PointerLeft),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.grab.press();
                let (x, y) = self.last_cursor;
                let now = Instant::now();
                let doubled = self.last_press.is_some_and(|(t, (px, py))| {
                    now.duration_since(t) <= DOUBLE_CLICK
                        && (x - px).abs() <= DOUBLE_CLICK_SLOP
                        && (y - py).abs() <= DOUBLE_CLICK_SLOP
                });
                let e = if doubled {
                    self.last_press = None;
                    self.left.double_clicked(x, y)
                } else {
                    self.last_press = Some((now, (x, y)));
                    self.left.pressed(x, y)
                };
                self.deliver(e);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                let (x, y) = self.last_cursor;
                if let Some(e) = self.left.released(x, y) {
                    self.deliver(e);
                }
            }
            // The right button's **down** edge — `g_mouseRightPressed`
            // (`0x004EABE0`), read five times in the image and by exactly one
            // arm we build: `Screen_FrameInput`'s minimap epilogue
            // (`0x0042FF10`). See `input::Event::RightPress`.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                let (x, y) = self.last_cursor;
                self.deliver(GameEvent::RightPress { x, y });
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Right,
                ..
            } => {
                let (x, y) = self.last_cursor;
                self.deliver(GameEvent::RightClick { x, y });
            }
            _ => {}
        }
        self.persist_prefs();
        self.sync_grab();
        if self.machine.should_quit() {
            event_loop.exit();
        }
    }
}


/// [D] ours, #155: the physical W, A, S and D keys.
fn pan_letter(key: &winit::keyboard::PhysicalKey) -> Option<char> {
    use winit::keyboard::{KeyCode, PhysicalKey};
    match key {
        PhysicalKey::Code(KeyCode::KeyW) => Some('W'),
        PhysicalKey::Code(KeyCode::KeyA) => Some('A'),
        PhysicalKey::Code(KeyCode::KeyS) => Some('S'),
        PhysicalKey::Code(KeyCode::KeyD) => Some('D'),
        _ => None,
    }
}
