//! A network game stopped (`docs/netcode.md` §8 *A dropped seat*, C240): what
//! happened, then Continue alone or Leave game (C342: *To the lobby* in its place when the
//! host ended the game). `[D]` ours: `L2.eng` has no group for it (C243). The box is [`super::choice_box`]
//! (C359, `Diplo_DrawScreen` `0x00416CF3` `[V]`), and it takes every event until answered.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
use crate::net::AfterHalt;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::choice_box::ChoiceBox;

const HEADING: &str = "The game has stopped";
pub const ALONE: &str = "Continue alone";
pub const LEAVE: &str = "Leave game";
/// `[D]` C342: shown when the host ended the game.
pub const ROOM: &str = "To the lobby";

#[derive(Default)]
pub struct NetHaltScreen {
    selected: usize,
}

impl NetHaltScreen {
    pub fn new() -> NetHaltScreen {
        NetHaltScreen::default()
    }

    pub fn layout(ctx: &Ctx) -> ChoiceBox {
        ChoiceBox::new(ctx, ctx.game.net.halted.as_deref().unwrap_or_default(), 2)
    }

    /// [`ALONE`], then [`LEAVE`] or [`ROOM`].
    pub fn buttons(ctx: &Ctx) -> [Rect; 2] {
        let r = NetHaltScreen::layout(ctx).rects();
        [r[0], r[1]]
    }

    fn answer(&self, ctx: &mut Ctx, i: usize) -> Transition {
        if i == 0 {
            ctx.game.net.after_halt = Some(AfterHalt::Alone);
            Transition::Pop
        } else {
            // C257's leave: the app closes the session between ticks.
            ctx.game.net.after_halt = Some(AfterHalt::Leave);
            if ctx.game.net.room {
                return crate::screens::leave::to_room(ctx, crate::screens::leave::Leaving::ToRoom);
            }
            ctx.game.leaving = Some(crate::screens::leave::Leaving::Leave);
            crate::screens::leave::to_front_end(ctx)
        }
    }
}

impl Screen for NetHaltScreen {
    fn id(&self) -> ScreenId {
        ScreenId::NetHalt
    }

    fn title(&self, _ctx: &Ctx) -> String {
        HEADING.into()
    }

    /// #81, C296 `[D]`: centred on the original's map area, so on the
    /// widened one. At 640 `Centred` and `Inherit` are the same origin.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        match event {
            Event::Click { x, y } => match NetHaltScreen::buttons(ctx).iter().position(|r| r.contains(x, y)) {
                Some(i) => self.answer(ctx, i),
                None => Transition::Stay,
            },
            Event::Pointer { x, y } => {
                if let Some(i) = NetHaltScreen::buttons(ctx).iter().position(|r| r.contains(x, y)) {
                    self.selected = i;
                }
                Transition::Stay
            }
            Event::KeyDown(Key::Up) | Event::KeyDown(Key::Down) => {
                self.selected ^= 1;
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) => self.answer(ctx, self.selected),
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let go = if ctx.game.net.room { ROOM } else { LEAVE };
        NetHaltScreen::layout(ctx).draw(ctx, canvas, HEADING, &[ALONE, go], self.selected);
    }
}
