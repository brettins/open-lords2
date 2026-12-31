//! A save taken mid-battle resumes it: `FUN_004976A1` (`0x004976A1`),
//! `g_battlePhase` 2 -> screen 0x29. Ablation: drop the `saved_battle::resume`
//! call in `scenario::campaign_from_save` and the first assertion fails.
use l2_formats::save::Save;
use l2_kingdom::tables::Tables;

/// `g_battleMenA`, `g_battleMenB`.
const MEN_A: u32 = 0x0053_F028;
const MEN_B: u32 = 0x0055_3C58;

/// `g_battleMen` (`0x00554480`, stride `0x1B0`): owner `+0x2C`, x/y `+0x20`/`+0x22`.
fn saved_men(save: &Save) -> Vec<(u8, u8)> {
    (1..=80u32)
        .map(|i| 0x0055_4480 + i * 0x1B0)
        .filter(|&r| save.u8_at(r + 0x2C).unwrap() != 0)
        .map(|r| (save.i16_at(r + 0x20).unwrap() as u8, save.i16_at(r + 0x22).unwrap() as u8))
        .collect()
}

#[test]
fn a_battle_saved_on_the_field_is_on_the_field_after_the_load() {
    for name in ["battle-during.sav", "siege-sieging.sav", "noorders-start.sav"] {
        let save: Save = l2_testkit::fixture!(name);
        let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
        let live = game.battle.as_ref().unwrap_or_else(|| panic!("{name}: no battle"));
        let r = &live.runner;
        let ours: Vec<(u8, u8)> = r
            .fighters
            .iter()
            .filter(|f| r.sim.figures[f.sim].is_alive())
            .map(|f| (f.x, f.y))
            .collect();
        assert_eq!(ours, saved_men(&save), "{name}: every live man where the save put him");
    }
}

#[test]
fn a_save_taken_on_the_map_loads_no_battle() {
    let save: Save = l2_testkit::fixture!("battle-before.sav");
    let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    assert!(game.battle.is_none());
}

/// DAT_0053F084 comes back from the save: Battle_CheckOutcome 0x00477DFC's film column.
/// Ablation: drop the `films.battle` line in `scenario::from_save`.
#[test]
fn the_battle_film_column_is_the_saves() {
    let save: Save = l2_testkit::fixture!("siege-sieging.sav");
    let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    assert_eq!(game.films.battle, 1);
}

/// FUN_004782C5 0x004782C5 `00470000.c:3452-3459`: a loaded battle ends on screen 0x13 too.
/// Ablation: drop the `game.turn.is_none()` arm in `turn::finish_battle` and this is `Stuck`.
#[test]
fn a_battle_loaded_from_a_save_ends_on_its_report() {
    use l2_game::turn::{self, TurnStep};
    let save: Save = l2_testkit::fixture!("battle-during.sav");
    let mut game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    assert!(matches!(turn::finish_battle(&mut game), TurnStep::Report(_)));
    assert!(matches!(turn::dismiss_report(&mut game), TurnStep::Running));
    assert!(game.battle.is_none() && turn::pending_report(&game).is_none());
}

/// UnitOrder_FieldFoot 00480000.c:4393 reads `DAT_00553080[DAT_005653f8]`, save blocks 191 and 56:
/// cursor 1, entry 41. Ablation: drop the `saved_playlist` line in `saved_battle::resume`.
#[test]
fn a_loaded_battle_keeps_the_saves_engagement_budget() {
    let save: Save = l2_testkit::fixture!("battle-during.sav");
    let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    assert_eq!(game.kingdom.campaign.field_playlist.cursor(), 1);
    assert_eq!(game.battle.as_ref().unwrap().runner.ai.engagement_budget, 41);
}

/// Save_Read 0x004ADFE6 keeps block 56 as saved; a siege's Battlefield_BuildCastle 0x0047C4BA
/// never bumps it. Ablation: drop `if siege { cursor }` in `saved_battle::saved_playlist`.
#[test]
fn a_loaded_siege_keeps_the_saved_cursor_and_its_budget() {
    let save: Save = l2_testkit::fixture!("siege-sieging.sav");
    let cursor = save.i32_at(0x0056_53F8).unwrap() as usize;
    let budget = save.u8_at(0x0055_3080 + cursor as u32).unwrap();
    let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    assert_eq!(game.kingdom.campaign.field_playlist.cursor(), cursor);
    assert_eq!(game.battle.as_ref().unwrap().runner.ai.engagement_budget as u32, budget as u32);
}

/// C416. Ablation: `look_where_saved` in `saved_battle::resume`; the census is `g_battleMenB` and `g_battleMenA`,
/// `Battle_CountMenByType`'s last frame before the save.
#[test]
fn a_loaded_battle_looks_where_it_did_and_counts_the_same_men() {
    for name in ["battle-during.sav", "siege-sieging.sav", "noorders-start.sav"] {
        let save: Save = l2_testkit::fixture!(name);
        let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
        let live = game.battle.as_ref().expect("a battle");
        let at = |va| save.i32_at(va).unwrap();
        assert_eq!(live.cam, (at(0x0055_CE70), at(0x0056_78A0)), "{name}");
        let men = |side| live.runner.men_of_side(side) as i32;
        assert_eq!((men(l2_sim::SIDE_B), men(l2_sim::SIDE_A)), (at(MEN_A), at(MEN_B)), "{name}");
    }
}

/// `BattleMan_RecomputeStrength` (`0x00481ABB`) against the save: every soldier's `band` (`+0x197`) and `meleeAttack` (`+0x19C`).
/// Ablation: `mpf` for the size class's figure in `raise_troop`.
#[test]
fn a_loaded_battles_soldiers_are_as_strong_as_the_save_has_them() {
    for name in ["battle-during.sav", "noorders-start.sav", "fought-start.sav"] {
        let save: Save = l2_testkit::fixture!(name);
        let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
        let r = &game.battle.as_ref().expect("a battle").runner;
        let saved: Vec<(u8, i16)> = (1..=80u32)
            .map(|i| 0x0055_4480 + i * 0x1B0)
            .filter(|&m| save.u8_at(m + 0x2C).unwrap() != 0)
            .map(|m| (save.u8_at(m + 0x197).unwrap(), save.i16_at(m + 0x19C).unwrap()))
            .collect();
        let ours: Vec<(u8, i16)> = r
            .fighters
            .iter()
            .map(|f| &r.sim.figures[f.sim])
            .map(|f| (f.strength_band(), f.stats().attack(f.strength_band()) as i16))
            .collect();
        assert!(saved.iter().any(|s| s.0 > 0), "{name}: a weakened soldier");
        assert_eq!(ours, saved, "{name}");
    }
}
