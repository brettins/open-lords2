//! C410 `[D]` ours, #310: a run of text selected in a field. The original's edit buffer has a caret and
//! no selection (`Edit_Begin` `0x00402009`), so a field that never calls these behaves as it did.

use super::*;

impl TextField {
    /// The field filled and all of it selected, inserting: typing puts new text in its place.
    pub fn seed_selected(&mut self, seed: &str) {
        self.buf = seed.chars().collect();
        self.insert = true;
        self.select_all();
    }

    /// B79 fixed: the seed without the spaces the kept name is padded with, all of it selected.
    pub fn select_seed(&mut self) {
        let seed = self.text();
        self.seed_selected(seed.trim_end());
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.buf.len();
    }

    /// First and one past the last selected character.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?.min(self.buf.len());
        let c = self.caret.min(self.buf.len());
        (a != c).then_some((a.min(c), a.max(c)))
    }

    /// The x of character `i` from the text's own origin.
    pub fn x_of(&self, i: usize, m: &dyn Metrics) -> i32 {
        m.width(&self.buf[..i.min(self.buf.len())])
    }

    /// The text at `(x, y)`, what is selected light on dark.
    pub fn draw_selected(&self, pen: &crate::shell::Pen, canvas: &mut l2_view::Canvas, x: i32, y: i32, m: &dyn Metrics) {
        use crate::shell::font;
        let (from, to) = self.selection().unwrap_or((0, 0));
        let part = |r: core::ops::Range<usize>| self.buf[r].iter().collect::<String>();
        let (a, z) = (x + self.x_of(from, m), x + self.x_of(to, m));
        pen.body(canvas, x, y, &part(0..from), font::TEXT);
        if to > from {
            canvas.fill_rect(a - 1, y - 2, z - a + 2, 18, font::TEXT);
            pen.body(canvas, a, y, &part(from..to), font::DISABLED);
        }
        pen.body(canvas, z, y, &part(to..self.buf.len()), font::TEXT);
    }

    fn at_x(&self, x: i32, m: &dyn Metrics) -> usize {
        (0..self.buf.len()).find(|&i| x < (self.x_of(i, m) + self.x_of(i + 1, m)) / 2).unwrap_or(self.buf.len())
    }

    /// A press in the field puts the caret there; a drag then selects from it.
    pub fn press_at(&mut self, x: i32, m: &dyn Metrics) {
        self.caret = self.at_x(x, m);
        self.anchor = Some(self.caret);
    }

    pub fn drag_to(&mut self, x: i32, m: &dyn Metrics) {
        self.caret = self.at_x(x, m);
    }

    /// Run before a key or a character: it takes the place of what is selected, or ends the selection.
    pub(super) fn selection_takes(&mut self, event: Event, m: &dyn Metrics) -> bool {
        let Some((from, to)) = self.selection() else {
            self.anchor = None;
            return false;
        };
        let whole = (self.buf.clone(), self.caret, self.anchor);
        let cut = |field: &mut TextField| {
            field.buf.drain(from..to);
            field.caret = from;
            field.anchor = None;
            field.clamp(m);
        };
        match event {
            Event::Text(c) => {
                cut(self);
                if !self.type_char(c, m) {
                    (self.buf, self.caret, self.anchor) = whole;
                }
                true
            }
            Event::KeyDown(Key::Backspace | Key::Delete) => {
                cut(self);
                true
            }
            Event::KeyDown(k @ (Key::Left | Key::Right)) => {
                self.caret = if k == Key::Left { from } else { to };
                self.anchor = None;
                true
            }
            Event::KeyDown(Key::Home | Key::End) => {
                self.anchor = None;
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ten;
    impl Metrics for Ten {
        fn advance(&self, _: char) -> i32 {
            10
        }
    }

    fn field(s: &str) -> TextField {
        let mut f = TextField::begin("", 64, 200, Kind::Filename);
        f.seed_selected(s);
        f
    }

    /// Ablation: return `false` first in `selection_takes`, or leave `insert` off in `seed_selected`.
    #[test]
    fn typing_replaces_what_is_selected_then_inserts() {
        let mut f = field("york");
        f.event(Event::Text('a'), &Ten);
        f.event(Event::Text('c'), &Ten);
        f.event(Event::KeyDown(Key::Left), &Ten);
        f.event(Event::Text('b'), &Ten);
        assert_eq!(f.text(), "abc");
    }

    /// Ablation: drop the restore of `whole`.
    #[test]
    fn a_refused_character_leaves_the_selection() {
        let mut f = field("york");
        f.event(Event::Text('?'), &Ten);
        assert_eq!((f.text().as_str(), f.selection()), ("york", Some((0, 4))));
    }

    /// Ablation: set `anchor` in `drag_to`.
    #[test]
    fn a_drag_selects_and_backspace_removes_it() {
        let mut f = field("before york");
        f.press_at(0, &Ten);
        f.drag_to(71, &Ten);
        assert_eq!(f.selection(), Some((0, 7)));
        f.event(Event::KeyDown(Key::Backspace), &Ten);
        assert_eq!(f.text(), "york");
    }
}
