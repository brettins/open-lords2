//! #232 `[D]` ours: what repainting the battle costs, and a budget for it. Allocations are
//! counted on the painting thread, so that figure is the same on a busy machine. The time is
//! the quickest of [`BATCHES`], and is held to its budget in a release build only:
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
    assets.frame_w = fw as i32;
    let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
        (x as i32 - 7, y as i32 - 7)
    });
    g.prefs.battle_zoomed_out = far;
    send(&mut m, &mut g, &assets, Event::Pointer { x: fw as i32 - 100, y: 300 });
    let mut canvas = Canvas::new(fw, 480);
    for _ in 0..3 {
        paint(&mut m, &mut g, &assets, &mut canvas);
    }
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

/// Ablation, run: `Sheet::frame` cloning the frame again allocates 4625 zoomed out; `blit_full`
/// a pixel at a time again takes 2.0 ms.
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
