//! An original save made mid-turn resumes at its saved phase (issue 6; `Turn_Tick` `0x0049A010`).

use l2_formats::save::Save;
use l2_game::scenario;
use l2_game::turn::{end_turn_opening, end_turn_to_autosave, reach_players_turn};
use l2_game::Game;
use l2_kingdom::phase::Phase;
use l2_kingdom::tables::Tables;

const TURN_PHASE: u32 = 0x0056_9584;
const TURN_PHASE_STEP: u32 = 0x0053_F658;
const SIEGE_CURSOR: u32 = 0x0057_CAD4;

fn patched(name: &str, edits: &[(u32, i32)]) -> Option<Save> {
    let path = l2_testkit::find(&l2_testkit::fixtures_dir()?, name)?;
    let exe = l2_testkit::executable()?;
    let mut bytes = std::fs::read(path).unwrap();
    let layout = Save::open(&exe, &bytes).unwrap().layout().clone();
    for &(va, value) in edits {
        let at = layout.offset_of(va).expect("a saved global");
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    Some(Save::open(&exe, &bytes).unwrap())
}

fn load(save: &Save) -> Game {
    scenario::from_save(save, Tables::DEFAULT).expect("the fixture loads")
}

fn besieger(game: &Game) -> usize {
    let found = game.kingdom.campaign.units.iter().find(|(_, u)| u.siege_seasons_left > 0);
    found.expect("an army with engines still to build").0
}

fn seasons_left(game: &Game, id: usize) -> u8 {
    game.kingdom.campaign.units.get(id).unwrap().siege_seasons_left
}

/// Phase 4 at step 48010 in a siege: phases 1-3 of that turn already ran, so the countdown
/// stays where the save has it until the next turn's phase 2.
/// Ablation: delete `game.kingdom.turn = turn.clone()` in `resume_turn` and the phase and step asserts fail.
#[test]
fn a_phase_four_save_does_not_run_the_turns_phases_one_to_three_again() {
    let edits = [(TURN_PHASE, 4), (TURN_PHASE_STEP, 48010)];
    let (Some(resumed), Some(boundary)) =
        (patched("siege-old_turn.sav", &edits), patched("siege-old_turn.sav", &[]))
    else {
        l2_testkit::skip!("no siege-old_turn.sav fixture")
    };
    let (mut resumed, mut boundary) = (load(&resumed), load(&boundary));
    let id = besieger(&boundary);
    let before = seasons_left(&resumed, id);

    assert_eq!(resumed.kingdom.turn.phase, Phase::PlayersTurn);
    assert_eq!(resumed.kingdom.turn.step, 48010);
    assert!(resumed.kingdom.turn.players_turn_open);

    end_turn_to_autosave(&mut resumed).expect("the turn machine asked nothing");
    end_turn_to_autosave(&mut boundary).expect("the turn machine asked nothing");
    assert_eq!(seasons_left(&resumed, id), before, "resumed in phase 4");
    assert_eq!(seasons_left(&boundary, id), before - 1, "from phase 1 the phase-2 build tick runs first");
}

/// Phase 2 past step 0: the sweep resumes at `g_siegeCursor`, so an army before it ticks and one after it does not.
/// Ablation: delete the `crate::turn::resume_siege(…)` call in `resume_turn` and the cursor-on-the-army case fails.
#[test]
fn a_phase_two_save_resumes_the_siege_sweep_at_the_saved_cursor() {
    let Some(boundary) = patched("siege-old_turn.sav", &[]) else {
        l2_testkit::skip!("no siege-old_turn.sav fixture")
    };
    let cursor_at = |at: usize| {
        let save = patched(
            "siege-old_turn.sav",
            &[(TURN_PHASE, 2), (TURN_PHASE_STEP, 82), (SIEGE_CURSOR, at as i32)],
        )
        .unwrap();
        let mut game = load(&save);
        let id = besieger(&game);
        let before = seasons_left(&game, id);
        reach_players_turn(&mut game).expect("the opening reaches phase 4");
        (id, before, seasons_left(&game, id))
    };
    let id = besieger(&load(&boundary));
    let (_, before, on_it) = cursor_at(id);
    let (_, _, past_it) = cursor_at(id + 1);
    assert_eq!(on_it, before - 1, "cursor on the army: its build tick runs");
    assert_eq!(past_it, before, "cursor past the army: the sweep never reaches it");
}

/// A save from the original at phase 4 waits there: no opening to run, and End Turn runs 5-7 and wraps.
/// Ablation: delete `game.kingdom.turn = turn.clone()` in `resume_turn` and the phase assert fails.
#[test]
fn a_real_phase_four_save_waits_in_phase_four() {
    let save = l2_testkit::fixture!("fought-end.sav");
    let mut game = load(&save);
    let g = save.globals().unwrap();
    assert_eq!(game.kingdom.turn.phase, Phase::PlayersTurn);
    assert_eq!(game.kingdom.turn.step, g.turn_phase_step as u32);
    assert_eq!(game.kingdom.turn.ai_cursor as i32, g.ai_cursor);
    assert!(end_turn_opening(&mut game).expect("no opening").is_empty());
    assert_eq!(game.kingdom.turn.phase, Phase::PlayersTurn);
    end_turn_to_autosave(&mut game).expect("the turn machine asked nothing");
    assert_eq!((game.kingdom.turn.phase, game.kingdom.turn.step), (Phase::NeutralCounties, 0));
}

/// A load restarts the AI programs of every realm with strength (`FUN_004976A1` `0x004976A1`), an autosave's too: #579.
/// Ablation: delete the `restart_ai_programs()` call in `resume_turn`.
#[test]
fn every_load_restarts_the_ai_programs() {
    let (Some(phase4), Some(phase2), Some(autosave)) = (
        patched("fought-end.sav", &[]),
        patched("siege-aftersie.sav", &[]),
        patched("siege-old_turn.sav", &[]),
    ) else {
        l2_testkit::skip!("no fixtures")
    };
    let steps = |g: &Game| -> Vec<i32> {
        g.kingdom.realms.iter().skip(1).filter(|r| r.strength != 0).map(|r| r.ai_step).collect()
    };
    assert!(steps(&load(&phase4)).iter().all(|&s| s == 1));
    assert!(steps(&load(&phase2)).iter().all(|&s| s == 1));
    assert!(steps(&load(&autosave)).iter().all(|&s| s == 1), "an autosave too");
}

/// The turn after a load keeps the file's totals for the person's realm: step 0 is what recounts them, and
/// `FUN_004976A1` (`0x004976A1`) skipped it. Ablation: the autosave test back in `resume_turn`: 1869 people.
#[test]
fn a_loaded_autosave_keeps_the_persons_totals_for_one_turn() {
    let Some(save) = patched("siege-old_turn.sav", &[]) else { l2_testkit::skip!("no siege-old_turn.sav") };
    let mut game = load(&save);
    let totals = |g: &Game| {
        let r = &g.kingdom.realms[g.player as usize];
        (r.population_total, r.mean_happiness, r.total_men)
    };
    let saved = totals(&game);
    reach_players_turn(&mut game).expect("the opening reaches phase 4");
    for _ in 0..10 {
        l2_game::turn::tick_ai_frame(&mut game);
    }
    assert_eq!(totals(&game), saved, "the turn of the load");
    end_turn_to_autosave(&mut game).expect("the turn machine asked nothing");
    reach_players_turn(&mut game).expect("the opening reaches phase 4");
    for _ in 0..10 {
        l2_game::turn::tick_ai_frame(&mut game);
    }
    assert_ne!(totals(&game), saved, "the next turn recounts");
}

/// A real phase-2 save (step 82, cursor 5) finishes its opening and reaches phase 4.
/// Ablation: delete `game.kingdom.turn = turn.clone()` in `resume_turn` and the phase-2 assert fails.
#[test]
fn a_real_phase_two_save_reaches_phase_four() {
    let Some(save) = patched("siege-aftersie.sav", &[]) else { l2_testkit::skip!("no siege-aftersie.sav") };
    let mut game = load(&save);
    assert_eq!(game.kingdom.turn.phase, Phase::ArmyMovement);
    reach_players_turn(&mut game).expect("the opening reaches phase 4");
    assert_eq!(game.kingdom.turn.phase, Phase::PlayersTurn);
}
