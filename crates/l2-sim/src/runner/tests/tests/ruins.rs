use super::*;
use crate::siege::{fill_moat_cell, lay_tower_ramp, our_castle, SiegeState, DOCK_REACH, SURFACE_WATER};

/// #515, `00470000.c:5344-5345`: men may walk the ditch the last siege filled, and its ramp is a defence post.
/// Ablation: `rebuild_blocked` or `file_defence_post` in `BattleRunner::lay_ruins`.
#[test]
fn a_restored_ditch_is_walkable_and_a_restored_ramp_is_a_post() {
    let (whole, mut left) = (our_castle(4), our_castle(4));
    let ditch = whole.cells.iter().position(|c| c.surface == SURFACE_WATER).unwrap();
    fill_moat_cell(&mut left, &mut SiegeState::castle(4), ditch);
    let (dx, dy) = DOCK_REACH[0];
    lay_tower_ramp(&mut left, 5, 5, 0, (5 + dy) as usize * DIM + (5 + dx) as usize);

    let muster = |t, owner| Muster { troops: t, owner, human: false, mercenaries: None };
    let (a, d) = ([(Troop::Swordsmen, 4)], [(Troop::Archers, 4)]);
    let open = |ruins: &[u8]| {
        BattleRunner::deploy_on_ruins(whole.clone(), None, DEFAULT_SEED, muster(&a, 1), muster(&d, 2), 4, Session::default(), ruins)
    };
    let (fresh, again) = (open(&[]), open(&crate::siege::read_ruins(&left)));
    assert!(fresh.blocked[ditch] && !again.blocked[ditch]);
    let corner = 4 * DIM + 4;
    assert!(!fresh.ai_field.defence_posts.contains(&corner));
    assert!(again.ai_field.defence_posts.contains(&corner));
}
