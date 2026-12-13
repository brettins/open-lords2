use super::*;
use crate::game::{Assets, Game, Prefs};
use crate::screens::menubar::{row_rect, titles, DropdownScreen, MENUS};

fn mid(e: Experience) -> (i32, i32) {
    let r = card(e);
    (r.x + r.w / 2, r.y + r.h / 2)
}

/// Ablation: `ctx.game.prefs.experience_asked = true` in `leave`, or `e.apply` in `pick`.
#[test]
fn before_the_intro_a_click_on_a_card_sets_it_and_goes_on_to_the_intro() {
    for e in Experience::ALL {
        let (mut game, assets) = (Game::new(1), Assets::placeholder());
        assert!(!game.prefs.experience_asked, "no prefs.ini was read");
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let (x, y) = mid(e);
        let t = ExperienceScreen::new(true).handle(Event::Click { x, y }, &mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
        assert_eq!(Experience::of(&game.prefs), Some(e));
        assert!(game.prefs.experience_asked);
    }
}

/// Ablation: `first.then_some(Experience::Enhanced)` in `new`; the Escape arm's `self.pick`.
#[test]
fn enter_and_escape_both_take_the_lit_card() {
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = ExperienceScreen::new(true);
    let t = screen.handle(Event::KeyDown(Key::Enter), &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
    assert_eq!(screen.take_clicks(), 0, "a key is no widget press");
    assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));

    let mut game = Game::new(1);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let t = ExperienceScreen::new(true).handle(Event::KeyDown(Key::Escape), &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
    assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));
    assert!(game.prefs.experience_asked);
}

/// Ablation: `if !self.first { return Transition::Stay; }` in `leave`.
#[test]
fn in_a_game_a_card_sets_its_rows_and_the_box_stays_until_ok_or_a_right_click() {
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    game.prefs.experience_asked = true;
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = ExperienceScreen::new(false);
    assert_eq!(screen.selected(), None, "nothing is lit until the pointer is on a card");
    assert_eq!(screen.handle(Event::KeyDown(Key::Enter), &mut ctx), Transition::Stay);
    assert_eq!(Experience::of(&ctx.game.prefs), None);
    let (x, y) = mid(Experience::Classic);
    assert_eq!(screen.handle(Event::Click { x, y }, &mut ctx), Transition::Stay);
    assert_eq!(Experience::of(&ctx.game.prefs), Some(Experience::Classic));
    assert_eq!(screen.take_clicks(), 1, "`Sound_RestartSlot(1)`");
    assert_eq!(screen.handle(Event::Release { x, y }, &mut ctx), Transition::Stay);
    assert_eq!(screen.handle(Event::Click { x: OK.x + 2, y: OK.y + 2 }, &mut ctx), Transition::Stay);
    assert_eq!(screen.take_clicks(), 0, "`Ui_OkButtonClicked` plays none");
    assert_eq!(screen.handle(Event::Release { x: OK.x + 2, y: OK.y + 2 }, &mut ctx), Transition::Pop);
    assert_eq!(screen.take_clicks(), 0);
    assert_eq!(screen.handle(Event::RightClick { x, y }, &mut ctx), Transition::Pop);
}

#[test]
fn the_cards_and_ok_lie_inside_the_box_and_apart() {
    let (bx, by, cols, rows) = BOX;
    let inside = Rect::new(bx + 16, by + 16, cols * 16 - 32, rows * 16 - 32);
    let [a, b] = Experience::ALL.map(card);
    for r in [a, b, OK] {
        assert!(inside.contains(r.x, r.y) && inside.contains(r.x + r.w - 1, r.y + r.h - 1), "{r:?}");
    }
    assert!(a.x + a.w <= b.x);
    assert!(OK.y >= a.y + a.h, "OK is under the cards, not on one");
}

/// `Sim_StepsThisFrame` (`0x004BB978`, `004b0000.c:7646`) holds the ticks under every panel the drop-down opens.
/// Ablation: `ScreenId::Experience(false) => 0x43` in `turn_clock::screen_byte`.
#[test]
fn the_game_waits_under_the_box_as_it_does_under_display() {
    use crate::screens::options::Page;
    use crate::turn_clock::screen_byte;
    assert_eq!(screen_byte(ScreenId::Experience(false)), screen_byte(ScreenId::Options(Page::Display)));
    assert_eq!(screen_byte(ScreenId::Experience(true)), screen_byte(ScreenId::Setup(SetupPage::Title)));
}

/// Ablation: the `Item::Experience` arm of `DropdownScreen::run`.
#[test]
fn the_last_item_of_the_options_menu_opens_the_box() {
    let (mut game, assets) = (Game::new(1), Assets::placeholder());
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let last = MENUS[1].items.len() - 1;
    let r = row_rect(&titles(&ctx), 1, MENUS[1].items[last].0);
    let t = DropdownScreen::new(1).handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
    assert_eq!(t, Transition::Replace(ScreenId::Experience(false)));
}
