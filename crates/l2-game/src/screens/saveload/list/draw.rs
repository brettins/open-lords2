//! C410: the box drawn, on the scroll in a game and on `FUN_004148E4`'s stone from the opening menus.

use l2_view::chrome::{self, system, MinimapTint};
use l2_view::Canvas;

use super::*;
use crate::input::Rect;
use crate::screens::saveload::{Status, ERROR_INDEX, FRONT_END_SYSTEM, GROUP, NETWORK_LINES};
use crate::shell::{self, font, Face, Pen};

/// `L2.eng` 40/5, *"Loading a game."*, `FUN_0041EF42`'s argument. [V]
const MENU_HEADING: usize = 5;

impl Ask {
    /// [D] ours, in the nouns of 40/0 and 40/5; the original deletes no save and replaces one unasked.
    pub fn question(self, place: Place) -> String {
        let what = match place {
            Place::Game => "conquest",
            Place::Menu => "game",
        };
        match self {
            Ask::Delete(_) => format!("Delete this {what}?"),
            Ask::Replace(_) => format!("Save over this {what}?"),
        }
    }
}

/// `s`, cut to `width` with three dots.
pub(super) fn fit(pen: &Pen, face: Face, s: &str, width: i32) -> String {
    if pen.width_in(face, s) <= width {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while chars.pop().is_some() {
        let cut = format!("{}...", chars.iter().collect::<String>().trim_end());
        if pen.width_in(face, &cut) <= width {
            return cut;
        }
    }
    String::new()
}

impl SaveList {
    fn pen<'a>(&self, ctx: &'a Ctx) -> Pen<'a> {
        let shadow = match self.place {
            Place::Game => font::SHADOW,
            Place::Menu => font::SHADOW_GATEWAY,
        };
        Pen { assets: &ctx.assets.shell, ink: &ctx.assets.ink, chrome: ctx.assets.chrome.as_ref(), shadow: Some(shadow), caps: None }
    }

    fn window(&self, pen: &Pen, canvas: &mut Canvas, (x, y, cols, rows): (i32, i32, i32, i32)) {
        match self.place {
            Place::Game => pen.window(canvas, x, y, cols, rows, 0),
            // `FUN_00409346(.., 0x60, 10, 0x1C, 0x15)` over `panels2`. [V]
            Place::Menu => pen.window_from(canvas, shell::WINDOW_SHEET, x, y, cols, rows),
        }
    }

    /// `Widget_Draw` `0x0040CFD2`; the front end's `g_systemSheet` is `System2.pl8`. [V]
    fn widget(&self, ctx: &Ctx, canvas: &mut Canvas, r: Rect, frame: usize) {
        let drawn = match self.place {
            Place::Menu => {
                let f = ctx.assets.shell.sheet(FRONT_END_SYSTEM).and_then(|s| s.frame(frame));
                f.map(|f| canvas.blit(&f, r.x, r.y)).is_some()
            }
            Place::Game => ctx.assets.chrome.as_ref().is_some_and(|c| c.draw_system(canvas, frame, r.x, r.y)),
        };
        if !drawn {
            shell::button_recess(canvas, r.x, r.y, r.w, r.h);
        }
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas, status: &Status) {
        let pen = self.pen(ctx);
        self.window(&pen, canvas, BOX);
        let heading = match self.place {
            Place::Game => self.mode.heading_index(),
            Place::Menu => MENU_HEADING,
        };
        pen.heading(canvas, HEAD.0, HEAD.1, &pen.assets.text(GROUP, heading).to_string(), font::TEXT);
        if self.mode == Mode::Save {
            self.draw_name(ctx, canvas, &pen);
        }
        self.draw_list(ctx, canvas, &pen);
        self.draw_side(canvas, &pen);
        // The question has hands of its own.
        if self.ask.is_none() {
            if self.can_go() {
                self.widget(ctx, canvas, YES, system::THUMB_UP + usize::from(self.press.is_pressed(0)));
            }
            self.widget(ctx, canvas, NO, system::THUMB_DOWN + usize::from(self.press.is_pressed(1)));
        }
        match status {
            Status::Idle => {}
            Status::Working => {
                pen.eng(canvas, GROUP, self.mode.working_index(), STATUS.0, STATUS.1, font::TEXT);
            }
            Status::NetworkGame => {
                pen.body(canvas, STATUS.0, STATUS.1, NETWORK_LINES[0], font::TEXT);
            }
            Status::Failed(_) | Status::Mismatch { .. } => {
                pen.eng(canvas, GROUP, ERROR_INDEX, STATUS.0, STATUS.1, font::TEXT);
            }
        }
        if let Some(ask) = self.ask {
            self.draw_ask(ctx, canvas, &pen, ask);
        }
    }

    fn draw_name(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let b = NAME_BOX;
        pen.outline(canvas, b.x, b.y, b.w, b.h, font::TEXT);
        let (x, y) = (b.x + EDGE + PAD, b.y + 5);
        let m = crate::text::FontMetrics::of(&ctx.assets.shell);
        // An old save's name can be wider than the box: shown cut, and whole in the file's name.
        let whole = self.name.text();
        if pen.body_width(&whole) > NAME_PIXELS {
            canvas.fill_rect(b.x + EDGE, b.y + EDGE, b.w - 2 * EDGE, b.h - 2 * EDGE, font::TEXT);
            pen.body(canvas, x, y, &fit(pen, Face::Body, &whole, NAME_PIXELS), font::DISABLED);
            return;
        }
        let text: Vec<char> = whole.chars().collect();
        let (from, to) = self.name.selection().unwrap_or((0, 0));
        let part = |r: core::ops::Range<usize>| text[r].iter().collect::<String>();
        let (a, z) = (x + self.name.x_of(from, &m), x + self.name.x_of(to, &m));
        pen.body(canvas, x, y, &part(0..from), font::TEXT);
        if to > from {
            canvas.fill_rect(a - 1, b.y + 3, z - a + 2, b.h - 6, font::TEXT);
            pen.body(canvas, a, y, &part(from..to), font::DISABLED);
        }
        pen.body(canvas, z, y, &part(to..text.len()), font::TEXT);
        if self.ask.is_none() {
            self.name.draw_caret(canvas, x + 1, y, font::TEXT, &m);
        }
    }

    fn draw_row(&self, canvas: &mut Canvas, pen: &Pen, r: Rect, row: &Row, ink: u8, bin: bool) {
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        // Every row keeps the bin's room, so a name does not change as the pointer passes.
        pen.body(canvas, x, r.y + 2, &fit(pen, Face::Body, &row.entry.name, w - art::BIN_W - 6), ink);
        if bin {
            art::bin(canvas, x + w - art::BIN_W, r.y + 3, ink);
        }
        let date = when::text(row.saved, self.now);
        let dw = pen.width_in(Face::Eight, &date);
        let small = pen.flat();
        small.text_in(Face::Eight, canvas, x + w - dw, r.y + 19, &date, ink);
        let what = match &row.facts {
            Facts::Unread => String::new(),
            Facts::Known(k) => k.row_text(),
            Facts::Bad(why) => why.text(),
        };
        small.text_in(Face::Eight, canvas, x, r.y + 19, &fit(pen, Face::Eight, &what, w - dw - 8), ink);
    }

    fn draw_list(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let l = list_box(self.mode);
        pen.outline(canvas, l.x, l.y, l.w, l.h, font::TEXT);
        if self.rows.is_empty() {
            pen.body_centred(canvas, l.x, l.y + l.h / 2 - 8, l.w, "No saved games", font::TEXT);
        }
        for (n, row) in self.rows.iter().enumerate().skip(self.top).take(self.page()) {
            let r = row_box(self.mode, n - self.top);
            if self.ask.is_some() && under_ask(r) {
                continue;
            }
            let lit = self.selected == Some(n);
            if lit {
                canvas.fill_rect(r.x, r.y, r.w, r.h, font::TEXT);
            }
            let bin = lit || self.pointed == Some(n);
            self.draw_row(canvas, pen, r, row, if lit { font::DISABLED } else { font::TEXT }, bin);
        }
        if self.max_top() > 0 {
            let down = |i| usize::from(self.ask.is_none() && self.press.is_pressed(i));
            self.widget(ctx, canvas, up_box(self.mode), system::SCROLL_UP + down(2));
            self.widget(ctx, canvas, down_box(), system::SCROLL_DOWN + down(3));
            let (r, g) = (rail_box(self.mode), grip_box(self.mode, self.top, self.rows.len()));
            pen.outline(canvas, r.x, r.y, r.w, r.h, font::TEXT);
            canvas.fill_rect(g.x, g.y, g.w, g.h, font::TEXT);
        }
    }

    fn draw_side(&self, canvas: &mut Canvas, pen: &Pen) {
        let row = self.selected.and_then(|i| self.rows.get(i));
        let facts = match row {
            Some(r) => &r.facts,
            None => &self.here,
        };
        let wide = SIDE_R - SIDE_X;
        let mut y = SIDE_NAME_Y;
        if let Some(r) = row {
            // The list cuts a long name; here it is whole. `Ui_DrawText` (`0x00402637`) shows `_` as a space.
            for line in pen.wrap(&r.entry.name.replace('_', " "), wide).iter().take(NAME_LINES) {
                pen.body(canvas, SIDE_X, y, &fit(pen, Face::Body, line, wide), font::TEXT);
                y += NAME_STEP;
            }
            y += FACTS_GAP;
        }
        let mut lines = match facts {
            Facts::Unread => return,
            Facts::Known(k) => {
                if !k.skirmish {
                    draw_map(canvas, pen, k);
                }
                k.lines()
            }
            Facts::Bad(why) => vec!["Cannot be loaded".into(), why.text()],
        };
        if let Some(r) = row {
            let t = when::text(r.saved, self.now);
            lines.push(format!("Saved {}", t.replace("Today", "today").replace("Yesterday", "yesterday")));
        }
        for (i, line) in lines.iter().enumerate() {
            pen.flat().text_in(Face::Eight, canvas, SIDE_X, y + FACT_STEP * i as i32, &fit(pen, Face::Eight, line, wide), font::TEXT);
        }
    }

    fn draw_ask(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen, ask: Ask) {
        self.window(pen, canvas, ASK_BOX);
        pen.body_centred(canvas, ASK_BOX.0, ASK_BOX.1 + 22, ASK_BOX.2 * 16, &ask.question(self.place), font::TEXT);
        if let Some(row) = self.rows.get(ask.row()) {
            self.draw_row(canvas, pen, Rect::new(ASK_ROW.0, ASK_ROW.1, LIST_W, ROW), row, font::TEXT, false);
        }
        self.widget(ctx, canvas, ASK_YES, system::THUMB_UP + usize::from(self.press.is_pressed(0)));
        self.widget(ctx, canvas, ASK_NO, system::THUMB_DOWN + usize::from(self.press.is_pressed(1)));
    }
}

/// The map under `Minimap_DrawOverlay`'s ramp (`0x00410CBD`), each lord's number on its counties and in its key.
fn draw_map(canvas: &mut Canvas, pen: &Pen, k: &Known) {
    let Some(m) = &k.minimap else { return };
    let owner = |c: u8| k.owner.get(c as usize).copied().unwrap_or(0);
    let tint = |c: u8| k.tint(owner(c));
    chrome::draw_minimap_at(canvas, m, MAP, 0, &MinimapTint::Owner(&tint));
    for &(county, (x, y)) in &k.marks {
        if let Some(n) = k.number(owner(county)) {
            art::digit(canvas, MAP.0 + x, MAP.1 + y, n, font::DISABLED, font::TEXT);
        }
    }
    for (i, l) in k.lords.iter().enumerate() {
        let (x, y) = (KEY.0, KEY.1 + KEY_STEP * i as i32);
        canvas.fill_rect(x, y, 11, 11, chrome::MINIMAP_REALM_RAMP[l.colour as usize][1]);
        pen.outline(canvas, x, y, 11, 11, font::TEXT);
        art::digit(canvas, x + 5, y + 5, i + 1, font::DISABLED, font::TEXT);
        let count = l.counties.to_string();
        let cw = pen.width_in(Face::Eight, &count);
        let small = pen.flat();
        small.text_in(Face::Eight, canvas, x + 15, y + 2, &fit(pen, Face::Eight, &l.name, SIDE_R - x - 15 - cw - 6), font::TEXT);
        small.text_in(Face::Eight, canvas, SIDE_R - cw, y + 2, &count, font::TEXT);
    }
}
