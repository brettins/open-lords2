//! B299, issue #224: `Msg_DrawWindow` (`0x0047309E`) category `0x0E` calls `Msg_PlayVoice`
//! (`0x004B35C1`) after `Smk_Play`, and `Smk_PlayLoop` (`0x0042DBC7`) closes on the last frame.
use super::*;

/// Realm 2's lord is the Knight (`realms()`); variant 1 is `Kt194_2.wav`, his longest take.
const KNIGHT: u8 = 2;
const LONG_TAKE: i32 = 1;

fn knight_falls(g: &mut Game) {
    let player = g.player;
    let record = Record { variant: LONG_TAKE, ..ending(KNIGHT, 194) };
    assert!(g.messages.enqueue(record, player));
}

/// Ticks from the film's first frame until it leaves the top of the stack.
fn ticks_the_film_stays(m: &mut Machine, g: &mut Game, a: &Assets) -> u32 {
    tick(m, g, a);
    let film = film_on_top(m).expect("the ending film");
    assert_eq!(film.file(), "cart_kgt.smk", "FUN_00475B41: the first six years");
    for n in 1..2000 {
        tick(m, g, a);
        if film_on_top(m).is_none() {
            return n;
        }
    }
    panic!("the film never closed");
}

fn clip_ticks(a: &Assets) -> u32 {
    let name = audio::names::message_voice(194, LONG_TAKE).expect("194 has a clip");
    assert_eq!(name.to_ascii_lowercase(), "kt194_2.wav");
    a.films.speech_ticks(&name).expect("the clip is in the install")
}

/// The original's defect, at Game Speed 40 and 90: the film's length closes the window.
#[test]
fn a_lords_ending_closes_with_its_film_before_his_longest_take_is_over() {
    let (_p, a) = install!();
    let clip = clip_ticks(&a);
    let mut closed = Vec::new();
    for speed in [40, 90] {
        let mut g = realms();
        g.prefs.game_speed = speed;
        knight_falls(&mut g);
        let mut m = Machine::new(ScreenId::Campaign);
        closed.push(ticks_the_film_stays(&mut m, &mut g, &a));
    }
    assert_eq!(closed[0], closed[1], "SmackWait is real milliseconds; Game Speed is not in it");
    let film = a.films.open("cart_kgt.smk").expect("the film");
    let film_ms = (film.frames() as u64 - 1) * film.header().period_10us() as u64 / 100;
    let closed_ms = closed[0] as u64 * l2_game::TICK_MS as u64;
    assert!(closed_ms.abs_diff(film_ms) <= 2 * l2_game::TICK_MS as u64, "{closed_ms} ms against {film_ms}");
    assert!(closed[0] < clip, "the window went at tick {} and the clip runs {clip}", closed[0]);
}

/// #304: fixed, the window closes on the film's last frame, as `Smk_PlayLoop` (`0x0042DBC7`) does.
/// Guards a hold arm coming back to `MovieScreen::update`.
#[test]
fn fixed_the_window_closes_with_its_film() {
    let (_p, a) = install!();
    let mut closed = Vec::new();
    for fixed in [false, true] {
        let mut g = realms();
        g.presentation_quirks.film_waits_for_speech = fixed;
        knight_falls(&mut g);
        let mut m = Machine::new(ScreenId::Campaign);
        closed.push(ticks_the_film_stays(&mut m, &mut g, &a));
    }
    assert_eq!(closed[0], closed[1]);
    assert!(closed[1] < clip_ticks(&a));
}

/// Ticks from the Knight's film opening until *Victory!* (group 225) opens; `skip_at` sends a
/// click (press, then release) on that tick; `release_at` sends a release alone, the end of a click begun on the map.
fn ticks_until_victory(g: &mut Game, a: &Assets, skip_at: Option<u32>) -> u32 {
    ticks_until_victory_with(g, a, skip_at, None)
}

fn ticks_until_victory_with(g: &mut Game, a: &Assets, skip_at: Option<u32>, release_at: Option<u32>) -> u32 {
    knight_falls(g);
    let mut m = Machine::new(ScreenId::Campaign);
    // `main.rs` paces by Game Speed; `Machine::new` does not.
    m.pace_by_speed = true;
    tick(&mut m, g, a);
    g.campaign.ranking.opponents_remaining = 0;
    let player = g.player;
    g.messages.enqueue(Record::from(l2_kingdom::victory::victory_message(player)), player);
    for n in 1..2000 {
        if skip_at == Some(n) {
            send(&mut m, g, a, Event::Click { x: 5, y: 5 });
            send(&mut m, g, a, Event::Release { x: 5, y: 5 });
        }
        if release_at == Some(n) {
            send(&mut m, g, a, Event::Release { x: 5, y: 5 });
        }
        tick(&mut m, g, a);
        if matches!(film_on_top(&m), Some(Film::Ending { record, .. }) if record.group == 225) {
            return n;
        }
    }
    panic!("Victory! never opened");
}

/// The last opponent: *Victory!*'s first draw calls `Msg_Dismiss` (`0x00476768`), which cuts
/// the lord. Ablation: the `spoken &&` guard of `Machine::pump_messages`.
#[test]
fn victory_waits_for_the_clip_not_the_film() {
    let (_p, a) = install!();
    let clip = clip_ticks(&a);
    let unfixed = ticks_until_victory(&mut realms(), &a, None);
    assert!(unfixed < clip, "unfixed, Victory! opened at {unfixed} and the clip runs {clip}");

    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    let fixed = ticks_until_victory(&mut g, &a, None);
    assert!((clip..=clip + 3).contains(&fixed), "Victory! opened at {fixed}, the clip runs {clip}");
}

/// Ablation: the `ctx.game.prefs.speech` filter of `MovieScreen::speech_wait`.
#[test]
fn fixed_with_speech_off_there_is_nothing_to_wait_for() {
    let (_p, a) = install!();
    let unfixed = ticks_until_victory(&mut realms(), &a, None);
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    g.prefs.speech = false;
    assert_eq!(ticks_until_victory(&mut g, &a, None), unfixed);
}

/// `Smk_Skip` (`0x0042DF30`). Ablation: `speech_wait = 0` in `MovieScreen::skip`.
#[test]
fn fixed_a_click_closes_the_film_and_ends_the_wait() {
    let (_p, a) = install!();
    let clip = clip_ticks(&a);
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    let opened = ticks_until_victory(&mut g, &a, Some(20));
    assert!(opened <= 23 && opened < clip, "Victory! opened at {opened} after a click at 20");
}

/// Ablation: the countdown in `Machine::update`; without it *Victory!* never opens. The fixture
/// runs one step a frame at both speeds, so a countdown per step is not told apart here.
#[test]
fn fixed_the_wait_runs_out_the_same_at_two_game_speeds() {
    let (_p, a) = install!();
    let mut opened = Vec::new();
    for speed in [40, 100] {
        let mut g = realms();
        g.prefs.game_speed = speed;
        g.presentation_quirks.film_waits_for_speech = true;
        opened.push(ticks_until_victory(&mut g, &a, None));
    }
    assert_eq!(opened[0], opened[1]);
}

/// A castle film has no clip. Ablation: the `voice().is_some()` guard of `MovieScreen::open`.
#[test]
fn fixed_a_film_with_no_clip_leaves_the_wait_running() {
    let (_p, a) = install!();
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    g.films.speech_wait = 500;
    let mut m = Machine::new(ScreenId::Movie(Film::Castle(0)));
    tick(&mut m, &mut g, &a);
    tick(&mut m, &mut g, &a);
    assert_eq!(g.films.speech_wait, 498);
}

/// #307: fixed, the release of a click begun on the map does not skip the film.
/// Ablation: the `release_counts` guards in `MovieScreen::handle`.
#[test]
fn fixed_a_release_without_its_press_leaves_the_film_playing() {
    let (_p, a) = install!();
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    let held = ticks_until_victory_with(&mut g, &a, None, Some(20));
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    assert_eq!(held, ticks_until_victory(&mut g, &a, None));
}

/// `Screen_FrameInput` `0x0042FF10`: unfixed, any release skips the film.
/// Ablation: `release_counts` returning false whatever the switch.
#[test]
fn unfixed_a_release_alone_skips_the_film() {
    let (_p, a) = install!();
    let unfixed = ticks_until_victory(&mut realms(), &a, None);
    let clip = clip_ticks(&a);
    assert!(unfixed < clip);
    let skipped = ticks_until_victory_with(&mut realms(), &a, None, Some(20));
    assert!(skipped < unfixed, "{skipped} against {unfixed}");
}

/// #307: fixed, a right release alone is ignored as well; the press first makes it count.
/// Ablation: the `Event::RightPress` arm of `MovieScreen::handle`.
#[test]
fn fixed_a_right_release_needs_its_press() {
    let (_p, a) = install!();
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    knight_falls(&mut g);
    let mut m = Machine::new(ScreenId::Campaign);
    tick(&mut m, &mut g, &a);
    assert!(film_on_top(&m).is_some());
    send(&mut m, &mut g, &a, Event::RightClick { x: 5, y: 5 });
    assert!(film_on_top(&m).is_some(), "a right release alone skipped the film");
    send(&mut m, &mut g, &a, Event::RightPress { x: 5, y: 5 });
    send(&mut m, &mut g, &a, Event::RightClick { x: 5, y: 5 });
    assert!(film_on_top(&m).is_none(), "press and release did not skip it");
}

/// #307: fixed, a quick second click (a double click, no release after it) skips the film.
/// Ablation: the `Event::DoubleClick` arm of `MovieScreen::handle`.
#[test]
fn fixed_a_double_click_skips_the_film() {
    let (_p, a) = install!();
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    knight_falls(&mut g);
    let mut m = Machine::new(ScreenId::Campaign);
    tick(&mut m, &mut g, &a);
    assert!(film_on_top(&m).is_some());
    send(&mut m, &mut g, &a, Event::DoubleClick { x: 5, y: 5 });
    assert!(film_on_top(&m).is_none());
}
