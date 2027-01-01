//! #457: a skirmish saved, loaded and finished rates as one played straight through.

use crate::older_prefix::as_version;
use l2_game::battlefield::LiveBattle;
use l2_game::game::Assets;
use l2_game::screen::{Ctx, Screen, ScreenId, Transition};
use l2_game::screens::battlefield::BattlefieldScreen;
use l2_game::screens::ratings::{score, Entry, Snapshot};
use l2_game::{save, Game};
use l2_kingdom::tables::Tables;
use l2_sim::{runner::Army, BattleRunner, Side, Troop, SIDE_A, SIDE_B};

fn standing(r: &BattleRunner, side: Side) -> Snapshot {
    let men = r.survivors(side);
    Snapshot::of(std::array::from_fn(|i| men[i] as i32))
}

/// A skirmish run until both armies have lost men; realm 1 is the player, on `side`.
fn half_fought(side: Side) -> Game {
    let mine = [(Troop::Peasants, 30u16), (Troop::Swordsmen, 10)];
    let theirs = [(Troop::Peasants, 24u16), (Troop::Macemen, 8)];
    let me = Army { troops: &mine, owner: 1, human: false };
    let foe = Army { troops: &theirs, owner: 2, human: false };
    // `deploy_armies` raises its first army on `SIDE_B`.
    let (a, b) = if side == SIDE_A { (foe, me) } else { (me, foe) };
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let mut runner = BattleRunner::deploy_armies(field, 0x5EED, a, b);
    let other = if side == SIDE_A { SIDE_B } else { SIDE_A };
    let start = (standing(&runner, side), standing(&runner, other));
    for _ in 0..20_000 {
        if standing(&runner, side) != start.0 && standing(&runner, other) != start.1 {
            break;
        }
        runner.step();
    }
    let left = (runner.men(side) as i32, runner.men(other) as i32);
    assert!((1..start.0.men).contains(&left.0) && (1..start.1.men).contains(&left.1), "not half fought: {left:?}");
    let mut battle = LiveBattle::new(runner, 1, 2, 0, None, 1, 1);
    battle.skirmish = true;
    let mut game = Game::new(5);
    game.player = 1;
    game.battle = Some(Box::new(battle));
    game.battle_master.begin((1, 2), side, start.0, start.1);
    game
}

/// `Battle_CheckOutcome`'s skirmish arm, reached by the autocalc button's yes.
fn finish(game: &mut Game) {
    assert!(game.issue(l2_game::command::BattleOrder { op: l2_game::battlefield::BattleOp::Autocalc }));
    let assets = Assets::placeholder();
    let t = BattlefieldScreen::new().update(&mut Ctx { game, assets: &assets });
    assert_eq!(t, Transition::Replace(ScreenId::Ratings));
}

fn scratch(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("l2-457-{name}-{}", std::process::id()))
}

/// Ablation: the `skirmish::encode`/`decode` pair in `save/mod.rs`, or `book.local_side()` written as 0.
#[test]
fn a_loaded_skirmish_rates_as_one_played_through() {
    let dir = scratch("rates");
    let _saves = l2_game::saves::scoped_dir(&dir);
    for side in [SIDE_A, SIDE_B] {
        let mut kept = half_fought(side);
        let mut back = save::decode(&save::encode(&kept), Tables::DEFAULT).expect("our own bytes");
        assert_eq!(back.battle_master, kept.battle_master);
        finish(&mut kept);
        finish(&mut back);
        let (kept, back) = (kept.battle_master.last, back.battle_master.last);
        assert_eq!(back, kept, "side {side}");
        assert_eq!(score(&back), score(&kept));
        assert!(back.mine.0.men > back.mine.1.men && back.theirs.0.men > back.theirs.1.men);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The last release's saves hold neither army: `docs/agents.md` *A save format bump*.
/// Ablation: `version < SINCE` in `save/skirmish.rs`, or its side taken as `SIDE_A`.
#[test]
fn a_version_13_skirmish_counts_from_the_men_standing_in_it() {
    let game = half_fought(SIDE_B);
    let old = as_version(&save::encode(&game), 13, 1 + 1 + 2 * 7 * 2 + 2 + 1 + 1);
    let back = save::decode(&old, Tables::DEFAULT).expect("13 loads");
    let runner = &back.battle.as_ref().expect("the battle").runner;
    let last = back.battle_master.last;
    assert_eq!(back.battle_master.local_side(), SIDE_B);
    assert_eq!((last.mine.0.men, last.theirs.0.men), (runner.men(SIDE_B) as i32, runner.men(SIDE_A) as i32));
    assert_eq!(last.realms, (1, 2));
}

/// #458 took 15 and left the section alone. Ablation: `SINCE` at 15 in `save/skirmish.rs`.
#[test]
fn a_version_14_skirmish_keeps_the_armies_it_started_with() {
    let game = half_fought(SIDE_B);
    let old = as_version(&save::encode(&game), 14, 2 + 1 + 1);
    let back = save::decode(&old, Tables::DEFAULT).expect("14 loads");
    assert_eq!(back.battle_master, game.battle_master);
}

/// Ablation: the `seed_defaults` call in `BattlefieldScreen::settle`; with no `score.dat` the ten names are blank rows.
#[test]
fn a_loaded_skirmish_enters_its_score_in_a_full_table() {
    let dir = scratch("table");
    let _saves = l2_game::saves::scoped_dir(&dir);
    let mut back = save::decode(&save::encode(&half_fought(SIDE_A)), Tables::DEFAULT).expect("our own bytes");
    finish(&mut back);
    let top: Vec<Entry> = back.battle_master.top;
    assert_eq!(top.len(), 10);
    assert!(top.iter().any(|e| e.score == score(&back.battle_master.last).0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// C453, B381: `FUN_0042C64F` (`00420000.c:4934`) gives the side that withdrew nothing. Ablation: `live.skirmish` in `side_owner`.
#[test]
fn a_retreat_from_a_skirmish_is_rated_as_a_withdrawal() {
    for side in [SIDE_A, SIDE_B] {
        let mut game = half_fought(side);
        game.kingdom.options.quirks.set_reproduced(l2_net::Quirk::GivingUpIgnoresTheBattle, false);
        assert!(game.issue(l2_game::command::BattleOrder { op: l2_game::battlefield::BattleOp::Retreat }));
        let b = game.battle.as_deref_mut().unwrap();
        assert!(!b.autocalc && b.conclusion.is_some_and(|c| c.winner != side));
        b.skip_outcome();
        game.prefs.animations = false;
        let assets = Assets::placeholder();
        let t = BattlefieldScreen::new().update(&mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(t, Transition::Replace(ScreenId::Ratings));
        assert_eq!(score(&game.battle_master.last).0, 0, "side {side}");
    }
}
