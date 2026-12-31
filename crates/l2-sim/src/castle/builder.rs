use super::*;
use super::tables_part::*;
use crate::siege::{
    code, FLAG_DRAWBRIDGE, FLAG_KEEP, FLAG_WALL, STRUCTURE_STONE, STRUCTURE_WOOD, SURFACE_BAILEY,
    SURFACE_DRAWBRIDGE, SURFACE_FIELD, SURFACE_GROUND, SURFACE_KEEP, SURFACE_RAMPART_WALK,
    SURFACE_WALL, SURFACE_WATER,
};
use crate::terrain::{flag, id, tileset, Battlefield, Cell, Lfsr, CELLS, DIM};

/// The escape bytes of the frame layer. Everything else indexes the structure
/// table. **[V]** — `if (bVar1 < 0xf0 && 0xec < bVar1)`.
pub const ESCAPE_KEEP_FRAME: u8 = 0xED;
pub const ESCAPE_MOAT: u8 = 0xEE;
pub const ESCAPE_GROUND: u8 = 0xEF;

/// **Build the battlefield from one castle's frame layer** —
/// `Battlefield_BuildCastle` (`0x0047C4BA`), from its first cell loop to
/// `Battlefield_ClassifySurfaces`.
///
/// The ladder is [`code`], and it *overwrites* `flags` for six of its eight
/// arms
/// through `0x10` even where the table says the tile is. **[V]**
///
/// The campaign's castles: `DAT_0057C910` is [`crate::siege::stone_level`].
pub fn build(level: u8, sheet: &CastleSheet) -> Battlefield {
    build_of(crate::siege::stone_level(level), sheet)
}

/// The skirmish's, `stnfiel2.pl8` by row: `DAT_0057C910` is [`crate::siege::STONE_SKIRMISH`].
pub fn build_skirmish(row: u8, sheet: &CastleSheet) -> Battlefield {
    build_of(crate::siege::skirmish_row(&crate::siege::STONE_SKIRMISH, row), sheet)
}

/// `stone` is `DAT_0057C910`, which picks the structure table (`Battlefield_BuildCastle`
/// `0x0047C4BA`, 00470000.c:5221). **[V]**
fn build_of(stone: bool, sheet: &CastleSheet) -> Battlefield {
    assert_eq!(sheet.frames.len(), LAYER_BYTES, "a castle layer is exactly 80 x 80 bytes");
    let table: &[u8; 512] = if stone { &STRUCTURE_STONE } else { &STRUCTURE_WOOD };
    let raster = &sheet.frames;

    let mut cells = vec![Cell::default(); CELLS];
    for (i, c) in cells.iter_mut().enumerate() {
        c.terrain = if raster[i] == ESCAPE_MOAT { id::WATER } else { id::OPEN };
    }
    let terrain: Vec<u8> = cells.iter().map(|c| c.terrain).collect();
    let moat = crate::terrain::moat_autotile(&terrain);

    // `FUN_00404B2C` is stepped once per escape cell, before the escape runs.
    let mut rng = Lfsr::new(0x5EED);
    let mut objective = [0usize; 2];
    let mut walls_seen = 0u32;

    for i in 0..CELLS {
        let b = raster[i];
        if (ESCAPE_KEEP_FRAME..=ESCAPE_GROUND).contains(&b) {
            let r = rng.next();
            let c = &mut cells[i];
            c.flags2 &= !tileset::MASK;
            match b {
                // `FUN_0047DC9C`: the frame is the escape byte itself and the
                // cell stays on slot 0 — the only escape that does.
                ESCAPE_KEEP_FRAME => c.gfx = ESCAPE_KEEP_FRAME,
                ESCAPE_MOAT => {
                    c.gfx = moat[i];
                    c.flags2 |= tileset::SECOND;
                    c.flags |= flag::IMPASSABLE;
                    c.surface = SURFACE_WATER;
                }
                // `FUN_0047E1DC`: open ground, sixteen variants, slot 1.
                _ => {
                    c.gfx = r & 0x0F;
                    c.flags2 |= tileset::SECOND;
                }
            }
            continue;
        }
        let c = &mut cells[i];
        c.gfx = b;
        c.flags2 &= !tileset::MASK;
        let e = table[b as usize * 2];
        c.elevation = e;
        if table[b as usize * 2 + 1] == 0 {
            c.flags |= flag::IMPASSABLE;
        }
        match e {
            code::RAISED_3 => {
                c.flags = flag::OVER_FIGURES;
                c.elevation = 3;
            }
            code::KEEP => {
                c.surface = SURFACE_KEEP;
                c.flags = FLAG_KEEP;
                c.elevation = if stone { 4 } else { 1 };
                c.flags2 |= 0x80;
                if objective[0] == 0 {
                    objective[0] = i.saturating_sub(DIM);
                }
            }
            code::SEVEN => {
                c.surface = 7;
                c.elevation = 2;
            }
            code::WALL => {
                c.surface = SURFACE_WALL;
                c.flags = FLAG_WALL | flag::OVER_FIGURES;
                c.elevation = 1;
                if objective[1] == 0 {
                    objective[1] = i.saturating_sub(DIM - 1);
                }
                walls_seen += 1;
                // The fifth wall cell seeds `DAT_0053E9D4`, which nothing in
                // the binary reads. Counted, not kept.
                let _ = walls_seen;
            }
            code::DRAWBRIDGE => {
                c.surface = SURFACE_DRAWBRIDGE;
                c.flags = FLAG_DRAWBRIDGE;
                c.elevation = 0;
            }
            code::TEN => {
                c.surface = 0x0E;
                c.flags |= flag::OVER_FIGURES;
                c.elevation = 0;
            }
            code::RAISED_1 => {
                c.flags = flag::OVER_FIGURES;
                c.elevation = 1;
            }
            code::RAISED_2 => {
                c.flags = flag::OVER_FIGURES;
                c.elevation = 2;
            }
            _ => {}
        }
    }

    classify(&mut cells);

    let mut field = Battlefield {
        cells,
        deploy_side0: [(0, 0); 12],
        deploy_side4: [(0, 0); 12],
        home_side0: (0, 0),
        home_side4: (0, 0),
        enemy_end: Default::default(),
        rally: Default::default(),
        unwritten: crate::terrain::ALL_UNWRITTEN,
    };
    let t = tables(sheet);
    let clamp = |(x, y): (i16, i16)| {
        (x.clamp(0, DIM as i16 - 1) as u8, y.clamp(0, DIM as i16 - 1) as u8)
    };
    for slot in 0..12 {
        field.deploy_side0[slot] = clamp(t.deploy_side0[slot]);
        field.deploy_side4[slot] = clamp(t.deploy_side4[slot]);
    }
    field.home_side0 = field.deploy_side0[0];
    field.home_side4 = field.deploy_side4[0];
    let _ = objective;
    // No DAT_00544050/00544070/g_rallyWaypoints write: `deploy_prepared` carries the last field's.
    field
}

/// **The besieger's ram-escort coin** — `Battlefield_BuildCastle`
/// (`0x0047C4BA`), 00470000.c:5265-5272.
///
/// ```c
/// if (g_units[g_battleArmyA].troops[9] == 0) { local_18 = 0; } else { local_18 = 0x80; }
/// sVar2 = g_units[g_battleArmyA].troops[8];
/// sVar3 = g_units[g_battleArmyA].troops[7];
/// Rand_Advance();
/// DAT_004eeb6c = (uint)(g_rand7A < local_18 + sVar2 * -0x14 + sVar3 * -10);
/// ```
///
/// `draw` is `g_rand7A`. `Rand_Advance` (`0x00404A46`) steps `g_randStateA/B`
/// and writes `g_rand7A = g_randStateA & 0x7f` (00400000.c:2421) — the **A
/// stream**, which `Battle_Frame` and the kingdom AI share, *not* the
/// `FUN_00404B2C` / `DAT_00591564` generator [`build`] steps per escape cell.
/// Our stand-in for it is [`crate::Ai::rng`]; `docs/netcode.md` D-3a.
///
/// `0x0047CE58: 39 05 7c fd 58 00` `cmp [g_rand7A], eax` then `0f 8d` **`jge`**
/// — the compare is **signed**, so with no ram the threshold is
/// `-20 * towers - 10 * catapults <= 0` and `g_rand7A` is 0..127: **no ram, no
/// coin**. **[V]** on the bytes.
///
/// Basket slot 9 is the battering ram, 8 the siege tower, 7 the catapult —
/// `docs/armies.md` engine table. `g_battleArmyA` is the aggressor
/// (`Battle_BeginArmyFight`: `g_battleArmyA = mover`). **[V]**
pub fn orientation(draw: u32, rams: u32, towers: u32, catapults: u32) -> u8 {
    let threshold = i32::from(rams > 0) * 0x80 - 20 * towers as i32 - 10 * catapults as i32;
    let rand7a = (draw & 0x7F) as i32;
    u8::from(rand7a < threshold)
}

/// **The muster corner** — `Battlefield_BuildCastle` (`0x0047C4BA`),
/// 00470000.c:5254-5262, `DAT_004EEB64`.
///
/// ```c
/// DAT_004eeb64 = 0;
/// if (*(int *)(&DAT_0055cdf4 + g_battleApproachLane * 8) < 0x3d) {
///   if (*(int *)(&DAT_0055cdf0 + g_battleApproachLane * 8) < 0x28) {
///     DAT_004eeb64 = 1;
///   }
///   else {
///     DAT_004eeb64 = 2;
///   }
/// }
/// ```
///
/// `DAT_0055CDF0`/`F4` is the secondary staging table — four lanes of `(x, y)`
/// eight bytes apart, [`crate::AiField::staging`], filled by `FUN_0047CEC1`
/// (00470000.c:5407-5408) from the side-4 marker of kind `0x47` at
/// `(g_foundTileX + 2, g_foundTileY + 2)`. So the layout is read off **this
/// battle's own lane**: `y < 0x3d` means that lane stages in the castle's half
/// of the 80-cell field rather than out on the attacker's edge, and then
/// `x < 0x28` says which side of the centre line it sits on.
///
/// Its one reader is `Order_ToFieldCorner` (`0x0048BECD`) — 1 musters at
/// `(6, 74)`, 2 at `(74, 74)`, and 0 skips the corner for
/// `Order_ToCastleApproach`. **[V]**
pub fn layout(staging: &[(i16, i16); 4], lane: usize) -> u8 {
    let (x, y) = staging[lane & 3];
    if y >= 0x3d {
        0
    } else if x < 0x28 {
        1
    } else {
        2
    }
}

/// **The surface classifier** — `Battlefield_ClassifySurfaces` (`0x0047E230`), six flood
/// passes over the whole field, each looping until it changes nothing.
///
/// | pass | what it spreads |
/// |---|---|
/// | `Battlefield_ClassifyKeep` | the keep (6) outward over surface `0x0E` and over anything above elevation 3 |
/// | `Battlefield_ClassifyBailey` | the bailey (5) over low ground beside the keep door, a 7 or another 5 |
/// | `Battlefield_ClassifyRampartWalk` | the rampart walk (4) over raised ground beside the bailey or another walk |
/// | `Battlefield_ClassifyOutsideGround` | the apron (3) over flat ground within **eight** neighbours of a walk or another apron |
/// | `Battlefield_ClassifyField` | the open field (1), seeded at cells `0` and `0x18B0` — `(0, 0)` and `(0, 79)` |
/// | `Battlefield_ClassifyLeftovers` | what is left: 3 beside water, 6 beside the keep |
///
/// Surface **4** is the one an order handler searches for by value
/// (`Siege_FindCellSurface4`), and surface **5** is what `Wall_Collapse` bills
/// a breach for — so which cells end up 4 and which 5 is not cosmetic. **[V]**
fn classify(cells: &mut [Cell]) {
    let at = |x: usize, y: usize| y * DIM + x;
    // `Cell_NeighbourHasSurface` (`0x00496F72`): the four orthogonals, clipped.
    let orth = |cells: &[Cell], x: usize, y: usize, s: u8| {
        (y >= 1 && cells[at(x, y - 1)].surface == s)
            || (x < 0x4F && cells[at(x + 1, y)].surface == s)
            || (y < 0x4F && cells[at(x, y + 1)].surface == s)
            || (x >= 1 && cells[at(x - 1, y)].surface == s)
    };
    // `FUN_00497024`: the same, plus the four diagonals.
    let eight = |cells: &[Cell], x: usize, y: usize, s: u8| {
        orth(cells, x, y, s)
            || [(1i32, -1i32), (1, 1), (-1, 1), (-1, -1)].iter().any(|&(dx, dy)| {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                (0..DIM as i32).contains(&nx)
                    && (0..DIM as i32).contains(&ny)
                    && cells[at(nx as usize, ny as usize)].surface == s
            })
    };
    // `FUN_0049719E`: **all four** orthogonals are water, off-map counting as
    // water. A cell the moat has closed round.
    let ringed_by_water = |cells: &[Cell], x: usize, y: usize| {
        (y < 1 || cells[at(x, y - 1)].surface == SURFACE_WATER)
            && (x >= 0x4F || cells[at(x + 1, y)].surface == SURFACE_WATER)
            && (y >= 0x4F || cells[at(x, y + 1)].surface == SURFACE_WATER)
            && (x < 1 || cells[at(x - 1, y)].surface == SURFACE_WATER)
    };
    // `FUN_00497247`: any orthogonal neighbour carries the keep-door flag.
    let beside_keep_door = |cells: &[Cell], x: usize, y: usize| {
        (y >= 1 && cells[at(x, y - 1)].flags & FLAG_KEEP != 0)
            || (x < 0x4F && cells[at(x + 1, y)].flags & FLAG_KEEP != 0)
            || (y < 0x4F && cells[at(x, y + 1)].flags & FLAG_KEEP != 0)
            || (x >= 1 && cells[at(x - 1, y)].flags & FLAG_KEEP != 0)
    };
    let sweep = |cells: &mut [Cell], f: &dyn Fn(&mut [Cell], usize, usize, usize) -> bool| {
        let mut again = true;
        while again {
            again = false;
            for y in 0..DIM {
                for x in 0..DIM {
                    if f(cells, x, y, at(x, y)) {
                        again = true;
                    }
                }
            }
        }
    };

    sweep(cells, &|c, x, y, i| {
        let s = c[i].surface;
        if (s == 0x0E || (s == 0 && c[i].elevation > 3)) && orth(c, x, y, SURFACE_KEEP) {
            c[i].surface = SURFACE_KEEP;
            if s == 0x0E {
                c[i].elevation = 4;
            }
            return true;
        }
        false
    });
    sweep(cells, &|c, x, y, i| {
        let s = c[i].surface;
        if s == 0x0E {
            c[i].surface = SURFACE_BAILEY;
            return true;
        }
        if s == 0
            && c[i].elevation < 2
            && (beside_keep_door(c, x, y) || orth(c, x, y, 7) || orth(c, x, y, SURFACE_BAILEY))
        {
            c[i].surface = SURFACE_BAILEY;
            return true;
        }
        false
    });
    sweep(cells, &|c, x, y, i| {
        if c[i].surface == 0
            && c[i].elevation != 0
            && (orth(c, x, y, SURFACE_BAILEY) || orth(c, x, y, SURFACE_RAMPART_WALK))
        {
            c[i].surface = SURFACE_RAMPART_WALK;
            return true;
        }
        false
    });
    sweep(cells, &|c, x, y, i| {
        if (c[i].surface == 0x0E || (c[i].surface == 0 && c[i].elevation == 0))
            && (eight(c, x, y, SURFACE_RAMPART_WALK) || eight(c, x, y, SURFACE_GROUND))
        {
            c[i].surface = SURFACE_GROUND;
            return true;
        }
        false
    });
    cells[0].surface = SURFACE_FIELD;
    cells[0x18B0].surface = SURFACE_FIELD;
    sweep(cells, &|c, x, y, i| {
        let s = c[i].surface;
        if s == SURFACE_FIELD || s == SURFACE_WATER || s >= 4 || c[i].elevation != 0 {
            return false;
        }
        let mut did = false;
        if eight(c, x, y, SURFACE_FIELD) {
            c[i].surface = SURFACE_FIELD;
            did = true;
        }
        if s != SURFACE_GROUND && ringed_by_water(c, x, y) {
            c[i].surface = SURFACE_FIELD;
            did = true;
        }
        did
    });
    sweep(cells, &|c, x, y, i| {
        if c[i].surface != 0 {
            return false;
        }
        if orth(c, x, y, SURFACE_WATER) {
            c[i].surface = SURFACE_GROUND;
            return true;
        }
        if orth(c, x, y, SURFACE_KEEP) {
            c[i].surface = SURFACE_KEEP;
            return true;
        }
        false
    });
    // Battlefield_ClassifySurfaces 0x0047E230 ends `push 0; call FUN_0046C7FC` (0x0047E254):
    // byte +0 of all 6400 cells is zeroed, so a built castle carries no damage count [V].
    cells.iter_mut().for_each(|c| c.terrain = 0);
}

