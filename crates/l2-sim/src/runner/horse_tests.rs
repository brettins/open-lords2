//! The knight's horse, `horseFrame` `+0x11` (#147, C333).

use super::blank_field;
use super::import::{MAN_STRIDE, MEN_LEN};
use super::dying_tests::knight;
use super::*;

/// `Anim_WalkA2` (`00480000.c:2762`) takes the horse through six poses in 24 ticks; `Anim_StandA2` (`:2900`)
/// and `Anim_StrikeA2` (`:2574`) write `|dirc| * 6`. Ablations: `>> 2` as `>> 3`; either `still_horse` call dropped.
#[test]
fn a_walking_horse_shows_six_poses_and_a_still_one_the_first() {
    let (mut r, i) = knight();
    r.fighters[i].facing = 3;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..24 {
        r.march(i, true);
        seen.insert(r.fighters[i].horse_frame);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), (18..24).collect::<Vec<u8>>());
    r.fighters[i].horse_frame = 23;
    r.stand(i);
    assert_eq!(r.fighters[i].horse_frame, 18, "standing");
    r.fighters[i].horse_frame = 23;
    r.strike(i, 3);
    assert_eq!(r.fighters[i].horse_frame, 18, "striking");
}

/// `Anim_CollapseA2` (`0x00487CE4`) calls `Anim_Stand` for troop 6. Ablations: `still_horse` out of the
/// corpse sweep; `raise_troop` writing 0.
#[test]
fn a_knights_horse_stands_when_he_is_raised_and_when_he_falls() {
    let knights = |owner, human| Army { troops: &[(Troop::Knights, 6)], owner, human };
    let both = BattleRunner::deploy_armies(blank_field(), 0x5EED, knights(1, false), knights(2, true));
    assert!(both.fighters.iter().any(|f| f.facing != 0), "facing 0 proves nothing");
    for f in &both.fighters {
        assert_eq!(f.horse_frame, f.facing * 6, "before the first tick");
    }
    let (mut r, i) = knight();
    r.fighters[i].facing = 3;
    r.fighters[i].horse_frame = 23;
    let sim = r.fighters[i].sim;
    r.sim.figures[sim].state = crate::State::Dead;
    r.step();
    assert_eq!(r.fighters[i].anim, Motion::Dying);
    assert_eq!(r.fighters[i].horse_frame, r.fighters[i].facing * 6);
}

/// `BattleMan_Step` writes `dirc` on success only (`00480000.c:6585`), so a refused knight's horse keeps his facing. `[V]`
/// Ablation: `still_horse` after `step_one`'s restore.
#[test]
fn a_standing_horse_never_faces_away_from_its_rider() {
    let knights = |owner| Army { troops: &[(Troop::Knights, 40)], owner, human: false };
    let mut r = BattleRunner::deploy_armies(blank_field(), 0x5EED, knights(1), knights(2));
    let mut turned = 0;
    for tick in 0..1500 {
        r.step();
        for (i, f) in r.fighters.iter().enumerate().filter(|(_, f)| f.anim == Motion::Idle) {
            assert_eq!(f.horse_frame, f.facing * 6, "tick {tick}, knight {i}");
            turned += (f.facing % 4 != 0) as u32;
        }
    }
    assert!(turned > 0, "nobody stood off the two starting facings");
}

/// An original save's own `+0x11` is drawn (`FUN_004BE4DF`, `004b0000.c:9094`). Ablation: the read in `overlay_saved`.
#[test]
fn an_original_save_brings_its_horse_frame() {
    let (mut r, i) = knight();
    let mut men = vec![0u8; MEN_LEN];
    let rec = &mut men[(i + 1) * MAN_STRIDE..(i + 2) * MAN_STRIDE];
    (rec[0x12], rec[0x2C], rec[0x18], rec[0x11]) = (6, 1, 2, 15);
    (rec[0x20], rec[0x22]) = (10, 10);
    r.overlay_saved(&[], &men);
    assert_eq!((r.fighters[i].facing, r.fighters[i].horse_frame), (2, 15));
}
