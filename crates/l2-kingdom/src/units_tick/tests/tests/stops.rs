//! `Unit_Step` (`0x00465D28`)'s two stop arms call `Sound_StopSlot(0xc)` for a human's unit only.
#![allow(unused_imports)]
use super::*;

fn stops_marching(owner: u8, to: (u8, u8)) -> usize {
    let mut k = kingdom();
    k.realms[2].in_play = true;
    let a = army(&mut k, owner, 5, 10);
    movement::order_move(&k.campaign.map, &mut k.campaign.units, a, to, movement::Routing::Direct).unwrap();
    let mut stopped = 0;
    for _ in 0..400 {
        stopped += k.tick_units().stopped.len();
    }
    assert!(!k.campaign.units.get(a).unwrap().moving, "the army has stopped");
    stopped
}

/// Ablation: `out.stopped +=` in `Kingdom::step_one`'s stop branch (path ended, `:4362`).
#[test]
fn a_human_army_reaching_the_end_of_its_path_stops_the_march_sound_once() {
    assert_eq!(stops_marching(1, (8, 10)), 1);
}

/// Ablation: `usize::from(u.owner_is_human)` in `Kingdom::step_one`.
#[test]
fn an_ai_army_stopping_leaves_the_march_sound_alone() {
    assert_eq!(stops_marching(2, (8, 10)), 0);
}
