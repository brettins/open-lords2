use super::builder::{e, match_table, Pattern};

/// `0x004D7930`, file offset `0xD5B30`, 49 twelve-byte entries: eight pattern
/// bytes, the frame at `+8`, the variant count at `+0x0A`. Entry 47 matches
/// everything, so entry 48 is never reached. [V]
const RUBBLE: [Pattern; 49] = [
    e(1, 1, 1, 1, 1, 1, 1, 1, 0x20, 1),
    e(0, 2, 1, 1, 1, 1, 1, 2, 0x21, 1),
    e(1, 2, 0, 2, 1, 1, 1, 1, 0x23, 1),
    e(1, 1, 1, 2, 0, 2, 1, 1, 0x25, 1),
    e(1, 1, 1, 1, 1, 2, 0, 2, 0x27, 1),
    e(0, 2, 1, 2, 0, 2, 1, 2, 0x2e, 1),
    e(1, 2, 0, 2, 1, 2, 0, 2, 0x2f, 1),
    e(0, 2, 0, 2, 1, 1, 1, 2, 0x22, 1),
    e(1, 2, 0, 2, 0, 2, 1, 1, 0x24, 1),
    e(1, 1, 1, 2, 0, 2, 0, 2, 0x26, 1),
    e(0, 2, 1, 1, 1, 2, 0, 2, 0x28, 1),
    e(0, 2, 0, 2, 1, 0, 1, 2, 0x30, 1),
    e(1, 2, 0, 2, 0, 2, 1, 0, 0x31, 1),
    e(1, 0, 1, 2, 0, 2, 0, 2, 0x32, 1),
    e(0, 2, 1, 0, 1, 2, 0, 2, 0x33, 1),
    e(0, 2, 0, 2, 0, 2, 1, 2, 0x29, 1),
    e(1, 2, 0, 2, 0, 2, 0, 2, 0x2a, 1),
    e(0, 2, 1, 2, 0, 2, 0, 2, 0x2b, 1),
    e(0, 2, 0, 2, 1, 2, 0, 2, 0x2c, 1),
    e(0, 2, 1, 0, 1, 0, 1, 2, 0x36, 1),
    e(1, 2, 0, 2, 1, 0, 1, 0, 0x39, 1),
    e(1, 0, 1, 2, 0, 2, 1, 0, 0x3c, 1),
    e(1, 0, 1, 0, 1, 2, 0, 2, 0x3f, 1),
    e(0, 2, 1, 0, 1, 2, 1, 2, 0x35, 1),
    e(1, 2, 0, 2, 1, 0, 1, 2, 0x38, 1),
    e(1, 2, 1, 2, 0, 2, 1, 0, 0x3b, 1),
    e(1, 0, 1, 2, 1, 2, 0, 2, 0x3e, 1),
    e(0, 2, 1, 2, 1, 0, 1, 2, 0x34, 1),
    e(1, 2, 0, 2, 1, 2, 1, 0, 0x37, 1),
    e(1, 0, 1, 2, 0, 2, 1, 2, 0x3a, 1),
    e(1, 2, 1, 0, 1, 2, 0, 2, 0x3d, 1),
    e(1, 0, 1, 0, 1, 0, 1, 0, 0x8a, 1),
    e(1, 0, 1, 0, 1, 0, 1, 1, 0x86, 1),
    e(1, 1, 1, 0, 1, 0, 1, 0, 0x87, 1),
    e(1, 0, 1, 1, 1, 0, 1, 0, 0x88, 1),
    e(1, 0, 1, 0, 1, 1, 1, 0, 0x89, 1),
    e(1, 0, 1, 1, 1, 0, 1, 1, 0x84, 1),
    e(1, 1, 1, 0, 1, 1, 1, 0, 0x85, 1),
    e(1, 0, 1, 0, 1, 1, 1, 1, 0x80, 1),
    e(1, 1, 1, 0, 1, 0, 1, 1, 0x81, 1),
    e(1, 1, 1, 1, 1, 0, 1, 0, 0x82, 1),
    e(1, 0, 1, 1, 1, 1, 1, 0, 0x83, 1),
    e(1, 0, 1, 1, 1, 1, 1, 1, 0x7c, 1),
    e(1, 1, 1, 0, 1, 1, 1, 1, 0x7d, 1),
    e(1, 1, 1, 1, 1, 0, 1, 1, 0x7e, 1),
    e(1, 1, 1, 1, 1, 1, 1, 0, 0x7f, 1),
    e(0, 0, 0, 0, 0, 0, 0, 0, 0x2d, 1),
    e(2, 2, 2, 2, 2, 2, 2, 2, 0x2d, 1),
    e(0, 0, 0, 0, 0, 0, 0, 0, 0x00, 0),
];

/// `FUN_0046C2DE(0x4D7930, 0x31)` (`0x0046C2DE`), called by `Wall_Collapse`
/// (`0x0047DFE0`): the frame is `+8` plus the entry's counter at `+0x0B`,
/// which stays 0 because every reachable count at `+0x0A` is 1.
pub fn rubble_frame(mask: [bool; 8]) -> Option<u8> {
    let mut counters = [0u8; RUBBLE.len()];
    match_table(&RUBBLE, &mut counters, mask).map(|h| h.base.wrapping_add(h.counter))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: swap entries 0 and 47 of `RUBBLE` and the first assert reads 0x2D.
    #[test]
    fn the_rubble_table_picks_by_the_eight_neighbours() {
        assert_eq!(rubble_frame([true; 8]), Some(0x20), "entry 0");
        assert_eq!(rubble_frame([false; 8]), Some(0x2D), "entry 46");
        let north_shut = [false, true, true, true, true, true, true, true];
        assert_eq!(rubble_frame(north_shut), Some(0x21), "entry 1");
        let only_ne_shut = [true, false, true, true, true, true, true, true];
        assert_eq!(rubble_frame(only_ne_shut), Some(0x7C), "entry 42");
        assert!(RUBBLE[..48].iter().all(|p| p.variants == 1), "+0x0A");
    }
}
