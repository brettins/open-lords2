use super::super::*;
use super::Boxes;
use l2_view::Canvas;

impl Machine {
    pub fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let from = self.base();
        let placed = self.placed(canvas.width as i32);
        canvas.small_off();
        let nav = self.nav(ctx.game, ctx.assets);
        self.boxes = Boxes::default();
        for i in from..self.stack.len() {
            canvas.origin = placed.origins[i];
            canvas.origin_y = self.stack[i].origin_y();
            if self.stack[i].darkens() {
                canvas.remap(&l2_view::dim::table(&self.set_palette(ctx.assets)));
            }
            match nav.filter(|_| i > from) {
                Some(nav) => self.draw_box(&nav, i, placed.origins[i], ctx, canvas),
                None => {
                    self.stack[i].draw_on_panel(ctx, canvas);
                    self.stack[i].draw(ctx, canvas);
                }
            }
            if i == from {
                self.draw_chat(ctx, canvas);
            }
        }
        canvas.origin_y = 0;
        let (timer, net, left) = self.marks(canvas.width as i32);
        canvas.origin = timer;
        match nav {
            Some(nav) => nav.on_the_panel(canvas, |c| self.draw_turn_timer(ctx, c)),
            None => self.draw_turn_timer(ctx, canvas),
        }
        canvas.origin = self.tip_origin(canvas.width as i32);
        // `FUN_00476E95` comes after `FUN_0041A639` in `Battle_Frame`.
        crate::tooltip::draw(ctx, &self.tooltips, canvas);
        canvas.origin = net;
        crate::net::draw_status(ctx, canvas, left);
    }

    /// #81, C296 `[D]`: the frame-wide marks stay put whichever box is on top. The
    /// countdown is the base screen's, by End turn (`turn_clock::FRAME_X`); the net
    /// boxes centre on the frame; the wait glyph and heartbeat keep its left edge,
    /// `left` from the net origin. At 640 all three are 0.
    pub(crate) fn marks(&self, fw: i32) -> (i32, i32, i32) {
        let p = self.placed(fw);
        let page = Frame::page_origin(fw);
        (p.origins.get(self.base()).copied().unwrap_or(0), page, p.shown.0 - page)
    }

    /// C282: the stack's [`Placement`] in a frame `fw` wide. C296 `[D]`: a job box over the village
    /// sits on it, as `Panel_JobDetail` (`0x00412B33`) draws its box at x 48..448 over
    /// `Village_Draw`'s (`0x00412143`) blit at x 64..427.
    pub(crate) fn placed(&self, fw: i32) -> Placement {
        let frames = self.stack.iter().enumerate().map(|(i, s)| match (s.frame(), s.id()) {
            (Frame::Centred, ScreenId::Job(..)) if i > 0 && matches!(self.stack[i - 1].id(), ScreenId::Village(_)) => {
                Frame::Inherit
            }
            (f, _) => f,
        });
        Placement::of(frames, fw)
    }

    /// C282: the origin of the screen the tooltip ladder reads, the top one
    /// that is not a message (`run_tooltips`).
    pub(crate) fn tip_origin(&self, fw: i32) -> i32 {
        let at = self.placed(fw).origins;
        let i = self.stack.iter().rposition(|s| s.id() != ScreenId::Message);
        i.map_or(0, |i| at[i])
    }

    pub(super) fn base(&self) -> usize {
        for i in (0..self.stack.len()).rev() {
            if !self.stack[i].frame().is_overlay() {
                return i;
            }
        }
        0
    }

    /// The original has one display palette and only a *painter* writes it —
    /// `Screen_Armoury` ends with `Palette_Set(armoury.256)`,
    /// `Screen_DrawBattlefield` (`0x004233F7`) sets `T32_bat1.256` — and nothing
    /// that draws over a page touches it.
    ///
    /// `Tip_Show` (`0x00476DA9`) saves `g_screenId`, writes `0x27` and posts a
    /// message; `FUN_00476E21` puts the byte back; `Msg_DrawWindow`
    /// (`0x0047309E`) has no `Palette_Set` anywhere in its 10,915 bytes.
    ///
    /// window over the armoury is in the armoury's colours. `[V]`
    ///
    /// This used to ask the top screen alone, and an overlay that names no
    /// palette — the tip host, the message scroll, the menu bar, the options
    /// pages — handed the page beneath it the campaign palette. A player saw the
    /// raise-army and castle screens *"color reversed"* behind their first tip
    /// until he dismissed it. `docs/decisions.md` C178.
    pub fn palette_name(&self) -> Option<&'static str> {
        self.down_to_the_page().find_map(|s| s.palette())
    }

    /// C178: whose palette may show, top first.
    fn down_to_the_page(&self) -> impl Iterator<Item = &dyn Screen> {
        self.stack[self.base()..].iter().rev().map(|s| s.as_ref())
    }

    /// The palette the display holds now: the screen's, entry 0 black, faded.
    pub fn shown_palette(&self, assets: &crate::game::Assets) -> l2_formats::Palette {
        let set = self.set_palette(assets);
        // `FUN_004B0CB4` never touches the framebuffer — it rewrites the display
        // palette and lets the unchanged plane of indices resolve darker. See
        // `l2_view::fade` and [`Screen::fade`].
        match self.fade() {
            Some(phase) => l2_view::fade::at(&set, phase),
            None => set,
        }
    }

    /// [`Machine::shown_palette`] before the fade.
    pub(super) fn set_palette(&self, assets: &crate::game::Assets) -> l2_formats::Palette {
        let live = self.live_palette();
        let palette = live.as_ref().unwrap_or_else(|| {
            self.palette_name()
                .and_then(|n| assets.shell.palette(n))
                .unwrap_or(&assets.palette)
        });
        // `Palette_ToFullScreenEntries` (`0x0042F306`) 00420000.c:6340-6344 sets entry 0 to
        // 0x004D50F0's `00 00 00` [V] on every upload: an unpainted pixel is black, never `T32_stn1`'s cyan. #218.
        let mut entries = *palette.entries();
        entries[0] = [0, 0, 0];
        l2_formats::Palette::from_entries(entries)
    }

    pub fn present(&self, assets: &crate::game::Assets, canvas: &Canvas, rgba: &mut [u8]) {
        let palette = &self.shown_palette(assets);
        // C259: a sharp canvas fills a buffer `k` x the logical size.
        let k = ((rgba.len() / 4 / (canvas.width * canvas.height)) as f64).sqrt().round() as usize;
        match (canvas.is_sharp() || canvas.has_fine(), k) {
            (false, 1) => canvas.to_rgba(palette, rgba),
            _ => canvas.to_rgba_at(palette, k, rgba),
        }
        let (from, to) = self.shown(canvas.width as i32);
        let (from, to, row) = (from as usize * k, to as usize * k, canvas.width * k);
        if from == 0 && to == row {
            return;
        }
        for line in rgba.chunks_exact_mut(row * 4) {
            let (left, rest) = line.split_at_mut(from * 4);
            let right = &mut rest[(to - from) * 4..];
            for px in left.chunks_exact_mut(4).chain(right.chunks_exact_mut(4)) {
                px.copy_from_slice(&[0, 0, 0, 0xff]);
            }
        }
    }

    /// The frame's columns that show; the rest present black.
    pub fn shown(&self, frame_w: i32) -> (i32, i32) {
        self.placed(frame_w).shown
    }

    /// [V] `Ui_OpenConfirm` (`0x0040E6F2`) sets no palette, and `Smk_PlayLoop` (`0x0042DBC7`) goes on
    /// applying the film's under the exit box. C178.
    pub fn live_palette(&self) -> Option<l2_formats::Palette> {
        self.down_to_the_page()
            .find(|s| s.live_palette().is_some() || s.palette().is_some())
            .and_then(|s| s.live_palette())
    }

    pub fn fade(&self) -> Option<u8> {
        self.stack.last().and_then(|s| s.fade())
    }

    pub fn title(&self, ctx: &Ctx) -> String {
        self.stack.last().map(|s| s.title(ctx)).unwrap_or_default()
    }

    pub(super) fn apply(&mut self, t: Transition) {
        let depth = self.stack.len().saturating_sub(1);
        self.apply_at(depth, t);
    }

    pub(crate) fn apply_in(&mut self, ctx: &mut Ctx, depth: usize, t: Transition) {
        if self.apply_at(depth, t) {
            if let Some(top) = self.stack.last_mut() {
                top.opened(ctx);
            }
        }
    }

    /// B63 fixed (`Screen_FrameInput`, `0x0042FF10`): a screen the map opens under a click passed through the village goes over the village.
    pub(super) fn over_the_village(&self, ctx: &Ctx, depth: usize, t: &Transition) -> usize {
        let opens = matches!(t, Transition::Push(id) if !matches!(id, ScreenId::Village(_)));
        let ids = self.ids();
        let village = matches!(ids.get(depth + 1..), Some([ScreenId::Village(_)] | [ScreenId::Village(_), ScreenId::Message]));
        let map = self.stack.get(depth).is_some_and(|s| s.id() == ScreenId::Campaign);
        depth + usize::from(ctx.game.presentation_quirks.village_stays_open && opens && village && map)
    }

    pub(crate) fn apply_at(&mut self, depth: usize, t: Transition) -> bool {
        match t {
            Transition::Stay | Transition::Pass => false,
            Transition::Reveal => {
                self.stack.truncate(depth + 1);
                false
            }
            Transition::Push(id) => {
                self.stack.truncate(depth + 1);
                self.stack.push(id.build());
                true
            }
            Transition::Pop => {
                self.stack.truncate(depth);
                if self.stack.is_empty() {
                    self.quit = true;
                }
                false
            }
            Transition::Replace(id) => {
                self.stack.truncate(depth);
                self.stack.push(id.build());
                true
            }
            Transition::Quit => {
                self.stack.clear();
                self.quit = true;
                false
            }
            Transition::Goto(id) => match self.stack.iter().position(|s| s.id() == id) {
                Some(at) => {
                    self.stack.truncate(at + 1);
                    false
                }
                None => {
                    self.stack.clear();
                    self.stack.push(id.build());
                    true
                }
            },
            Transition::OverTitle(id) => {
                self.stack.clear();
                self.stack.push(ScreenId::Setup(crate::screens::setup::SetupPage::Title).build());
                self.stack.push(id.build());
                true
            }
            Transition::Resume(landing) => self.land(depth, landing),
        }
    }

    pub(super) fn game_depth(&self) -> Option<usize> {
        self.stack.iter().position(|s| matches!(s.id(), ScreenId::Campaign | ScreenId::Battlefield))
    }

    /// The loader `FUN_004976A1` (`0x004976A1`) writes one screen, `g_screenId = 0` (`00490000.c:3128`), then
    /// `0x29` on `g_battlePhase == 2` (`FUN_00477C89`, `00470000.c:3240`), whatever was open. [V]
    /// [D] #453, #456: ours has a stack. The old game's screens go, except the ones the landing also has.
    fn land(&mut self, depth: usize, landing: Landing) -> bool {
        let mut at = self.game_depth().unwrap_or_else(|| {
            // Setup page 3 is the asker itself and stays below the game; the in-game box goes.
            let front = self.stack.get(depth).is_some_and(|s| matches!(s.id(), ScreenId::Setup(_)));
            depth + usize::from(front)
        });
        let mut opened = false;
        for &id in landing.screens() {
            if self.stack.get(at).map(|s| s.id()) != Some(id) {
                self.stack.truncate(at);
                self.stack.push(id.build());
                opened = true;
            }
            at += 1;
        }
        self.stack.truncate(at);
        opened
    }
}



#[cfg(test)]
mod tests {
    use crate::screen::{Frame, Placement};

    /// C444: 2560x1440 shows 853 columns and 1920x1080 shows 960, the panel the last 162. The bugs page is x 16 to 624, and
    /// Advanced options x 48 to 432. Ablation: `240` or `.max(0)` out of `Placement::of`'s arm.
    #[test]
    fn a_wide_page_has_its_middle_where_the_options_boxes_have_theirs() {
        let at = |f: Frame, fw: i32| Placement::of([Frame::Wide, f].into_iter(), fw).top();
        for fw in [853, 960, 1706] {
            let page = at(Frame::OnMap(320), fw);
            assert_eq!(page + 320, at(Frame::Centred, fw) + 240, "frame {fw}");
            assert!(page + 624 <= fw - 162, "frame {fw}: off the panel");
        }
        assert_eq!(at(Frame::OnMap(320), 640), 0, "no room: the page covers the panel");
    }

    /// #218: `Palette_ToFullScreenEntries` (`0x0042F306`) sets entry 0 black on every upload, so an
    /// unpainted pixel shows black under a palette whose file holds cyan there, as `T32_stn1.256` does.
    /// Ablation, run: drop the `entries[0]` line from `Machine::present` and the pixel is cyan.
    #[test]
    fn palette_entry_zero_presents_black() {
        let mut assets = crate::game::Assets::placeholder();
        let mut entries = *assets.palette.entries();
        entries[0] = [0, 238, 255];
        assets.palette = l2_formats::Palette::from_entries(entries);
        let m = crate::screen::Machine::new(crate::screen::ScreenId::Campaign);
        let canvas = l2_view::Canvas::new(640, 480);
        let mut rgba = vec![0u8; 640 * 480 * 4];
        m.present(&assets, &canvas, &mut rgba);
        assert_eq!(&rgba[..3], &[0, 0, 0]);
    }
}
