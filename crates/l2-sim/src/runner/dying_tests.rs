
use super::*;
use super::blank_field;

fn fight(seed: u64) -> BattleRunner {
    BattleRunner::deploy_armies(
        blank_field(),
        seed,
        Army { troops: &[(Troop::Swordsmen, 6), (Troop::Archers, 4)], owner: 1, human: false },
        Army { troops: &[(Troop::Pikemen, 6), (Troop::Peasants, 4)], owner: 2, human: true },
    )
}

/// `Motion::Dying` is state 2's pose — `BattleMan_StateDead` (`0x004830E9`),
/// `Anim_CollapseA2` (`0x00487CE4`) then `Anim_DyingA2` (`0x00487908`). Only
/// `BattleMan_StateFillMoat` (`0x00483FE1`) plays it on a living man, and there
/// is no moat on a field battlefield.
#[test]
fn no_living_figure_is_drawn_dying_in_a_field_battle() {
    for seed in [0x5EED, 1, 2, 7, 0xC0FFEE] {
        let mut r = fight(seed);
        let mut corpses = 0;
        for tick in 0..12_000u32 {
            r.step();
            for i in 0..r.fighters.len() {
                assert!(
                    !(r.is_alive(i) && r.fighters[i].anim == Motion::Dying),
                    "seed {seed} tick {tick}: figure {i} alive with the corpse pose"
                );
            }
            corpses = r.fighters.iter().filter(|f| f.anim == Motion::Dying).count();
            if r.is_decided() {
                break;
            }
        }
        assert!(corpses > 0, "seed {seed}: nobody died, the invariant proved nothing");
    }
}

/// **The moat filler is the one living man who plays `Anim_Dying`** —
/// `BattleMan_StateFillMoat` (`0x00483FE1`) is its only caller — and he must
/// wear [`Motion::Shovelling`], not the corpse pose.
///
/// **Ablation**: give him `Motion::Dying`, as this did, and two things follow
/// at once. He is drawn in the frames every dead man wears, and `step`'s corpse
/// arm counts `+0x173` out under him, so [`BattleRunner::corpse_gone`] stops
/// the renderer collecting a man who is alive and working.
#[test]
fn a_man_shovelling_earth_into_the_moat_is_alive_and_not_a_corpse() {
    let mut r = fight(0x5EED);
    let sim = r.fighters[0].sim;
    let cell = r.fighters[0].y as usize * DIM + r.fighters[0].x as usize + 1;
    r.field.cells[cell].surface = crate::siege::SURFACE_WATER;
    r.field.cells[cell].terrain = 0;
    r.sim.figures[sim].state = State::FillingMoat;
    r.fighters[0].moat_cell = Some(cell as u32);
    for _ in 0..200 {
        assert!(r.fill_moat_tick(0), "he stopped shovelling");
        assert!(r.is_alive(0));
        assert_eq!(r.fighters[0].anim, Motion::Shovelling);
        assert!(!r.corpse_gone(0), "a living man was cleared away as a body");
    }
    assert!(r.fighters[0].phase <= 0x5F);
}

/// **`Anim_DyingA2` has no knight arm.** `00480000.c:3004-3006` returns for
/// every `troopType` the band misses — of 0 … 6 that is 6 alone — *before*
/// `animPhase += 1` and *before* `facingDrawn = dirc`, so a shovelling knight
/// holds both.
#[test]
fn a_shovelling_knight_holds_his_phase_and_his_drawn_facing() {
    let (mut r, i) = knight();
    r.fighters[i].phase = 7;
    r.fighters[i].facing = 3;
    r.fighters[i].facing_drawn = 5;
    for _ in 0..200 {
        r.shovel(i);
        assert_eq!(r.fighters[i].anim, Motion::Shovelling);
        assert_eq!(r.fighters[i].phase, 7, "the knight's phase was stepped");
        assert_eq!(r.fighters[i].facing_drawn, 5, "the knight's drawn facing moved");
    }
}

fn knight() -> (BattleRunner, usize) {
    let r = BattleRunner::deploy_armies(
        blank_field(),
        0x5EED,
        Army { troops: &[(Troop::Knights, 6)], owner: 1, human: false },
        Army { troops: &[(Troop::Peasants, 6)], owner: 2, human: true },
    );
    let i = r.fighters.iter().position(|f| f.troop == Troop::Knights).unwrap();
    (r, i)
}

/// **The horse is held too.** `Anim_DyingA2` returns at `00480000.c:3004-3006`
/// before `horseFrame` (`+0x11`) is written, and state 9's latched arm
/// (`00480000.c:1697-1725`) calls no other handler — so the byte
/// `Anim_WalkA2`'s knight arm left (`2766`, `|dirc| * 6 + animPhase >> 2`) is
/// what the painter draws for as long as he digs.
///
/// **Ablation**: drop the `horse_frame` write from [`BattleRunner::march`].
#[test]
fn a_shovelling_knight_holds_his_horse_mid_stride() {
    let (mut r, i) = knight();
    r.fighters[i].facing = 3;
    r.fighters[i].phase = 0x0E;
    r.march(i, true);
    let held = r.fighters[i].horse_frame;
    assert_eq!(held, 3 * 6 + (0x0F >> 2), "the walk arm did not write `+0x11`");
    assert_ne!(held % 6, 0, "a horse already at pose 0 would prove nothing");
    for _ in 0..200 {
        r.shovel(i);
        assert_eq!(r.fighters[i].horse_frame, held, "the shovel moved the horse");
    }
}

/// `Anim_WalkA2` (`00480000.c:2762`) takes the horse through six poses in 24 ticks; `Anim_StandA2` (`:2900`)
/// and `Anim_StrikeA2` (`:2574`) write the bare facing. Ablations: `>> 2` as `>> 3`; either `still_horse`.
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

/// BattleMan_StateDead 0x004830E9, 00480000.c:1337: freed on the 81st run; StateEngineDead :1958 on the 121st.
/// Ablation: `>` to `>=` in `state_dead` frees on the 80th / 120th.
#[test]
fn a_body_is_freed_on_its_eighty_first_dead_run_an_engine_on_its_hundred_and_twenty_first() {
    for (troop, runs) in [(Troop::Swordsmen, 81u32), (Troop::Catapults, 121)] {
        let mut r = fight(0x5EED);
        r.fighters[0].troop = troop;
        let sim = r.fighters[0].sim;
        r.sim.figures[sim].men = 0;
        r.sim.figures[sim].state = State::Dead;
        let mut n = 0;
        while r.sim.figures[sim].owner != 0 {
            r.step();
            n += 1;
        }
        assert_eq!(n, runs, "{troop:?}");
        assert!(r.corpse_gone(0));
    }
}

/// Battle_UpdateAllMen 0x004822ED runs state 2 in the man's own slot (00480000.c:899). Melee_Tick 0x00494908
/// kills g_curBattleMan in his own handler (00490000.c:1803/1824): first dead run next frame, freed 81 on.
/// BattleMan_BurnTick runs before his dispatch (00480000.c:882): the death frame is his first run, 80 on.
/// Ablation: count the dead in the end-of-frame sweep and the melee dead are freed 80 frames on.
#[test]
fn a_man_cut_down_is_freed_eighty_one_frames_on_a_man_burnt_eighty() {
    let mut cut = 0;
    for seed in [0x5EED, 1, 2, 7, 0xC0FFEE] {
        let mut r = fight(seed);
        let mut died = vec![None; r.fighters.len()];
        for tick in 0..12_000u32 {
            r.step();
            for i in 0..r.fighters.len() {
                if !r.is_alive(i) && died[i].is_none() {
                    died[i] = Some(tick);
                }
                let Some(d) = died[i] else { continue };
                if d != u32::MAX && r.sim.figures[r.fighters[i].sim].owner == 0 {
                    assert_eq!(tick - d, 81, "seed {seed}: figure {i}");
                    cut += 1;
                    died[i] = Some(u32::MAX);
                }
            }
            if r.is_decided() {
                break;
            }
        }
    }
    assert!(cut > 0, "nobody was freed");

    let mut r = fight(0x5EED);
    let sim = r.fighters[0].sim;
    let cell = r.fighters[0].y as usize * DIM + r.fighters[0].x as usize;
    r.field.cells[cell].surface = fire::SURFACE_BURNING;
    r.sim.figures[sim].men = 1;
    r.sim.figures[sim].hits = 99;
    let mut d = None;
    for tick in 0..400u32 {
        r.step();
        if !r.is_alive(0) && d.is_none() {
            d = Some(tick);
        }
        if r.sim.figures[sim].owner == 0 {
            assert_eq!(tick - d.unwrap(), 80);
            return;
        }
    }
    panic!("the burnt man was never freed (died {d:?})");
}

/// `BattleMan_Step` (`00480000.c:6507`) latches a digger on `state == 9 && DAT_004EEA94 == 2`, the
/// refused cell's surface (`Cell_TryEnter`, `00490000.c:270`): water only.
/// Ablation: drop the surface test in `refuse_step` and the first assert is red.
#[test]
fn a_digger_latches_only_the_water_he_is_refused() {
    let mut r = fight(0x5EED);
    let sim = r.fighters[0].sim;
    let (x, y) = (r.fighters[0].x, r.fighters[0].y);
    let ahead = Pos::new(x + 1, y);
    let cell = y as usize * DIM + x as usize + 1;
    r.occupant[cell] = None;
    r.field.cells[cell].flags |= crate::terrain::flag::BLOCKED;
    r.sim.figures[sim].state = State::FillingMoat;
    r.enter(0, ahead);
    assert_eq!(r.fighters[0].moat_cell, None, "a refusal on dry ground is no ditch");
    r.field.cells[cell].surface = crate::siege::SURFACE_WATER;
    r.enter(0, ahead);
    assert_eq!(r.fighters[0].moat_cell, Some(cell as u32));
}

/// [V] The latch arm is `onRoute = 0` too (`00480000.c:6506`). Ablation, run: `drop_route` back to `path.clear()` in `refuse_step`; the spent route stays.
#[test]
fn a_digger_who_latches_a_ditch_forgets_his_spent_route() {
    let mut r = fight(0x5EED);
    let sim = r.fighters[0].sim;
    let (x, y) = (r.fighters[0].x, r.fighters[0].y);
    let cell = y as usize * DIM + x as usize + 1;
    r.occupant[cell] = None;
    r.field.cells[cell].flags |= crate::terrain::flag::BLOCKED;
    r.field.cells[cell].surface = crate::siege::SURFACE_WATER;
    r.sim.figures[sim].state = State::FillingMoat;
    r.fighters[0].route_spent = true;
    r.enter(0, Pos::new(x + 1, y));
    assert!(!r.fighters[0].route_spent);
}

/// `Cell_TryEnter` (`00490000.c:270`) writes the surface before an elevation refusal (`:279-284`) and
/// `BattleMan_Step` latches on its answer 2 (`00480000.c:6504-6507`). Ablation: `request_path` for
/// `refuse_step` at the elevation test in `enter_cell` and this is red. (#398)
#[test]
fn a_digger_latches_the_water_he_is_refused_by_elevation() {
    let mut r = fight(0x5EED);
    let sim = r.fighters[0].sim;
    let (x, y) = (r.fighters[0].x, r.fighters[0].y);
    let ahead = Pos::new(x + 1, y);
    let cell = y as usize * DIM + x as usize + 1;
    r.occupant[cell] = None;
    r.field.cells[cell].surface = crate::siege::SURFACE_WATER;
    r.field.cells[cell].elevation = r.field.cells[cell - 1].elevation + 3;
    r.sim.figures[sim].state = State::FillingMoat;
    r.enter(0, ahead);
    assert_eq!(r.fighters[0].moat_cell, Some(cell as u32));
}

fn digger_at_water(r: &mut BattleRunner) -> (Pos, usize) {
    let sim = r.fighters[0].sim;
    let (x, y) = (r.fighters[0].x, r.fighters[0].y);
    let cell = y as usize * DIM + x as usize + 1;
    r.field.cells[cell].surface = crate::siege::SURFACE_WATER;
    r.sim.figures[sim].state = State::FillingMoat;
    (Pos::new(x + 1, y), cell)
}

/// `BattleMan_Step` (`0x0048F1DD`, `00480000.c:6472`): a friend of another unit on the cell answers 3.
/// Ablation: `request_path` for `refuse_step` at the tail of `friendly_step`. (#398)
#[test]
fn a_digger_latches_the_water_a_friend_of_another_unit_stands_on() {
    let mut r = fight(0x5EED);
    let (ahead, cell) = digger_at_water(&mut r);
    let side = r.fighters[0].side;
    let friend = (0..r.fighters.len())
        .find(|&j| j != 0 && r.fighters[j].side == side && r.unit_of(j) != r.unit_of(0))
        .unwrap();
    r.occupant[cell] = Some(friend as u16);
    r.enter(0, ahead);
    assert_eq!(r.fighters[0].moat_cell, Some(cell as u32));
}

/// `BattleMan_Step` (`00480000.c:6481`, `:6502`): a dead enemy on the cell answers 3.
/// Ablation: drop the `refuse_step` in the dead-enemy arm of `enter_cell`. (#398)
#[test]
fn a_digger_latches_the_water_a_dead_enemy_lies_on() {
    let mut r = fight(0x5EED);
    let (ahead, cell) = digger_at_water(&mut r);
    let side = r.fighters[0].side;
    let foe = (0..r.fighters.len()).find(|&j| r.fighters[j].side != side).unwrap();
    let sim = r.fighters[foe].sim;
    r.sim.figures[sim].state = State::Dead;
    r.occupant[cell] = Some(foe as u16);
    r.enter(0, ahead);
    assert_eq!(r.fighters[0].moat_cell, Some(cell as u32));
}
