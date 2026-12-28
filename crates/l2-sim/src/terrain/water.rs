use super::builder::{match_table, WATER};
use super::Cell;

/// Byte `+0x0B` of each entry of `0x004D7610`, which `FUN_0046C2DE` (`0x0046C2DE`) advances and only the two open-field
/// builders clear (`FUN_0046C40C`, `00470000.c:4737`, `:4991`), so a sweep starts where the last one stopped. `[V]`
pub struct WaterCounters([u8; WATER.len()]);

impl WaterCounters {
    /// [D] The original keeps the bytes in the table for the whole run; ours reads them off the frames. Every match
    /// writes `base + counter`, so an entry's last cell in scan order shows its byte. Only the variant differs, never
    /// the bank, where an entry has no cell left (it restarts at 0), after `Castle_LoadRuins` (`0x004AEA70`) lays the
    /// last siege's frames, and in a second castle battle of one run (`moat_autotile` starts at 0).
    pub fn left_by(cells: &[Cell], is_water: impl Fn(&Cell) -> bool) -> Self {
        let mut counters = [0; WATER.len()];
        for c in cells.iter().filter(|c| is_water(c)) {
            let entry = WATER.iter().position(|p| c.gfx.checked_sub(p.base).is_some_and(|n| n < p.variants));
            if let Some(i) = entry {
                counters[i] = c.gfx - WATER[i].base;
            }
        }
        WaterCounters(counters)
    }

    /// `FUN_0046C2DE(0x4D7610, 0x31)` (`0x0046C2DE`): the frame is `+8` plus the advanced `+0x0B`. `[V]`
    pub fn frame(&mut self, mask: [bool; 8]) -> Option<u8> {
        match_table(&WATER, &mut self.0, mask).map(|h| h.base.wrapping_add(h.counter))
    }
}
