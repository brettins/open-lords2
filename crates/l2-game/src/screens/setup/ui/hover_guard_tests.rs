use super::*;
use crate::game::{Assets, Game};

fn frames(screen: &mut SetupScreen, ctx: &mut Ctx, n: usize) {
    for _ in 0..n {
        let _ = screen.update(ctx);
    }
}

fn row0(screen: &SetupScreen) -> (i32, i32) {
    let (r, _) = screen.hotspots().into_iter().find(|(_, a)| *a == Action::Choose(0)).unwrap();
    (r.x + 2, r.y + 2)
}

fn right(screen: &mut SetupScreen, ctx: &mut Ctx, (x, y): (i32, i32)) {
    screen.handle(Event::RightClick { x, y }, ctx);
}

/// Screen_FrameInput 00420000.c:7447, 7456, with `FUN_00433998`'s reset: the frame a list opens and
/// the one after ignore a right release, the third closes it.
/// Ablate: the `same_hover` test in `handle_page`'s guard; `hover_reset` in `store_hover` (second assert).
#[test]
fn a_right_release_waits_two_frames_after_a_list_opens() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.act(Action::Open(0), &mut ctx);
    let at = row0(&screen);
    right(&mut screen, &mut ctx, at);
    assert_eq!(screen.page, SetupPage::Dropdown, "the frame it opens");
    frames(&mut screen, &mut ctx, 1);
    right(&mut screen, &mut ctx, at);
    assert_eq!(screen.page, SetupPage::Dropdown, "the next frame");
    frames(&mut screen, &mut ctx, 1);
    right(&mut screen, &mut ctx, at);
    assert_eq!(screen.page, SetupPage::Custom, "the frame after");
}

/// 00420000.c:7447 against `FUN_00433CE4`'s row: moving onto a row and releasing in one frame is ignored.
/// Ablate: `hover_at`'s `Choose` arm (the row reads 0 everywhere).
#[test]
fn a_right_release_on_a_row_the_pointer_just_reached_does_nothing() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.act(Action::Open(0), &mut ctx);
    let at = row0(&screen);
    screen.handle(Event::Pointer { x: 5, y: 5 }, &mut ctx);
    frames(&mut screen, &mut ctx, 3);
    right(&mut screen, &mut ctx, at);
    assert_eq!(screen.page, SetupPage::Dropdown, "off the list last frame, on row 1 now");
    screen.handle(Event::Pointer { x: at.0, y: at.1 }, &mut ctx);
    frames(&mut screen, &mut ctx, 1);
    right(&mut screen, &mut ctx, at);
    assert_eq!(screen.page, SetupPage::Custom);
}

/// `FUN_00433998` :1054 resets to -1 on every list open, including one opened over a list.
/// Ablate: `reset_hover` in `act`'s Open arm.
#[test]
fn opening_a_list_again_resets_the_guard() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.act(Action::Open(0), &mut ctx);
    let at = row0(&screen);
    screen.handle(Event::Pointer { x: at.0, y: at.1 }, &mut ctx);
    frames(&mut screen, &mut ctx, 3);
    screen.act(Action::Open(0), &mut ctx);
    right(&mut screen, &mut ctx, at);
    assert_eq!(screen.page, SetupPage::Dropdown);
}

/// `go` from a page whose handler resets (`FUN_00432B05` and its kin) holds back the next two frames' right
/// releases; Skirmish to its file box is `FUN_0043DDF4`, which does not.
/// Ablate: `reset_hover` in `go` (the first two asserts), or its Skirmish exemption (the last).
#[test]
fn go_resets_the_guard_except_into_the_skirmish_file_box() {
    let assets = Assets::placeholder();
    let mut game = Game::new(crate::scenario::SEED);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let mut screen = SetupScreen::new(SetupPage::Title);
    frames(&mut screen, &mut ctx, 3);
    screen.go(SetupPage::NoCd);
    right(&mut screen, &mut ctx, (300, 300));
    assert_eq!(screen.page, SetupPage::NoCd, "the frame it opens");
    frames(&mut screen, &mut ctx, 1);
    right(&mut screen, &mut ctx, (300, 300));
    assert_eq!(screen.page, SetupPage::NoCd, "the next frame");
    frames(&mut screen, &mut ctx, 1);
    right(&mut screen, &mut ctx, (300, 300));
    assert_eq!(screen.page, SetupPage::Title, "00420000.c:7449-7454");

    let mut screen = SetupScreen::new(SetupPage::Skirmish);
    frames(&mut screen, &mut ctx, 3);
    screen.go(SetupPage::SkirmishFile);
    right(&mut screen, &mut ctx, (10, 10));
    assert_eq!(screen.page, SetupPage::Skirmish, "no reset opening page 13");
}
