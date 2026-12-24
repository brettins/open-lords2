//! #228: `BattleMan_StateRamGate` (`0x00484A0C`) calls `FUN_0048895E` (`0x0048895E`) every frame.

use l2_sim::runner::RAM_BEAM_TOP;
use l2_sim::siege::{self, FLAG_KEEP};
use l2_sim::{BattleRunner, Motion, Muster, State, Troop, SIDE_B};

/// One ram and nobody else to hit the gate, ordered at the keep.
fn ram_ordered_at_the_keep() -> (BattleRunner, usize) {
    let level = 1;
    let field = siege::our_castle(level);
    let keep = field.cells.iter().position(|c| c.flags & FLAG_KEEP != 0).expect("a keep");
    let mut r = BattleRunner::deploy_siege(
        field,
        21,
        Muster { troops: &[(Troop::BatteringRams, 1u32)], owner: 1, human: true, mercenaries: None },
        Muster { troops: &[(Troop::Peasants, 1u32)], owner: 2, human: false, mercenaries: None },
        level,
    );
    let ram = r.fighters.iter().position(|f| f.troop == Troop::BatteringRams).expect("a ram");
    r.order_side(SIDE_B, (keep % 80) as u8, (keep / 80) as u8);
    (r, ram)
}

/// The ram ordered at the keep and run until it beats.
pub fn ram_at_the_gate() -> (BattleRunner, usize) {
    let (mut r, ram) = ram_ordered_at_the_keep();
    for _ in 0..4000 {
        if r.fighters[ram].anim == Motion::Attacking {
            return (r, ram);
        }
        r.run(1);
    }
    panic!("the ram never beat on the gate: {:?}", r.fighters[ram].anim);
}

/// `00480000.c:1915` then `:3429-3431`: `animPhase - 1`, `0x8F` past zero, each frame of
/// state 14; `:1921` `g_wallHitsGate += 0x14` beside it; no `Sound_*` in either function.
/// Ablation, run: without the step in `BattleRunner::engine_work` the phase stays put.
#[test]
fn a_ram_at_a_gate_counts_its_beam_down_every_tick_and_round_again() {
    let (mut r, ram) = ram_at_the_gate();
    assert!(r.fighters[ram].phase <= RAM_BEAM_TOP);
    let mut pictures = Vec::new();
    for tick in 0..2 * (RAM_BEAM_TOP as usize + 1) {
        let (phase, gate) = (r.fighters[ram].phase, r.siege.gate_hits);
        r.run(1);
        let f = &r.fighters[ram];
        assert_eq!(f.anim, Motion::Attacking, "tick {tick}");
        let want = if phase == 0 { RAM_BEAM_TOP } else { phase - 1 };
        assert_eq!(f.phase, want, "tick {tick}");
        assert_eq!(r.siege.gate_hits - gate, 20, "tick {tick}: twenty a frame, whatever the picture");
        assert_eq!(r.sim.cues.walls_smashed(), 0, "tick {tick}: a swing is silent");
        pictures.push(f.phase >> 4);
    }
    pictures.dedup();
    assert!(pictures.windows(2).all(|w| w[1] + 1 == w[0] || w == [0, 8]), "8 down to 0: {pictures:?}");
    assert!((18..=19).contains(&pictures.len()), "two swings of nine: {pictures:?}");
}

/// `:1929-1934`: the gate past 20,000 is `Wall_Smash`, `bathit2.wav`, and state 11.
#[test]
fn the_beam_stops_when_the_gate_opens_and_only_then_is_it_heard() {
    let (mut r, ram) = ram_at_the_gate();
    for _ in 0..1100 {
        if r.siege.gate_breached {
            break;
        }
        r.run(1);
    }
    assert!(r.siege.gate_breached);
    assert_eq!(r.sim.cues.walls_smashed(), 1);
    r.run(2);
    assert_ne!(r.fighters[ram].anim, Motion::Attacking, "it beats on a gate that is gone");
}

fn state_of(r: &BattleRunner, ram: usize) -> State {
    r.sim.figures[r.fighters[ram].sim].state
}

fn ram_meeting_the_gate() -> (BattleRunner, usize) {
    let (mut r, ram) = ram_at_the_gate();
    r.siege = Default::default();
    r.siege.is_siege = true;
    r.siege.castle_level = 1;
    (r, ram)
}

/// `BattleMan_Step` (`00480000.c:6442-6444`) only writes `state = 0xE`: the frame the leading edge meets
/// the wall is not a hit. Ablation: hit in `engine_step`'s `Edge::Wall` arm and the first assert is red.
#[test]
fn a_ram_hits_from_the_frame_after_its_edge_meets_the_wall() {
    let (mut r, ram) = ram_ordered_at_the_keep();
    for _ in 0..4000 {
        r.run(1);
        if state_of(&r, ram) == State::Battering {
            break;
        }
    }
    assert_eq!(state_of(&r, ram), State::Battering);
    assert_eq!(r.siege.gate_hits, 0, "the frame it met the wall");
    r.run(1);
    assert_eq!(r.siege.gate_hits, 20);
}

/// `:1909-1941`: state 14 ends on the three conditions alone, whatever is in front of the ram.
/// Ablation: test the leading edge again in `ram_gate` and the first part is red.
#[test]
fn a_battering_ram_keeps_hitting_with_no_wall_before_it_and_leaves_on_the_three_conditions() {
    let (mut r, ram) = ram_meeting_the_gate();
    for c in r.field.cells.iter_mut() {
        c.flags &= !(siege::FLAG_WALL | siege::FLAG_DRAWBRIDGE);
    }
    let before = r.siege.gate_hits;
    r.run(5);
    assert_eq!(state_of(&r, ram), State::Battering);
    assert_eq!(r.siege.gate_hits - before, 100, "twenty a frame with nothing in front");

    let (x, y) = (r.fighters[ram].x as usize, r.fighters[ram].y as usize);
    r.field.cells[y * l2_sim::terrain::DIM + x].surface = siege::SURFACE_BAILEY;
    r.siege.ramparts_breached = 1;
    r.run(1);
    assert_eq!(state_of(&r, ram), State::Battering, "one gap is not enough");
    r.siege.ramparts_breached = 2;
    r.run(1);
    assert_eq!(state_of(&r, ram), State::Idle, "on a rampart with a second gap open");
    assert_eq!(r.fighters[ram].target, (x as u8, y as u8), "state 11 does not step");

    let (mut r, ram) = ram_meeting_the_gate();
    r.siege.gate_breached = true;
    r.run(1);
    assert_eq!(state_of(&r, ram), State::Idle, "off a rampart with the gate open");
}

/// `:1927-1931`: a rampart that opens under the beam sends the ram to state 11 on that frame.
/// Ablation: drop `blow == WallBlow::RampartBreached ||` from `ram_gate` and this is red.
#[test]
fn a_ram_that_opens_a_rampart_halts() {
    let (mut r, ram) = ram_meeting_the_gate();
    let (x, y) = (r.fighters[ram].x as usize, r.fighters[ram].y as usize);
    r.field.cells[y * l2_sim::terrain::DIM + x].surface = siege::SURFACE_BAILEY;
    r.siege.rampart_hits = siege::RAMPART_HITS - 1;
    r.run(1);
    assert_eq!(r.siege.ramparts_breached, 1);
    assert_eq!(state_of(&r, ram), State::Idle);
}
