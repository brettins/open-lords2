//! C410 `[D]` ours, #310: the save and load screen as one list, a save a row, with the chosen save's map
//! beside it. `Screen_SaveLoad` (`0x00414819`) and `FUN_004148E4` are the painters it stands in for;
//! `Prefs::save_list` off keeps them. The load and the write stay [`super::SaveLoadScreen::confirm`]'s.

mod art;
mod draw;
mod facts;
mod input;
mod layout;
mod when;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod original_tests;
#[cfg(test)]
mod tests;

pub use facts::{Facts, Fight, Known, Lord, Side, Why, COMPUTER, PLAYERS};
pub use layout::*;

use super::Mode;
use crate::press::Press;
use crate::saves::Entry;
use crate::screen::Ctx;
use crate::screens::setup::SetupPage;
use crate::text::{Kind, TextField};

/// Where the list is open: it picks the heading and parchment or stone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `g_screenId` `0x35` and `0x36`.
    Game,
    /// Setup page 3, `FUN_004148E4(5)`.
    Menu,
    /// The lobby's *Continue a saved game* (C263).
    Lobby,
}

pub struct Row {
    pub entry: Entry,
    /// Seconds since 1970.
    pub saved: i64,
    pub facts: Facts,
}

#[cfg(test)]
impl Row {
    fn facts_read(&self) -> bool {
        !matches!(self.facts, Facts::Unread)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Delete(usize),
    Replace(usize),
}

impl Place {
    /// `Ui_DrawText` `0x00402637` [V], #186.
    pub fn shadow(self) -> (u8, u8) {
        match self {
            Place::Game => crate::shell::font::SHADOW,
            Place::Menu | Place::Lobby => crate::shell::font::SHADOW_GATEWAY,
        }
    }

    pub fn window(self) -> (i32, i32, i32, i32) {
        if self == Place::Game { BOX } else { STONE }
    }

    /// [`crate::screen::Machine::shown_palette`]'s, for the screen under the list. #127: a seat on neither side of a
    /// network battle stays on its map.
    fn palette<'a>(self, ctx: &Ctx<'a>) -> &'a l2_formats::Palette {
        let assets: &'a crate::game::Assets = ctx.assets;
        let fighting = crate::command::concerns(ctx.game, crate::command::battle_sides(ctx.game));
        let name = match (self, ctx.game.battle.as_deref().filter(|_| fighting)) {
            (Place::Menu, _) => Some(SetupPage::Load.palette()),
            (Place::Lobby, _) => Some(SetupPage::Custom.palette()),
            (Place::Game, Some(live)) => Some(crate::screens::battlefield::ground_of(Some(live)).palette()),
            (Place::Game, None) => None,
        };
        name.and_then(|n| assets.shell.palette(n)).unwrap_or(&assets.palette)
    }
}

impl Ask {
    pub fn row(self) -> usize {
        match self {
            Ask::Delete(i) | Ask::Replace(i) => i,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Stay,
    Close,
    Load(Entry),
    Save(String),
    Failed(String),
}

pub struct SaveList {
    pub(super) mode: Mode,
    pub(super) place: Place,
    pub(super) rows: Vec<Row>,
    pub(super) top: usize,
    pub(super) selected: Option<usize>,
    pub(super) pointed: Option<usize>,
    pub(super) ask: Option<Ask>,
    pub(super) name: TextField,
    pub(super) here: Facts,
    pub(super) press: Press,
    pub(super) selecting: bool,
    pub(super) now: i64,
}

impl SaveList {
    pub fn open(mode: Mode, place: Place, entries: &[Entry], ctx: &Ctx) -> SaveList {
        let mut rows: Vec<Row> =
            entries.iter().map(|e| Row { entry: e.clone(), saved: when::saved(&e.path), facts: Facts::Unread }).collect();
        rows.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| a.entry.name.cmp(&b.entry.name)));
        let here = if mode == Mode::Save { Facts::Known(Box::new(Known::of(ctx, place.palette(ctx)))) } else { Facts::Unread };
        let mut name = TextField::begin("", crate::saves::MAX_NAME, NAME_PIXELS, Kind::Filename);
        if let Facts::Known(k) = &here {
            name.seed_selected(&suggest(k, &rows));
        }
        let selected = (mode == Mode::Load && !rows.is_empty()).then_some(0);
        let mut list = SaveList {
            mode,
            place,
            rows,
            top: 0,
            selected,
            pointed: None,
            ask: None,
            name,
            here,
            press: Press::new(),
            selecting: false,
            now: ctx.assets.wall_clock.unwrap_or(0),
        };
        list.read_shown(ctx);
        list
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn asking(&self) -> Option<Ask> {
        self.ask
    }

    pub fn name(&self) -> String {
        self.name.text()
    }

    pub fn page(&self) -> usize {
        page_rows(self.mode)
    }

    pub(super) fn max_top(&self) -> usize {
        self.rows.len().saturating_sub(self.page())
    }

    pub(super) fn scroll(&mut self, by: i32) {
        self.top = (self.top as i32 + by).clamp(0, self.max_top() as i32) as usize;
    }

    /// Reads the saves in view, not the whole folder: a file is decoded whole.
    pub(super) fn read_shown(&mut self, ctx: &Ctx) {
        let shown = self.top..(self.top + self.page()).min(self.rows.len());
        for i in shown.chain(self.selected) {
            let Some(row) = self.rows.get_mut(i).filter(|r| matches!(r.facts, Facts::Unread)) else { continue };
            row.facts = Facts::read(&row.entry.path, ctx, self.place.palette(ctx));
        }
    }

    pub(super) fn select(&mut self, i: usize) {
        self.selected = Some(i);
        if i < self.top {
            self.top = i;
        } else if i >= self.top + self.page() {
            self.top = i + 1 - self.page();
        }
    }

    /// [D] C410: the exact name first, then either case; Windows and macOS hold one file for both.
    pub(super) fn named(&self, name: &str) -> Option<usize> {
        let row = |same: fn(&str, &str) -> bool| self.rows.iter().position(|r| same(&r.entry.name, name));
        row(|a, b| a == b).or_else(|| row(str::eq_ignore_ascii_case))
    }

    pub fn can_go(&self) -> bool {
        match self.mode {
            Mode::Load => self.selected.is_some_and(|i| matches!(self.rows[i].facts, Facts::Known(_))),
            Mode::Save => crate::saves::is_valid_name(self.name.text().trim()),
        }
    }

    pub(super) fn go(&mut self) -> Answer {
        if !self.can_go() {
            return Answer::Stay;
        }
        if self.mode == Mode::Load {
            return self.selected.map_or(Answer::Stay, |i| Answer::Load(self.rows[i].entry.clone()));
        }
        let name = self.name.text().trim().to_string();
        match self.named(&name) {
            Some(i) => {
                self.ask = Some(Ask::Replace(i));
                Answer::Stay
            }
            None => Answer::Save(name),
        }
    }

    pub(super) fn yes(&mut self) -> Answer {
        // C257: a network game writes its own saves while the list is up; the question then shows the new one.
        if let Some(row) = self.ask.and_then(|a| self.rows.get_mut(a.row())) {
            let now = when::saved(&row.entry.path);
            if now != 0 && now != row.saved {
                (row.saved, row.facts) = (now, Facts::Unread);
                return Answer::Stay;
            }
        }
        match self.ask.take() {
            None => Answer::Stay,
            Some(Ask::Replace(i)) => Answer::Save(self.rows[i].entry.name.clone()),
            Some(Ask::Delete(i)) => {
                if let Err(e) = crate::saves::remove_path(&self.rows[i].entry.path) {
                    return Answer::Failed(e.to_string());
                }
                self.rows.remove(i);
                self.pointed = None;
                self.selected = match self.selected {
                    Some(s) if s > i => Some(s - 1),
                    Some(s) if s == i && self.mode == Mode::Save => None,
                    s => s.map(|s| s.min(self.rows.len().saturating_sub(1))).filter(|_| !self.rows.is_empty()),
                };
                self.scroll(0);
                Answer::Stay
            }
        }
    }
}

/// The name a new save opens with: map, season and year, and a number when that is taken.
pub(super) fn suggest(k: &Known, rows: &[Row]) -> String {
    let base = match k.skirmish() {
        true => "skirmish".to_string(),
        false => format!("{} {} {}", k.map, k.season, k.year),
    };
    let base: String = base.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-')).take(24).collect();
    let base = base.trim().to_string();
    let taken = |n: &str| rows.iter().any(|r| r.entry.name.eq_ignore_ascii_case(n));
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base} {n}")).find(|n| !taken(n)).unwrap_or(base)
}
