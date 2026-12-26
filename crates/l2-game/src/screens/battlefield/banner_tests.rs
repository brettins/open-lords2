//! #263: the keep's banner in a skirmish, which has no campaign unit behind its defender.

use super::*;
use crate::battlefield::LiveBattle;
use crate::game::{Assets, Game};
use l2_sim::{runner::Army, Troop};

/// Ablation: the `live.skirmish` arm of `banner_of` — without it the answer is `None`.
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
    let mut game = Game::new(1);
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

/// Ablate the `clamp` in `draw_pips`: one of 40 held lights nothing, or 39 of 40 the whole bar.
#[test]
fn a_unit_too_big_for_pips_gets_a_bar_that_is_full_only_when_all_are_held() {
    let r = crate::battlefield::BANNERS_MANY.rect(0);
    let lit = |held, all| {
        let mut c = l2_view::Canvas::screen();
        draw_pips(&mut c, r, held, all);
        (0..r.w).filter(|&i| c.at((r.x + i) as usize, (r.y + r.h - 5) as usize) == 0x20).count()
    };
    assert_eq!([lit(1, 40), lit(4, 8), lit(39, 40), lit(40, 40)], [1, 8, 15, 16]);
}
