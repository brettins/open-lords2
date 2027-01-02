use super::*;
use crate::game::{Assets, Game};
use crate::screens::menubar::{row_rect, title_text, titles, DropdownScreen, MENUS};
use crate::screens::options::{OptionsScreen, Page};

fn mid(e: Experience) -> (i32, i32) {
    let r = card(e);
    (r.x + r.w / 2, r.y + r.h / 2)
}

/// Ablation: `ctx.game.prefs.experience_asked = true` or `e.apply` in `pick`.
#[test]
fn before_the_intro_a_click_on_a_card_sets_it_and_goes_on_to_the_intro() {
    for e in Experience::ALL {
        let (mut game, assets) = (Game::new(1), Assets::placeholder());
        assert!(!game.prefs.experience_asked, "no prefs.ini was read");
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let (x, y) = mid(e);
        let t = ExperienceScreen::new().handle(Event::Click { x, y }, &mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
        assert_eq!(Experience::of(&game.prefs), Some(e));
        assert!(game.prefs.experience_asked);
    }
}

/// Ablation: `Experience::Classic` in `new`; `Key::Escape` out of the arm that picks.
#[test]
fn enter_and_escape_both_take_the_lit_card() {
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = ExperienceScreen::new();
    let t = screen.handle(Event::KeyDown(Key::Enter), &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
    assert_eq!(screen.take_clicks(), 0, "a key is no widget press");
    assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));

    let mut game = Game::new(1);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let t = ExperienceScreen::new().handle(Event::KeyDown(Key::Escape), &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
    assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));
    assert!(game.prefs.experience_asked);
}

/// C477, C450: even gaps inside the rim. Ablation: `CARD_X` 48; `GAP` out of `HEADING_Y` or `FOOT_Y`.
#[test]
fn the_cards_lie_inside_the_box_and_apart() {
    let (bx, by, cols, rows) = BOX;
    let inside = Rect::new(bx + 16, by + 16, cols * 16 - 32, rows * 16 - 32);
    let [a, b] = Experience::ALL.map(card);
    for r in [a, b] {
        assert!(inside.contains(r.x, r.y) && inside.contains(r.x + r.w - 1, r.y + r.h - 1), "{r:?}");
    }
    assert!(a.x + a.w <= b.x);
    let gaps = [a.x - inside.x, b.x - (a.x + a.w), inside.x + inside.w - (b.x + b.w), HEADING_Y - inside.y];
    assert_eq!(gaps, [GAP; 4]);
    // `Fntl2_9.pl8`'s letters are 14 rows.
    assert!((inside.y + inside.h - (FOOT_Y + 14) - GAP).abs() <= 2);
    assert!(a.y + a.h < MORE_BUTTON.y && MORE_BUTTON.y + MORE_BUTTON.h < FOOT_Y);
}

/// `Sim_StepsThisFrame` (`0x004BB978`, `004b0000.c:7646`) holds the ticks under every panel the drop-down opens.
/// Ablation: `Page::Quirks` or `Page::Enhanced` out of the `0x39` arm of `turn_clock::screen_byte`.
#[test]
fn the_game_waits_under_our_pages_as_it_does_under_advanced() {
    use crate::turn_clock::{passes_the_minimap_press, screen_byte};
    for page in [Page::Enhanced, Page::Quirks] {
        assert_eq!(screen_byte(ScreenId::Options(page)), screen_byte(ScreenId::Options(Page::Advanced)));
        assert!(!passes_the_minimap_press(ScreenId::Options(page)), "{page:?}");
    }
    assert_eq!(screen_byte(ScreenId::Experience), screen_byte(ScreenId::Setup(SetupPage::Title)));
}

/// C471. Ablation: either of our records in `MENUS[1]`; `LATER` naming another menu; the `Page::Enhanced` arm of `title`.
#[test]
fn the_options_menus_last_two_items_open_our_boxes() {
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    assert_eq!(MENUS[1].items.len(), 7);
    assert!(LATER.to_lowercase().contains(&title_text(&ctx, 1).to_lowercase()));
    assert_eq!(OptionsScreen::new(Page::Enhanced).title(&ctx), "Enhanced options.");
    for (item, page) in [(5, Page::Enhanced), (6, Page::Quirks)] {
        let r = row_rect(&titles(&ctx), 1, MENUS[1].items[item].0);
        let t = DropdownScreen::new(1).handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Options(page)));
    }
}

/// Ablation: `quirks_follow_prefs` in `pick`; the `game.prefs` lines in `set_quirk`.
#[test]
fn a_pick_sets_this_games_fixes_and_the_bugs_page_is_kept_in_prefs() {
    use l2_net::Quirk::{DeadArcherKeepsShooting as B267, HarvestIgnoresLabourCap as B1};
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = ExperienceScreen::new();
    let (x, y) = mid(Experience::Enhanced);
    screen.handle(Event::Click { x, y }, &mut ctx);
    assert!(game.kingdom.options.quirks.is_fixed(B267));
    assert!(game.kingdom.options.quirks.reproduces(B1));
    assert!(game.presentation_quirks.units_in_depth_order && !game.presentation_quirks.even_game_speed);

    let row = crate::screens::options::quirk_rows().into_iter().find(|r| r.entry == "B1").unwrap();
    crate::screens::options::set_quirk(row, false, &mut game);
    assert!(game.prefs.fixes.is_fixed(B1));
    assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced), "C471");

    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let (x, y) = mid(Experience::Classic);
    screen.handle(Event::Click { x, y }, &mut ctx);
    assert_eq!(game.kingdom.options.quirks, l2_net::Quirks::PLAIN);
    assert_eq!(game.presentation_quirks, crate::game::Quirks::plain());
}

/// Ablation: `if game.net.lockstep { return; }` in `quirks_follow_prefs`.
#[test]
fn a_network_games_rules_are_not_one_seats_to_pick() {
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    game.net.lockstep = true;
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let (x, y) = mid(Experience::Enhanced);
    ExperienceScreen::new().handle(Event::Click { x, y }, &mut ctx);
    assert_eq!(game.kingdom.options.quirks, l2_net::Quirks::FAITHFUL);
    assert!(game.net.outbox.is_empty(), "no SetQuirk went to the other seats");
    assert!(game.presentation_quirks.units_in_depth_order, "the screen fixes are this seat's");
    assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));
    assert_eq!(game.own_quirks(), game.prefs.fixes, "the next game is the pick's");
}
