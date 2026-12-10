//! `Map_EdgeScroll` (`0x00432221`), one port. C285.

use l2_view::campaign::Dir;

/// `Map_EdgeScroll` (`0x00432221`): `g_mapScrollDir` (`0x005533A4`) for a pointer, or none.
/// `shown` is the shown columns in `pointer`'s columns (C282), which stand for `DAT_004E65A0`.
/// A `None` pointer is ours: the pointer is outside the window `[D]`. C285.
pub fn dir(pointer: Option<(i32, i32)>, shown: (i32, i32), message_open: bool, campaign_far: bool) -> Option<Dir> {
    if message_open || campaign_far {
        return None;
    }
    let (x, y) = pointer?;
    // `Map_EdgeScroll` (`0x00432221`) 00430000.c:131: `x <= 0`; C282 moves it to the frame's edge.
    let west = x <= shown.0;
    let east = x >= shown.1 - 1;
    let north = y <= 0;
    let south = y >= l2_view::canvas::HEIGHT as i32 - 1;
    ladder(north, east, south, west)
}

/// `g_mapScrollDir` (`0x005533A4`)'s eight values for the edges touched; a corner is a diagonal.
fn ladder(north: bool, east: bool, south: bool, west: bool) -> Option<Dir> {
    match (north, east, south, west) {
        (true, false, false, false) => Some(Dir::N),
        (true, true, false, false) => Some(Dir::NE),
        (false, true, false, false) => Some(Dir::E),
        (false, true, true, false) => Some(Dir::SE),
        (false, false, true, false) => Some(Dir::S),
        (false, false, true, true) => Some(Dir::SW),
        (false, false, false, true) => Some(Dir::W),
        (true, false, false, true) => Some(Dir::NW),
        _ => None,
    }
}

/// [D] ours, #155: W, A, S and D held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PanKeys {
    pub up: bool,
    pub left: bool,
    pub down: bool,
    pub right: bool,
}

impl PanKeys {
    /// [D] ours, #155: `false` for a letter that is not one of the four.
    pub fn hold(&mut self, letter: char, down: bool) -> bool {
        let key = match letter.to_ascii_uppercase() {
            'W' => &mut self.up,
            'A' => &mut self.left,
            'S' => &mut self.down,
            'D' => &mut self.right,
            _ => return false,
        };
        *key = down;
        true
    }
}

/// [D] ours, #155: the held keys as [`dir`]'s direction, under its two refusals. `map_on_top`
/// is the campaign map with nothing over it: every box, menu and text field is a screen above.
/// `[I]` not the chat line: `Chat_Toggle` 0x0043600C opens it on screen 0 and 0x29 (00430000.c:3303-3307), so
/// whoever builds `0x00420316/chat-line` refuses the keys while it is up.
pub fn keys(held: PanKeys, map_on_top: bool, message_open: bool, campaign_far: bool) -> Option<Dir> {
    if !map_on_top || message_open || campaign_far {
        return None;
    }
    // arm: ours/map-wasd-pan key
    ladder(held.up && !held.down, held.right && !held.left, held.down && !held.up, held.left && !held.right)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: i32 = l2_view::canvas::WIDTH as i32;
    const H: i32 = l2_view::canvas::HEIGHT as i32;

    /// Ablation, run: `west` as `x <= 0` and the x -319 row of the wide frame fails.
    #[test]
    fn the_ladder_names_every_edge_of_the_shown_columns() {
        let cases = [
            ((320, 0), Some(Dir::N)),
            ((W - 1, 0), Some(Dir::NE)),
            ((W - 1, 240), Some(Dir::E)),
            ((W - 1, H - 1), Some(Dir::SE)),
            ((320, H - 1), Some(Dir::S)),
            ((0, H - 1), Some(Dir::SW)),
            ((0, 240), Some(Dir::W)),
            ((0, 0), Some(Dir::NW)),
            ((320, 240), None),
            ((1, 1), None),
            ((W - 2, H - 2), None),
        ];
        for (at, want) in cases {
            assert_eq!(dir(Some(at), (0, W), false, false), want, "pointer at {at:?}");
        }
        let wide = (-320, W);
        assert_eq!(dir(Some((-320, 240)), wide, false, false), Some(Dir::W), "x -320");
        assert_eq!(dir(Some((-319, 240)), wide, false, false), None, "x -319");
        assert_eq!(dir(Some((0, 240)), wide, false, false), None, "x 0 of a wide frame");
        assert_eq!(dir(None, (0, W), false, false), None, "no pointer");
    }

    /// Ablation, run: drop `message_open ||` and the message row fails.
    #[test]
    fn a_message_or_the_far_campaign_refuses_the_edge() {
        assert_eq!(dir(Some((0, 240)), (0, W), false, false), Some(Dir::W));
        assert_eq!(dir(Some((0, 240)), (0, W), true, false), None, "g_messageGroup");
        assert_eq!(dir(Some((0, 240)), (0, W), false, true), None, "g_mapZoom == 2");
    }
}
