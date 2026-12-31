//! C410: what a row and the side beside the list say about a save, read by the loader the
//! load itself uses ([`crate::saves::read_path_with`]).

use std::path::Path;

use crate::save::LoadError;
use crate::saves;
use crate::screen::Ctx;
use crate::screens::{map, message};
use l2_view::chrome::{Minimap, MINIMAP_DIM};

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
}

impl Why {
    pub fn text(&self) -> String {
        match self {
            Why::Older => "From an older version".into(),
            Why::Newer => "From a newer version".into(),
            Why::NeedsMap(m) => format!("Needs the map {m}"),
            Why::Damaged => "Damaged file".into(),
        }
    }
}

pub struct Lord {
    pub name: String,
    pub realm: u8,
    /// The row of [`chrome::MINIMAP_REALM_RAMP`] its counties are drawn in.
    pub colour: u8,
    pub counties: usize,
}

pub struct Known {
    pub map: String,
    pub season: String,
    pub year: i32,
    pub crowns: i32,
    pub counties: usize,
    pub skirmish: bool,
    /// The county of the battle the save was made in.
    pub battle: Option<String>,
    /// C257: how many people played it, from `Game::owners`; 0 for a single player game.
    pub people: usize,
    /// The player's own realm first.
    pub lords: Vec<Lord>,
    pub minimap: Option<Minimap>,
    pub owner: Vec<u8>,
    /// County, and the middle of its widest part on the map.
    pub marks: Vec<(u8, (i32, i32))>,
}

impl Facts {
    pub fn read(path: &Path, ctx: &Ctx) -> Facts {
        match saves::read_path_with(path, ctx.game.kingdom.tables, ctx.assets.custom_maps()) {
            Ok(mut game) => Facts::Known(Box::new(Known::of(&Ctx { game: &mut game, assets: ctx.assets }))),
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
        _ => Why::Damaged,
    }
}

impl Known {
    pub fn of(ctx: &Ctx) -> Known {
        let (game, k) = (&*ctx.game, &ctx.game.kingdom);
        let n = k.county_count;
        let owner: Vec<u8> = (0..=n).map(|c| if c == 0 { 0 } else { k.counties[c].owner }).collect();
        let me = game.player;
        let mut lords: Vec<Lord> = (1..k.realms.len() as u8)
            .filter_map(|r| {
                let counties = owner.iter().filter(|&&o| o == r).count();
                let colour = game.minimap_ramp(r);
                let name = if r == me { "You".to_string() } else { crate::text::shown_name(&message::lord_name(ctx, r)).to_string() };
                (counties > 0).then_some(Lord { name, realm: r, colour, counties })
            })
            .collect();
        lords.sort_by_key(|l| l.realm != me);
        let minimap = ctx.assets.minimap(game.map_slot);
        let marks = minimap.as_ref().map_or_else(Vec::new, |m| middles(&m.counties));
        let battle = game.battle.as_deref();
        Known {
            // [D] #47: `map_name` appends the file's name when two maps share a name.
            map: game.custom_map.as_ref().map_or_else(|| map::map_name(ctx), |m| m.name.clone()),
            season: map::season_text(ctx.assets, k.season),
            year: k.year,
            crowns: k.realms.get(me as usize).map_or(0, |r| r.gold),
            counties: n,
            skirmish: battle.is_some_and(|b| b.skirmish),
            battle: battle.filter(|b| !b.skirmish).map(|b| message::county_name(ctx, b.county)),
            people: game.owners.len(),
            lords,
            minimap,
            owner,
            marks,
        }
    }

    pub fn row_text(&self) -> String {
        if self.skirmish {
            return "Skirmish".into();
        }
        let mut s = format!("{} {} {}", self.map, self.season, self.year);
        if self.battle.is_some() {
            s += ", battle";
        }
        if self.people > 0 {
            s += ", network";
        }
        s
    }

    pub fn lines(&self) -> Vec<String> {
        if self.skirmish {
            return vec!["Skirmish".into()];
        }
        let mine = self.lords.first().filter(|l| l.name == "You").map_or(0, |l| l.counties);
        let mut out = vec![
            self.map.clone(),
            format!("{} {}", self.season, self.year),
            format!("{mine} of {} counties", self.counties),
            if self.crowns == 1 { "1 crown".into() } else { format!("{} crowns", self.crowns) },
        ];
        if let Some(c) = &self.battle {
            out.push(format!("Battle in {c}"));
        }
        if self.people > 0 {
            out.push(format!("Network game, {} players", self.people));
        }
        out
    }

    /// 0 is the ramp's unowned row.
    pub fn tint(&self, realm: u8) -> u8 {
        self.lords.iter().find(|l| l.realm == realm).map_or(0, |l| l.colour)
    }

    /// The number on a lord's counties and beside its name.
    pub fn number(&self, realm: u8) -> Option<usize> {
        self.lords.iter().position(|l| l.realm == realm).map(|i| i + 1)
    }
}

/// For each county, the pixel farthest from its border, so a mark sits inside it.
fn middles(counties: &[u8]) -> Vec<(u8, (i32, i32))> {
    let dim = MINIMAP_DIM as usize;
    let mut depth = vec![0i32; counties.len()];
    let at = |d: &[i32], x: usize, y: usize, c: u8| if counties[y * dim + x] == c { d[y * dim + x] } else { 0 };
    for pass in 0..2 {
        for step in 0..dim * dim {
            let i = if pass == 0 { step } else { dim * dim - 1 - step };
            let (x, y, c) = (i % dim, i / dim, counties[i]);
            if c == 0 || x == 0 || y == 0 || x + 1 == dim || y + 1 == dim {
                continue;
            }
            let near = if pass == 0 {
                [(x - 1, y), (x, y - 1), (x - 1, y - 1), (x + 1, y - 1)]
            } else {
                [(x + 1, y), (x, y + 1), (x + 1, y + 1), (x - 1, y + 1)]
            };
            let best = near.iter().map(|&(nx, ny)| at(&depth, nx, ny, c)).min().unwrap_or(0) + 1;
            depth[i] = if pass == 0 { best } else { depth[i].min(best) };
        }
    }
    let mut best: Vec<(u8, usize)> = Vec::new();
    for (i, &c) in counties.iter().enumerate().filter(|(_, &c)| c != 0) {
        match best.iter_mut().find(|(k, _)| *k == c) {
            Some((_, b)) if depth[i] > depth[*b] => *b = i,
            Some(_) => {}
            None => best.push((c, i)),
        }
    }
    best.into_iter().map(|(c, i)| (c, ((i % dim) as i32, (i / dim) as i32))).collect()
}
