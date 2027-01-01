//! The original's outline of the view on the battle overview. C192.
use super::panel::*;
use super::*;
use l2_game::game::BattleControls;

/// Twenty frames of four rows, `Battle_Frame`'s sweep.
const SWEEP: usize = 20;

struct Panel {
    g: Game,
    m: Machine,
    a: Assets,
    c: Canvas,
    bat1: Vec<u8>,
    spri: Vec<u8>,
}

impl Panel {
    /// Two men far from the view, which is at `cam`, paused, Classic.
    fn at(cam: (i32, i32)) -> Option<Panel> {
        let (a, platform) = install()?;
        let (mut g, m) = staged_with_shields(74, &[(Troop::Swordsmen, 1)], &[(Troop::Macemen, 1)]);
        g.prefs.battle_controls = BattleControls::Classic;
        let b = g.battle.as_mut().unwrap();
        (b.paused, b.cam) = (true, cam);
        for (f, x) in b.runner.fighters.iter_mut().zip([70, 76]) {
            (f.x, f.y) = (x, 74);
        }
        let read = |n: &str| platform.vfs.read(n).unwrap().to_vec();
        let (bat1, spri) = (read("T2_bat1.pl8"), read("T2_spri.pl8"));
        Some(Panel { g, m, a, c: Canvas::screen(), bat1, spri })
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            frame(&mut self.m, &mut self.g, &self.a, &mut self.c);
        }
    }

    /// The pointer on the frame's right edge for one frame.
    fn scroll_east(&mut self) {
        send(&mut self.m, &mut self.g, &self.a, Event::Pointer { x: 639, y: 240 });
        self.frames(1);
        send(&mut self.m, &mut self.g, &self.a, Event::Pointer { x: 240, y: 240 });
    }

    fn stale(&self, edge: impl Fn(i32, i32) -> bool) -> Vec<usize> {
        stale_rows(&self.c, &expected_panel(&self.g, &self.bat1, &self.spri, edge))
    }
}

macro_rules! panel {
    ($cam:expr) => {
        match Panel::at($cam) {
            Some(p) => p,
            None => l2_testkit::skip!("no game install, so no T2_spri.pl8"),
        }
    };
}

/// `FUN_004BCBDC` `0x004BCBDC` flags the edge, `Overview_DrawRows` `0x004BC51A` draws it on the next
/// sweep; a man on it shows his colour. Ablation: the `on_edge` arm.
#[test]
fn the_views_edge_is_chequered_within_a_sweep() {
    let mut p = panel!((20, 20));
    p.g.battle.as_mut().unwrap().runner.fighters[0].x = 20;
    p.g.battle.as_mut().unwrap().runner.fighters[0].y = 25;
    p.frames(1);
    assert!(p.stale(|_, _| false).is_empty(), "the full pass comes before the first flags");
    p.frames(SWEEP);
    let stale = p.stale(|x, y| view_edge((20, 20), x, y));
    assert!(stale.is_empty(), "rows {stale:?}");
}

/// `Map_ScrollStep` writes `g_mapRedraw` 1 (00430000.c:102) and `Battle_Frame` 1 again after the
/// painter (004b0000.c:6759): the first pass still draws the old edge, the second clears it.
/// Ablation: `self.redraw = 2` at 1, or only from 0; `self.edge = Some(view)` before the sweep.
#[test]
fn the_old_edge_lasts_one_frame_after_a_scroll() {
    let mut p = panel!((20, 20));
    p.frames(1 + SWEEP);
    p.scroll_east();
    assert_eq!(live(&p.g).cam, (21, 20), "one step");
    let stale = p.stale(|x, y| view_edge((20, 20), x, y));
    assert!(stale.is_empty(), "the scroll's own frame, rows {stale:?}");
    p.frames(1);
    let stale = p.stale(|x, y| view_edge((21, 20), x, y));
    assert!(stale.is_empty(), "the next frame, rows {stale:?}");

    // Moved by hand: `edge_scroll` waits between its steps.
    for x in [22, 23] {
        p.g.battle.as_mut().unwrap().cam.0 = x;
        p.frames(1);
    }
    p.frames(1);
    let stale = p.stale(|x, y| view_edge((23, 20), x, y));
    assert!(stale.is_empty(), "moved on two frames running, rows {stale:?}");
}

/// `BattleMap_Click` `0x00432443` centres on the cell less 7, and 00420000.c:7711 writes 2.
/// Ablation: `self.redraw = 2` at 1.
#[test]
fn an_overview_press_takes_the_outline_with_it() {
    let mut p = panel!((20, 20));
    p.frames(1 + SWEEP);
    let (x, y) = (bf::OVERVIEW.x + 2 * 40, bf::OVERVIEW.y + 2 * 30);
    send(&mut p.m, &mut p.g, &p.a, Event::Click { x, y });
    p.frames(2);
    let stale = p.stale(|x, y| view_edge((33, 23), x, y));
    assert!(stale.is_empty(), "rows {stale:?}");
}

/// C467: one outline for both schemes, round what the frame draws, zoomed out too (C291).
/// Ablation: `Wide::NONE.camera(..)` in place of `camera_at` in `step_overview`.
#[test]
fn modern_and_classic_outline_the_cells_drawn_at_either_zoom() {
    for controls in [BattleControls::Classic, BattleControls::Modern] {
        // Cells from the camera's own: 15 x 14, or 30 x 28 round the same middle.
        for (out, (left, right), (up, down)) in [(false, (0, 14), (0, 13)), (true, (-8, 21), (-7, 20))] {
            let mut p = panel!((20, 20));
            p.g.prefs.battle_controls = controls;
            (p.g.prefs.battle_zoomed_out, p.a.window_scale) = (out, 2);
            p.frames(1 + SWEEP);
            let cam = live(&p.g).cam;
            let ((x0, x1), (y0, y1)) = ((cam.0 + left, cam.0 + right), (cam.1 + up, cam.1 + down));
            let stale = p.stale(|x, y| (x0..=x1).contains(&x) && (y0..=y1).contains(&y) && (x == x0 || x == x1 || y == y0 || y == y1));
            assert!(stale.is_empty(), "{controls:?}, zoomed out {out}, camera {cam:?}: rows {stale:?}");
        }
    }
}
