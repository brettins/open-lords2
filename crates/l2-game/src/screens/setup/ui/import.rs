//! #100: page 7's Import plate and the box after it. [D] ours: page 7 tests three records of
//! `0x004DCD28` (`FUN_0040E3EE(0, 0, table, 3)`, `004b0000.c:7388`) and draws three captions; the fourth plate is art.

use std::sync::mpsc::{self, Receiver};

use super::super::*;
use crate::game::map_import::Report;
use crate::input::{Event, Key, Rect};
use crate::os::Picked;
use crate::screen::{Ctx, Transition};
use crate::shell::font::{self, Font, Style};
use crate::shell::Pen;
use l2_view::Canvas;

pub(crate) const CAPTION: &str = "Import";
/// The dialog is the desktop's own window and a full-screen game can cover it.
const WAITING: &str = "Choose maps in the file window.";
pub(crate) const PLATE: Rect = Rect::new(CUSTOM_BUTTONS[3].0, CUSTOM_HIT_Y, CUSTOM_BUTTON_W, CUSTOM_HIT_H);
const BOX_X: i32 = 112;
const BOX_COLS: i32 = 26;
const BOX_W: i32 = BOX_COLS * 16;
const TEXT_X: i32 = BOX_X + 28;
const TEXT_W: i32 = BOX_W - 56;
const PAD_TOP: i32 = 24;
const PAD_BOTTOM: i32 = 44;
const MAX_ROWS: i32 = 28;
const LINE: i32 = 22;
const ITEM_GAP: i32 = 16;
const INDENT: i32 = 14;
const UNDERSCORE_W: i32 = 5;

pub(crate) struct Import {
    pub(super) browser: super::community::Browser,
    pub(crate) picker: fn() -> Picked,
    picking: Option<Receiver<Picked>>,
    pub(crate) report: Option<Report>,
}

impl Default for Import {
    fn default() -> Import {
        Import { browser: Default::default(), picker: crate::os::pick_map_files, picking: None, report: None }
    }
}

enum Line {
    Body(String, i32),
    Small(String, i32),
    NameFile(String, String),
    Gap,
}

impl SetupScreen {
    pub(crate) fn import_event(&mut self, event: Event, ctx: &mut Ctx) -> Option<Transition> {
        if self.page != SetupPage::Custom {
            return None;
        }
        if self.browse_import(event, ctx) || self.import.picking.is_some() {
            return Some(Transition::Stay);
        }
        if let Some(r) = &self.import.report {
            let (ox, oy, _) = ok_at(&layout(r, &ctx.assets.shell));
            let close = match event {
                Event::KeyDown(Key::Enter | Key::Escape | Key::Space) | Event::RightClick { .. } => true,
                Event::Release { x, y } => Rect::new(ox, oy, 24, 24).contains(x, y),
                _ => false,
            };
            if close {
                self.import.report = None;
                self.clock_redraw = true;
            }
            return Some(Transition::Stay);
        }
        None
    }

    pub(crate) fn start_import(&mut self) {
        if self.import.picking.is_none() {
            let (tx, rx) = mpsc::channel();
            let pick = self.import.picker;
            std::thread::spawn(move || tx.send(pick()));
            self.import.picking = Some(rx);
        }
    }

    /// `map_import::service` answers in `app_frame.rs`.
    pub(crate) fn poll_import(&mut self, ctx: &mut Ctx) {
        self.poll_community(ctx);
        if let Some(answer) = self.import.picking.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.import.picking = None;
            self.clock_redraw = true;
            match answer {
                Picked::Files(paths) => ctx.game.map_import.picked = Some(paths),
                Picked::Cancelled => {}
                Picked::NoPicker => self.show_import(ctx, Report { no_picker: true, ..Report::default() }),
            }
        }
        if let Some(report) = ctx.game.map_import.report.take() {
            self.show_import(ctx, report);
        }
    }

    fn show_import(&mut self, ctx: &Ctx, report: Report) {
        let slots = ctx.assets.scenario_slots();
        if let Some(i) = report.first_slot.and_then(|s| slots.iter().position(|&x| x == s)) {
            self.map_top = i.min(slots.len().saturating_sub(MAP_LIST_ROWS));
            self.map_row = i - self.map_top;
            self.map = slots[i];
            self.read_map(ctx);
        }
        self.import.report = Some(report);
        self.clock_redraw = true;
    }

    pub(crate) fn paint_import(&self, canvas: &mut Canvas, pen: &Pen) {
        let lines = match (&self.import.picking, &self.import.report) {
            (Some(_), _) => vec![Line::Body(WAITING.into(), 0)],
            (None, Some(r)) => layout(r, pen.assets),
            (None, None) => return,
        };
        let (ox, oy, top) = ok_at(&lines);
        pen.window(canvas, BOX_X, top, BOX_COLS, rows(&lines), crate::shell::BOX_SET);
        let style = Style { colour: font::TEXT, shadow: pen.shadow, caps: None };
        let mut y = top + PAD_TOP;
        for line in &lines {
            match line {
                Line::Body(s, indent) => {
                    say(canvas, pen.assets.body.as_ref(), TEXT_X + indent, y, s, &style);
                }
                Line::Small(s, indent) => {
                    say(canvas, pen.assets.small.as_ref(), TEXT_X + indent, y + 2, s, &style);
                }
                Line::NameFile(name, file) => {
                    let room = TEXT_W - INDENT - 6 - pen.width_in(crate::shell::Face::Small, &format!("({file})"));
                    let name = super::community::fit(pen, crate::shell::Face::Body, name, room);
                    let w = say(canvas, pen.assets.body.as_ref(), TEXT_X + INDENT, y, &name, &style);
                    say(canvas, pen.assets.small.as_ref(), TEXT_X + INDENT + w + 6, y + 2, &format!("({file})"), &style);
                }
                Line::Gap => {}
            }
            y += height(line);
        }
        if self.import.picking.is_none() {
            pen.ok_button(canvas, ox, oy, 0);
        }
    }
}

fn say(canvas: &mut Canvas, face: Option<&Font>, x: i32, y: i32, s: &str, style: &Style) -> i32 {
    let Some(f) = face else { return l2_view::text::draw(canvas, x, y, s, style.colour) - x };
    let base = y + f.height("L") - 1;
    let mut cx = x;
    for (i, part) in s.split('_').enumerate() {
        if i > 0 {
            // [V] 2026-12-05: `Fntl2_9.pl8` draws `_` as a blank; `L2_maps.dat` read "L2 maps.dat".
            canvas.fill_rect(cx, base, UNDERSCORE_W, 1, style.colour);
            cx += UNDERSCORE_W + 1;
        }
        cx += f.draw(canvas, cx, y, part, style);
    }
    cx - x
}

fn height(line: &Line) -> i32 {
    if matches!(line, Line::Gap) { ITEM_GAP } else { LINE }
}

fn rows(lines: &[Line]) -> i32 {
    let h = total(lines);
    ((h + PAD_TOP + PAD_BOTTOM + 15) / 16).min(MAX_ROWS)
}

/// `(x, y)` of the seal, then the box's top.
fn ok_at(lines: &[Line]) -> (i32, i32, i32) {
    let h = rows(lines) * 16;
    let top = ((l2_view::canvas::HEIGHT as i32 - h) / 2).max(8);
    (BOX_X + BOX_W - 52, top + h - 40, top)
}

fn layout(r: &Report, shell: &crate::shell::ShellAssets) -> Vec<Line> {
    let width = |s: &str| shell.body.as_ref().map_or(s.len() as i32 * 7, |f| f.width(s));
    let wrap_words = |words: Vec<String>, indent: i32| -> Vec<Line> {
        let mut out = Vec::new();
        let mut cur = String::new();
        for word in words {
            let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && width(&next) > TEXT_W - indent {
                out.push(Line::Body(std::mem::replace(&mut cur, word), indent));
            } else {
                cur = next;
            }
        }
        out.push(Line::Body(cur, indent));
        out
    };
    let wrap = |s: &str, indent: i32| wrap_words(s.split(' ').map(String::from).collect(), indent);
    let mut lines = Vec::new();
    if r.no_picker {
        lines.extend(wrap("No file picker was found. Install kdialog or zenity, then press Import again.", 0));
    }
    if !r.imported.is_empty() {
        lines.push(Line::Body("Imported:".into(), 0));
        let mut files: Vec<&str> = Vec::new();
        for (_, f) in &r.imported {
            if !files.contains(&f.as_str()) {
                files.push(f);
            }
        }
        for file in files {
            let names: Vec<&str> = r.imported.iter().filter(|(_, f)| f == file).map(|(n, _)| n.as_str()).collect();
            if let [one] = names[..] {
                lines.push(Line::NameFile(one.into(), file.into()));
            } else {
                lines.push(Line::Small(file.into(), INDENT));
                let last = names.len() - 1;
                let items = names.iter().enumerate().map(|(i, n)| if i < last { format!("{n},") } else { n.to_string() });
                lines.extend(wrap_words(items.collect(), 2 * INDENT));
            }
        }
    }
    let mut advice = Vec::new();
    for a in r.advice() {
        advice.push(Line::Gap);
        advice.extend(wrap(a, 0));
    }
    if !r.refused.is_empty() {
        if !lines.is_empty() {
            lines.push(Line::Gap);
        }
        lines.push(Line::Body("Not imported:".into(), 0));
        let room = MAX_ROWS * 16 - PAD_TOP - PAD_BOTTOM - total(&advice) - ITEM_GAP - LINE;
        for (i, (file, why)) in r.refused.iter().enumerate() {
            let mut item = if i > 0 { vec![Line::Gap] } else { Vec::new() };
            item.push(Line::Small(file.clone(), INDENT));
            item.extend(wrap(why.text(), 2 * INDENT));
            let last = i + 1 == r.refused.len();
            if total(&lines) + total(&item) > room + if last { ITEM_GAP + LINE } else { 0 } {
                lines.push(Line::Gap);
                lines.push(Line::Body(format!("And {} more files.", r.refused.len() - i), INDENT));
                break;
            }
            lines.extend(item);
        }
    }
    lines.extend(advice);
    lines
}

fn total(lines: &[Line]) -> i32 {
    lines.iter().map(height).sum()
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
