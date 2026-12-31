//! C410: what a row and the side beside the list say about a save, read by the decoder the
//! load itself uses ([`crate::saves::open_as_saved`]).

use std::path::Path;

use crate::save::LoadError;
use crate::saves;
use crate::scenario::Error as Unreadable;
use crate::screen::Ctx;
use crate::screens::battle::ownerless;
use crate::screens::{battlefield, map, message};
use l2_formats::save::SaveError;
use l2_formats::Palette;
use l2_view::chrome::Minimap;
use l2_view::Canvas;

pub enum Facts {
    Unread,
    Known(Box<Known>),
    Bad(Why),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    Older,
    Newer,
    /// #47: the custom map the save names is not in the maps folder.
    NeedsMap(String),
    Damaged,
    /// C416: a `.sav` is a memory image with no version in it, so its length is all that tells.
    WrongLength,
    /// C416: only `Lords2.exe` says what a `.sav` holds.
    NoLayout,
}

impl Why {
    pub fn text(&self) -> String {
        match self {
            Why::Older => refused("from an older version"),
            Why::Newer => refused("from a newer version"),
            Why::NeedsMap(m) => refused(&format!("needs the map {m}")),
            Why::Damaged => self.row_text(),
            Why::WrongLength => refused("damaged or another version"),
            Why::NoLayout => refused("needs Lords2.exe 1.03"),
        }
    }

    pub fn row_text(&self) -> String {
        refused(match self {
            Why::Older => "older version",
            Why::Newer => "newer version",
            Why::NeedsMap(_) => "missing map",
            Why::Damaged | Why::WrongLength => "damaged file",
            Why::NoLayout => "no Lords2.exe",
        })
    }
}

fn refused(why: &str) -> String {
    format!("Cannot be loaded: {why}")
}

pub struct Lord {
    pub name: String,
    pub realm: u8,
    /// The row of `chrome::MINIMAP_REALM_RAMP` its counties are drawn in.
    pub colour: u8,
    pub counties: usize,
    pub person: bool,
}

pub struct Side {
    pub name: String,
    /// The palette index of its men's dots, in the shown palette.
    pub dot: u8,
    pub men: u32,
    /// `None` is `levy::OWNERLESS`.
    pub person: Option<bool>,
}

pub struct Fight {
    /// `None` is a skirmish.
    pub county: Option<String>,
    pub sides: Vec<Side>,
    /// [`battlefield::field_picture`] in the shown palette.
    pub picture: Option<Canvas>,
}

pub struct Known {
    pub map: String,
    pub season: String,
    pub year: i32,
    pub crowns: i32,
    pub counties: usize,
    pub fight: Option<Fight>,
    pub people: usize,
    /// The player's own realm first.
    pub lords: Vec<Lord>,
    pub minimap: Option<Minimap>,
    pub owner: Vec<u8>,
}

impl Facts {
    pub fn read(path: &Path, ctx: &Ctx, shown: &Palette) -> Facts {
        match saves::open_as_saved(path, ctx.game, ctx.assets) {
            Ok(mut game) => Facts::Known(Box::new(Known::of(&Ctx { game: &mut game, assets: ctx.assets }, shown))),
            Err(e) => Facts::Bad(why(&e)),
        }
    }
}

fn why(e: &saves::Error) -> Why {
    if let Some((found, expected)) = e.version_mismatch() {
        return if found < expected { Why::Older } else { Why::Newer };
    }
    match e {
        saves::Error::Load { detail: LoadError::MissingMap(m), .. } => Why::NeedsMap(m.clone()),
        saves::Error::NoLayout => Why::NoLayout,
        saves::Error::Original { detail: Unreadable::Save(SaveError::SizeMismatch { .. }), .. } => Why::WrongLength,
        _ => Why::Damaged,
    }
}

impl Known {
    pub fn of(ctx: &Ctx, shown: &Palette) -> Known {
        let (game, k) = (&*ctx.game, &ctx.game.kingdom);
        let n = k.county_count;
        let owner: Vec<u8> = (0..=n).map(|c| if c == 0 { 0 } else { k.counties[c].owner }).collect();
        let me = game.player;
        let people = people(game);
        let mut lords: Vec<Lord> = (1..k.realms.len() as u8)
            .filter_map(|r| {
                let counties = owner.iter().filter(|&&o| o == r).count();
                let colour = game.minimap_ramp(r);
                (counties > 0 || people.contains(&r)).then(|| Lord { name: name(ctx, r), realm: r, colour, counties, person: people.contains(&r) })
            })
            .collect();
        lords.sort_by_key(|l| l.realm != me);
        let minimap = ctx.assets.minimap(game.map_slot);
        Known {
            // [D] #47: `map_name` appends the file's name when two maps share a name.
            map: game.custom_map.as_ref().map_or_else(|| map::map_name(ctx), |m| m.name.clone()),
            season: map::season_text(ctx.assets, k.season),
            year: k.year,
            crowns: k.realms.get(me as usize).map_or(0, |r| r.gold),
            counties: n,
            fight: game.battle.as_deref().map(|b| fight(ctx, b, &people, shown)),
            people: people.len(),
            lords,
            minimap,
            owner,
        }
    }

    pub fn skirmish(&self) -> bool {
        self.fight.as_ref().is_some_and(|f| f.county.is_none())
    }

    pub fn row_text(&self) -> String {
        let players = if self.people > 0 { format!("{} players, ", self.people) } else { String::new() };
        match self.headline() {
            Some(h) if self.people > 0 && !self.skirmish() => format!("{players}{}", h.replacen('B', "b", 1)),
            Some(h) => h,
            None => format!("{players}{} {} {}", self.map, self.season, self.year),
        }
    }

    pub fn headline(&self) -> Option<String> {
        self.fight.as_ref().map(|f| f.county.as_ref().map_or("Skirmish".into(), |c| format!("Battle in {c}")))
    }

    pub fn lines(&self) -> Vec<String> {
        if self.skirmish() {
            return Vec::new();
        }
        let mine = self.lords.first().filter(|l| l.name == YOU).map_or(0, |l| l.counties);
        let when = format!("{} {}", self.season, self.year);
        let held = format!("{mine} of {} counties", self.counties);
        let crowns = if self.crowns == 1 { "1 crown".into() } else { format!("{} crowns", self.crowns) };
        let mut out = Vec::new();
        if self.fight.is_none() {
            out.extend([self.map.clone(), when, held, crowns]);
            out.extend((self.people > 0).then(|| "Network game".to_string()));
            return out;
        }
        for (word, person) in [(PLAYERS, true), (COMPUTER, false)] {
            let names: Vec<&str> = self.lords.iter().filter(|l| l.person == person).map(|l| l.name.as_str()).collect();
            if self.people > 0 && !names.is_empty() {
                out.push(format!("{word}: {}", names.join(", ")));
            }
        }
        out.extend([format!("{}, {when}", self.map), format!("{held}, {crowns}")]);
        out
    }

    /// 0 is the ramp's unowned row.
    pub fn tint(&self, realm: u8) -> u8 {
        self.lords.iter().find(|l| l.realm == realm).map_or(0, |l| l.colour)
    }
}

const YOU: &str = "You";
pub const PLAYERS: &str = "Players";
pub const COMPUTER: &str = "Computer";

fn name(ctx: &Ctx, realm: u8) -> String {
    if realm == ctx.game.player { YOU.into() } else { crate::text::shown_name(&message::lord_name(ctx, realm)).to_string() }
}

/// [D] C257: a save names its players in `Game::owners`, a game under way in its seats; one who left is no longer
/// `is_human`, one beaten no longer `in_play`. With one person left, none is listed.
fn people(game: &crate::Game) -> Vec<u8> {
    let named: Vec<u8> = match game.seats.is_empty() {
        true => game.owners.iter().map(|o| o.0).collect(),
        false => game.seats.iter().map(|s| s.1).collect(),
    };
    let plays = |r: u8| game.kingdom.realms.get(r as usize).is_some_and(|x| x.in_play && (x.is_human || r == game.player));
    let people: Vec<u8> = named.into_iter().filter(|&r| plays(r)).collect();
    if people.len() > 1 { people } else { Vec::new() }
}

fn fight(ctx: &Ctx, live: &crate::battlefield::LiveBattle, people: &[u8], shown: &Palette) -> Fight {
    let game = &*ctx.game;
    let county = (!live.skirmish).then(|| message::county_name(ctx, live.county));
    let (picture, dots) = battlefield::field_picture(ctx, live).map_or((None, [0; 2]), |mut p| {
        let table: [u8; 256] = core::array::from_fn(|i| l2_view::ink::nearest(shown, p.palette.rgb(i as u8)));
        p.raster.remap(&table);
        (Some(p.raster), p.dots.map(|d| table[d as usize]))
    });
    let mut sides: Vec<(bool, Side)> = [l2_sim::SIDE_B, l2_sim::SIDE_A]
        .into_iter()
        .zip(dots)
        .map(|(side, dot)| {
            let owner = crate::command::side_owner(game, live, side).unwrap_or(0);
            // `levy::OWNERLESS`: `L2.eng` 99, *"The people."*, as `Screen_BattlePrompt` `0x00422D22` has it [V]; [D] ours drops the quotes and the full stop here.
            let lord = (1..game.kingdom.realms.len() as u8).contains(&owner) && owner != l2_kingdom::levy::OWNERLESS;
            let name = if lord { name(ctx, owner) } else { ownerless(ctx).trim_matches(['"', '.']).to_string() };
            (owner == game.player, Side { name, dot, men: live.runner.men_of_side(side), person: lord.then(|| people.contains(&owner)) })
        })
        .collect();
    sides.sort_by_key(|s| !s.0);
    Fight { county, sides: sides.into_iter().map(|s| s.1).collect(), picture }
}

#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
