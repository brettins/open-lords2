//! B399, #710: a Modern click on any part of an enemy engine attacks it.

use super::*;

/// Swordsmen held, the camera on an enemy ram.
fn beside_a_ram(controls: BattleControls) -> (LiveBattle, usize) {
    let runner = BattleRunner::deploy_armies(
        l2_sim::runner::blank_field(),
        0x5EED,
        Army { troops: &[(Troop::BatteringRams, 1u16), (Troop::Peasants, 4)], owner: FOE, human: true },
        Army { troops: &[(Troop::Swordsmen, 6u16)], owner: ME, human: true },
    );
    let mut b = LiveBattle::new(runner, 0, 0, 0, None, ME, ME);
    b.latch_controls(controls);
    b.pointer_in = true;
    // The east one of four: no other ram's 3 x 3 touches its own.
    let rams = (0..b.runner.fighters.len()).filter(|&f| b.runner.fighters[f].troop == Troop::BatteringRams);
    let ram = rams.max_by_key(|&f| b.runner.fighters[f].x).unwrap();
    let unit = units_of(&b, ME)[0];
    hold(&mut b, unit);
    for m in b.sel.clone() {
        b.runner.select_figure(m as usize, ME);
    }
    let at = (b.runner.fighters[ram].x, b.runner.fighters[ram].y);
    b.look_at(at);
    (b, ram)
}

fn round(b: &LiveBattle, ram: usize) -> Vec<(u8, u8)> {
    let (x, y) = (b.runner.fighters[ram].x, b.runner.fighters[ram].y);
    (y - 1..=y + 1).flat_map(|cy| (x - 1..=x + 1).map(move |cx| (cx, cy))).collect()
}

/// Ablations: the `engine_round` arm in `update_hover`; `middle` in `aim_at`; `is_modern` in `engine_round`.
#[test]
fn a_modern_click_on_any_cell_of_an_enemy_engine_attacks_it() {
    for controls in [BattleControls::Modern, BattleControls::Classic] {
        let (mut b, ram) = beside_a_ram(controls);
        b.deferred = true;
        let middle = (b.runner.fighters[ram].x, b.runner.fighters[ram].y);
        for cell in round(&b, ram) {
            let p = cell_px(&b, cell);
            b.point_at(p.0, p.1);
            let attacks = b.is_modern() || cell == middle;
            assert_eq!(b.hover.enemy, attacks.then_some(ram), "{controls:?} {cell:?}");
            assert_eq!(b.cursor() == Cursor::Attack, attacks, "{controls:?} {cell:?}");
            if b.is_modern() {
                b.outbox.clear();
                b.m_right_click(p.0, p.1, false);
                let sent = matches!(b.outbox[..], [BattleOp::Command { at, target: Some(t), .. }] if at == middle && t == ram);
                assert!(sent, "{cell:?}: {:?}", b.outbox);
            }
        }
    }
}

/// Ablations: `is_alive` and `is_ours` in `is_enemy_engine`; the `drawn_engine` arm in `engine_round`.
#[test]
fn only_a_living_enemy_engine_is_attacked_by_its_edge() {
    let (mut b, ram) = beside_a_ram(BattleControls::Modern);
    let sim = b.runner.fighters[ram].sim;
    let (x, y) = (b.runner.fighters[ram].x, b.runner.fighters[ram].y);
    let edge = cell_px(&b, (x - 1, y));
    b.runner.sim.figures[sim].owner = ME;
    b.point_at(edge.0, edge.1);
    assert_eq!((b.hover.enemy, b.hover.friendly_picked), (None, None), "our own");
    b.runner.sim.figures[sim].owner = FOE;
    // A picture reaches past the 3 x 3; `refit` found it there.
    let below = cell_px(&b, (x, y + 2));
    b.point_at(below.0, below.1);
    assert_eq!(b.hover.enemy, None, "the grass below");
    b.drawn_engine = Some(ram);
    b.point_at(below.0, below.1);
    assert_eq!(b.hover.enemy, Some(ram), "the part of the picture below");
    b.runner.sim.figures[sim].state = l2_sim::figure::State::Dead;
    b.runner.sim.figures[sim].men = 0;
    b.point_at(edge.0, edge.1);
    assert_eq!(b.hover.enemy, None, "a wreck");
}
