//! C410: the list inside [`SaveLoadScreen`] and the machine. Each test names the line it fails without.

use super::*;
use crate::game::Assets;
use crate::input::{Event, Key, Rect};
use crate::saves;
use crate::screen::{Machine, Screen, ScreenId, Transition};
use crate::screens::saveload::{SaveLoadScreen, Status};
use crate::Game;

fn world(tag: &str, names: &[&str]) -> (std::path::PathBuf, saves::ScopedDir, Game, Assets) {
    let dir = std::env::temp_dir().join(format!("l2-savescreen-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let scope = saves::scoped_dir(&dir);
    for name in names {
        saves::write(name, &Game::new(1)).expect("write a save");
    }
    let mut game = Game::new(1);
    game.prefs.save_list = true;
    (dir, scope, game, Assets::placeholder())
}

fn press(s: &mut SaveLoadScreen, r: Rect, ctx: &mut Ctx) -> Transition {
    s.handle(Event::Click { x: r.x + r.w / 2, y: r.y + r.h / 2 }, ctx)
}

/// Widget_Test 0x0040DA1E. Ablation: `self.press.release()` in `fire`, and the held thumb overwrites the save.
#[test]
fn a_thumb_held_down_answers_nothing_but_its_own_press() {
    let (dir, _scope, mut game, assets) = world("held", &["york"]);
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut s = SaveLoadScreen::new(Mode::Save);
    press(&mut s, row_box(Mode::Save, 0), ctx);
    press(&mut s, YES, ctx);
    for _ in 0..60 {
        assert_eq!(s.update(ctx), Transition::Stay);
    }
    assert_eq!(s.list(ctx).unwrap().asking(), Some(Ask::Replace(0)));
    s.handle(Event::Release { x: YES.x, y: YES.y }, ctx);
    press(&mut s, ASK_NO, ctx);
    for _ in 0..60 {
        assert_eq!(s.update(ctx), Transition::Stay, "a held no answers the question and leaves the box");
    }
    assert_eq!(s.list(ctx).unwrap().asking(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: the `self.ask != asked` release in `event`.
#[test]
fn a_press_on_the_bin_dragged_to_the_thumb_deletes_nothing() {
    let (dir, _scope, mut game, assets) = world("drag", &["york"]);
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut s = SaveLoadScreen::new(Mode::Load);
    press(&mut s, bin_box(row_box(Mode::Load, 0)), ctx);
    s.handle(Event::Pointer { x: ASK_YES.x + 9, y: ASK_YES.y + 9 }, ctx);
    (0..60).for_each(|_| assert_eq!(s.update(ctx), Transition::Stay));
    assert_eq!((s.list(ctx).unwrap().asking(), saves::list().len()), (Some(Ask::Delete(0)), 1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: `LIST_W` in `ASK_YES` made `LIST_W / 2`; the `2` in `widgets`.
#[test]
fn a_double_click_on_a_bin_under_the_question_deletes_nothing() {
    let names: Vec<String> = (0..12).map(|i| format!("york {i}")).collect();
    let (dir, _scope, mut game, assets) = world("double", &names.iter().map(String::as_str).collect::<Vec<_>>());
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    for mode in [Mode::Load, Mode::Save] {
        for i in 0..page_rows(mode) {
            let mut s = SaveLoadScreen::new(mode);
            let r = bin_box(row_box(mode, i));
            assert!(list_box(mode).x + list_box(mode).w <= ASK_YES.x, "the hands are right of every row");
            let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
            for e in [Event::Click { x, y }, Event::Release { x, y }, Event::DoubleClick { x, y }] {
                assert_eq!(s.handle(e, ctx), Transition::Stay);
            }
            assert_eq!(s.list(ctx).unwrap().asking(), Some(Ask::Delete(i)));
            s.take_clicks();
            press(&mut s, down_box(), ctx);
            assert_eq!(s.take_clicks(), 0, "an arrow that is not drawn makes no click");
        }
    }
    assert_eq!(saves::list().len(), 12);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: `takes_repeat`'s `matches!`.
#[test]
fn a_held_enter_is_one_enter_on_the_list_alone() {
    use crate::screens::setup::SetupPage;
    for id in [ScreenId::SaveLoad(Mode::Save), ScreenId::Setup(SetupPage::Load), ScreenId::Lobby] {
        assert!(!id.takes_repeat(Key::Enter) && !id.takes_repeat(Key::Escape) && id.takes_repeat(Key::Down));
    }
    assert!(ScreenId::Campaign.takes_repeat(Key::Enter) && !ScreenId::Setup(SetupPage::Title).has_save_list());
}

/// Ablation: `picked` in `path_of`, and a name wider than its box or with an outer space finds no file.
#[test]
fn the_row_picked_is_the_file_loaded() {
    let long = "w".repeat(saves::MAX_NAME);
    let (dir, _scope, mut game, assets) = world("picked", &["york", &long]);
    std::fs::rename(dir.join("york.l2sav"), dir.join("york .l2sav")).unwrap();
    for name in ["york ", &long] {
        let ctx = &mut Ctx { game: &mut game, assets: &assets };
        let mut s = SaveLoadScreen::new(Mode::Load);
        let i = s.list(ctx).unwrap().rows().iter().position(|r| r.entry.name == name).expect("listed");
        press(&mut s, row_box(Mode::Load, i), ctx);
        s.handle(Event::KeyDown(Key::Enter), ctx);
        let last = (0..5).map(|_| s.update(ctx)).find(|t| *t != Transition::Stay);
        assert!(matches!(last, Some(Transition::Resume(_))), "{name:?}: {last:?} {:?}", s.status());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// C245. Ablation: the `net.lockstep` gate in `confirm`.
#[test]
fn a_network_game_loads_nothing_from_the_list() {
    let (dir, _scope, mut game, assets) = world("net", &["york"]);
    game.net.lockstep = true;
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut s = SaveLoadScreen::new(Mode::Load);
    s.handle(Event::KeyDown(Key::Enter), ctx);
    (0..5).for_each(|_| assert_eq!(s.update(ctx), Transition::Stay));
    assert_eq!(*s.status(), Status::NetworkGame);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: `self.list(ctx)` in `draw` made `self.list.as_ref()`, and the first frame is the original's box.
#[test]
fn the_first_frame_is_the_list() {
    let (dir, _scope, mut game, assets) = world("first", &["york"]);
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut frame = |ticks: usize| {
        let mut s = SaveLoadScreen::new(Mode::Load);
        (0..ticks).for_each(|_| assert_eq!(s.update(ctx), Transition::Stay));
        let mut c = l2_view::Canvas::new(640, 480);
        s.draw(ctx, &mut c);
        c.pixels
    };
    assert!(frame(0) == frame(1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: `&& !listing` in `Machine::handle_event`, and Escape asks to exit the game.
#[test]
fn escape_on_the_map_closes_the_list_and_asks_nothing() {
    let (dir, _scope, mut game, assets) = world("escape", &["york"]);
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::SaveLoad(Mode::Load));
    m.handle(Event::KeyDown(Key::Delete), ctx);
    m.handle(Event::KeyDown(Key::Escape), ctx);
    assert_eq!(m.top_id(), Some(ScreenId::SaveLoad(Mode::Load)), "the question first");
    m.handle(Event::KeyDown(Key::Escape), ctx);
    assert_eq!(m.top_id(), Some(ScreenId::Campaign));
    let _ = std::fs::remove_dir_all(&dir);
}

/// DAT_004D6FB8[0x35] is 1. Ablation: the `save_list` arm of `tooltip::screen_byte`, and the thumbs name wheat.
#[test]
fn the_side_panel_under_the_list_shows_no_tip() {
    let mut game = Game::new(1);
    for (on, byte) in [(false, Some(0x35)), (true, None)] {
        game.prefs.save_list = on;
        assert_eq!(crate::tooltip::screen_byte(ScreenId::SaveLoad(Mode::Load), &game, None), byte);
    }
}
