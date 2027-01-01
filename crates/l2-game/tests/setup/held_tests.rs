//! `Hotspot_Test` (`0x0040E3EE`) kind 2 on page 12: the down edge, then the
//! handler again every 320 ms while the button is down on the record. The
//! coordinates are the widget table's own — `node tools/oracle/widgets.js
//! widgets 4dcf68 22`.
use super::*;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::setup::{SetupPage, SetupScreen};

/// C179: a gate is two 16 ms ticks, `g_pulse80` four gates, `DAT_0057D3C8`
/// four `g_pulse80`s.
const PULSE_TICKS: u32 = 32;

fn page12() -> SetupScreen {
    SetupScreen::new(SetupPage::Skirmish)
}

fn release(screen: &mut SetupScreen, game: &mut Game, assets: &Assets, x: i32, y: i32) {
    let mut ctx = Ctx { game, assets };
    screen.handle(Event::Release { x, y }, &mut ctx);
}

fn ticks(screen: &mut SetupScreen, game: &mut Game, assets: &Assets, n: u32) {
    for _ in 0..n {
        tick(screen, game, assets);
    }
}

/// Ablation: give the scroll arrow `Kind::Press` in `held_kind` and the top
/// never leaves 1.
#[test]
fn holding_the_scroll_arrow_repeats_after_320_ms() {
    let (mut game, assets) = world!();
    let mut s = page12();
    // `FUN_0043D9CD`, the lower arrow, hotspot +1.
    click(&mut s, &mut game, &assets, 610, 276);
    assert_eq!(s.skirmish().top, 1, "the down edge acts once");
    ticks(&mut s, &mut game, &assets, PULSE_TICKS - 1);
    assert_eq!(s.skirmish().top, 1, "one tick short of DAT_0057D3C8");
    ticks(&mut s, &mut game, &assets, 1);
    assert_eq!(s.skirmish().top, 2, "DAT_0057D3C8 is the second call");
    ticks(&mut s, &mut game, &assets, PULSE_TICKS);
    assert_eq!(s.skirmish().top, 3, "and it repeats flat, no ramp");
}

/// Ablation: drop the `Event::Release` arm from `SetupScreen::press_event` and
/// the top runs to the clamp on its own.
#[test]
fn a_plain_click_acts_once() {
    let (mut game, assets) = world!();
    let mut s = page12();
    click(&mut s, &mut game, &assets, 610, 276);
    release(&mut s, &mut game, &assets, 610, 276);
    ticks(&mut s, &mut game, &assets, PULSE_TICKS * 4);
    assert_eq!(s.skirmish().top, 1, "no repeat after the release");
}

/// C466. Ablation: `self.press.release()` in `SetupScreen::handle`, and the list scrolls on under the question.
#[test]
fn a_held_arrow_is_let_go_under_the_exit_question() {
    let (mut game, assets) = world!();
    let mut s = page12();
    click(&mut s, &mut game, &assets, 610, 276);
    s.handle(Event::KeyDown(l2_game::input::Key::Escape), &mut Ctx { game: &mut game, assets: &assets });
    ticks(&mut s, &mut game, &assets, PULSE_TICKS * 4);
    assert_eq!(s.skirmish().top, 1);
}

fn pointer(screen: &mut SetupScreen, game: &mut Game, assets: &Assets, x: i32, y: i32) {
    let mut ctx = Ctx { game, assets };
    screen.handle(Event::Pointer { x, y }, &mut ctx);
}

/// `Hotspot_Test` re-hit-tests the record every frame and keeps no memory of
/// where the press began (`00400000.c:7878-7891`), so off the record the pulse
/// reaches no handler and back on it the press's own count — `DAT_0058FEB0`,
/// zeroed at `7882` and nowhere else — carries on.
///
/// Ablation: zero the pulse count on re-entry and the 320th millisecond passes
/// with the top still 1.
#[test]
fn the_pointer_leaving_the_record_suspends_the_pulse_and_returning_resumes_it() {
    let (mut game, assets) = world!();
    let mut s = page12();
    click(&mut s, &mut game, &assets, 610, 276);
    pointer(&mut s, &mut game, &assets, 300, 100);
    ticks(&mut s, &mut game, &assets, PULSE_TICKS - 1);
    assert_eq!(s.skirmish().top, 1, "off the record is not held");
    pointer(&mut s, &mut game, &assets, 610, 276);
    ticks(&mut s, &mut game, &assets, 1);
    assert_eq!(s.skirmish().top, 2, "the count is the press's, not the re-entry's");
}

fn double_click(screen: &mut SetupScreen, game: &mut Game, assets: &Assets, x: i32, y: i32) {
    let mut ctx = Ctx { game, assets };
    screen.handle(Event::DoubleClick { x, y }, &mut ctx);
}

/// `App_WndProc` (`0x004B29BE`) sets `g_mouseLeftDown` on `0x201` before any
/// hit test (`004b0000.c:2115-2117`) and `Hotspot_Test` asks it alone
/// (`00400000.c:7877-7879`), so a press begun on the background holds the
/// record it is dragged onto.
///
/// Ablation: set `Press::down` only when a Click hit a record and the top
/// stays 0.
#[test]
fn a_press_begun_off_the_table_and_dragged_onto_an_arrow_pulses() {
    let (mut game, assets) = world!();
    let mut s = page12();
    // No hotspot of page 12 covers it.
    click(&mut s, &mut game, &assets, 220, 440);
    assert_eq!(s.skirmish().top, 0, "the background acts nothing");
    pointer(&mut s, &mut game, &assets, 610, 276);
    ticks(&mut s, &mut game, &assets, PULSE_TICKS);
    assert_eq!(s.skirmish().top, 1, "DAT_0057D3C8 reaches the arrow");
}

/// `Hotspot_Test`'s kind-2 arm runs on `g_mouseLeftPressed ||
/// g_mouseLeftDoubleClick` (`00400000.c:7880-7888`).
///
/// Ablation: drop the `Event::DoubleClick` arm of `SetupScreen::press_event`
/// and the second press acts nothing.
#[test]
fn a_double_click_on_the_scroll_arrow_steps_twice() {
    let (mut game, assets) = world!();
    let mut s = page12();
    click(&mut s, &mut game, &assets, 610, 276);
    double_click(&mut s, &mut game, &assets, 610, 276);
    assert_eq!(s.skirmish().top, 2, "both presses act");
    // `0x203` sets no down bit, so the hold ends with the second press.
    ticks(&mut s, &mut game, &assets, PULSE_TICKS * 2);
    assert_eq!(s.skirmish().top, 2, "and it does not auto-repeat");
}

/// The kind-2 arm is reached from the loop that hit-tests the pointer, so the
/// button held while the pointer crosses to the other arrow pulses **that**
/// arrow — the two are one table, `0x004DCF68`.
#[test]
fn dragging_onto_the_other_arrow_pulses_the_other_arrow() {
    let (mut game, assets) = world!();
    let mut s = page12();
    click(&mut s, &mut game, &assets, 610, 276);
    ticks(&mut s, &mut game, &assets, PULSE_TICKS);
    assert_eq!(s.skirmish().top, 2, "two pulses down");
    // `FUN_0043D9CD` again, hotspot −1.
    pointer(&mut s, &mut game, &assets, 610, 190);
    ticks(&mut s, &mut game, &assets, PULSE_TICKS);
    assert_eq!(s.skirmish().top, 1, "the up arrow, on the next pulse of the same divider");
}

/// Issue #260. With `DAT_0056899C` up and a castle chosen, `held_table` is the 44
/// kind-4 records of `DAT_004DE000` and then the kind-2 records of
/// `0x004DD130`: the second `FUN_0043DBAC` is record 52 and `FUN_0043DD83`
/// record 53, and the last siege row's buttons are 40…43.
///
/// Ablation: `press::MAX_WIDGETS` back to 32 and each click panics in
/// `Press::slot`.
/// Ablation: `Press::delayed` back to `u32` and the count button, record 41,
/// overflows `1 << w` in `Press::press`, where overflow checks are on.
#[test]
fn the_custom_siege_page_answers_every_record_past_the_thirty_second() {
    use l2_game::screens::setup::{COUNT_PITCH, COUNT_X, COUNT_Y0, ONE_FEWER};

    let (mut game, assets) = world!();
    let mut s = page12();
    s.skirmish_mut().custom = true;
    s.skirmish_mut().choose_kind(2);

    click(&mut s, &mut game, &assets, 280 + 60, 373 + 13);
    release(&mut s, &mut game, &assets, 280 + 60, 373 + 13);
    assert_eq!(s.skirmish().difficulty[1], 3, "FUN_0043DBAC steps realm 2 off Normal");

    let defends = s.skirmish().realm1_defends();
    click(&mut s, &mut game, &assets, 267 + 16, 423 + 16);
    release(&mut s, &mut game, &assets, 267 + 16, 423 + 16);
    assert_ne!(s.skirmish().realm1_defends(), defends, "FUN_0043DD83 swaps the sides");

    click(&mut s, &mut game, &assets, COUNT_X[ONE_FEWER] + 8, COUNT_Y0 + 10 * COUNT_PITCH + 8);
    release(&mut s, &mut game, &assets, COUNT_X[ONE_FEWER] + 8, COUNT_Y0 + 10 * COUNT_PITCH + 8);
    ticks(&mut s, &mut game, &assets, 4);
}
