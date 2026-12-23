use super::*;
use crate::game::{Assets, Game};

fn frame(screen: &mut SetupScreen, ctx: &mut Ctx) {
    let _ = screen.update(ctx);
}

fn open_list(screen: &mut SetupScreen, ctx: &mut Ctx) -> (i32, i32) {
    screen.act(Action::Open(0), ctx);
    let (r, _) = screen.hotspots().into_iter().find(|(_, a)| *a == Action::Choose(0)).unwrap();
    (r.x + 2, r.y + 2)
}

/// Screen_FrameInput 00420000.c:7447, 7456: the open list closes on a right release only once the hover repeats.
/// Ablate: the `same_hover` test in `handle_page`'s guard.
#[test]
fn a_right_release_on_the_frame_a_list_opens_does_nothing_and_the_next_closes_it() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    let (x, y) = open_list(&mut screen, &mut ctx);
    screen.handle(Event::RightClick { x, y }, &mut ctx);
    assert_eq!(screen.page, SetupPage::Dropdown);
    frame(&mut screen, &mut ctx);
    screen.handle(Event::RightClick { x, y }, &mut ctx);
    assert_eq!(screen.page, SetupPage::Custom);
}

/// 00420000.c:7447 against `FUN_00433CE4`'s row: moving onto another row and releasing in one frame is ignored.
/// Ablate: `hover_at`'s `Choose` arm (the row reads 0 everywhere).
#[test]
fn a_right_release_on_a_row_the_pointer_just_reached_does_nothing() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    let (x, y) = open_list(&mut screen, &mut ctx);
    screen.handle(Event::Pointer { x: 5, y: 5 }, &mut ctx);
    frame(&mut screen, &mut ctx);
    screen.handle(Event::RightClick { x, y }, &mut ctx);
    assert_eq!(screen.page, SetupPage::Dropdown, "off the list last frame, on row 1 now");
    screen.handle(Event::Pointer { x, y }, &mut ctx);
    frame(&mut screen, &mut ctx);
    screen.handle(Event::RightClick { x, y }, &mut ctx);
    assert_eq!(screen.page, SetupPage::Custom);
}

/// 00420000.c:7447 on page 0xD and page 10: the first frame after the page opens ignores the release.
/// Ablate: `reset_hover` in `go`.
#[test]
fn the_file_box_and_the_no_cd_notice_wait_one_frame_before_a_right_release() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    for (from, page, back) in [
        (SetupPage::Title, SetupPage::NoCd, SetupPage::Title),
        (SetupPage::Skirmish, SetupPage::SkirmishFile, SetupPage::Skirmish),
    ] {
        let mut screen = SetupScreen::new(from);
        screen.reset_hover();
        screen.page = page;
        screen.handle(Event::RightClick { x: 300, y: 300 }, &mut ctx);
        assert_eq!(screen.page, page, "{page:?} first frame");
        frame(&mut screen, &mut ctx);
        screen.handle(Event::RightClick { x: 300, y: 300 }, &mut ctx);
        assert_eq!(screen.page, back, "{page:?} next frame");
    }
}

/// `FUN_00433998` :1054 resets to -1 on every list open, `go` on a button handler's page change.
/// Ablate: `reset_hover` in `act`'s Open arm.
#[test]
fn opening_another_list_resets_the_guard() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    let (x, y) = open_list(&mut screen, &mut ctx);
    frame(&mut screen, &mut ctx);
    screen.act(Action::Open(1), &mut ctx);
    screen.handle(Event::RightClick { x, y }, &mut ctx);
    assert_eq!(screen.page, SetupPage::Dropdown);
}
