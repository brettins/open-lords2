//! [D] C451, ours: a season's letters about the seat's counties, one scroll in place of one letter after another.
//! The original keeps no such list: `Msg_Pump` (`0x00472E46`) empties each ring slot as it opens it [V].

use l2_kingdom::report::{Message, Notice, SeasonReport, MSG_COUNTY_SECEDED, MSG_DROUGHT, MSG_FLOODING};
use l2_kingdom::County;

use super::{category, Record, RING};
use crate::game::Game;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeasonLetters {
    pub letters: Vec<Record>,
    pub go_to: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub county: u8,
    pub letters: Vec<Record>,
}

/// [D] C451: whether the scroll takes this letter. `0x7F` (one county seceded) opens by itself, as does
/// `0x80` (several), which names none.
pub fn about_a_county(n: &Notice) -> bool {
    n.about != 0 && n.group != MSG_COUNTY_SECEDED
}

/// `Weather_UpdateAll` (`0x00449889`) passes county 0, category 0 [V]. [D] C451: category `0x10`,
/// `Army_Starve`'s layout, puts the county's line over the title.
pub fn name_the_county(r: Record, about: u8) -> Record {
    match r.group {
        MSG_DROUGHT | MSG_FLOODING => Record { category: category::COUNTY_TALL, county: about, ..r },
        _ => r,
    }
}

/// `L2.eng` 108/0, *"A message has arrived."*
pub const ARRIVED_GROUP: usize = 108;

/// [D] C451: group 108 only marks the ring slot as full.
pub fn scroll(player: u8) -> Record {
    Record { to: player, group: ARRIVED_GROUP as u16, category: category::SEASON, ..Record::default() }
}

/// `Event_Post` (`0x00448D7E`)'s record.
pub(super) fn event_letter(player: u8, county: u8, group: u16) -> Record {
    Record { to: player, group, category: category::EVENT, county, ..Record::default() }
}

impl SeasonLetters {
    pub fn of(report: &SeasonReport, player: u8, counties: &[County]) -> SeasonLetters {
        SeasonLetters::from_notices(&report.notices, report, player, counties)
    }

    /// The same list from a save, which keeps `messages` and not `notices`. [D] C451: by each county's owner at the load, without a
    /// county that revolted (`0x99`), and a repaired castle's letter reads as a new one's.
    pub fn loaded(report: &SeasonReport, player: u8, counties: &[County]) -> SeasonLetters {
        let owner = |m: &Message| {
            let c = m.county().filter(|c| !report.revolts.contains(c)).unwrap_or(0);
            counties.get(usize::from(c)).map_or(0, |c| c.owner)
        };
        let notices: Vec<Notice> = report.messages.iter().flat_map(|m| m.notices(owner(m))).collect();
        SeasonLetters::from_notices(&notices, report, player, counties)
    }

    fn from_notices(notices: &[Notice], report: &SeasonReport, player: u8, counties: &[County]) -> SeasonLetters {
        let told = notices.iter().filter(|n| about_a_county(n)).filter_map(|n| {
            let r = crate::season_letters::record(n, player).filter(|r| r.to == player)?;
            Some(name_the_county(Record { county: n.about, ..r }, n.about))
        });
        let events = report.messages.iter().filter_map(|m| match *m {
            Message::Event { county, kind } if counties.get(usize::from(county)).is_some_and(|c| c.owner == player) => {
                Some(event_letter(player, county, kind.id()))
            }
            _ => None,
        });
        SeasonLetters { letters: told.chain(events).collect(), go_to: None }
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut counties: Vec<u8> = self.letters.iter().map(|r| r.county).collect();
        counties.sort_unstable();
        counties.dedup();
        let of = |county| self.letters.iter().filter(|r| r.county == county).copied().collect();
        counties.into_iter().map(|county| Row { county, letters: of(county) }).collect()
    }
}

/// [D] C451: the list of a loaded world for the seat that plays it, and no scroll without one.
pub fn from_the_save(game: &mut Game) {
    let counties = &game.kingdom.counties;
    let report = crate::turn::newest_report(game);
    game.season = report.map(|r| SeasonLetters::loaded(r, game.player, counties)).unwrap_or_default();
    if game.season.is_empty() {
        game.messages.drop_season_scroll();
    }
}

/// An event's letter is a surprise until `Event_Post` (`0x00448D7E`) would have shown it.
pub fn still_sealed(game: &Game, r: &Record) -> bool {
    r.category == category::EVENT && !game.event_posted.get(usize::from(r.county)).is_some_and(|p| *p)
}

pub fn reopen(game: &mut Game) {
    if game.messages.is_open() || game.messages.season_scroll_due() {
        return;
    }
    let player = game.player;
    game.messages.enqueue_next(&[scroll(player)]);
}

pub fn visit(game: &mut Game, row: &Row) {
    super::dismiss(game);
    game.season.go_to = Some(row.county);
    game.messages.enqueue_next(&row.letters);
    if row.letters.iter().any(|r| r.category == category::EVENT) {
        if let Some(posted) = game.event_posted.get_mut(usize::from(row.county)) {
            *posted = true;
        }
    }
}

impl super::MessageQueue {
    pub fn enqueue_next(&mut self, records: &[Record]) {
        let mut all = records.to_vec();
        all.extend(self.waiting());
        all.truncate(RING - 1);
        self.fill(&all);
        self.pending = true;
    }

    pub fn drop_season_scroll(&mut self) {
        if !self.season_scroll_due() {
            return;
        }
        if self.open.is_some_and(|r| r.category == category::SEASON) {
            self.close();
        }
        let kept: Vec<Record> = self.waiting().into_iter().filter(|r| r.category != category::SEASON).collect();
        self.fill(&kept);
    }

    /// [D] C451: `Event_Post` (`0x00448D7E`) waits while the scroll is open or waiting.
    pub fn season_scroll_due(&self) -> bool {
        self.open.iter().chain(&self.ring).any(|r| r.category == category::SEASON)
    }
}
