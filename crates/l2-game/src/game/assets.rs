#![allow(unused_imports)]
use super::*;

use unit_frames::*;
use levy::*;
use game_methods::*;
use l2_formats::maps::{MapSet, MapSlot};
use l2_formats::Palette;
use l2_kingdom::county::{LABOUR_CEILING_IGNORED, MAX_COUNTIES};
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::tables::JOB_IDLE_TOWNSFOLK;
use l2_kingdom::{Kingdom, SeasonReport};
use l2_mods::vfs::Vfs;
use l2_view::campaign::{self, MapAssets};
use l2_view::chrome::{Chrome, Minimap};
use l2_view::village::VillageArt;
use l2_view::Ink;
use crate::shell::ShellAssets;
use super::custom_maps::{self, CustomMap, FIRST_CUSTOM_SLOT};
use l2_kingdom::tables::MAX_TAX_RATE;
use l2_kingdom::county::MAX_RATION_SPLIT;

pub struct Assets {
    pub palette: Palette,
    pub ink: Ink,
    pub map: MapAssets,
    pub quirks: Quirks,
    pub wall_clock: Option<i64>,
    /// [D] ours, #192: the desktop refused `pointer_grab::Grab`; the Options row says so.
    pub pointer_refused: bool,
    /// C282: the frame's width, 640 or wider. Presentation; not in the digest.
    pub frame_w: i32,
    /// #276: `window::scale`, the screen pixels to one of the frame's. Presentation; not in the digest.
    pub window_scale: u32,
    pub chrome: Option<Chrome>,
    pub village: Option<VillageArt>,
    /// `T32_bat1.pl8`, its palette and six colours of seven troop sheets — the
    /// battlefield's own artwork, loaded by `Battle_LoadAssets` (`0x004987B7`)
    /// and by nothing else.
    ///
    /// `None` on a partial install, and the battlefield then draws its own flat
    /// ground and a block for each man. That keeps every input arm testable
    /// without the install, and it is safe here for a reason the campaign map's
    /// hit test was not (`docs/decisions.md` C61): **every hotspot on this
    /// screen is a constant out of the binary**, not a consequence of the
    /// artwork,
    pub battle: Option<l2_view::scene::BattleAssets>,
    /// What the shell screens draw with: `L2.eng`, the two panel fonts, and
    /// the per-screen artwork the front end and the management screens load.
    pub shell: ShellAssets,
    pub films: crate::movie::FilmFiles,
    /// `L2help.hlp`, which `Opt_GameHelpContents` (`0x00434942`) hands to `WinHelpA`; `None` on the DOS release.
    pub help: Option<l2_formats::hlp::Hlp>,
    maps: Vec<u8>,
    minimap_files: Vec<Option<Vec<u8>>>,
    custom: Vec<CustomMap>,
}

impl Assets {
    pub fn load(vfs: &Vfs) -> Result<Assets, String> {
        let assets = Assets::art(vfs)?;
        crate::castle::publish_from(|name| vfs.read(name).ok());
        crate::batfield::publish_from(|name| vfs.read(name).ok());
        Ok(assets)
    }

    /// C282: the pictures alone; the castle and field sheets are process globals, and
    /// a test that set them would race a parallel one that reads them unset.
    pub(crate) fn art(vfs: &Vfs) -> Result<Assets, String> {
        let maps = vfs.read("L2_maps.dat").map_err(|e| format!("L2_maps.dat: {e}"))?;
        MapSet::parse(&maps).map_err(|e| format!("L2_maps.dat: {e}"))?;
        let palette = vfs
            .palette(campaign::PALETTE)
            .map_err(|e| format!("{}: {e}", campaign::PALETTE))?;
        let map = MapAssets::load(|name| vfs.read(name).map_err(|e| format!("{name}: {e}")))?;
        let chrome =
            Chrome::load(|name| vfs.read(name).map_err(|e| format!("{name}: {e}"))).ok();
        let village =
            VillageArt::load(|name| vfs.read(name).map_err(|e| format!("{name}: {e}"))).ok();
        let battle = l2_view::scene::BattleAssets::load(
            |name| vfs.read(name).map_err(|e| format!("{name}: {e}")),
            l2_view::figures::Colour::Red,
            l2_view::figures::Colour::Blue,
        )
        .ok();
        let minimap_files = (0..16)
            .map(|n| vfs.read(&Minimap::file_for_slot(n * 4)).ok())
            .collect();
        let mod_maps: Vec<(String, Vec<u8>)> = vfs
            .entries_with_extension("l2map")
            .into_iter()
            .filter_map(|n| Some((n.to_string(), vfs.read(n).ok()?)))
            .collect();
        let mut assets = Assets {
            ink: Ink::for_palette(&palette),
            quirks: Quirks::default(),
            wall_clock: None,
            pointer_refused: false,
            frame_w: l2_view::canvas::WIDTH as i32,
            window_scale: 1,
            palette,
            map,
            chrome,
            village,
            battle,
            shell: ShellAssets::load(vfs),
            films: crate::movie::FilmFiles::index(vfs),
            help: vfs.read("L2help.hlp").ok().and_then(|b| l2_formats::hlp::Hlp::parse(&b)),
            maps,
            minimap_files,
            custom: Vec::new(),
        };
        for problem in assets.add_custom_maps(mod_maps) {
            eprintln!("custom map refused: {problem}");
        }
        Ok(assets)
    }

    pub fn add_custom_maps(&mut self, files: Vec<(String, Vec<u8>)>) -> Vec<String> {
        let first = FIRST_CUSTOM_SLOT + self.custom.len();
        let known: Vec<u64> = self.custom.iter().map(|c| c.id).collect();
        let parsed = custom_maps::parse_all(files, first, &known);
        if !parsed.maps.is_empty() {
            custom_maps::resize_slots(&mut self.maps, first);
        }
        for (c, m) in parsed.maps {
            self.maps.extend_from_slice(m.slot_bytes());
            if let Some(eng) = self.shell.eng.as_mut() {
                for (group, index, text) in custom_maps::names(c.slot, &m) {
                    eng.set_extra(group, index, text);
                }
            }
            self.custom.push(c);
        }
        parsed.refused
    }

    /// The install's own `L2_maps.dat` slot, before any custom map.
    pub fn installed_slot(&self, slot: usize) -> Option<&[u8]> {
        if slot >= FIRST_CUSTOM_SLOT {
            return None;
        }
        self.maps.get(slot * l2_formats::maps::SLOT_LEN..(slot + 1) * l2_formats::maps::SLOT_LEN)
    }

    pub fn custom_maps(&self) -> &[CustomMap] {
        &self.custom
    }

    pub fn custom_map(&self, slot: usize) -> Option<&CustomMap> {
        self.custom.get(slot.checked_sub(FIRST_CUSTOM_SLOT)?)
    }

    /// [D] ours, #48: `Realms_AssignLords` (`0x0049CAAA`) reads `g_scenarioIndex & 3`; a custom map's slot
    /// is per machine, so the file's hash stands in and every peer deals the same lords.
    pub fn deal_index(&self, slot: usize) -> usize {
        self.custom_map(slot).map_or(slot, |c| (c.id & 3) as usize)
    }

    pub fn slot(&self, index: usize) -> Option<MapSlot<'_>> {
        MapSet::parse(&self.maps).ok()?.slot(index).ok()
    }

    /// `FUN_0046A101` `0x0046A101`: the slots whose `MAPnn.PL8` opens, packed
    /// into `DAT_0050A460`; its length is `DAT_00554018`. [V]
    pub fn scenario_slots(&self) -> Vec<usize> {
        (0..FIRST_CUSTOM_SLOT)
            .filter(|s| matches!(self.minimap_files.get(s >> 2), Some(Some(_))))
            .chain(self.custom.iter().map(|c| c.slot))
            .collect()
    }

    pub fn minimap(&self, slot: usize) -> Option<Minimap> {
        if slot >= FIRST_CUSTOM_SLOT {
            return self.custom_map(slot).map(CustomMap::minimap);
        }
        let bytes = self.minimap_files.get(slot >> 2)?.as_ref()?;
        Minimap::load(bytes, slot).ok()
    }

    pub fn placeholder() -> Assets {
        let mut palette_bytes = vec![0u8; Palette::FILE_LEN];
        for i in 0..256usize {
            let v = (i / 4) as u8;
            palette_bytes[i * 3] = v;
            palette_bytes[i * 3 + 1] = v;
            palette_bytes[i * 3 + 2] = v;
        }
        let palette = Palette::from_bytes(&palette_bytes).expect("768 bytes");

        let mut pl8 = vec![0u8; 8 + 16];
        pl8[2] = 1; // one frame
        pl8[8] = 2; // width
        pl8[10] = 2; // height
        pl8[12..16].copy_from_slice(&24u32.to_le_bytes());
        pl8.extend_from_slice(&[1, 2, 3, 4]);
        let map = MapAssets::load(|_| Ok(pl8.clone())).expect("a synthetic sheet parses");

        Assets {
            ink: Ink::for_palette(&palette),
            quirks: Quirks::default(),
            wall_clock: None,
            pointer_refused: false,
            frame_w: l2_view::canvas::WIDTH as i32,
            window_scale: 1,
            palette,
            map,
            chrome: None,
            village: None,
            battle: None,
            shell: ShellAssets::empty(),
            films: crate::movie::FilmFiles::default(),
            help: None,
            maps: vec![0u8; l2_formats::maps::SLOT_LEN],
            minimap_files: vec![None; 16],
            custom: Vec::new(),
        }
    }
}

