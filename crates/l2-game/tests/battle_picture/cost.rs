//! #232 `[D]` ours: what repainting the battle and a still campaign map cost, and a budget for
//! each. Allocations are counted on the painting thread, so that figure is the same on a busy
//! machine; work that allocates nothing shows only in the battle's time, which is the quickest of
//! [`BATCHES`], and is held to its budget in a release build only:
//! `cargo test --release -p l2-game --test battle_picture cost -- --nocapture`.

use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local!(static ALLOCS: Cell<u64> = const { Cell::new(0) });

struct Counting;

// SAFETY: every call goes to `System` unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

const BATCHES: u32 = 20;
const FRAMES: u32 = 10;

/// Allocations and milliseconds for one repaint of a 20-a-side battle in a frame `fw` wide.
fn repaint(fw: usize, far: bool) -> Option<(u64, f64)> {
    let (mut assets, _) = install()?;
    // 4 is 3840x2160. `Ratio::zoomed(1)`, the scale of a bare `Assets`, is not zoomed out at all.
    (assets.frame_w, assets.window_scale) = (fw as i32, 4);
    let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
        (x as i32 - 7, y as i32 - 7)
    });
    g.prefs.battle_zoomed_out = far;
    send(&mut m, &mut g, &assets, Event::Pointer { x: fw as i32 - 100, y: 300 });
    let mut canvas = Canvas::new(fw, 480);
    for _ in 0..3 {
        paint(&mut m, &mut g, &assets, &mut canvas);
    }
    assert_eq!(canvas.has_fine(), far, "the zoomed-out field is drawn on its plane");
    let n0 = ALLOCS.with(Cell::get);
    let mut best = f64::MAX;
    for _ in 0..BATCHES {
        let t0 = std::time::Instant::now();
        for _ in 0..FRAMES {
            paint(&mut m, &mut g, &assets, &mut canvas);
        }
        best = best.min(t0.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64);
    }
    Some(((ALLOCS.with(Cell::get) - n0) / (BATCHES * FRAMES) as u64, best))
}

/// Frame width, zoomed out, then the most allocations and release-build milliseconds one
/// repaint may take. The test build's draw trace allocates once a blit, which the game does not.
const BUDGET: [(usize, bool, u64, f64); 3] = [(640, false, 600, 0.3), (960, false, 800, 0.4), (960, true, 2400, 1.0)];

/// Ablations, run: without `window_scale` the zoomed-out row draws no plane; `Sheet::frame` cloning
/// the frame again allocates 4625 zoomed out; `blit_full` a pixel at a time again takes 2.0 ms;
/// without C473's row-at-a-time `fill_rect` and `fine_claim_at`, 2.9 ms in a release build.
#[test]
fn a_battle_repaint_stays_inside_its_budget() {
    for (fw, far, most, ms_most) in BUDGET {
        let Some((allocs, ms)) = repaint(fw, far) else {
            l2_testkit::skip!("no game install, so no battlefield art");
        };
        println!("battle repaint {fw}x480 zoomed_out={far}: {allocs} allocations, {ms:.3} ms");
        assert!(allocs <= most, "{fw} zoomed out {far}: {allocs} allocations a repaint, budget {most}");
        if !cfg!(debug_assertions) {
            assert!(ms <= ms_most, "{fw} zoomed out {far}: {ms:.3} ms a repaint, budget {ms_most}");
        }
    }
}

/// Redraws and allocations in one second of England's still map, the frame `fw` wide.
fn still_map(save: &l2_formats::Save, fw: usize) -> Option<(u32, u64)> {
    let (mut assets, _) = install()?;
    assets.frame_w = fw as i32;
    let mut g = l2_game::scenario::from_save(save, l2_kingdom::tables::Tables::DEFAULT).expect("the fixture loads");
    g.prefs.tip_screens = false;
    let mut m = Machine::new(ScreenId::Campaign);
    let mut canvas = Canvas::new(fw, 480);
    let mut second = || {
        let (n0, mut redraws) = (ALLOCS.with(Cell::get), 0);
        for _ in 0..1000 / l2_game::TICK_MS {
            m.update(&mut Ctx { game: &mut g, assets: &assets });
            if m.take_dirty() {
                redraws += 1;
                paint(&mut m, &mut g, &assets, &mut canvas);
            }
        }
        (redraws, ALLOCS.with(Cell::get) - n0)
    };
    second();
    let cost = second();
    assert_eq!(m.top_id(), Some(ScreenId::Campaign), "a screen opened over the map");
    Some(cost)
}

/// Frame width, the most redraws and the most allocations a second of the still map may take.
const STILL_BUDGET: [(usize, u32, u64); 2] = [(640, 12, 4000), (960, 12, 4200)];

/// Ablations, run: `repaint` that never keeps the last picture allocates 5378 and 7140;
/// `MapScreen::animate` marking every tick redraws 62 times.
#[test]
fn a_second_of_the_still_map_stays_inside_its_budget() {
    let save = l2_testkit::england!();
    for (fw, redraws_most, most) in STILL_BUDGET {
        let Some((redraws, allocs)) = still_map(&save, fw) else {
            l2_testkit::skip!("no game install, so no map art");
        };
        println!("still map {fw}x480: {redraws} redraws, {allocs} allocations a second");
        assert!(redraws <= redraws_most, "{fw}: {redraws} redraws a second, budget {redraws_most}");
        assert!(allocs <= most, "{fw}: {allocs} allocations a second, budget {most}");
    }
}
