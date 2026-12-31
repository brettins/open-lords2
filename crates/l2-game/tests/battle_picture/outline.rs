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

/// [D] C307: our *Minimap box* stands in the original outline's place.
/// Ablation: `outlined` true in `step_overview`.
#[test]
fn our_minimap_box_replaces_the_chequer() {
    let mut p = panel!((20, 20));
    p.frames(1 + SWEEP);
    p.g.prefs.minimap_view = Some(true);
    p.frames(2);
    let b = bf::view_box(live(&p.g).camera_at(640, l2_view::fine::Ratio::ONE));
    let stale: Vec<_> = p.stale(|_, _| false);
    let boxed: Vec<_> = (0..80).filter(|y| (b.y..b.y + b.h).contains(&(bf::OVERVIEW.y + *y as i32 * 2))).collect();
    assert_eq!(stale, boxed, "the box's rows and no others");
    // The box is one pixel wide, so the inner half of its left cells is ground.
    let ground = expected_panel(&p.g, &p.bat1, &p.spri, |_, _| false);
    for y in 4..20 {
        let (px, py) = ((b.x - bf::OVERVIEW.x) as usize + 1, (b.y - bf::OVERVIEW.y) as usize + y);
        assert_eq!(p.c.at(b.x as usize + 1, b.y as usize + y), ground[py * 160 + px], "line {y}");
    }
    p.g.prefs.minimap_view = Some(false);
    p.frames(2);
    let stale = p.stale(|x, y| view_edge((20, 20), x, y));
    assert!(stale.is_empty(), "off, the chequer is back; rows {stale:?}");
}
