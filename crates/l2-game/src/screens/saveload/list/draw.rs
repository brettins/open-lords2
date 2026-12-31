//! C410: the box drawn, on the scroll in a game and on `FUN_004148E4`'s stone from the opening menus.

use l2_view::chrome::{self, system, MinimapTint};
use l2_view::scene::OVERVIEW_SIDE;
use l2_view::Canvas;

use super::*;
use crate::input::Rect;
use crate::screens::saveload::helpers::{draw_widget, fit};
use crate::screens::saveload::{Status, ERROR_INDEX, GROUP, NETWORK_LINES};
use crate::shell::{self, font, Face, Pen};

/// `L2.eng` 40/5, *"Loading a game."*, `FUN_0041EF42`'s argument. [V]
const MENU_HEADING: usize = 5;
/// [D] ours, C416.
const ORIGINAL: &str = "Original";

impl Ask {
    /// [D] ours, in the nouns of 40/0 and 40/5; the original deletes no save and replaces one unasked [V].
    pub fn question(self, place: Place) -> String {
        let what = match place {
            Place::Game => "conquest",
            Place::Menu | Place::Lobby => "game",
        };
        match self {
            Ask::Delete(_) => format!("Delete this {what}?"),
            Ask::Replace(_) => format!("Save over this {what}?"),
        }
    }
}

impl SaveList {
    fn pen<'a>(&self, ctx: &'a Ctx) -> Pen<'a> {
        Pen { assets: &ctx.assets.shell, ink: &ctx.assets.ink, chrome: ctx.assets.chrome.as_ref(), shadow: Some(self.place.shadow()), caps: None }
    }

    fn window(&self, pen: &Pen, canvas: &mut Canvas, (x, y, cols, rows): (i32, i32, i32, i32)) {
        match self.place {
            Place::Game => pen.window(canvas, x, y, cols, rows, 0),
            // `FUN_00409346(.., 0x60, 10, 0x1C, 0x15)` over `panels2`. [V]
            Place::Menu | Place::Lobby => pen.window_from(canvas, shell::WINDOW_SHEET, x, y, cols, rows),
        }
    }

    fn widget(&self, ctx: &Ctx, canvas: &mut Canvas, r: Rect, frame: usize) {
        draw_widget(ctx, canvas, self.place != Place::Game, r, frame);
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas, status: &Status) {
        let pen = self.pen(ctx);
        if let Some(ask) = self.ask {
            return self.draw_ask(ctx, canvas, &pen, ask);
        }
        self.window(&pen, canvas, self.place.window());
        let heading = match self.place {
            Place::Game => self.mode.heading_index(),
            Place::Menu | Place::Lobby => MENU_HEADING,
        };
        pen.heading(canvas, HEAD.0, HEAD.1, &pen.assets.text(GROUP, heading).to_string(), font::TEXT);
        if self.mode == Mode::Save {
            self.draw_name(ctx, canvas, &pen);
        }
        self.draw_list(ctx, canvas, &pen);
        self.draw_side(canvas, &pen);
        if self.can_go() {
            self.widget(ctx, canvas, YES, system::THUMB_UP + usize::from(self.press.is_pressed(0)));
        }
        self.widget(ctx, canvas, NO, system::THUMB_DOWN + usize::from(self.press.is_pressed(1)));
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
    }

    fn draw_name(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let b = NAME_BOX;
        pen.outline(canvas, b.x, b.y, b.w, b.h, font::TEXT);
        let (x, y) = (b.x + EDGE + PAD, b.y + 5);
        let m = crate::text::FontMetrics::of(&ctx.assets.shell);
        // [D] C410: an old save's name can be wider than the box.
        let whole = self.name.text();
        if pen.body_width(&whole) > NAME_ROOM {
            canvas.fill_rect(b.x + EDGE, b.y + EDGE, b.w - 2 * EDGE, b.h - 2 * EDGE, font::TEXT);
            pen.body(canvas, x, y, &fit(pen, Face::Body, &whole, NAME_ROOM), font::DISABLED);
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
        self.name.draw_caret(canvas, x + 1, y, font::TEXT, &m);
    }

    fn draw_row(&self, canvas: &mut Canvas, pen: &Pen, r: Rect, row: &Row, ink: u8, bin: bool) {
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        // Every row keeps the bin's room, so a name does not change as the pointer passes.
        let fighting = matches!(&row.facts, Facts::Known(k) if k.fight.is_some());
        let mark = if fighting { art::SWORDS_W + 6 } else { 0 };
        if fighting {
            art::swords(canvas, x, r.y + 3, ink);
        }
        let tag = if row.entry.original { pen.width_in(Face::Eight, ORIGINAL) } else { art::BIN_W };
        pen.body(canvas, x + mark, r.y + 2, &fit(pen, Face::Body, &row.entry.name, w - mark - tag - 6), ink);
        // C416: an original save has no bin; its folder is never written to.
        if row.entry.original {
            pen.flat().text_in(Face::Eight, canvas, x + w - tag, r.y + 6, ORIGINAL, ink);
        } else if bin {
            art::bin(canvas, x + w - art::BIN_W, r.y + 3, ink);
        }
        let date = when::text(row.saved, self.now);
        let dw = pen.width_in(Face::Eight, &date);
        let small = pen.flat();
        small.text_in(Face::Eight, canvas, x + w - dw, r.y + 19, &date, ink);
        let what = match &row.facts {
            Facts::Unread => String::new(),
            Facts::Known(k) => k.row_text(),
            Facts::Bad(why) => why.row_text(),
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
            let lit = self.selected == Some(n);
            if lit {
                canvas.fill_rect(r.x, r.y, r.w, r.h, font::TEXT);
            }
            let bin = lit || self.pointed == Some(n);
            self.draw_row(canvas, pen, r, row, if lit { font::DISABLED } else { font::TEXT }, bin);
        }
        if self.max_top() > 0 {
            let down = |i| usize::from(self.press.is_pressed(i));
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
        let fight = if let Facts::Known(k) = facts { k.fight.as_ref() } else { None };
        let mut y = name_y(if fight.is_some() { OVERVIEW_SIDE as i32 } else { chrome::MINIMAP_DIM });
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
                match fight {
                    Some(f) => draw_fight(canvas, pen, f, k.people > 0),
                    None => draw_map(canvas, pen, k),
                }
                if let Some(h) = k.headline() {
                    art::swords(canvas, SIDE_X, y + 1, font::TEXT);
                    pen.body(canvas, SIDE_X + art::SWORDS_W + 6, y, &h, font::TEXT);
                    y += NAME_STEP + FACTS_GAP;
                }
                k.lines()
            }
            Facts::Bad(why) => vec![why.text()],
        };
        if row.is_some_and(|r| r.entry.original) {
            lines.push("Original Lords 2 save".into());
        }
        if let Some(r) = row {
            let t = when::text(r.saved, self.now);
            lines.push(format!("Saved {}", t.replace("Today", "today").replace("Yesterday", "yesterday")));
        }
        let bad = matches!(facts, Facts::Bad(_));
        for line in lines.iter().flat_map(|l| if bad { pen.wrap_in(Face::Eight, l, wide) } else { vec![l.clone()] }) {
            let room = if y + FACT_STEP > YES.y { YES.x - SIDE_X - 8 } else { wide };
            pen.flat().text_in(Face::Eight, canvas, SIDE_X, y, &fit(pen, Face::Eight, &line, room), font::TEXT);
            y += FACT_STEP;
        }
    }

    fn draw_ask(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen, ask: Ask) {
        self.window(pen, canvas, ASK_BOX);
        pen.body_centred(canvas, ASK_BOX.0, ASK_BOX.1 + 22, ASK_BOX.2 * 16, &ask.question(self.place), font::TEXT);
        if let Some(row) = self.rows.get(ask.row()) {
            let l = ASK_LIST;
            pen.outline(canvas, l.x, l.y, l.w, l.h, font::TEXT);
            self.draw_row(canvas, pen, ASK_ROW, row, font::TEXT, false);
        }
        self.widget(ctx, canvas, ASK_YES, system::THUMB_UP + usize::from(self.press.is_pressed(0)));
        self.widget(ctx, canvas, ASK_NO, system::THUMB_DOWN + usize::from(self.press.is_pressed(1)));
    }
}

/// The map under `Minimap_DrawOverlay`'s ramp (`0x00410CBD`), each lord's colour in its key.
fn draw_map(canvas: &mut Canvas, pen: &Pen, k: &Known) {
    let Some(m) = &k.minimap else { return };
    let tint = |c: u8| k.tint(k.owner.get(c as usize).copied().unwrap_or(0));
    chrome::draw_minimap_at(canvas, m, MAP, 0, &MinimapTint::Owner(&tint));
    let small = pen.flat();
    let mut y = KEY.1;
    let mut group = None;
    // C257: a network game's people first, each kind under its own word.
    for l in k.lords.iter().filter(|l| l.person).chain(k.lords.iter().filter(|l| !l.person)) {
        if k.people > 0 && group.replace(l.person) != Some(l.person) {
            y += if y > KEY.1 { FACTS_GAP } else { 0 };
            small.text_in(Face::Eight, canvas, KEY.0, y, if l.person { PLAYERS } else { COMPUTER }, font::TEXT);
            y += KEY_HEAD;
        }
        swatch(canvas, pen, KEY.0, y, chrome::MINIMAP_REALM_RAMP[l.colour as usize][1]);
        let count = l.counties.to_string();
        let (x, cw) = (KEY.0 + 15, pen.width_in(Face::Eight, &count));
        small.text_in(Face::Eight, canvas, x, y + 2, &fit(pen, Face::Eight, &l.name, SIDE_R - x - cw - 6), font::TEXT);
        small.text_in(Face::Eight, canvas, SIDE_R - cw, y + 2, &count, font::TEXT);
        y += KEY_STEP;
    }
}

fn swatch(canvas: &mut Canvas, pen: &Pen, x: i32, y: i32, index: u8) {
    canvas.fill_rect(x, y, 11, 11, index);
    pen.outline(canvas, x, y, 11, 11, font::TEXT);
}

fn draw_fight(canvas: &mut Canvas, pen: &Pen, f: &Fight, network: bool) {
    let side = OVERVIEW_SIDE as i32;
    if let Some(p) = &f.picture {
        canvas.blit_raster(&p.pixels, OVERVIEW_SIDE, MAP.0, MAP.1, 1);
        pen.outline(canvas, MAP.0, MAP.1, side, side, font::TEXT);
    }
    let small = pen.flat();
    let (x, mut y) = (FIELD_KEY_X + 15, KEY.1);
    for (i, s) in f.sides.iter().enumerate() {
        if i > 0 {
            small.text_in(Face::Eight, canvas, x, y, "against", font::TEXT);
            y += KEY_STEP + FACTS_GAP;
        }
        if f.picture.is_some() {
            swatch(canvas, pen, FIELD_KEY_X, y, s.dot);
        }
        small.text_in(Face::Eight, canvas, x, y + 2, &fit(pen, Face::Eight, &s.name, SIDE_R - x), font::TEXT);
        y += FACT_STEP + 2;
        if let Some(person) = s.person.filter(|_| network) {
            small.text_in(Face::Eight, canvas, x, y, if person { "player" } else { "computer" }, font::TEXT);
            y += FACT_STEP;
        }
        small.text_in(Face::Eight, canvas, x, y, &if s.men == 1 { "1 man".into() } else { format!("{} men", s.men) }, font::TEXT);
        y += KEY_STEP + FACTS_GAP;
    }
}
