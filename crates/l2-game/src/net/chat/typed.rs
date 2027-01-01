//! `[D]` C472: the typed line over several rows. `Edit_Insert` (`0x00401D26`) takes nothing past its one row. [V]

use crate::text::Metrics;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub rows: Vec<String>,
    /// The caret's row, and its x in that row.
    pub caret: (usize, i32),
}

/// Broken after a space, or inside a word wider than `width`. Every character typed stays, for the caret to step
/// over: `message::break_lines` drops the spaces at a break. A space past the edge stays on its row.
pub fn typed_rows(m: &dyn Metrics, text: &str, caret: usize, width: i32) -> Typed {
    let text: Vec<char> = text.chars().collect();
    let (mut starts, mut word, mut x) = (vec![0], 0, 0);
    for (i, &c) in text.iter().enumerate() {
        let w = m.advance(c);
        if c == ' ' {
            word = i + 1;
        } else if x + w > width && i > starts[starts.len() - 1] {
            let at = if word > starts[starts.len() - 1] { word } else { i };
            starts.push(at);
            x = m.width(&text[at..i]);
        }
        x += w;
    }
    let row = starts.iter().rposition(|&s| s <= caret).unwrap_or(0);
    let end = |r: usize| starts.get(r + 1).copied().unwrap_or(text.len());
    let rows = (0..starts.len()).map(|r| text[starts[r]..end(r)].iter().collect()).collect();
    let x = m.width(&text[starts[row]..caret.min(text.len())]).min(width);
    Typed { rows, caret: (row, x) }
}
