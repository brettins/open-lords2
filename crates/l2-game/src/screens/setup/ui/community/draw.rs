//! Same 640 x 480 coordinate space, Custom.256, panel tiles and selection
//! colours as the scenario list. Measure with the installed proportional font.
use super::*;
use crate::shell::font::{DISABLED, HIGHLIGHT, TEXT};

const DETAIL_X: i32 = 327;
const DETAIL_W: i32 = 259;

pub(in super::super) fn fit(pen: &Pen, face: Face, text: &str, width: i32) -> String {
    if pen.width_in(face, text) <= width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut remaining = width - pen.width_in(face, "...");
    for c in text.chars() {
        remaining -= pen.width_in(face, c.encode_utf8(&mut [0; 4]));
        if remaining < 0 {
            break;
        }
        out.push(c);
    }
    out.push_str("...");
    out
}

fn button(canvas: &mut Canvas, pen: &Pen, r: Rect, text: &str, lit: bool, enabled: bool) {
    shell::button_recess(canvas, r.x, r.y, r.w, r.h);
    if enabled && lit {
        pen.outline(canvas, r.x + 2, r.y + 2, r.w - 4, r.h - 4, HIGHLIGHT);
    }
    let ink = if !enabled {
        DISABLED
    } else if lit {
        HIGHLIGHT
    } else {
        TEXT
    };
    pen.body_centred(canvas, r.x, r.y + (r.h - 16) / 2, r.w, text, ink);
}

impl Browser {
    fn over(&self, r: Rect) -> bool {
        self.pointer.is_some_and(|(x, y)| r.contains(x, y))
    }

    pub(crate) fn paint(&self, canvas: &mut Canvas, pen: &Pen, head: &Pen) {
        if self.view == View::Choose {
            pen.window(canvas, 128, 120, 24, 15, shell::BOX_SET);
            head.heading_centred(canvas, 128, 144, 384, "Import a map", TEXT);
            for (i, (r, label)) in
                [(FILE, "From a file"), (ONLINE, "Community maps"), (CANCEL, "Cancel")].into_iter().enumerate()
            {
                button(canvas, pen, r, label, self.choice == i, true);
            }
            return;
        }

        pen.window(canvas, 32, 32, 36, 26, shell::BOX_SET);
        head.heading_centred(canvas, 32, 51, 576, "Community maps", TEXT);
        shell::inset_rect(canvas, 54, 86, 532, 2);
        let busy = matches!(self.view, View::Loading | View::Downloading | View::Installing);
        if self.list.maps.is_empty() {
            let message = match self.view {
                View::Loading => "Loading maps...",
                View::Offline => "Could not reach the map catalogue.",
                _ => "No maps on this page.",
            };
            pen.body_centred(canvas, 52, 209, 536, message, TEXT);
        } else {
            self.paint_list(canvas, pen);
            self.paint_detail(canvas, pen);
        }
        let page = (self.offset + self.top()) / ROWS + 1;
        if page > 1 || self.can_advance() {
            pen.body_centred(
                canvas,
                PREV.x + PREV.w,
                PREV.y + 7,
                NEXT.x - PREV.x - PREV.w,
                &page.to_string(),
                TEXT,
            );
            button(canvas, pen, PREV, "Prev", self.over(PREV), !busy && page > 1);
            button(canvas, pen, NEXT, "Next", self.over(NEXT), !busy && self.can_advance());
        } else if let Some(entry) = self.list.maps.get(self.selected) {
            let count =
                if entry.downloads == 1 { "1 download".into() } else { format!("{} downloads", entry.downloads) };
            pen.body_centred(canvas, LIST.x, PREV.y + 7, LIST.w, &count, TEXT);
        }
        button(canvas, pen, BACK, "Back", self.over(BACK), self.view != View::Installing);
        let action = match self.view {
            View::Failed | View::Offline => "Retry",
            View::Loading => "Loading...",
            View::Downloading => "Getting map...",
            View::Installing => "Installing...",
            _ if self.list.maps.is_empty() => "Refresh",
            _ => "Download",
        };
        button(canvas, pen, GET, action, self.over(GET), !busy);
        let note = if self.view == View::Failed {
            "Map unavailable or invalid. Please try again."
        } else {
            "Lord Editor   -   lord-editor.200.work"
        };
        let x = (640 - pen.width_in(Face::Small, note)) / 2;
        pen.text_in(Face::Small, canvas, x, 418, note, if self.view == View::Failed { HIGHLIGHT } else { TEXT });
    }

    fn paint_list(&self, canvas: &mut Canvas, pen: &Pen) {
        pen.inset(canvas, Rect::new(LIST.x - 2, LIST.y - 2, LIST.w + 4, LIST.h + 4));
        canvas.fill_rect(LIST.x, LIST.y, LIST.w, LIST.h, DISABLED);
        for (row, entry) in self.list.maps.iter().skip(self.top()).take(ROWS).enumerate() {
            let y = LIST.y + row as i32 * ROW_H;
            let chosen = self.top() + row == self.selected;
            let rect = Rect::new(LIST.x, y, LIST.w, ROW_H);
            if chosen {
                canvas.fill_rect(rect.x, y, rect.w, ROW_H, TEXT);
            }
            let ink = if chosen {
                DISABLED
            } else if self.over(rect) {
                HIGHLIGHT
            } else {
                TEXT
            };
            let name = fit(pen, Face::Body, &entry.title, LIST.w - 16);
            pen.body(canvas, LIST.x + 8, y + 2, &name, ink);
        }
    }

    fn paint_detail(&self, canvas: &mut Canvas, pen: &Pen) {
        let Some(entry) = self.list.maps.get(self.selected) else { return };
        let x = DETAIL_X + (DETAIL_W - catalog::WIDTH as i32) / 2;
        pen.inset(canvas, Rect::new(x - 2, 98, catalog::WIDTH as i32 + 4, catalog::HEIGHT as i32 + 4));
        if let Some(pixels) = &self.preview {
            canvas.blit_raster(pixels, catalog::WIDTH, x, 100, 1);
        } else {
            let text = if self.preview_failed { "No preview" } else { "..." };
            pen.body_centred(canvas, x, 153, catalog::WIDTH as i32, text, TEXT);
        }
        let title = fit(pen, Face::Body, &entry.title, DETAIL_W);
        pen.body_centred(canvas, DETAIL_X, 232, DETAIL_W, &title, HIGHLIGHT);
        let author = fit(pen, Face::Small, &format!("by {}", entry.author.name), DETAIL_W);
        let players = if entry.players == 1 { "1 player".into() } else { format!("{} players", entry.players) };
        let counties =
            if entry.counties == 1 { "1 county".into() } else { format!("{} counties", entry.counties) };
        let info = format!("{players}   /   {counties}");
        let info = fit(pen, Face::Small, &info, DETAIL_W);
        for (y, line) in [(255, author), (274, info)] {
            pen.text_in(
                Face::Small,
                canvas,
                DETAIL_X + (DETAIL_W - pen.width_in(Face::Small, &line)) / 2,
                y,
                &line,
                TEXT,
            );
        }
        let width = DETAIL_X + DETAIL_W - LIST.x;
        shell::inset_rect(canvas, LIST.x, 297, width, 2);
        let lines = pen.wrap_in(Face::Small, &entry.description, width);
        for (i, line) in lines.iter().take(4).enumerate() {
            let mut line = line.clone();
            if i == 3 && lines.len() > 4 {
                line.push_str("...");
            }
            let line = fit(pen, Face::Small, &line, width);
            pen.text_in(Face::Small, canvas, LIST.x, 304 + i as i32 * 17, &line, TEXT);
        }
    }
}
