//! #223: the selection box is painted from the pointer on every display frame, and painting
//! changes nothing a box selects, a peer is sent or the digest covers.

use super::modern_screen_tests::{game, man};
use super::*;
use crate::battlefield::BattleOp;
use crate::clock::Ticker;
use crate::game::{Assets, BattleControls, Game};
use crate::input::Event;
use crate::screen::repaint::{Paint, Repaint};
use crate::screen::Machine;
use l2_net::canonical::Canonical;
use l2_view::Canvas;

const PRESS: (i32, i32) = (40, 60);

/// The pointer `ms` after a press at `from`, a pixel a millisecond.
fn pointer(from: (i32, i32), ms: i32) -> (i32, i32) {
    (from.0 + ms, from.1 + ms / 2)
}

fn press(m: &mut Machine, g: &mut Game, assets: &Assets, (x, y): (i32, i32)) {
    for e in [Event::Pointer { x, y }, Event::Click { x, y }] {
        m.handle(e, &mut Ctx { game: &mut *g, assets });
    }
}

/// Ablate `Repaint::wake` to `if !dirty || owed == 0 { return Paint::Nothing; }`, the rule before
/// #223: the corner drawn is the pointer of the last 16 ms tick and the first frame off a tick fails.
#[test]
fn the_box_corner_is_the_pointer_of_each_display_frame_not_of_each_tick() {
    let (mut g, assets) = (game(BattleControls::Modern), Assets::placeholder());
    let mut m = Machine::new(ScreenId::Battlefield);
    let mut canvas = Canvas::screen();
    press(&mut m, &mut g, &assets, PRESS);
    let (mut ticker, mut repaint, mut asked, mut frames) = (Ticker::new(), Repaint::default(), false, 0);
    for ms in 1..=200 {
        let (x, y) = pointer(PRESS, ms);
        m.handle(Event::Pointer { x, y }, &mut Ctx { game: &mut g, assets: &assets });
        let owed = ticker.due(ms as u64 * 1_000_000);
        for _ in 0..owed {
            m.update(&mut Ctx { game: &mut g, assets: &assets });
        }
        asked |= repaint.wake(m.is_dirty(), owed) != Paint::Nothing;
        // A 240 Hz display: a frame every 4 ms, drawn only if the loop asked for one.
        if ms % 4 != 0 {
            continue;
        }
        if std::mem::take(&mut asked) && m.take_dirty() {
            m.draw(&Ctx { game: &mut g, assets: &assets }, &mut canvas);
            repaint.presented();
        }
        let at = |dx: i32, dy: i32| canvas.at((x + dx) as usize, (y + dy) as usize);
        assert_eq!(at(0, 0), BAND_INK, "frame at {ms} ms: no corner under the pointer {x}, {y}");
        assert!(at(1, 0) != BAND_INK && at(0, 1) != BAND_INK, "frame at {ms} ms: the box runs past the pointer");
        frames += 1;
    }
    assert_eq!(frames, 50);
}

/// What a finished drag leaves: the seat's men, the figures' flags, the commands queued, the digest.
fn drag(controls: BattleControls, deferred: bool, paint_each_move: bool) -> (Vec<u8>, Vec<u8>, Vec<BattleOp>, u64) {
    let (mut g, assets) = (game(controls), Assets::placeholder());
    g.battle.as_deref_mut().expect("a battle").deferred = deferred;
    let mut m = Machine::new(ScreenId::Battlefield);
    let mut canvas = Canvas::screen();
    m.update(&mut Ctx { game: &mut g, assets: &assets });
    let (mx, my) = man(&mut g);
    let from = (mx - 14, my - 14);
    press(&mut m, &mut g, &assets, from);
    let mut ticker = Ticker::new();
    for ms in 1..=300 {
        let (x, y) = pointer(from, ms);
        m.handle(Event::Pointer { x, y }, &mut Ctx { game: &mut g, assets: &assets });
        for _ in 0..ticker.due(ms as u64 * 1_000_000) {
            m.update(&mut Ctx { game: &mut g, assets: &assets });
        }
        if paint_each_move {
            m.draw(&Ctx { game: &mut g, assets: &assets }, &mut canvas);
        }
    }
    let (x, y) = pointer(from, 300);
    m.handle(Event::Release { x, y }, &mut Ctx { game: &mut g, assets: &assets });
    let b = g.battle.as_deref().expect("a battle");
    let flags = b.runner.sim.figures.iter().map(|f| f.selected).collect();
    (b.sel.clone(), flags, b.outbox.clone(), Canonical::hash_of(&b.runner))
}

/// No one line to ablate, `Screen::draw` takes `&Ctx`: read failing once with the painted run released at `pointer(from, 2)`.
#[test]
fn a_box_selects_the_same_men_and_sends_the_same_commands_however_often_it_is_painted() {
    for controls in [BattleControls::Modern, BattleControls::Classic] {
        for deferred in [false, true] {
            let (plain, painted) = (drag(controls, deferred, false), drag(controls, deferred, true));
            assert_eq!(plain, painted, "{controls:?}, deferred {deferred}");
            let held = if deferred { !plain.2.is_empty() } else { !plain.0.is_empty() || plain.1.iter().any(|&s| s != 0) };
            assert!(held, "{controls:?}, deferred {deferred}: the box took nobody, so the comparison is empty");
        }
    }
}
