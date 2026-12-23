//! #263: the keep's banner in a skirmish, which has no campaign unit behind its defender.

use super::*;
use crate::battlefield::LiveBattle;
use crate::game::{Assets, Game};
use l2_sim::{runner::Army, Troop};

/// Ablation: the `live.skirmish` arm of `banner_of` — without it the defender's campaign unit is
/// looked up and the answer is `None`.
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
