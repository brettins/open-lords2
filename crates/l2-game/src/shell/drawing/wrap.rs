use super::*;
use l2_view::Canvas;

/// Room above a line for an accent.
const ACCENT: i32 = 4;

impl<'a> Pen<'a> {
    /// `FUN_0040328E(group, index, x, y, width, …)` (`0x0040328E`): one `L2.eng`
    /// string wrapped by [`crate::message::break_lines`], a line per
    /// `y += 0x10` (`0x18` in `g_fontHeading`). [V] Returns the height painted.
    pub fn body_wrapped(&self, canvas: &mut Canvas, x: i32, y: i32, width: i32, s: &str, colour: u8) -> i32 {
        l2_net::trace_leaf!("text", 0x0040328E, "FUN_0040328E", s = s, x = x, y = y, width = width; {
            self.lines(canvas, x, y, &self.wrap(s, width), colour) })
    }

    /// `FUN_0040352F(buffer, x, y, width, font, colour)` (`0x0040352F`): a raw
    /// buffer, whose wrapped lines keep their leading spaces. [V]
    pub fn buffer_wrapped(&self, canvas: &mut Canvas, x: i32, y: i32, width: i32, s: &str, colour: u8) -> i32 {
        l2_net::trace_leaf!("text", 0x0040352F, "FUN_0040352F", s = s, x = x, y = y, width = width; {
            self.lines(canvas, x, y, &self.wrap_buffer(s, width), colour) })
    }

    pub fn wrapped_height(&self, s: &str, width: i32) -> i32 {
        self.line_step() * self.wrap(s, width).len() as i32
    }

    pub fn line_step(&self) -> i32 {
        self.assets.body.as_ref().map_or(16, |f| f.line)
    }

    /// `[D]` ours, C359: `Fnt_8.pl8` (`g_font8`), the game's plainest face, at twice its 8 pixels,
    /// cut to `width`: a name from the wire (`l2_net::MAX_NAME`) may pass the lobby field's.
    pub fn eight_doubled(&self, canvas: &mut Canvas, x: i32, y: i32, s: &str, width: i32, colour: u8) {
        let mut s = s;
        while 2 * self.width_in(Face::Eight, s) > width {
            s = &s[..s.char_indices().next_back().map_or(0, |(i, _)| i)];
        }
        let (w, h) = (self.width_in(Face::Eight, s).max(0) as usize + 8, 16);
        let mut small = Canvas::new(w, h);
        self.flat().text_in(Face::Eight, &mut small, 0, ACCENT, s, 1);
        for (i, _) in small.pixels.iter().enumerate().filter(|(_, &p)| p != 0) {
            let (px, py) = ((i % w) as i32, (i / w) as i32 - ACCENT);
            canvas.fill_rect(x + 2 * px, y + 2 * py, 2, 2, colour);
        }
    }

    fn lines(&self, canvas: &mut Canvas, x: i32, y: i32, lines: &[String], colour: u8) -> i32 {
        let step = self.line_step();
        let mut line = y;
        for text in lines {
            self.body(canvas, x, line, text, colour);
            line += step;
        }
        line - y
    }

    /// `FUN_004015B9` (`0x004015B9`): a glyph's frame width plus one, 4 for a space.
    fn glyph(&self, c: char) -> i32 {
        self.width_in(Face::Body, c.encode_utf8(&mut [0; 4]))
    }

    pub fn wrap(&self, s: &str, width: i32) -> Vec<String> {
        self.wrap_in(Face::Body, s, width)
    }

    pub fn wrap_buffer(&self, s: &str, width: i32) -> Vec<String> {
        crate::message::break_buffer(s, width, |c| self.glyph(c))
    }
}
