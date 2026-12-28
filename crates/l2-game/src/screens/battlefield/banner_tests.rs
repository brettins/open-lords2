//! A skirmish has no campaign unit behind either army: the keep's banner (#263), the outcome (#533).

use super::*;
use crate::battlefield::LiveBattle;
use crate::game::{Assets, Game};
use l2_sim::{runner::Army, Troop};

/// Ablation: the `live.skirmish` arm of `side_owner` — without it the answer is `None`.
/// The dead garrison's figures carry owner 0 (`BattleMan_StateDead`'s clear, `l2_sim` `stepping.rs`).
#[test]
fn a_skirmish_keep_flies_the_defending_realms_shield() {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = l2_sim::runner::BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 12u16)], owner: 1, human: true },
        Army { troops: &[(Troop::Peasants, 8u16)], owner: 2, human: false },
    );
    let mut live = LiveBattle::new(runner, 1, 2, 0, Some(0), 1, 1);
    live.skirmish = true;
    live.runner.sim.figures.iter_mut().for_each(|f| f.owner = 0);
    let mut game = Game::new(1);
    game.battle_master.begin((1, 2), l2_sim::SIDE_B, Default::default(), Default::default());
    game.kingdom.realms[2].shield_index = 4;
    game.battle = Some(Box::new(live));
    let assets = Assets::placeholder();
    let ctx = Ctx { game: &mut game, assets: &assets };
    assert_eq!(BattlefieldScreen::new().banner_of(&ctx), Some((4, 0)));
}

/// `FUN_004B1310` greys through the live palette: `Palette_Set(0x5675A0)` in a siege. [V]
/// Ablate `ground.palette()` in `battle_grey` (the field's for both): the two tables are equal.
#[test]
fn a_siege_greys_through_its_own_palette() {
    use l2_view::scene::Ground;
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no T32_stn1.256");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = Assets::load(&platform.vfs).expect("assets load");
    let siege = assets.shell.palette("T32_stn1.256").expect("the siege palette");
    let grey = battle_grey(&assets, Ground::Stone);
    assert!(grey == l2_view::canvas::shade_table(siege));
    assert!(grey != battle_grey(&assets, Ground::Field), "the two palettes differ");
}

/// `Battle_SelectOutcomeBanner` (`0x00478419`), all six rows, the local player on each side.
/// Ablation: the `live.skirmish` arm of `side_owner` — without it every won row reads as lost.
#[test]
fn a_skirmish_tells_its_winner_that_he_won() {
    use l2_sim::{End, SIDE_A, SIDE_B};
    let pair = |castle: Option<u8>, attacks: bool, winner| {
        let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
        let troops = &[(Troop::Peasants, 8u16)];
        let (att, def) = if attacks { (1, 2) } else { (2, 1) };
        let runner = l2_sim::runner::BattleRunner::deploy_armies(
            field,
            0x5EED,
            Army { troops, owner: att, human: attacks },
            Army { troops, owner: def, human: !attacks },
        );
        let mut live = LiveBattle::new(runner, 1, 2, 0, castle, 1, 1);
        live.skirmish = true;
        live.conclusion = Some(l2_sim::runner::Conclusion { winner, cause: End::Annihilation });
        let mut game = Game::new(1);
        game.battle_master.begin((1, 2), if attacks { SIDE_B } else { SIDE_A }, Default::default(), Default::default());
        outcome_banner(&game, &live)
    };
    assert_eq!(pair(None, true, SIDE_B), 0, "a field battle won in attack");
    assert_eq!(pair(None, false, SIDE_A), 0, "a field battle won in defence");
    assert_eq!(pair(None, true, SIDE_A), 1);
    assert_eq!(pair(None, false, SIDE_B), 1);
    assert_eq!(pair(Some(3), true, SIDE_B), 2, "the siege is won");
    assert_eq!(pair(Some(3), true, SIDE_A), 3);
    assert_eq!(pair(Some(3), false, SIDE_A), 4, "the castle held");
    assert_eq!(pair(Some(3), false, SIDE_B), 5);
}
