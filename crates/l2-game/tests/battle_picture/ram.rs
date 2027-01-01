//! #228: `RamBeam_Draw` (`0x004BEAB9`) from `BattleFigure_Draw` (`004b0000.c:8957`), state 14 only.

use super::*;
use l2_sim::runner::{Muster, RAM_BEAM_TOP};
use l2_sim::{Motion, SIDE_B};

/// One ram beating on the gate of a level-1 castle, the camera on it.
fn ram_at_the_gate() -> (Game, Machine, usize) {
    let level = 1;
    let field = l2_sim::siege::our_castle(level);
    let keep = field.cells.iter().position(|c| c.flags & l2_sim::siege::FLAG_KEEP != 0).expect("a keep");
    let mut runner = BattleRunner::deploy_siege(
        field,
        21,
        Muster { troops: &[(Troop::BatteringRams, 1)], owner: 1, human: true, mercenaries: None },
        Muster { troops: &[(Troop::Peasants, 1)], owner: 2, human: false, mercenaries: None },
        level,
    );
    let ram = runner.fighters.iter().position(|f| f.troop == Troop::BatteringRams).expect("a ram");
    runner.order_side(SIDE_B, (keep % DIM) as u8, (keep / DIM) as u8);
    for _ in 0..4000 {
        if runner.fighters[ram].anim == Motion::Attacking {
            break;
        }
        runner.run(1);
    }
    assert_eq!(runner.fighters[ram].anim, Motion::Attacking, "the ram never beat on the gate");
    let cam = (runner.fighters[ram].x as i32 - 7, runner.fighters[ram].y as i32 - 6);
    let mut live = LiveBattle::new(runner, 0, 0, 0, Some(level), 1, 1);
    live.paused = true;
    live.cam = cam;
    let mut g = Game::new(5);
    g.prefs.tip_screens = false;
    g.prefs.tool_tips = false;
    g.player = 1;
    g.battle = Some(Box::new(live));
    (g, Machine::new(ScreenId::Battlefield), ram)
}

/// The simulation's own ticks move the beam through its nine pictures at 640, on a
/// wide field and zoomed out. Ablation, run: without the step in
/// `BattleRunner::engine_work` every mode paints one picture nine times.
#[test]
fn a_ram_at_a_gate_swings_its_beam_in_every_view() {
    let Some((mut assets, _)) = install() else {
        l2_testkit::skip!("no game install, so no Engine.pl8");
    };
    for (fw, far) in [(640usize, false), (960, false), (640, true), (960, true)] {
        (assets.frame_w, assets.window_scale) = (fw as i32, 2);
        let (mut g, mut m, ram) = ram_at_the_gate();
        g.prefs.battle_zoomed_out = far;
        send(&mut m, &mut g, &assets, Event::Pointer { x: fw as i32 - 100, y: 300 });
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for _ in 0..9 {
            let mut canvas = Canvas::new(fw, 480);
            paint(&mut m, &mut g, &assets, &mut canvas);
            assert_eq!(canvas.has_fine(), far, "{fw} far {far}");
            let mut picture = canvas.pixels.clone();
            if far {
                picture.extend_from_slice(&canvas.fine_plane().pixels);
            }
            if !seen.contains(&picture) {
                seen.push(picture);
            }
            let battle = g.battle.as_deref_mut().expect("a live battle");
            battle.runner.run((RAM_BEAM_TOP as u32 + 1) / 9);
            assert_eq!(battle.runner.fighters[ram].anim, Motion::Attacking);
        }
        assert_eq!(seen.len(), 9, "frame {fw}, zoomed out {far}: the beam's nine pictures");
    }
}
