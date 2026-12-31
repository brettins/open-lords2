use super::*;
use l2_game::screen::Machine;
use l2_game::Game;
use l2_sim::Troop;
use l2_view::Canvas;

// **A fourth report, on build `EE0CB9233`**: *"battle is still a blue mess
// where the grass should be, a black minimap"*. The blue was C183's palette;
// the black was a painter we did not have.

fn t2_pixels(bytes: &[u8], index: usize) -> [u8; 4] {
    let count = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
    assert!(index < count, "frame {index} of {count}");
    let rec = 8 + index * 16;
    assert_eq!(u16::from_le_bytes([bytes[rec], bytes[rec + 1]]), 2, "frame {index} is not 2 wide");
    assert_eq!(
        u16::from_le_bytes([bytes[rec + 2], bytes[rec + 3]]),
        2,
        "frame {index} is not 2 high"
    );
    let off = u32::from_le_bytes(bytes[rec + 4..rec + 8].try_into().unwrap()) as usize;
    bytes[off..off + 4].try_into().unwrap()
}

/// `FUN_004BC107(…, 0x1E0, 0x18, 2)` and `FUN_004BC51A`'s `g_drawX += 2` /
/// `g_drawY += 2`. Literals, not `l2_view::scene`'s constants.
const PANEL_X: usize = 0x1E0;
const PANEL_Y: usize = 0x18;
/// `FUN_004BC020(…, 0x50, 0x50, …)`.
const PANEL_CELLS: usize = 0x50;
/// `Battle_Frame`'s `FUN_004bc1d1(4)`.
const PANEL_ROWS_A_FRAME: usize = 4;

/// The colour `FUN_004BC51A` picks for the man standing on each cell:
///
/// `g_realms[man.owner].shieldIndex`, or `6` for owner 6, and `0` — no man —
/// everywhere else. The *cell* is `mapX`/`mapY`, which `FUN_00491B1F` moves at
/// the start of a crossing; [`l2_view::scene::drawn_cell`] is that rule, and is
/// not what these two tests are checking.
fn expected_occupants(g: &Game) -> Vec<u8> {
    let l = live(g);
    let mut occ = vec![0u8; PANEL_CELLS * PANEL_CELLS];
    for i in 0..l.runner.fighters.len() {
        if !l.runner.is_alive(i) {
            continue;
        }
        let f = &l.runner.fighters[i];
        let owner = l.runner.sim.figures[f.sim].owner;
        let colour = if owner == 6 { 6 } else { g.kingdom.realms[owner as usize].shield_index };
        if colour == 0 {
            continue;
        }
        let ((cx, cy), _) = l2_view::scene::drawn_cell(f);
        occ[cy as usize * PANEL_CELLS + cx as usize] = colour;
    }
    occ
}

/// `edge`: the cells `FUN_004BCBDC` flags, drawn as frame 0 when empty.
pub(crate) fn expected_panel(g: &Game, bat1: &[u8], spri: &[u8], edge: impl Fn(i32, i32) -> bool) -> Vec<u8> {
    let occ = expected_occupants(g);
    let side = PANEL_CELLS * 2;
    let mut out = vec![0u8; side * side];
    for cy in 0..PANEL_CELLS {
        for cx in 0..PANEL_CELLS {
            let colour = occ[cy * PANEL_CELLS + cx];
            // [V] 0x004BC78E: column 0 of an empty cell, `g_appPhase == 3`. #516.
            let px = if colour == 0 && (cx == 0 || edge(cx as i32, cy as i32)) {
                t2_pixels(spri, 0)
            } else if colour == 0 {
                t2_pixels(bat1, live(g).runner.field.at(cx, cy).gfx as usize)
            } else {
                t2_pixels(spri, colour as usize)
            };
            for j in 0..2 {
                for i in 0..2 {
                    out[(cy * 2 + j) * side + cx * 2 + i] = px[j * 2 + i];
                }
            }
        }
    }
    out
}

/// `FUN_004BC020(…, 0xF, 0xE, 0x20)`: the first and last column and row of 15 x 14 cells.
pub(crate) fn view_edge((x0, y0): (i32, i32), x: i32, y: i32) -> bool {
    let (dx, dy) = (x - x0, y - y0);
    (0..15).contains(&dx) && (0..14).contains(&dy) && (dx % 14 == 0 || dy % 13 == 0)
}

pub(crate) fn stale_rows(canvas: &Canvas, want: &[u8]) -> Vec<usize> {
    let side = PANEL_CELLS * 2;
    (0..PANEL_CELLS)
        .filter(|&cy| {
            (0..2).any(|j| {
                let y = cy * 2 + j;
                (0..side).any(|x| canvas.at(PANEL_X + x, PANEL_Y + y) != want[y * side + x])
            })
        })
        .collect()
}

/// A staged battle whose two realms carry shields 2 and 5 — the byte
/// `FUN_004BC51A` indexes `t2_spri.pl8` with.
pub(crate) fn staged_with_shields(
    ai_row: usize,
    human: &[(Troop, u16)],
    ai: &[(Troop, u16)],
) -> (Game, Machine) {
    let (mut g, m) = staged(ai_row, human, ai, |(x, y)| (x as i32 - 7, y as i32 - 6));
    g.kingdom.realms[1].shield_index = 2;
    g.kingdom.realms[2].shield_index = 5;
    (g, m)
}

/// `Battle_LoadAssets` (`0x004987B7`) registers the painter with
/// `FUN_004BC107(t2_bat1, t2_bat2, t2_spri, 0x1E0, 0x18, 2)` — entries `0x0B`,
/// `0x0C` and `0x11` of the asset table at `0x004DA550` — and `FUN_004BC51A`
/// draws
/// `g_realms[owner].shieldIndex` of `t2_spri` over a cell holding a man. It
/// also outlines the view, but not on this first pass (C192, `outline.rs`). This compares every pixel of the panel,
#[test]
fn the_overview_panel_is_t2_bat1_under_t2_spri_with_no_rectangle_on_it() {
    let Some((assets, platform)) = install() else {
        l2_testkit::skip!("no game install, so no T2_bat1.pl8 to compare the panel against");
    };
    let bat1 = platform.vfs.read("T2_bat1.pl8").expect("T2_bat1.pl8");
    let spri = platform.vfs.read("T2_spri.pl8").expect("T2_spri.pl8");
    assert_eq!(
        u16::from_le_bytes([bat1[2], bat1[3]]),
        252,
        "t2_bat1 is one 2 x 2 frame per T32_bat1 tile"
    );
    assert_eq!(
        u16::from_le_bytes([spri[2], spri[3]]),
        7,
        "t2_spri is the chequer and six colours"
    );

    let (mut g, mut m) = staged_with_shields(
        74,
        &[(Troop::Swordsmen, 3), (Troop::Archers, 3)],
        &[(Troop::Macemen, 3)],
    );
    // A man in column 0 shows his colour there. Ablation: `_ if x == 0`; `frame(0)`.
    let man = human_figure(&g);
    let f = &mut g.battle.as_mut().unwrap().runner.fighters[man];
    f.x = 0;
    let mut canvas = Canvas::screen();
    paint(&mut m, &mut g, &assets, &mut canvas);

    let want = expected_panel(&g, &bat1, &spri, |_, _| false);
    assert!(expected_occupants(&g).iter().step_by(PANEL_CELLS).any(|&c| c != 0), "nobody in column 0");
    let stale = stale_rows(&canvas, &want);
    assert!(stale.is_empty(), "the panel disagrees with the install's sheets on cell rows {stale:?}");

    let (a, b) = (t2_pixels(&spri, 2)[0], t2_pixels(&spri, 5)[0]);
    assert_ne!(a, b, "shields 2 and 5 are the same colour in this install's t2_spri.pl8");
    let count = |idx: u8| {
        (0..PANEL_CELLS * 2)
            .flat_map(|y| (0..PANEL_CELLS * 2).map(move |x| (x, y)))
            .filter(|&(x, y)| canvas.at(PANEL_X + x, PANEL_Y + y) == idx)
            .count()
    };
    assert!(count(a) >= 4, "realm 1's shield colour {a} is not on the panel");
    assert!(count(b) >= 4, "realm 2's shield colour {b} is not on the panel");
}

/// **Four rows a frame, and the whole panel in twenty** — `FUN_004BC1D1`
/// (`0x004BC1D1`), which `Battle_Frame` (`0x004B99C0`) calls with `4` once
/// `g_mapRedraw` has been spent:
///
/// ```c
/// DAT_004E5D74 += n;
/// if (0x50 - n < DAT_004E5D74) DAT_004E5D74 = 0;
/// if (DAT_004E5D58 == 2) FUN_004BC51A(DAT_004E5D74, n);
/// ```
///
/// `Screen_DrawBattlefield` (`0x004233F7`) enters with `g_mapRedraw = 1` and
/// `FUN_004bc1d1(0x50)`; `FUN_004BC142`, called straight after the schedule in
/// `Battle_Frame`, ends `if (g_mapRedraw != 0) g_mapRedraw--`. **So the entry's
/// full pass happens once, and with no other write the panel lags the field by up to twenty
/// frames.** Without that decrement the obvious reading is that the full pass
/// runs every frame, and it does not.
#[test]
fn the_overview_panel_is_repainted_four_cell_rows_a_frame() {
    let Some((assets, platform)) = install() else {
        l2_testkit::skip!("no game install, so no T2_bat1.pl8 to repaint the panel from");
    };
    let bat1 = platform.vfs.read("T2_bat1.pl8").expect("T2_bat1.pl8");
    let spri = platform.vfs.read("T2_spri.pl8").expect("T2_spri.pl8");

    let (mut g, mut m) = staged_with_shields(74, &[(Troop::Swordsmen, 3)], &[(Troop::Macemen, 3)]);
    g.battle.as_mut().expect("a live battle").paused = true;
    let mut canvas = Canvas::screen();
    // The entry pass: `Screen_DrawBattlefield`'s `FUN_004bc1d1(0x50)`.
    frame(&mut m, &mut g, &assets, &mut canvas);
    assert!(
        stale_rows(&canvas, &expected_panel(&g, &bat1, &spri, |_, _| false)).is_empty(),
        "the entry pass did not paint the whole panel"
    );

    {
        let field = &mut g.battle.as_mut().unwrap().runner.field;
        for cell in field.cells.iter_mut() {
            let old = t2_pixels(&bat1, cell.gfx as usize);
            cell.gfx = (1..252)
                .map(|d| ((cell.gfx as usize + d) % 252) as u8)
                .find(|&n| t2_pixels(&bat1, n as usize) != old)
                .expect("some frame of t2_bat1 is drawn in different pixels");
        }
    }
    let cam = live(&g).cam;
    let want = expected_panel(&g, &bat1, &spri, |x, y| view_edge(cam, x, y));
    assert_eq!(
        stale_rows(&canvas, &want).len(),
        PANEL_CELLS,
        "the field did not change under the panel"
    );

    frame(&mut m, &mut g, &assets, &mut canvas);
    let stale = stale_rows(&canvas, &want);
    let fresh: Vec<usize> = (0..PANEL_CELLS).filter(|r| !stale.contains(r)).collect();
    assert_eq!(
        fresh,
        (PANEL_ROWS_A_FRAME..2 * PANEL_ROWS_A_FRAME).collect::<Vec<_>>(),
        "one frame repainted cell rows {fresh:?}"
    );

    for _ in 1..(PANEL_CELLS / PANEL_ROWS_A_FRAME) {
        frame(&mut m, &mut g, &assets, &mut canvas);
    }
    let left = stale_rows(&canvas, &want);
    assert!(left.is_empty(), "twenty frames left cell rows {left:?} stale");
}

#[test]
fn painting_the_battlefield_with_its_artwork_does_not_change_the_battle() {
    let Some((assets, _platform)) = install() else {
        l2_testkit::skip!("no game install, so the placeholder test above is the whole check");
    };
    let (drawn, blind, killed) = played(&assets, 1_500);
    same_battle(&drawn, &blind, "install", killed);
}


