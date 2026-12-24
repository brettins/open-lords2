#![allow(unused_imports)]
use super::*;
use super::audio_coverage::*;
use super::*;
use super::events::*;
use super::determinism::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use l2_game::audio::{self, names, Audio, Request, TroopCries};
use l2_game::battlefield::{self as bf, cry, Cry, LiveBattle};
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::Game;
use l2_sim::runner::{Army, BattleRunner};
use l2_sim::{Cues, Troop, SIDE_A, SIDE_B};

/// The literals are cells of `g_troopSounds` (`0x004DB0D0`) as the bytes hold
/// them. Ablation: read the counter before stepping it and the first assertion
/// gets `Peas_U1.wav`; drop the `class == 3` clause and the `_M` row walks into
/// `Peas_U5.wav`.
#[test]
fn a_troop_cry_is_a_round_robin_that_starts_at_take_one() {
    let mut cries = TroopCries::default();
    let peasants_selected: Vec<_> =
        (0..5).map(|_| cries.cry(Troop::Peasants.index() as u8, cry::SELECTED)).collect();
    assert_eq!(
        peasants_selected,
        [Some("Peas_U2.wav"), Some("Peas_U3.wav"), Some("Peas_U4.wav"), Some("Peas_U1.wav"), Some("Peas_U2.wav")]
    );
    for _ in 0..4 {
        assert_eq!(cries.cry(Troop::Peasants.index() as u8, cry::MOAT), Some("Peas_M1.wav"));
    }
    assert_eq!(cries.cry(Troop::Peasants.index() as u8, cry::ORDERED), Some("Peas_P2.wav"));
    assert_eq!(cries.cry(Troop::Knights.index() as u8, cry::ATTACK), Some("Knig_E2.wav"));
    assert_eq!(cries.cry(Troop::Swordsmen.index() as u8, cry::MOAT), Some("Pike_M1.wav"));
    assert_eq!(cries.cry(Troop::Catapults.index() as u8, cry::SELECTED), None);
    assert_eq!(cries.cry(Troop::Catapults.index() as u8, cry::ORDERED), Some("movcat.wav"));
}

#[test]
fn the_men_answer_a_pick_a_box_an_order_an_attack_and_the_formation_key() {
    let a = Assets::placeholder();
    let (mut g, mut m) = staged(&[(Troop::Pikemen, 4), (Troop::Archers, 2)], &[(Troop::Knights, 3)]);

    let archer = live(&g)
        .runner
        .fighters
        .iter()
        .enumerate()
        .find(|(i, f)| f.troop == Troop::Archers && live(&g).runner.is_alive(*i))
        .map(|(_, f)| (f.x, f.y))
        .expect("an archer");
    let at = pixel(live(&g), archer);
    click_at(&mut m, &mut g, &a, at);
    assert_eq!(live(&g).cries, [Cry { troop: 5, class: cry::SELECTED }], "the pick");
    assert_eq!(live(&g).runner.selected_count(1), 1);

    box_the_army(&mut m, &mut g, &a);
    assert_eq!(live(&g).runner.selected_count(1), 6);
    assert_eq!(live(&g).cries[1], Cry { troop: 4, class: cry::SELECTED }, "the box");

    let ground = pixel(live(&g), empty_cell(live(&g)));
    click_at(&mut m, &mut g, &a, ground);
    assert_eq!(live(&g).cries[2], Cry { troop: 4, class: cry::ORDERED }, "the order");

    let knight = *cells_of(live(&g), SIDE_B).first().expect("a knight");
    let at = pixel(live(&g), knight);
    click_at(&mut m, &mut g, &a, at);
    assert_eq!(live(&g).cries.len(), 4, "the attack did not cry: {:?}", live(&g).cries);
    assert_eq!(live(&g).cries[3], Cry { troop: 4, class: cry::ATTACK }, "the attack");

    send(&mut m, &mut g, &a, Event::KeyDown(Key::letter('h')));
    assert_eq!(live(&g).cries[4], Cry { troop: 4, class: cry::ORDERED }, "the formation key");
    assert_eq!(live(&g).cries.len(), 5, "and nothing else cried: {:?}", live(&g).cries);
}

/// **`H` cries even when there is nothing to turn and the battle is paused**,
/// because `FUN_0043C77A` calls `Sound_PlayTroopCry(1)` before it looks.
#[test]
fn the_formation_key_cries_with_nothing_held_and_the_battle_paused() {
    let a = Assets::placeholder();
    let (mut g, mut m) = staged(&[(Troop::Swordsmen, 2)], &[(Troop::Knights, 1)]);
    g.battle.as_deref_mut().unwrap().paused = true;
    send(&mut m, &mut g, &a, Event::KeyDown(Key::letter('v')));
    assert_eq!(live(&g).cries, [Cry { troop: 0, class: cry::ORDERED }]);
}

/// **`H` and `V` turn the unit while the battle is paused**, because nothing
/// between the key and the order asks about the pause. The window procedure's
/// `WM_CHAR` arm tests `g_battlePhase == 2 && DAT_0057A0CC == 0`, and
/// `FUN_0043C77A` tests `DAT_00553C6C == 0 && g_appPhase == 3`; the pause word is
/// `DAT_0053F238`, which `Battle_OrderClicked` tests.
///
/// `[V]`
#[test]
fn the_formation_key_turns_the_unit_while_the_battle_is_paused() {
    let a = Assets::placeholder();
    let (mut g, mut m) = staged(&[(Troop::Swordsmen, 4)], &[(Troop::Knights, 1)]);
    box_the_army(&mut m, &mut g, &a);
    let unit = live(&g).current_unit;
    assert_ne!(unit, 0, "the box made no unit to turn");
    assert_eq!(live(&g).runner.units.get(unit).orientation, 0, "a line to start with");

    g.battle.as_deref_mut().unwrap().paused = true;
    send(&mut m, &mut g, &a, Event::KeyDown(Key::letter('v')));
    assert_eq!(live(&g).runner.units.get(unit).orientation, 1, "V did not form a column while paused");
    assert!(live(&g).paused, "and the key is not an unpause");
    send(&mut m, &mut g, &a, Event::KeyDown(Key::letter('h')));
    assert_eq!(live(&g).runner.units.get(unit).orientation, 0, "H did not form a line while paused");
}

#[test]
fn an_order_onto_the_moat_is_the_fourth_cry() {
    let a = Assets::placeholder();
    let level = 3; // the first moated level of the stand-in
    let runner = BattleRunner::deploy_siege(
        l2_sim::siege::our_castle(level),
        9,
        l2_sim::Muster { troops: &[(Troop::Knights, 40u32)], owner: 1, human: true, mercenaries: None },
        l2_sim::Muster { troops: &[(Troop::Archers, 8u32)], owner: 2, human: false, mercenaries: None },
        level,
    );
    let mut live_battle = LiveBattle::new(runner, 0, 0, 0, Some(level), 1, 1);
    live_battle.paused = false;
    let knights: Vec<(u8, u8)> = cells_of(&live_battle, SIDE_B);
    let (kx, ky) = knights[0];
    live_battle.cam = ((kx as i32 - 7).clamp(0, 80 - bf::VIEW_COLS), (ky as i32 - 7).clamp(0, 80 - bf::VIEW_ROWS));
    let mut g = Game::new(5);
    g.prefs.tip_screens = false;
    g.player = 1;
    g.battle = Some(Box::new(live_battle));
    let mut m = Machine::new(ScreenId::Battlefield);
    let at = pixel(live(&g), (kx, ky));
    click_at(&mut m, &mut g, &a, at);
    assert_eq!(live(&g).runner.selected_count(1), 1, "a knight is held");

    let field = &live(&g).runner.field;
    let moat = (0..80u8)
        .flat_map(|y| (0..80u8).map(move |x| (x, y)))
        .find(|&(x, y)| {
            field.at(x as usize, y as usize).surface == cry::MOAT_SURFACE
                && live(&g).runner.occupant_of(x, y).is_none()
        })
        .expect("a moated castle has surface 2");
    g.battle.as_deref_mut().unwrap().cam = (
        (moat.0 as i32 - 7).clamp(0, 80 - bf::VIEW_COLS),
        (moat.1 as i32 - 7).clamp(0, 80 - bf::VIEW_ROWS),
    );
    let at = pixel(live(&g), moat);
    click_at(&mut m, &mut g, &a, at);
    assert_eq!(live(&g).cries.last(), Some(&Cry { troop: Troop::Knights.index() as u8, class: cry::MOAT }));
}



/// `Screen_FrameInput`'s `0x2A` ladder, `00420000.c:7428`:
/// `Battle_DragSelect()` then `Battle_OrderClicked()`. A click on empty ground
/// is a press that opens `0x2A` and a release the drag arm declines, so the
/// order is the `0x2A` ladder's second guard. Ablation: drop `order_at` from
/// the release arm in `screens/battlefield/view/screen/screen.rs`.
#[test]
fn a_release_the_drag_declines_is_ordered_from_0x2a() {
    let a = Assets::placeholder();
    let (mut g, mut m) = staged(&[(Troop::Pikemen, 4)], &[(Troop::Knights, 3)]);
    box_the_army(&mut m, &mut g, &a);
    let (x, y) = pixel(live(&g), empty_cell(live(&g)));
    send(&mut m, &mut g, &a, Event::Pointer { x, y });
    send(&mut m, &mut g, &a, Event::Click { x, y });
    assert_eq!(live(&g).screen_id(), 0x2A, "the press opened the drag");
    let before = live(&g).cries.len();
    send(&mut m, &mut g, &a, Event::Release { x, y });
    assert_eq!(live(&g).cries[before..], [Cry { troop: 4, class: cry::ORDERED }]);
}

/// BattleMap_Click 0x00432443 `00430000.c:241` orders through Battle_OrderSelection 0x0043C634,
/// which cries first. Ablation: `click_overview` acting the order without `order_selection`.
#[test]
fn an_order_on_the_overview_cries_like_one_on_the_field() {
    let a = Assets::placeholder();
    let (mut g, mut m) = staged(&[(Troop::Pikemen, 4)], &[(Troop::Knights, 3)]);
    box_the_army(&mut m, &mut g, &a);
    let before = live(&g).cries.len();
    // BattleMap_Click: (x - 0x1E0) / 2, (y - 0x18) / 2 -> cell (10, 10).
    click_at(&mut m, &mut g, &a, (500, 44));
    assert_eq!(live(&g).cries[before..], [Cry { troop: 4, class: cry::ORDERED }]);
}
