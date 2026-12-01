//! `FUN_004BB978` (`0x004BB978`), the ticks-due count `Battle_Frame` runs
//! `Turn_Tick` + `Units_Tick` (or the battle's passes) that many times for.
//! [V] `004b0000.c:7641`:
//!
//! ```c
//! if ((&DAT_004e31b0)[g_screenId] == '\x02') { if (g_multiplayer == 0) return 0; }
//! else if ((&DAT_004e31b0)[g_screenId] != '\0') return 0;
//! if (g_messageGroup != 0) { if (g_multiplayer == 0) return 0;
//!                            if ((&DAT_004e3240)[g_messageCategory] != '\0') return 0; }
//! ```

/// `DAT_004E31B0`, indexed by `g_screenId`; nonzero stops the tick. [V] read
/// out of `.data`; it holds no `2`, so the single-player-only arm is dead.
pub const PAUSES: [u8; 0x46] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0x00
    0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1, // 0x10
    0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, // 0x20
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 0x30
    1, 1, 1, 1, 1, 1, // 0x40
];

/// Whether this frame's ticks are withheld. `byte` is the top screen's
/// `g_screenId` (the message scroll is not a screen there); `None`, a screen
/// the original does not have, withholds nothing [I].
///
/// [D] netcode: a network game winds through `net::frame` whatever is on
/// screen — one peer's screen cannot pause the world — so the original's
/// multiplayer arms (the table's `1`s, `DAT_004E3240`) have no counterpart.
pub fn withheld(byte: Option<u8>, message_open: bool, multiplayer: bool) -> bool {
    if multiplayer {
        return false;
    }
    byte.is_some_and(|b| PAUSES.get(b as usize).is_some_and(|&p| p != 0)) || message_open
}

/// FUN_004BB978's clock half, `004b0000.c:7638` [V]:
///
/// ```c
/// iVar3 = (100 - _g_optGameSpeed) / 10;
/// if (iVar3 < 10) { …the screen table above…
///   if (((iVar3 != 0) || (g_multiplayer == 0)) && (DVar1 = DVar2, local_8 < iVar3 * 10 + 2)) {
///     local_10 = 0; DVar1 = _DAT_004e5b0c; } }
/// else local_10 = 0;
/// ```
///
/// `local_8` is `timeGetTime() - _DAT_004E5B0C`, restamped only on a tick, so a
/// withheld frame's time counts towards the next. Single player `FUN_0043DE70`
/// returns 1 and row 0 of `DAT_004E3260` is 160 ones [V], so neither withholds.
/// Per seat, never in the digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    since_ms: Option<u32>,
    due: bool,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace { since_ms: None, due: true }
    }
}

impl Pace {
    /// `iVar3 * 10 + 2` ms, or `None` at `iVar3 >= 10`: speed 0 never ticks [V].
    pub fn period_ms(speed: i32) -> Option<u32> {
        let q = (100 - speed.clamp(0, 100)) / 10;
        (q < 10).then(|| (q * 10 + 2) as u32)
    }

    /// One frame of [`crate::TICK_MS`]; whether `Turn_Tick`/`Units_Tick` or the battle's passes run.
    /// At most one a frame: `local_10` is 1 in single player [V]. [D] a remainder under one period
    /// is carried where the original stamps `now`: its frame was far under our 16 ms, and
    /// discarding here would give speed 80 speed 70's rate. More than that is a pause: restamped.
    pub fn frame(&mut self, speed: i32, withheld: bool) -> bool {
        let since = self.since_ms.map_or(u32::MAX, |s| s.saturating_add(crate::TICK_MS));
        self.since_ms = Some(since);
        self.due = !withheld
            && Pace::period_ms(speed).is_some_and(|p| {
                if since < p {
                    return false;
                }
                let over = since - p;
                self.since_ms = Some(if over < p { over } else { 0 });
                true
            });
        self.due
    }

    /// This frame's answer, for the battlefield's passes (`004b0000.c:6940`).
    pub fn due(&self) -> bool {
        self.due
    }
}

/// `FUN_0043AD25` (`0x0043AD25`), run by `Turn_Tick` phase 7 before `Season_Advance`:
/// `if (g_screenId == '"') { Smk_Skip(); … } g_screenId = 0;` [V] `00430000.c:6185`.
/// The film above `depth` (the campaign) it skips. `DAT_004E31B0[0x22]` is 1, which
/// withholds the original's ticks in both modes [V]; ours reaches it in a network game
/// only, where [`withheld`] pauses nothing [D] netcode (lockstep cannot pause per peer).
pub fn season_skips_film(ids: &[super::ScreenId], depth: usize) -> Option<crate::movie::Film> {
    ids.get(depth + 1..)?.iter().rev().find_map(|id| match id {
        super::ScreenId::Movie(f) => Some(*f),
        _ => None,
    })
}

/// Whether a screen above the campaign outlives `FUN_0043AD25`'s `g_screenId = 0`
/// (`00430000.c:6185`), which every arm reaches; the arms differ only in
/// `Gfx_LoadCountyMode` and `Screen_Draw(1|2)`, no game state [V]. The scroll is
/// `g_messageGroup`, not a screen [V]; the tip host re-seats from `g_tips` [I].
pub fn season_keeps(id: super::ScreenId) -> bool {
    matches!(id, super::ScreenId::Message | super::ScreenId::Tip)
}

/// Screen_FrameInput 0x0042FF10's force_close: pops what `closed_by_turn_end` names while
/// `DAT_0055403C` stands. Presentation only, no world state.
pub(super) fn close_on_turn_end(stack: &mut Vec<Box<dyn super::Screen>>, game: &crate::game::Game) -> bool {
    if !game.turn_clock.force_close(game.multiplayer || game.net.lockstep) {
        return false;
    }
    let in_battle = game.battle.is_some();
    let mut closed = false;
    while let Some(id) = stack.last().map(|s| s.id()) {
        if id == super::ScreenId::BattleResult || !crate::turn_clock::closed_by_turn_end(id, in_battle) {
            break;
        }
        stack.pop();
        closed = true;
    }
    closed
}
#[cfg(test)]
mod tests {
    use super::*;

    /// FUN_0043AD25 0x0043AD25: a film over the campaign is skipped; none, nothing.
    #[test]
    fn the_season_turn_skips_a_film_over_the_campaign() {
        use super::super::ScreenId;
        use crate::movie::Film;
        let ids = [ScreenId::Menu, ScreenId::Campaign, ScreenId::Movie(Film::Credits)];
        assert_eq!(season_skips_film(&ids, 1), Some(Film::Credits));
        assert_eq!(season_skips_film(&ids[..2], 1), None);
        assert!(withheld(Some(0x22), false, false), "DAT_004E31B0[0x22] = 1 in single player");
    }

    /// FUN_0043AD25 0x0043AD25 writes g_screenId only.
    #[test]
    fn the_season_keeps_only_the_scroll_and_the_tip() {
        use super::super::ScreenId;
        assert!(season_keeps(ScreenId::Message) && season_keeps(ScreenId::Tip), "g_messageGroup, g_tips");
        assert!(!season_keeps(ScreenId::RaiseArmy(1)) && !season_keeps(ScreenId::Court), "0x17, 0x09");
    }

    fn ticks(speed: i32, frames: u32) -> u32 {
        let mut p = Pace::default();
        (0..frames).filter(|_| p.frame(speed, false)).count() as u32
    }

    /// FUN_004BB978 `004b0000.c:7638`: `iVar3 * 10 + 2` ms a tick, none at speed 0.
    #[test]
    fn game_speed_sets_the_ticks_period() {
        assert_eq!(ticks(90, 100), 100, "Options_SetDefaults' 90 is 12 ms: one every frame");
        assert_eq!(ticks(100, 100), 100, "local_10 is 1: never two a frame");
        for (speed, ms) in [(80, 22), (70, 32), (50, 52), (10, 92)] {
            let want = 1000 * 16 / ms;
            assert!(ticks(speed, 1000).abs_diff(want) <= 1, "speed {speed}: {ms} ms");
        }
        assert_eq!(ticks(0, 1000), 0, "iVar3 = 10: local_10 = 0");
    }

    /// `_DAT_004E5B0C` is restamped only on a tick: a withheld frame's time counts.
    #[test]
    fn a_withheld_frame_keeps_its_time() {
        let mut p = Pace::default();
        assert!(p.frame(10, false));
        assert!((0..12).all(|_| !p.frame(10, true)) && !p.due());
        assert!(p.frame(10, false), "208 ms since the stamp, over 92");
        assert!((0..5).all(|_| !p.frame(10, false)), "and a whole period to the next, not a burst");
    }

    /// DAT_004E31B0: 0x1E (confirm) 0, 0x12/0x13 battle prompt/result 1, 0x32 menu 1.
    #[test]
    fn the_confirm_box_winds_and_the_menu_does_not() {
        assert!(!withheld(Some(0x1E), false, false), "0x1E is 0: the turn runs under Ui_OpenConfirm");
        assert!(withheld(Some(0x12), false, false) && withheld(Some(0x13), false, false));
        assert!(withheld(Some(0x32), false, false));
        assert!(!withheld(Some(0x32), true, true), "[D] netcode: no screen pauses a network game");
    }
}
