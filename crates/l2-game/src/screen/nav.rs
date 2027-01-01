//! C469 `[D]` ours: how large the menus and the side panel are, where each stands, and what of its own
//! picture a place in the frame is. The original has the one size [I]. Presentation only: no order carries it.
//! Places are in frame columns from the frame's left edge; the campaign map's own x 0 is `fw - 640`.

use l2_view::campaign::{Around, PANEL_W, PANEL_X};
use l2_view::canvas::{Clip, HEIGHT, WIDTH};
use l2_view::fine::Ratio;
use l2_view::{small, Canvas};

use super::Frame;
use crate::game::{Assets, Game};
use crate::screens::map::{CANVAS_H, TOP_BAR};

/// Added to the y of a place on the map where the original has its bar or side panel, so that no control of
/// theirs answers there. `MapScreen::on_map` takes it off.
pub const UNDER: i32 = 4096;

/// A place on the map, [`UNDER`] taken off it.
pub fn on_the_map(y: i32) -> i32 {
    if y >= UNDER { y - UNDER } else { y }
}

/// Where the original has its panel or its bar.
pub fn on_the_frame(x: i32, y: i32) -> bool {
    x >= PANEL_X || y < TOP_BAR
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nav {
    pub ratio: Ratio,
    pub menus: bool,
    pub panel: bool,
    fw: i32,
}

/// A picture's pixel `(x, y)` is at `(x + dx, y + dy)` of the small plane, or of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub small: bool,
    pub dx: i32,
    pub dy: i32,
}

impl Nav {
    pub fn of(game: &Game, assets: &Assets) -> Nav {
        let ratio = Ratio::zoomed(assets.window_scale);
        let can = Ratio::zooms(assets.window_scale);
        let p = &game.prefs;
        Nav { ratio, menus: can && p.menus_small(assets.window_scale), panel: can && p.small_panel, fw: assets.frame_w }
    }

    /// Something is small, so nothing stands where the original has it.
    pub fn any(&self) -> bool {
        self.menus || self.panel
    }

    fn plane_w(&self) -> i32 {
        small::plane_size(self.ratio, self.fw as usize, HEIGHT).0
    }

    /// The frame's rows the bar covers; a part-row is the map's too.
    pub fn bar_h(&self) -> i32 {
        if self.menus { self.ratio.to_frame(TOP_BAR) } else { TOP_BAR }
    }

    /// The small plane's first row under the bar.
    fn plane_top(&self) -> i32 {
        if self.menus { TOP_BAR } else { self.ratio.to_plane(TOP_BAR) }
    }

    pub fn panel_place(&self) -> Place {
        match self.panel {
            true => {
                Place { small: true, dx: Frame::wide_origin(self.plane_w()), dy: self.plane_top() - TOP_BAR }
            }
            false => Place { small: false, dx: Frame::wide_origin(self.fw), dy: self.bar_h() - TOP_BAR },
        }
    }

    /// The side panel in the frame.
    fn panel_in_frame(&self) -> Clip {
        let p = self.panel_place();
        let (x, y, r, b) = (PANEL_X + p.dx, TOP_BAR + p.dy, WIDTH as i32 + p.dx, CANVAS_H + p.dy);
        match p.small {
            true => Clip::new(self.fw - self.ratio.to_frame_up(PANEL_W), self.ratio.to_frame(y), self.fw, self.ratio.to_frame_up(b)),
            false => Clip::new(x, y, r, b),
        }
    }

    /// What the map's view keeps clear of, in the map's own columns.
    pub fn around(&self) -> Around {
        if !self.any() {
            return Around::ORIGINAL;
        }
        // `Map_SetZoom` (`0x00451FCC`) sets 480 columns, two of them under the panel [V].
        let east = self.panel_in_frame().x0 - Frame::wide_origin(self.fw) + Around::ORIGINAL.east - PANEL_X;
        Around { top: self.bar_h(), east, edge: WIDTH as i32 }
    }

    /// The bar, and a menu hanging from it: both lay their words from the frame's left edge.
    pub fn bar_art(&self) -> Canvas {
        let w = if self.menus { self.plane_w() } else { self.fw };
        Canvas { origin: Frame::wide_origin(w), ..Canvas::noting(w as usize, 2 * TOP_BAR as usize) }
    }

    pub fn bar_place(&self, art: &Canvas) -> Place {
        Place { small: self.menus, dx: art.origin, dy: 0 }
    }

    /// A menu's own picture, in the columns [`crate::screens::menubar::titles`] counts.
    pub fn menu_art(&self) -> Canvas {
        Canvas { origin: Frame::wide_origin(self.fw), ..Canvas::noting(self.fw as usize, HEIGHT) }
    }

    pub fn menu_place(&self) -> Place {
        Place { small: self.menus, dx: Frame::wide_origin(self.fw), dy: 0 }
    }

    /// A small box `round` its picture, in the middle of the map: from the frame's left edge to the panel
    /// and from the bar to the foot.
    pub fn box_place(&self, round: Clip) -> Place {
        let r = self.ratio;
        let right = if self.panel { self.plane_w() - PANEL_W } else { r.to_plane(self.panel_in_frame().x0) };
        let top = self.plane_top();
        let foot = r.to_plane(CANVAS_H);
        let middle = |from: i32, to: i32, size: i32| (from + (to - from - size) / 2).max(from);
        Place {
            small: true,
            dx: middle(0, right, round.width()) - round.x0,
            dy: middle(top, foot, round.height()) - round.y0,
        }
    }

    pub fn stamp(&self, canvas: &mut Canvas, art: &Canvas, at: Place) {
        let Some(round) = art.drawn_box() else { return };
        let to = (round.x0 + at.dx, round.y0 + at.dy);
        match at.small {
            true => canvas.small_stamp(self.ratio, art, round, to),
            false => {
                let was = (std::mem::take(&mut canvas.origin), std::mem::take(&mut canvas.origin_y));
                canvas.stamp(art, round, to);
                (canvas.origin, canvas.origin_y) = was;
            }
        }
    }

    /// `draw`n in the original's place for it, where the side panel is now.
    pub fn on_the_panel(&self, canvas: &mut Canvas, draw: impl FnOnce(&mut Canvas)) {
        let at = self.panel_place();
        if at.small {
            let mut art = Canvas::noting(WIDTH, HEIGHT);
            draw(&mut art);
            return self.stamp(canvas, &art, at);
        }
        // Straight on the frame, which holds C259's sharp text.
        let was = (std::mem::replace(&mut canvas.origin, at.dx), std::mem::replace(&mut canvas.origin_y, at.dy));
        draw(canvas);
        (canvas.origin, canvas.origin_y) = was;
    }

    /// The pixel of a picture at `at` under the frame's `(x, y)`.
    pub fn within(&self, at: Place, x: i32, y: i32) -> (i32, i32) {
        let (px, py) = if at.small {
            // Flush right, as `small::plane_size`'s phase lays it.
            (self.plane_w() - self.ratio.to_plane_up(self.fw - x), self.ratio.to_plane(y))
        } else {
            (x, y)
        };
        (px - at.dx, py - at.dy)
    }

    /// The side panel's own place under the frame's `(x, y)`, if that is on it.
    pub fn on_panel(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let (px, py) = self.within(self.panel_place(), x, y);
        (px >= PANEL_X && (TOP_BAR..CANVAS_H).contains(&py)).then_some((px, py))
    }

    /// The bar's own place: its left half keeps to the frame's left edge with the menus' words, its right half to
    /// the right edge, and the stretch between is the bar's empty middle.
    fn on_bar(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let half = WIDTH as i32 / 2;
        let (left, row) = self.within(self.menu_place(), x, y);
        if row >= TOP_BAR {
            return None;
        }
        if left + Frame::wide_origin(self.fw) < half {
            return Some((left, row));
        }
        let wide = if self.menus { self.plane_w() } else { self.fw };
        let right = Place { dx: Frame::wide_origin(wide), ..self.menu_place() };
        Some((self.within(right, x, y).0.max(half), row))
    }

    /// The campaign map screen's own place: on its bar, on its panel, or on the map.
    pub fn for_map(&self, x: i32, y: i32) -> (i32, i32) {
        if let Some(at) = self.on_bar(x, y).or_else(|| self.on_panel(x, y)) {
            return at;
        }
        let x = x - Frame::wide_origin(self.fw);
        if on_the_frame(x, y) { (x, y + UNDER) } else { (x, y) }
    }

    /// A box's own place. Outside it the panel and the bar are where the original has them, and a place on the
    /// map never reads as either: it is held to the near side of them.
    pub fn for_box(&self, at: Place, round: Clip, x: i32, y: i32) -> (i32, i32) {
        let (px, py) = self.within(at, x, y);
        if round.contains(px, py) {
            return (px, py);
        }
        if let Some(at) = self.on_bar(x, y).or_else(|| self.on_panel(x, y)) {
            return at;
        }
        (px.min((PANEL_X - 1).max(round.x1 - 1)), py.max(TOP_BAR.min(round.y0)))
    }
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
