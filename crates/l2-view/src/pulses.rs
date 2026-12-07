//! `Tick_Pulses` (`0x004BBC80`) and `FUN_00451F1A` (`0x00451F1A`): `Battle_Frame`
//! (`0x004B99C0`) calls both first in every frame, on every screen [V]. C284.

/// **The gate at the head of `Tick_Pulses` (`0x004BBC80`), and it throws its
/// remainder away.**
///
/// ```c
/// now = timeGetTime();
/// if (0x13 < (int)(now - stamp) || (int)(now - stamp) < 0) {
///     DAT_005AEB2C++;  DAT_0058FCB0 = 1;  stamp = now;     /* now, not +20 */
/// }
/// ```
///
/// `docs/decisions.md` C179, which found it in the armoury walker.
pub const GATE_MS: u32 = 20;

/// `DAT_005AEA54`'s wrap: `if (0xC < n) n = 0`. `Armtorch.pl8` is 13 frames of
/// 77 × 49 followed by 13 of 77 × 48 — the two torches, and the second's
/// `+0x0D` is exactly the first block's length.
pub const TORCH_FRAMES: u8 = 13;

/// `DAT_005AEA48`'s wrap: `if (0x17 < n) n = 0`, and every `Arm_<weapon>.pl8`
/// holds exactly 24 frames of 100 × 100.
pub const WEAPON_FRAMES: u8 = 24;

/// One flag `Tick_Pulses` (`0x004BBC80`) clears and may set again each frame [V].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pulse {
    /// `DAT_0058FCB0`, the 20 ms gate.
    Gate,
    /// `g_pulse80` (`DAT_00591510`): `if (3 < DAT_005AEB2C)`.
    P80,
    /// `g_pulse160` (`DAT_0057D3AC`): `DAT_0058FEB4` past 1.
    P160,
    /// `DAT_0057D3C8`: `DAT_0058FEB0` past 3.
    P320,
    /// `DAT_0058FD08`: `DAT_0058FEB8` past 7.
    P640,
}

/// Not `Copy`: a clock that can be duplicated gets stepped twice (C63).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pulses {
    since_ms: u32,
    /// `DAT_005AEB2C`.
    gates: u8,
    /// `DAT_0058FEB4`, `DAT_0058FEB0`, `DAT_0058FEB8`.
    halves: u8,
    quarters: u8,
    eighths: u8,
    /// `DAT_005AEA54`, 0…12: the armoury's torches.
    pub torch: u8,
    /// `DAT_005AEA48`, 0…23: the weapon turning in the rack panel's well.
    pub weapon: u8,
    /// `DAT_0053E9A4`, 0…15: `FUN_00451F1A`'s damage frame on the campaign map.
    pub damage: u8,
    fired: [bool; 5],
}

impl Pulses {
    /// One `Battle_Frame` (`0x004B99C0`): `Tick_Pulses()` then `FUN_00451f1a()` [V].
    pub fn frame(&mut self, tick_ms: u32) {
        self.fired = [false; 5];
        self.since_ms += tick_ms;
        if self.since_ms >= GATE_MS {
            self.since_ms = 0;
            self.gates += 1;
            self.fired[Pulse::Gate as usize] = true;
        }
        if self.gates <= 3 {
            return;
        }
        self.gates = 0;
        self.fired[Pulse::P80 as usize] = true;
        self.halves = (self.halves + 1) % 2;
        self.fired[Pulse::P160 as usize] = self.halves == 0;
        self.quarters = (self.quarters + 1) % 4;
        self.fired[Pulse::P320 as usize] = self.quarters == 0;
        self.eighths = (self.eighths + 1) % 8;
        self.fired[Pulse::P640 as usize] = self.eighths == 0;
        self.torch = (self.torch + 1) % TORCH_FRAMES;
        self.weapon = (self.weapon + 1) % WEAPON_FRAMES;
        // FUN_00451F1A 0x00451F1A: `if (DAT_00591510 != 0)`, wrapping past 0xf.
        self.damage = (self.damage + 1) % crate::campaign::DAMAGE_FRAMES;
    }

    pub fn fired(&self, pulse: Pulse) -> bool {
        self.fired[pulse as usize]
    }

    /// `Hotspot_Test` (`0x0040E3EE`) runs `DAT_0058feb0 = 0;` on a pressed kind-2 record [V]. C284.
    pub fn restart_p320(&mut self) {
        self.quarters = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **`Tick_Pulses` (`0x004BBC80`) throws its remainder away**: it fires on
    /// the first tick 20 ms after the last and then sets `stamp = now`. At the
    /// 16 ms tick a gate is two ticks, so the 80 ms pulse is eight ticks and
    /// the 160 ms one sixteen — not five and ten. C179.
    #[test]
    fn the_pulse_chain_drops_its_remainder_at_every_rung() {
        let mut p = Pulses::default();
        let mut first = [0u32; 2];
        let mut count = [0u32; 2];
        for n in 1..=240u32 {
            p.frame(16);
            for (k, rung) in [Pulse::P80, Pulse::P160].into_iter().enumerate() {
                if p.fired(rung) {
                    count[k] += 1;
                    if first[k] == 0 {
                        first[k] = n;
                    }
                }
            }
        }
        assert_eq!(first, [8, 16], "80 ms is eight ticks at a 16 ms tick, 160 ms is sixteen");
        assert_eq!(count, [30, 15], "240 ticks, against the 48 and 24 a carry gives");

        let mut slow = Pulses::default();
        slow.frame(1000);
        assert!(slow.fired(Pulse::Gate), "a 1000 ms tick is one gate");
        assert!(!slow.fired(Pulse::P80), "and no pulse");

        let mut exact = Pulses::default();
        let mut pulses = 0;
        for _ in 0..4 {
            exact.frame(GATE_MS);
            pulses += usize::from(exact.fired(Pulse::P80));
        }
        assert_eq!(pulses, 1, "four 20 ms gates are one 80 ms pulse");
    }

    /// `DAT_0058FEB0` and `DAT_0058FEB8` count `g_pulse80`s and fire past 3 and
    /// past 7 [V]. Ablation: wrap `quarters` at 3 and the 320 ms rung runs fast.
    #[test]
    fn the_slow_rungs_divide_the_eighty_millisecond_pulse() {
        let mut p = Pulses::default();
        let mut p80 = 0u32;
        for _ in 0..64 * 4 {
            p.frame(GATE_MS);
            if !p.fired(Pulse::P80) {
                assert!(!p.fired(Pulse::P160) && !p.fired(Pulse::P320) && !p.fired(Pulse::P640));
                continue;
            }
            p80 += 1;
            assert_eq!(p.fired(Pulse::P160), p80 % 2 == 0, "g_pulse160 at pulse {p80}");
            assert_eq!(p.fired(Pulse::P320), p80 % 4 == 0, "DAT_0057D3C8 at pulse {p80}");
            assert_eq!(p.fired(Pulse::P640), p80 % 8 == 0, "DAT_0058FD08 at pulse {p80}");
        }
        assert_eq!(p80, 64);
    }
}
