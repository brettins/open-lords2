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
/// [D] C451: `letter` is [`holds_the_world`], so with `season_scroll` a plain letter holds nothing.
///
/// [D] netcode: a network game winds through `net::frame` whatever is on
/// screen — one peer's screen cannot pause the world — so the original's
/// multiplayer arms (the table's `1`s, `DAT_004E3240`) have no counterpart.
pub fn withheld(byte: Option<u8>, letter: bool, multiplayer: bool) -> bool {
    if multiplayer {
        return false;
    }
    byte.is_some_and(|b| PAUSES.get(b as usize).is_some_and(|&p| p != 0)) || letter
}

/// Whether the open letter stops a single player's ticks: any does under `FUN_004BB978` (`0x004BB978`) [V].
/// [D] C451: with `season_scroll`, only a yes or no question and the ending's.
pub fn holds_the_world(game: &crate::Game) -> bool {
    game.messages.open().is_some_and(|r| {
        !game.prefs.season_scroll || r.answer_widgets().is_some() || r.category == crate::message::category::ENDING
    })
}

/// `FUN_0043AD25` (`0x0043AD25`), run by `Turn_Tick` phase 7 before `Season_Advance`:
/// `if (g_screenId == '"') { Smk_Skip(); … } g_screenId = 0;` [V] `00430000.c:6185`.
/// The film above `depth` (the campaign) it skips. `DAT_004E31B0[0x22]` is 1, which
/// withholds the original's ticks in both modes [V]; ours reaches it in a network game
/// only, where [`withheld`] pauses nothing [D] netcode (lockstep cannot pause per peer).
pub fn season_skips_film(ids: &[super::ScreenId], depth: usize) -> Option<crate::movie::Film> {
    ids.get(depth + 1..)?.iter().rev().find_map(|id| match id {
        super::ScreenId::Movie(f) if !season_keeps(*id) => Some(*f),
        _ => None,
    })
}

/// Whether a screen above the campaign outlives `FUN_0043AD25`'s `g_screenId = 0`
/// (`00430000.c:6185`), which every arm reaches; the arms differ only in
/// `Gfx_LoadCountyMode` and `Screen_Draw(1|2)`, no game state [V]. The scroll is
/// `g_messageGroup`, not a screen [V]; the tip host re-seats from `g_tips` [I].
pub fn season_keeps(id: super::ScreenId) -> bool {
    matches!(id, super::ScreenId::Message | super::ScreenId::Tip) || ends_the_game(id)
}

/// The film that ends this seat's game, and screen `0x1C`. [D] C346: the lockstep world does not
/// close or cover them. `DAT_004E31B0` stops the original's ticks under both, and `Smk_OnFinished`
/// (`0x0042E060`) leaves the session [V].
pub fn ends_the_game(id: super::ScreenId) -> bool {
    use crate::movie::Film;
    matches!(id, super::ScreenId::Conquest | super::ScreenId::Movie(Film::Ending { game_over: true, .. }))
}

/// Screen_FrameInput 0x0042FF10's force_close: pops what `closed_by_turn_end` names while
/// `DAT_0055403C` stands. Presentation only, no world state.
pub(super) fn close_on_turn_end(stack: &mut Vec<Box<dyn super::Screen>>, game: &crate::game::Game) -> bool {
    // [D] C249: a network game closes nothing in phases 1 to 3, where `map_input_shut` lets every seat act.
    let opening = game.networked() && crate::turn::before_players_phase(game);
    if opening || !game.turn_clock.force_close(game.networked()) {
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

    /// FUN_0043AD25 0x0043AD25 writes g_screenId only. Ablation: `|| ends_the_game(id)` in `season_keeps`.
    #[test]
    fn the_season_keeps_the_scroll_the_tip_and_the_end_of_the_game() {
        use super::super::ScreenId;
        assert!(season_keeps(ScreenId::Message) && season_keeps(ScreenId::Tip), "g_messageGroup, g_tips");
        let film = |game_over| {
            let record = crate::message::Record::default();
            ScreenId::Movie(crate::movie::Film::Ending { file: "jail.smk", record, game_over })
        };
        assert!(season_keeps(ScreenId::Conquest) && season_keeps(film(true)), "#496");
        assert_eq!(season_skips_film(&[ScreenId::Campaign, film(true)], 0), None);
        assert!(!season_keeps(film(false)), "another lord's film is skipped");
        assert!(!season_keeps(ScreenId::RaiseArmy(1)) && !season_keeps(ScreenId::Court), "0x17, 0x09");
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
