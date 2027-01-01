use super::*;
use l2_view::Canvas;
use crate::input::Event;

pub trait Screen {
    fn id(&self) -> ScreenId;

    fn title(&self, ctx: &Ctx) -> String;

    /// `Sidebar_Button` (`0x0043AE30`) fills the supplies cart in the click that opens it, #401.
    fn opened(&mut self, _ctx: &mut Ctx) {}

    fn handle(&mut self, _event: Event, _ctx: &mut Ctx) -> Transition {
        Transition::Stay
    }

    fn update(&mut self, _ctx: &mut Ctx) -> Transition {
        Transition::Stay
    }

    /// `Battle_Frame` (`0x004B99C0`) ends its inner loop with
///
    /// ```c
    /// if ((g_battlePhase == 0) && (ticksDue != 0)) { FUN_0040490d(); Turn_Tick(); Units_Tick(); }
    /// ```
///
    /// and — `[V]`, read whole. Only
    /// `Screen_Draw` and `Screen_FrameInput`, in the tail below it, dispatch on
    /// the screen. So the campaign winds on under a county panel, a village, an
    /// open menu and the message scroll alike, and the one thing that stops it
    /// is a battle.
    fn wind_turn(&mut self, _ctx: &mut Ctx) -> Transition {
        Transition::Stay
    }

    /// `Map_EdgeScroll` (`0x00432221`) runs `Map_ScrollStep` (`0x00431F59`) before it returns 1 and
    /// `Screen_FrameInput`'s 0x04 arm closes the panel [V]: the machine calls this on the screen it uncovers. #128.
    fn edge_step(&mut self, _ctx: &mut Ctx) {}

    /// `MapScreen::view`, which `Map_ScrollStep` (`0x00431F59`) moves.
    #[cfg(test)]
    fn campaign_view(&self) -> Option<l2_view::campaign::Viewport> {
        None
    }

    fn take_redraw(&mut self) -> bool {
        false
    }

    /// The per-frame presentation of the screen `g_screenId` names: `Battle_Frame` (`0x004B99C0`,
    /// `004b0000.c:6718-6721`) runs it after `Tick_Pulses` [V]. A letter keeps `g_screenId`, so the
    /// machine runs it for the top screen that is not [`ScreenId::Message`]. C284.
    fn animate(&mut self, _ctx: &mut Ctx) {}

    /// **How many widget clicks this screen owes the audio layer**, taken and
    /// forgotten — `Widget_Test`'s (`0x0040DA1E`) `Sound_RestartSlot(1)`.
    fn take_clicks(&mut self) -> u8 {
        0
    }

    /// **Whether this screen has just reached a `Save_RotateAndWrite`
    /// (`0x0049A453`)**, taken and forgotten.
    ///
    /// The original calls it from exactly two places, `[V]` — both of them
    /// screens here:
    ///
    /// * `FUN_0049A3E6`, which fires on `g_screenId == 0x24` and is the bottom
    ///   of the end-of-turn fade: reload the seasonal art, fade back up,
    ///   autosave. [`crate::screens::map::MapScreen`] raises it there.
    ///
    /// * `Game_NewGame` (`0x00497CED`), after `Season_Advance` and
    ///   `Move_BuildCostMap`. [`crate::screens::setup::SetupScreen`] raises it
/// there,
    fn take_autosave(&mut self) -> bool {
        false
    }

    fn mode_screen_id(&self) -> Option<u8> {
        None
    }

    /// **`g_minimapMode` (`0x0057A0C4`)**, from the one screen that keeps it.
    ///
    /// A global in the original and a field of the campaign map here, and the
    /// tool-tip ladder (`FUN_00477320`) reads it on every screen that sits on
    /// the sidebar — so the machine asks the stack. See [`crate::tooltip`].
    fn minimap_mode(&self) -> Option<u8> {
        None
    }

    /// `g_mapZoom` (`0x0057CB18`) is a global in the original; here the campaign map's
    /// zoom, which the machine copies to `Game::map_zoom_far` before `Map_EdgeScroll` reads it. C285.
    fn map_zoom_far(&self) -> Option<bool> {
        None
    }

    /// [D] C466: what is under this screen is drawn darker ([`l2_view::dim`]).
    fn darkens(&self) -> bool {
        false
    }

    /// C306: how far down the machine draws this screen and maps its pointer; 0 for the
    /// original's fixed places.
    fn origin_y(&self) -> i32 {
        0
    }

    fn palette(&self) -> Option<&'static str> {
        None
    }

    fn live_palette(&self) -> Option<l2_formats::Palette> {
        None
    }

    /// **The canvas is not involved.** `FUN_004B0CB4` is entirely a palette
    /// effect — no dither table, no half-brightness blit —
    /// fading draws exactly what it always draws and answers this instead. The
    /// presenter turns the number into colour, which is the same division
    /// [`Screen::palette`] already makes and for the same reason: a [`Canvas`]
    /// is a plane of indices and only one place in the application knows what
    /// they mean.
    fn fade(&self) -> Option<u8> {
        None
    }

    /// A left press in the minimap raster (`Screen_FrameInput` epilogue, `0x0042FF10`): `None` leaves it to
    /// `handle`, `Pass` gives it to the campaign map. Default: [`crate::turn_clock::PASSES_THE_MINIMAP_PRESS`].
    fn on_minimap(&mut self, _ctx: &mut Ctx) -> Option<Transition> {
        crate::turn_clock::passes_the_minimap_press(self.id()).then_some(Transition::Pass)
    }

    /// C282, C286: where this screen's 640 sits in a wider frame, and whether it draws over the
    /// screen beneath.
    fn frame(&self) -> Frame;

    /// C469: what it draws over the campaign map's side panel, in the original's place for that; before [`Screen::draw`].
    fn draw_on_panel(&mut self, _ctx: &Ctx, _canvas: &mut Canvas) {}

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas);
}

/// C282 `[D]` ours: the original's frame is 640 wide. lords2-hd widens it and
/// shows unwidened screens centred; facts only, its code is not ours (rule 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// `[D]` A screen of its own: centred, the frame either side dark. `Machine::draw` starts at
    /// the topmost one.
    Page,
    /// `[D]` An overlay where the screen beneath it is: a framed `Ui_DrawBox` window, or the
    /// village's raw blit over the map (C22): `vill.pl8` frame 0, 363 x 320, at (64,
    /// `g_villageTopY`), over a map it repaints itself (`FUN_004050C0` -> `FUN_004CFB08` ->
    /// `Map_DrawFrame`).
    Inherit,
    /// `[D]` A box re-centred on the frame, the screen beneath still showing.
    /// lords2-hd: every `Ui_OpenConfirm` (`0x0040E6F2`) caller opens at (160, 160).
    Centred,
    /// `[D]` C444: a box whose middle is this x, put where `Centred` puts x 240, the middle of the original's Advanced,
    /// Sound and Display options (48, 384 wide, `Screen_AdvancedOptions` `0x00414F68` [V]), and never left of the frame's edge.
    OnMap(i32),
    /// `[D]` Draws the whole frame; its own 640 columns at the right edge, the extra
    /// ones at negative x. lords2-hd: the county map's extra columns go left.
    Wide,
}

impl Frame {
    /// C286: drawn over the screen beneath, whose palette it keeps.
    pub const fn is_overlay(self) -> bool {
        matches!(self, Frame::Inherit | Frame::Centred | Frame::OnMap(_))
    }

    /// C282: where a `Wide` screen's x 0 lands in a frame `fw` wide; its extra columns are left of it.
    pub const fn wide_origin(fw: i32) -> i32 {
        fw - l2_view::canvas::WIDTH as i32
    }

    /// C282: where a centred screen's x 0 lands in a frame `fw` wide.
    pub const fn page_origin(fw: i32) -> i32 {
        Frame::wide_origin(fw) / 2
    }
}

/// C282: each stacked screen's x 0 in frame columns, and the frame columns `[from, to)` shown;
/// the presenter darkens the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) origins: Vec<i32>,
    pub(crate) shown: (i32, i32),
}

impl Placement {
    /// C282: a stack's frames, bottom first, in a frame `fw` wide.
    pub(crate) fn of(frames: impl Iterator<Item = Frame>, fw: i32) -> Placement {
        let side = Frame::wide_origin(fw);
        let left = Frame::page_origin(fw);
        let page = (left, left + l2_view::canvas::WIDTH as i32);
        let (mut origin, mut shown) = (page.0, page);
        let mut origins = Vec::new();
        for frame in frames {
            match frame {
                Frame::Wide => (origin, shown) = (side, (0, fw)),
                Frame::Page => (origin, shown) = (page.0, page),
                Frame::Centred => origin = page.0,
                Frame::OnMap(middle) => {
                    let (x, _, cols, ..) = crate::screens::options::Page::Advanced.window();
                    origin = (page.0 + x + cols * 8 - middle).max(0);
                }
                Frame::Inherit => {}
            }
            origins.push(origin);
        }
        Placement { origins, shown }
    }

    /// C282: the top screen's x 0.
    #[cfg(test)]
    pub(crate) fn top(&self) -> i32 {
        self.origins.last().copied().unwrap_or(0)
    }

    /// C282: a pointer event held inside the shown columns, as the window border is held to the
    /// canvas edge.
    pub(crate) fn clamp(&self, event: Event) -> Event {
        event.map_x(|x| x.clamp(self.shown.0, self.shown.1 - 1))
    }
}

