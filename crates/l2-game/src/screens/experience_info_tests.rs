use super::*;
use crate::game::{Assets, Game};
use crate::screen::{Screen, ScreenId, Transition};
use crate::screens::experience::{ExperienceScreen, MORE_BUTTON};

fn mid(r: Rect) -> (i32, i32) {
    (r.x + r.w / 2, r.y + r.h / 2)
}

fn click(at: Rect) -> Event {
    let (x, y) = mid(at);
    Event::Click { x, y }
}

fn release(at: Rect) -> Event {
    let (x, y) = mid(at);
    Event::Release { x, y }
}

fn open(assets: &Assets) -> (Game, ExperienceScreen) {
    let (mut game, mut page) = (Game::new(1), ExperienceScreen::new());
    let t = page.handle(click(MORE_BUTTON), &mut Ctx { game: &mut game, assets });
    assert_eq!((t, page.take_clicks()), (Transition::Stay, 1));
    assert!(page.info().is_some());
    (game, page)
}

/// Ablation: the `MORE_BUTTON` arm; `Event::Release` or `Key::Escape` in `Info::handle`.
#[test]
fn more_info_opens_and_closes_without_choosing() {
    let assets = Assets::placeholder();
    let (x, y) = mid(OK);
    for shut in [release(OK), Event::KeyDown(Key::Escape), Event::RightClick { x, y }] {
        let (mut game, mut page) = open(&assets);
        let t = page.handle(shut, &mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(t, Transition::Stay);
        assert!(page.info().is_none() && !game.prefs.experience_asked, "{shut:?}");
    }
}

/// A held Enter would close the list and then take the lit card. Ablation: `Key::Enter` beside `Key::Escape` in `Info::handle`.
#[test]
fn enter_and_a_press_over_a_card_do_nothing_in_the_list() {
    let assets = Assets::placeholder();
    let (mut game, mut page) = open(&assets);
    for e in [Event::KeyDown(Key::Enter), click(crate::screens::experience::card(Experience::Classic))] {
        assert_eq!(page.handle(e, &mut Ctx { game: &mut game, assets: &assets }), Transition::Stay);
        assert!(page.info().is_some() && !game.prefs.experience_asked);
    }
}

/// Ablation: `.clamp(0, max)`; either arrow's sign; `-WHEEL_LINES`; the rail's arm; `ScreenId::Experience` in `takes_wheel`.
#[test]
fn the_list_scrolls_by_arrow_wheel_key_and_bar_and_stops_at_its_ends() {
    let assets = Assets::placeholder();
    let mut game = Game::new(1);
    let mut info = Info::new(&Ctx { game: &mut game, assets: &assets });
    let (last, page) = (info.lines().len() - info.view(), info.view());
    assert!(ScreenId::Experience.takes_wheel() && last > page);
    let mut go = |e: Event, want: usize| {
        assert!(!info.handle(e));
        info.handle(Event::Release { x: 0, y: 0 });
        assert_eq!(info.top(), want, "{e:?}");
    };
    go(click(UP), 0);
    go(click(DOWN), 1);
    go(Event::KeyDown(Key::Down), 2);
    go(Event::Wheel(-1), 5);
    go(Event::Wheel(1), 2);
    go(Event::KeyDown(Key::Up), 1);
    go(click(UP), 0);
    let foot = Event::Click { x: RAIL.x + 2, y: RAIL.y + RAIL.h - 2 };
    go(foot, page);
    go(Event::Wheel(-99), last);
    go(Event::Click { x: RAIL.x + 2, y: RAIL.y + 2 }, last - page);
}

/// Each bug once, under the right count, as the choices treat it.
/// Ablation: `quirk_enhanced` or `!` in `lines`; `Section::RuleChanges`' `break`.
#[test]
fn the_list_has_every_fix_of_each_choice_once() {
    let assets = Assets::placeholder();
    let mut game = Game::new(1);
    let info = Info::new(&Ctx { game: &mut game, assets: &assets });
    let mut listed: Vec<(QuirkRow, bool)> = Vec::new();
    for line in info.lines() {
        if let Line::Row(cells, Some(bug)) = line {
            if !cells[2].is_empty() {
                assert_eq!(cells[2], "Fixed");
                listed.push((*bug, cells[1] == "Fixed"));
            }
        }
    }
    for row in quirk_rows() {
        let fixed = |e: Experience| {
            let mut g = Game::new(1);
            e.apply(&mut g.prefs);
            crate::screens::options::quirks_follow_prefs(&mut g);
            crate::screens::options::quirk_ticked(row, &g)
        };
        let want: Vec<bool> = if fixed(Experience::Enhanced) { vec![fixed(Experience::Classic)] } else { vec![] };
        let have: Vec<bool> = listed.iter().filter(|(b, _)| b.home == row.home).map(|(_, c)| *c).collect();
        assert_eq!(have, want, "{}", quirk_summary(row));
    }
    let both = listed.iter().filter(|(_, classic)| *classic).count();
    for head in [format!("{} rules fixed only in Enhanced", listed.len() - both), format!("{both} bugs fixed in both")] {
        assert!(info.lines().iter().any(|l| matches!(l, Line::Head(s) if *s == head)), "{head}");
    }
}

/// C477, C450: the gaps inside the sheet are even. Ablation: `GAP` out of `FOOT` or `LEFT`.
#[test]
fn the_list_stands_evenly_in_the_sheet() {
    let (x, y, cols, rows) = BOX;
    let inside = Rect::new(x + RIM, y + RIM, cols * 16 - 2 * RIM, rows * 16 - 2 * RIM);
    assert_eq!(LIST.x - inside.x, inside.x + inside.w - (OK.x + OK.w));
    assert_eq!(NAMES_Y - inside.y, inside.y + inside.h - (LIST.y + LIST.h));
    assert_eq!(OK.y + OK.h, LIST.y + LIST.h);
    assert!(DOWN.y + DOWN.h < OK.y && RAIL.h > 0);
}
