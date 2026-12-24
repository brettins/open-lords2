#![allow(unused_imports)]
use super::*;
use super::handlers::*;
use super::breaches_and_assaults::*;
use super::outcomes::*;
use super::player_tactics::*;
use l2_sim::ai::{handler_for, TABLE_FIELD, TABLE_SIEGE_ATT, TABLE_SIEGE_DEF};
use l2_sim::runner::{ASSAULT_REPEATS_BELOW_LEVEL, ASSAULT_REPEAT_SCORE};
use l2_sim::siege::{
    self, SiegeState, FLAG_KEEP, FLAG_WALL, SURFACE_BAILEY, SURFACE_RAMPART_WALK, SURFACE_WALL,
};
use l2_sim::{BattleRunner, End, Muster, Troop, SIDE_A, SIDE_B};

/// This test used to assert `SURFACE_BREACH == 4` and `SURFACE_RAMPART == 5`
/// and it was wrong about the first: nothing in `Lords2.exe` writes surface 4
/// outside the castle build's flood classifier, and a breach leaves **5**
/// (`Wall_Smash`) or **9** (`Wall_Collapse`). `docs/decisions.md`
/// `C99`.
#[test]
fn a_smashed_wall_joins_the_bailey_and_a_collapsed_one_does_not() {
    assert_eq!(SURFACE_WALL, 8, "an intact wall, the cell that carries 0x20");
    assert_eq!(SURFACE_BAILEY, 5, "the bailey — and what Wall_Smash leaves");
    assert_eq!(SURFACE_RAMPART_WALK, 4, "what Siege_FindCellSurface4 hunts");
    assert_eq!(siege::SURFACE_COLLAPSED, 9, "what Wall_Collapse leaves");

    let mut s = SiegeState::castle(2);
    for _ in 0..siege::RAMPART_HITS {
        siege::strike_wall(&mut s, SURFACE_BAILEY, false);
    }
    assert_eq!(
        siege::strike_wall(&mut s, SURFACE_BAILEY, false),
        siege::WallBlow::RampartBreached
    );
    let mut g = SiegeState::castle(2);
    siege::strike_wall(&mut g, SURFACE_RAMPART_WALK, false);
    assert_eq!(g.gate_hits, 1);
    assert_eq!(g.rampart_hits, 0);
}

#[test]
fn a_breach_is_nine_cells_wide_and_a_collapse_is_one() {
    let mut field = siege::our_castle(2);
    let wall_before = field.cells.iter().filter(|c| c.flags & FLAG_WALL != 0).count();

    let opened = siege::smash_walls(&mut field, 40, 34, siege::SMASH_RADIUS);
    assert_eq!(opened, 9, "a 9 x 9 centred on one wall cell meets nine of them");
    let wall_after = field.cells.iter().filter(|c| c.flags & FLAG_WALL != 0).count();
    assert_eq!(wall_before - wall_after, 9);
    for x in 36..=44u32 {
        let c = &field.cells[34 * 80 + x as usize];
        assert_eq!(c.flags & FLAG_WALL, 0, "({x}, 34) is open");
        assert_eq!(c.surface, SURFACE_BAILEY, "and joins the bailey");
        assert_eq!(
            c.elevation,
            siege::WALL_ELEVATION,
            "and keeps the wall's own height — Wall_Smash does not flatten"
        );
    }

    let mut field = siege::our_castle(2);
    let mut s = SiegeState::castle(2);
    let cell = 34 * 80 + 40;
    let billed = siege::collapse_wall(&mut field, &mut s, cell);
    assert_eq!(field.cells[cell].surface, siege::SURFACE_COLLAPSED);
    assert_eq!(field.cells[cell].elevation, siege::BREACH_ELEVATION);
    assert_eq!(field.cells[cell].flags & FLAG_WALL, 0);
    assert_eq!(field.cells[cell - 80].flags & FLAG_WALL, 0, "north of it is the bailey");
    assert_eq!(billed, 1, "one neighbour — the bailey cell inside it");
    assert_eq!(s.wall_damage, 1, "and the bill is the same count");
    assert_eq!(
        field.cells[cell + 1].flags & FLAG_WALL,
        FLAG_WALL,
        "the wall either side of it still stands"
    );
}

/// `Missile_Step`'s class-3 gate (`0x00492C8B`, `docs/battle.md` §17.7) is
/// `elevation != 0 && surface == 4 && frame > 2`
/// into the cell's byte `+0`. Ours read `flags & 0x20`, which no surface-4 cell
/// carries — and `UnitOrder_SiegeAttCatapult` (`0x0048DB84`) aims at surface 4
/// (`nearest_surface(.., 4, ..)`, the original's `Siege_FindCellSurface4`,
/// `0x00496566`). Every aimed shot therefore counted nothing.
#[test]
fn a_shot_counts_on_masonry_by_elevation_and_not_on_the_wall_flag() {
    let field = siege::our_castle(2);
    let mut walk = 0;
    for c in &field.cells {
        if c.surface == SURFACE_RAMPART_WALK {
            assert_eq!(c.flags & FLAG_WALL, 0, "the walk carries no 0x20");
            assert!(siege::shot_damages_wall(c), "and a shot still counts on it");
            assert_eq!(c.terrain, 0, "FUN_0046C7FC(0) at 0x0047E254, so the sixteenth shot brings it down");
            walk += 1;
        }
    }
    assert!(walk > 0, "our_castle(2) has a rampart walk at all");

    // Missile_Step 0x00492C8B class 3 tests `surface == 4` only; code 8 is surface 8 (#9).
    // Ablation: `|| cell.surface == SURFACE_WALL` in `shot_damages_wall`.
    let c = field.cells[34 * 80 + 40].clone();
    assert_eq!((c.surface, c.flags & FLAG_WALL), (SURFACE_WALL, FLAG_WALL), "the south wall at (40, 34)");
    assert!(!siege::shot_damages_wall(&c), "a shot does not count on surface 8");
    let mut walk = c.clone();
    walk.surface = SURFACE_RAMPART_WALK;
    assert!(siege::shot_damages_wall(&walk), "and the flag is not what says so");

    let mut low = walk.clone();
    low.elevation = 0;
    assert!(!siege::shot_damages_wall(&low));
    for s in [SURFACE_BAILEY, siege::SURFACE_COLLAPSED] {
        let mut o = walk.clone();
        o.surface = s;
        assert!(!siege::shot_damages_wall(&o), "surface {s} is not masonry");
    }
    let mut smashed = siege::our_castle(2);
    siege::smash_walls(&mut smashed, 40, 34, siege::SMASH_RADIUS);
    assert!(!siege::shot_damages_wall(&smashed.cells[34 * 80 + 40]));
}

#[test]
fn a_catapult_raises_the_cell_byte_of_the_wall_it_is_aimed_at() {
    let damaged = |r: &BattleRunner, s: u8| {
        r.field.cells.iter().filter(|c| c.terrain > 0 && c.surface == s).count()
    };
    // `Battle_Start` (`0x004778A0`, 00470000.c:3060) draws the approach lane,
    // so which of the four the party climbs is the seed's; the storming party
    // reaches the masonry on some of them and not others.
    let mut struck = 0;
    for lane in 0..4usize {
        let mut r = storming_party(2);
        r.ai.approach_lane = lane;
        let mut walk = 0;
        for _ in 0..60 {
            r.run(500);
            walk = damaged(&r, SURFACE_RAMPART_WALK);
            if walk > 0 {
                break;
            }
        }
        if r.sim.cues.walls_struck() > 0 && walk > 0 {
            struck += 1;
        }
    }
    assert!(struck > 0, "no lane counted a shot against the flag-free rampart walk");
}



/// `Wall_Collapse` (`0x0047DFE0`): `flags2 = (flags2 & 0xE3) | 4`, then every
/// surface-9 cell takes its frame from `0x004D7930` on the mask of neighbours
/// at surface 9, 3, 1 or 5. Ablation: drop `retile_rubble(field)` from
/// `collapse_wall` and the frames stay 0x55 (#194).
#[test]
fn a_collapsed_wall_is_rubble_from_the_ground_sheet() {
    let mut field = l2_sim::runner::blank_field();
    let at = |x: usize, y: usize| y * 80 + x;
    for x in 38..=42 {
        let c = &mut field.cells[at(x, 40)];
        (c.surface, c.elevation, c.gfx, c.flags2) = (SURFACE_RAMPART_WALK, 2, 0x55, 0);
    }
    for x in 0..80 {
        field.cells[at(x, 39)].surface = siege::SURFACE_FIELD;
        field.cells[at(x, 41)].surface = SURFACE_BAILEY;
    }
    let mut s = SiegeState::castle(0);

    assert_eq!(siege::collapse_wall(&mut field, &mut s, at(40, 40)), 1, "one bailey neighbour");
    let c = field.cells[at(40, 40)];
    assert_eq!((c.surface, c.flags, c.elevation, c.tileset()), (9, 2, 0, 1));
    assert_eq!(c.gfx, 0x2F, "entry 6: east and west still wall");
    assert_eq!(field.cells[at(39, 40)].gfx, 0x55, "a standing cell is not re-tiled");
    assert_eq!(field.cells[at(39, 40)].tileset(), 0);

    siege::collapse_wall(&mut field, &mut s, at(41, 40));
    assert_eq!(field.cells[at(40, 40)].gfx, 0x27, "entry 4: re-tiled, only west is wall");
    assert_eq!(field.cells[at(41, 40)].gfx, 0x23, "entry 2: only east is wall");

    siege::collapse_wall(&mut field, &mut s, at(39, 40));
    assert_eq!(field.cells[at(40, 40)].gfx, 0x20, "entry 0: open all round");
}

/// `00480000.c:1546-1576`, `:1909-1929`. Ablation: `wall_score` answers 4 for `RampartBreached`, or
/// drops the `is_ram` split so a ram repeats the gate's add, and an assert below is red.
#[test]
fn a_rampart_adds_no_score_and_a_mans_hit_on_an_open_gate_adds_four_each_time() {
    let four = siege::GATE_BREACH_SCORE;
    let mut s = SiegeState::castle(0);
    let mut hit = |s: &mut SiegeState, on, ram| {
        let blow = siege::strike_wall(s, on, ram);
        (blow, siege::wall_score(s, blow, ram))
    };
    s.rampart_hits = siege::RAMPART_HITS;
    assert_eq!(hit(&mut s, SURFACE_BAILEY, false), (siege::WallBlow::RampartBreached, 0));
    s.rampart_hits = siege::RAMPART_HITS;
    assert_eq!(hit(&mut s, SURFACE_BAILEY, true), (siege::WallBlow::RampartBreached, 0));

    s.gate_hits = siege::GATE_HITS;
    assert_eq!(hit(&mut s, siege::SURFACE_GROUND, false), (siege::WallBlow::GateBreached, four));
    for _ in 0..3 {
        assert_eq!(hit(&mut s, siege::SURFACE_GROUND, false), (siege::WallBlow::Absorbed, four));
    }
    assert_eq!(hit(&mut s, siege::SURFACE_GROUND, true), (siege::WallBlow::Absorbed, 0), "a ram guards it");
}
