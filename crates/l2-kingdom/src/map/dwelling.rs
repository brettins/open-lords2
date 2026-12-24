//! `County_UpdateDwellings` (`0x004684C6`): a county's four dwelling plots follow its population.
use super::*;

/// County `+0x80`, four `i32` slots ending on `fieldProgress` at `+0x90`.
pub const DWELLING_PLOTS: usize = 4;

/// [V] `Population_UpdateAll` (`0x00449EF3`) makes five `County_UpdateDwellings` calls: `pop < 0x259` → 0 … `< 0x641` → 3, else 4.
const DWELLINGS_BY_POPULATION: [(i32, usize); DWELLING_PLOTS] =
    [(0x259, 0), (0x3E9, 1), (0x579, 2), (0x641, 3)];

pub fn dwellings_wanted(population: i32) -> usize {
    DWELLINGS_BY_POPULATION
        .iter()
        .find(|(limit, _)| population < *limit)
        .map_or(DWELLING_PLOTS, |&(_, n)| n)
}

/// `0x3B` beside `0x10`, `0x3C` beside `0x11`/`0x12` (`County_UpdateDwellings`) and `0x13` (`Unit_BurnDwelling`, `0x00468AE2`).
pub fn dwelling_frame(content: u8) -> u8 {
    if content == terrain::DWELLING {
        0x3B
    } else {
        0x3C
    }
}

/// `County_FindDwellingPlots` (`0x00468C41`)'s sweep: this county's plane-0 `0x10` tiles, in tile order.
pub fn plot_tiles<'a>(flags: &'a [u8], county: &'a [u8], id: u8) -> impl Iterator<Item = usize> + 'a {
    (0..flags.len().min(county.len()))
        .filter(move |&t| flags[t] & flags::PLOT != 0 && county[t] == id)
}

impl CampaignMap {
    /// `County_FindDwellingPlots`' four slots; a county with three leaves slot 3 at tile 0.
    /// [D] a fifth is dropped: the original writes it onto `fieldProgress` (`+0x90`), which
    /// `County_CollectFieldTiles(1)` (`0x0046DA4B`) zeroes before anything reads it.
    pub fn find_dwelling_plots(&self, id: u8) -> [u16; DWELLING_PLOTS] {
        let mut plots = [0u16; DWELLING_PLOTS];
        for (slot, t) in plots.iter_mut().zip(plot_tiles(&self.flags, &self.county, id)) {
            *slot = t as u16;
        }
        plots
    }

    /// `County_UpdateDwellings` (`0x004684C6`). Slot 3 of a three-plot county is tile 0, raised
    /// and razed like the rest: the original has no zero guard [V].
    /// [D] `frame` and `savedFrame` are used only where the map carries them; a new game draws from the file.
    pub fn update_dwellings(&mut self, plots: &[u16; DWELLING_PLOTS], wanted: usize) {
        for (slot, &plot) in plots.iter().enumerate() {
            let t = plot as usize;
            if slot < wanted {
                let content = match self.terrain[t] {
                    terrain::DWELLING_BURNT => 0x12,
                    0x12 => 0x11,
                    _ => terrain::DWELLING,
                };
                self.terrain[t] = content;
                self.bank[t] = (self.bank[t] & !BANK_SELECTOR) | BANK_TOWN | BANK_OVERLAY;
                self.flags[t] |= flags::PLOT;
                if let Some(f) = self.frame.get_mut(t) {
                    *f = dwelling_frame(content);
                }
            } else {
                // 00460000.c:5538, 5566: `bVar1` is the flags byte read before `flags &= 0xEF`.
                let boundary = self.flags[t] & flags::BOUNDARY != 0;
                if let (Some(f), Some(&saved)) = (self.frame.get_mut(t), self.saved_frame.get(t)) {
                    *f = saved;
                }
                self.bank[t] &= !BANK_SELECTOR;
                self.flags[t] &= !flags::PLOT;
                if boundary {
                    self.bank[t] |= BANK_ROADS;
                }
                self.bank[t] &= !BANK_OVERLAY;
                self.terrain[t] = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests;
