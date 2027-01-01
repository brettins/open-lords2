
use l2_view::{text, Canvas};

use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::options::Page as OptionsPage;
use crate::screens::saveload::Mode as SaveLoadMode;
use crate::screens::setup::SetupPage;
use crate::widget;

struct Row {
    label: String,
    to: Option<ScreenId>,
}

const COL_W: i32 = 300;
const ROW_H: i32 = 13;
const TOP: i32 = 44;
const LEFT: i32 = 12;
const PER_COL: usize = 32;

pub struct IndexScreen {
    rows: Vec<Row>,
    selected: usize,
}

impl IndexScreen {
    pub fn new() -> IndexScreen {
        let mut rows = Vec::new();
        let mut push = |label: String, to: Option<ScreenId>| rows.push(Row { label, to });

        push("-- IMPLEMENTED --".into(), None);
        push("0x00 CAMPAIGN MAP".into(), Some(ScreenId::Campaign));
        push("0x14/15/16/19 COUNTY PANELS".into(), Some(ScreenId::County(1, crate::screens::county::Panel::Tax)));
        push("0x02 THE VILLAGE (ANOTHER AGENT)".into(), None);
        push("0x1D SIEGE PREPARATIONS".into(), Some(ScreenId::Siege(1)));
        push("0x17 RAISE AN ARMY".into(), Some(ScreenId::RaiseArmy(1)));
        push("0x0A THE ARMOURY".into(), Some(ScreenId::Armoury(1)));
        push("0x0D THE SWORD RACK".into(), Some(ScreenId::Rack(1, 3)));
        push("0x11 ARMY DIVISION".into(), Some(ScreenId::Divide(1)));
        push("0x08 THE MERCHANT".into(), Some(ScreenId::Merchant(1)));
        push("0x0C TRADE GOODS (GRAIN)".into(), Some(ScreenId::Trade(1, 1)));
        push("0x0B THE OTHER LORDS".into(), Some(ScreenId::Diplomacy));
        push("0x1A   DISPATCH A GIFT".into(), Some(ScreenId::DiploCompose(2, 0)));
        push("0x1A   A LETTER".into(), Some(ScreenId::DiploCompose(2, 1)));
        push("0x1A   ASK AN ALLY FOR HELP".into(), Some(ScreenId::DiploCompose(2, 5)));
        push("0x35 LOAD A CONQUEST".into(), Some(ScreenId::SaveLoad(SaveLoadMode::Load)));
        push("0x36 SAVE A CONQUEST".into(), Some(ScreenId::SaveLoad(SaveLoadMode::Save)));
        push("0x04 MAP INFO: A UNIT".into(), Some(ScreenId::Info(crate::screens::info::Target::Unit(1))));
        push("0x04 MAP INFO: A TILE".into(), Some(ScreenId::Info(crate::screens::info::Target::Tile(0))));
        push("0x09 THE COURT".into(), Some(ScreenId::Court));
        push("0x18 SEND SUPPLIES".into(), Some(ScreenId::Supplies(1)));
        push("0x20 THE STANDINGS".into(), Some(ScreenId::Nobles));
        push("0x25 ABOUT".into(), Some(ScreenId::About));
        push("0x2E BATTLE MASTER RATINGS".into(), Some(ScreenId::Ratings));
        push("0x2F THE SKIRMISH MASTERS".into(), Some(ScreenId::Rank));

        push(String::new(), None);
        push("-- 0x1F GAME SETUP, 13 PAGES --".into(), None);
        for p in SetupPage::ALL {
            push(format!("  PAGE {:>2}  {}", p.number(), setup_name(p)), Some(ScreenId::Setup(p)));
        }

        push(String::new(), None);
        push("-- OPTIONS: 4 PANELS, 1 MENU --".into(), None);
        for p in OptionsPage::ALL {
            let label = match p.screen_id() {
                Some(id) => format!("  0x{id:02X} POPUP {}", options_name(p)),
                None => format!("  OURS  POPUP {}", options_name(p)),
            };
            push(label, Some(ScreenId::Options(p)));
        }

        push(String::new(), None);
        push("-- 0x1C CONQUEST --".into(), None);
        push("  WON / LOST / CAMPAIGN OVER".into(), Some(ScreenId::Conquest));


        IndexScreen { rows, selected: 1 }
    }

    fn rect(&self, i: usize) -> Rect {
        let (col, row) = (i / PER_COL, i % PER_COL);
        Rect::new(LEFT + col as i32 * COL_W, TOP + row as i32 * ROW_H, COL_W - 8, ROW_H)
    }

    pub(crate) fn at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.rows.len())
            .find(|&i| self.rows[i].to.is_some() && self.rect(i).contains(x, y))
    }

    fn step(&mut self, by: i32) {
        let n = self.rows.len();
        for _ in 0..n {
            self.selected = ((self.selected as i32 + by).rem_euclid(n as i32)) as usize;
            if self.rows[self.selected].to.is_some() {
                return;
            }
        }
    }

    pub(crate) fn activate(&self) -> Transition {
        match self.rows.get(self.selected).and_then(|r| r.to) {
            Some(id) => Transition::Push(id),
            None => Transition::Stay,
        }
    }
}

impl Default for IndexScreen {
    fn default() -> Self {
        IndexScreen::new()
    }
}

fn setup_name(p: SetupPage) -> &'static str {
    match p {
        SetupPage::Title => "TITLE MENU",
        SetupPage::Options => "YOUR OPTIONS",
        SetupPage::Load => "LOAD A GAME",
        SetupPage::Shield => "TITLE AND SHIELD",
        SetupPage::Campaign => "WHICH CAMPAIGN",
        SetupPage::GameType => "FULL GAME OR SKIRMISH",
        SetupPage::Custom => "CUSTOM GAME",
        SetupPage::CustomMulti => "CUSTOM GAME, MULTIPLAYER",
        SetupPage::Dropdown => "AN OPTION DROP-DOWN",
        SetupPage::NoCd => "NO LORDS OF THE REALM CD",
        SetupPage::SkirmishMulti => "SKIRMISH, MULTIPLAYER",
        SetupPage::Skirmish => "SKIRMISH",
        SetupPage::SkirmishFile => "SKIRMISH FILE BOX",
    }
}

impl Screen for IndexScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Index
    }

    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Page
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "open-lords2 — screen index (ours)".into()
    }

    fn handle(&mut self, event: Event, _ctx: &mut Ctx) -> Transition {
        match event {
            Event::KeyDown(Key::Escape) => Transition::Pop,
            Event::KeyDown(Key::Up) => {
                self.step(-1);
                Transition::Stay
            }
            Event::KeyDown(Key::Down) => {
                self.step(1);
                Transition::Stay
            }
            Event::KeyDown(Key::Left) => {
                self.step(-(PER_COL as i32));
                Transition::Stay
            }
            Event::KeyDown(Key::Right) => {
                self.step(PER_COL as i32);
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) | Event::KeyDown(Key::Space) => self.activate(),
            Event::Pointer { x, y } => {
                if let Some(i) = self.at(x, y) {
                    self.selected = i;
                }
                Transition::Stay
            }
            Event::Click { x, y } => match self.at(x, y) {
                Some(i) => {
                    self.selected = i;
                    self.activate()
                }
                None => Transition::Stay,
            },
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let ink = &ctx.assets.ink;
        canvas.clear(ink.background);
        text::draw(canvas, LEFT, 10, "OPEN-LORDS2 SCREEN INDEX", ink.highlight);
        text::draw(
            canvas,
            LEFT,
            24,
            "THIS SCREEN IS OURS. THE GAME HAS NOTHING LIKE IT.",
            ink.dim,
        );

        for (i, row) in self.rows.iter().enumerate() {
            if row.label.is_empty() {
                continue;
            }
            let r = self.rect(i);
            if r.y + ROW_H > 460 {
                continue;
            }
            match row.to {
                None => {
                    text::draw(canvas, r.x, r.y, &row.label, ink.dim);
                }
                Some(_) if i == self.selected => {
                    widget::frame(canvas, r, ink.highlight);
                    text::draw(canvas, r.x + 3, r.y + 3, &row.label, ink.highlight);
                }
                Some(_) => {
                    text::draw(canvas, r.x + 3, r.y + 3, &row.label, ink.text);
                }
            }
        }

        let missing = if ctx.assets.shell.has_artwork() {
            "GAME ARTWORK AND L2.ENG LOADED"
        } else {
            "NO GAME ARTWORK: EVERY SHELL IS DRAWN IN OUR OWN PLACEHOLDER"
        };
        text::draw(canvas, LEFT, 464, missing, ink.dim);
    }
}

/// What the index calls each options page. The original supplies a name for
/// four of the five (`L2.eng` group 2 and group 45's own heading); the fifth is
/// ours and says so.
fn options_name(p: OptionsPage) -> &'static str {
    match p {
        OptionsPage::Advanced => "ADVANCED OPTIONS",
        OptionsPage::Sound => "SOUNDS",
        OptionsPage::Display => "DISPLAY OPTIONS",
        OptionsPage::Help => "HELP OPTIONS",
        OptionsPage::Quirks => "THE ORIGINAL'S BUGS (OURS)",
        OptionsPage::Enhanced => "ENHANCED (OURS)",
        OptionsPage::Battlefield => "BATTLEFIELD (OURS)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_this_workspace_can_draw_is_reachable_from_here() {
        let s = IndexScreen::new();
        let dests: Vec<ScreenId> = s.rows.iter().filter_map(|r| r.to).collect();
        assert!(dests.contains(&ScreenId::Campaign));
        assert!(dests.contains(&ScreenId::County(1, crate::screens::county::Panel::Tax)));
        assert!(dests.contains(&ScreenId::Conquest));
        assert!(dests.contains(&ScreenId::SaveLoad(SaveLoadMode::Load)));
        assert!(dests.contains(&ScreenId::SaveLoad(SaveLoadMode::Save)));
        for p in SetupPage::ALL {
            assert!(dests.contains(&ScreenId::Setup(p)), "setup page {}", p.number());
        }
        for &(id, module) in crate::screens::shells::GRADUATED {
            if let Some(to) = crate::screens::shells::screen_for(id) {
                assert!(
                    dests.contains(&to),
                    "0x{id:02X} ({module}) graduated and is not on the index",
                );
            }
        }
        for p in OptionsPage::ALL {
            assert!(
                dests.contains(&ScreenId::Options(p)),
                "options page {p:?} is not reachable from the index"
            );
        }
    }

    #[test]
    fn the_headings_cannot_be_selected() {
        let mut s = IndexScreen::new();
        for _ in 0..s.rows.len() * 2 {
            s.step(1);
            assert!(s.rows[s.selected].to.is_some(), "landed on a heading");
        }
    }

    #[test]
    fn the_two_columns_do_not_overlap_and_stay_on_screen() {
        let s = IndexScreen::new();
        for i in 0..s.rows.len() {
            let r = s.rect(i);
            assert!(r.x >= 0 && r.x + r.w <= 640, "row {i} at x {}", r.x);
        }
        assert!(s.rows.len() <= PER_COL * 2, "the index needs a third column");
    }
}
