//! C469 `[D]` ours: the boxes over the campaign map where [`Nav`] has something small, each drawn on a canvas
//! of its own and put in its place, and the pointer mapped back to each screen's own coordinates.

use super::super::nav::{Nav, Place};
use super::super::*;
use crate::game::{Assets, Game};
use crate::input::Event;
use l2_view::canvas::{Clip, HEIGHT, WIDTH};
use l2_view::Canvas;

type Placed = (ScreenId, Place, Clip);

/// A box's screen, its place and its picture's edges; the sizes they were placed for; and the boxes before them.
#[derive(Debug, Default)]
pub(crate) struct Boxes(Vec<Placed>, Option<Nav>, Vec<Placed>);

impl Boxes {
    /// None placed yet for `nav`. C469: a box that is open stays where it is when the side panel alone changes.
    pub(super) fn restart(&mut self, nav: Option<Nav>) {
        let stay = self.1.zip(nav).is_some_and(|(was, now)| was.but_for_the_panel(&now));
        let before = std::mem::take(&mut self.0);
        *self = Boxes(vec![], nav, if stay { before } else { vec![] });
    }

    #[cfg(test)]
    pub(crate) fn only(&self) -> Option<&Placed> {
        self.0.first().filter(|_| self.0.len() == 1)
    }
}

/// C469: these keep the frame's size under small menus: a film and its window, which darken the frame round
/// them, and the bugs page, already drawn at the plane's own size (C444).
fn stays_full(id: ScreenId) -> bool {
    matches!(id, ScreenId::Movie(..) | ScreenId::Options(crate::screens::options::Page::Quirks))
}

impl Machine {
    /// C469: the sizes, where the campaign map is the page that shows and one of them is small.
    pub(crate) fn nav(&self, game: &Game, assets: &Assets) -> Option<Nav> {
        let map = self.stack.get(self.base()).is_some_and(|s| s.id() == ScreenId::Campaign);
        Some(Nav::of(game, assets)).filter(|n| map && n.any())
    }

    /// A frame's place as the campaign map has it ([`Nav::for_map`]), or `origin` columns in.
    pub(super) fn map_place(&self, (x, y): (i32, i32), origin: i32, ctx: &Ctx) -> (i32, i32) {
        self.nav(ctx.game, ctx.assets).map_or((x - origin, y), |nav| nav.for_map(x, y))
    }

    fn on_the_frame(&self, i: usize, game: &Game) -> bool {
        let id = self.stack[i].id();
        // C284: the "switched off" label stands by the press it answers.
        let label = game.messages.open().is_some_and(|r| r.category == crate::message::category::TIP);
        stays_full(id) || id == ScreenId::Message && label
    }

    pub(super) fn draw_box(&mut self, nav: &Nav, i: usize, origin: i32, ctx: &Ctx, canvas: &mut Canvas) {
        nav.on_the_panel(canvas, |c| self.stack[i].draw_on_panel(ctx, c));
        if self.on_the_frame(i, ctx.game) {
            return self.stack[i].draw(ctx, canvas);
        }
        let (art, place, round) = self.box_art(nav, i, origin, ctx);
        if place.small {
            nav.stamp(canvas, &art, place);
        } else {
            self.stack[i].draw(ctx, canvas);
        }
        self.boxes.0.push((self.stack[i].id(), place, round));
    }

    fn box_art(&mut self, nav: &Nav, i: usize, origin: i32, ctx: &Ctx) -> (Canvas, Place, Clip) {
        let id = self.stack[i].id();
        let menu = matches!(id, ScreenId::MenuBar(_));
        let mut art = if menu { nav.menu_art() } else { Canvas::noting(WIDTH, HEIGHT) };
        self.stack[i].draw(ctx, &mut art);
        let round = art.drawn_box().unwrap_or(Clip::new(0, 0, 0, 0));
        // C296: a job's box sits on the village it was opened from.
        let village = self.boxes.0.last().filter(|b| matches!((b.0, id), (ScreenId::Village(_), ScreenId::Job(..))));
        let place = match village {
            Some(under) => under.1,
            None if menu => nav.menu_place(),
            None if nav.menus => match self.boxes.2.iter().find(|b| b.0 == id && b.2 == round) {
                Some(open) => open.1,
                None => nav.box_place(round),
            },
            None => Place { small: false, dx: origin, dy: self.stack[i].origin_y() },
        };
        (art, place, round)
    }

    /// Where the boxes stand, if the pointer comes before a draw of them.
    fn place_boxes(&mut self, nav: &Nav, placed: &Placement, ctx: &Ctx) {
        let base = self.base();
        let over: Vec<usize> = (base + 1..self.stack.len()).filter(|&i| !self.on_the_frame(i, ctx.game)).collect();
        if self.boxes.1 == Some(*nav) && over.iter().map(|&i| self.stack[i].id()).eq(self.boxes.0.iter().map(|b| b.0)) {
            return;
        }
        self.boxes.restart(Some(*nav));
        for i in over {
            let (_, place, round) = self.box_art(nav, i, placed.origins[i], ctx);
            self.boxes.0.push((self.stack[i].id(), place, round));
        }
    }

    /// `event` with its pointer where the screen at `depth` has what the player sees under it.
    pub(super) fn seen_by(&mut self, depth: usize, event: Event, placed: &Placement, ctx: &Ctx) -> Event {
        let (ox, oy) = (placed.origins[depth], self.stack[depth].origin_y());
        let Some(nav) = self.nav(ctx.game, ctx.assets) else {
            return event.map_at(|x, y| (x - ox, y - oy));
        };
        if self.stack[depth].id() == ScreenId::Campaign {
            return event.map_at(|x, y| nav.for_map(x, y));
        }
        if depth < self.base() || self.on_the_frame(depth, ctx.game) {
            return event.map_at(|x, y| nav.on_panel(x, y).unwrap_or((x - ox, y - oy)));
        }
        self.place_boxes(&nav, placed, ctx);
        let id = self.stack[depth].id();
        let Some(&(_, place, round)) = self.boxes.0.iter().find(|b| b.0 == id) else { return event };
        event.map_at(|x, y| nav.for_box(place, round, x, y))
    }
}
