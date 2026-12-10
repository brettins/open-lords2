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

/// Ablation: the `player.ticks() < self.hold` arm of `MovieScreen::update`.
#[test]
fn fixed_the_window_stays_until_the_clip_is_over() {
    let (_p, a) = install!();
    let clip = clip_ticks(&a);
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    knight_falls(&mut g);
    let mut m = Machine::new(ScreenId::Campaign);
    let closed = ticks_the_film_stays(&mut m, &mut g, &a);
    assert!((clip..=clip + 2).contains(&closed), "closed at {closed}, the clip runs {clip}");
}

/// Ablation: the `ctx.game.prefs.speech` filter of `MovieScreen::speech_hold`.
#[test]
fn fixed_with_speech_off_there_is_nothing_to_wait_for() {
    let (_p, a) = install!();
    let mut plain = realms();
    knight_falls(&mut plain);
    let mut m = Machine::new(ScreenId::Campaign);
    let unfixed = ticks_the_film_stays(&mut m, &mut plain, &a);

    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    g.prefs.speech = false;
    knight_falls(&mut g);
    let mut m = Machine::new(ScreenId::Campaign);
    assert_eq!(ticks_the_film_stays(&mut m, &mut g, &a), unfixed);
}

/// `Smk_Skip` (`0x0042DF30`) is not held: a click closes the window while the film is held.
#[test]
fn fixed_a_click_still_closes_the_held_window() {
    let (_p, a) = install!();
    let clip = clip_ticks(&a);
    let mut g = realms();
    g.presentation_quirks.film_waits_for_speech = true;
    knight_falls(&mut g);
    let mut m = Machine::new(ScreenId::Campaign);
    tick(&mut m, &mut g, &a);
    for _ in 0..clip - 20 {
        tick(&mut m, &mut g, &a);
    }
    let held = matches!(film_on_top(&m), Some(Film::Ending { record, .. }) if record.from == KNIGHT);
    assert!(held, "the Knight's window is held past its film: {:?}", film_on_top(&m));
    send(&mut m, &mut g, &a, Event::Release { x: 5, y: 5 });
    assert!(film_on_top(&m).is_none());
}

/// The last opponent: group 225's own `Msg_PlayVoice` starts with `Sound_StopOneShot`, so
/// *Victory!* opening is what cuts the lord. Fixed, it does not open until he is done.
#[test]
fn victory_waits_behind_the_held_window() {
    let (_p, a) = install!();
    let clip = clip_ticks(&a);
    for (fixed, at_least) in [(false, 0), (true, clip)] {
        let mut g = realms();
        g.presentation_quirks.film_waits_for_speech = fixed;
        knight_falls(&mut g);
        let mut m = Machine::new(ScreenId::Campaign);
        tick(&mut m, &mut g, &a);
        g.campaign.ranking.opponents_remaining = 0;
        let player = g.player;
        g.messages.enqueue(Record::from(l2_kingdom::victory::victory_message(player)), player);
        let mut opened = None;
        for n in 1..2000 {
            tick(&mut m, &mut g, &a);
            if matches!(film_on_top(&m), Some(Film::Ending { record, .. }) if record.group == 225) {
                opened = Some(n);
                break;
            }
        }
        let opened = opened.expect("Victory! never opened");
        assert!(opened >= at_least, "fixed={fixed}: Victory! opened at {opened}, the clip runs {clip}");
        assert_eq!(opened < clip, !fixed, "fixed={fixed}: opened at {opened}");
    }
}
