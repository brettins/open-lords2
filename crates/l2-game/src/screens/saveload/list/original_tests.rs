//! C416: the original's saves in the list. Each test names the line it fails without.

use super::*;
use crate::game::Assets;
use crate::input::{Event, Key, Rect};
use crate::original_saves::Originals;
use crate::saves;
use crate::screen::Screen;
use crate::screens::saveload::SaveLoadScreen;
use crate::Game;

/// One save of ours, `york`, and an install folder that holds `OLD.SAV` and no `Lords2.exe`.
fn world(tag: &str) -> (std::path::PathBuf, saves::ScopedDir, Game, Assets) {
    let dir = std::env::temp_dir().join(format!("l2-original-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let install = dir.join("install");
    std::fs::create_dir_all(&install).unwrap();
    std::fs::write(install.join("OLD.SAV"), b"anything").unwrap();
    let scope = saves::scoped_dir(dir.join("ours"));
    saves::write("york", &Game::new(1)).unwrap();
    let mut game = Game::new(1);
    game.prefs.save_list = true;
    let mut vfs = l2_mods::vfs::Vfs::new();
    vfs.push_layer("base", &install).unwrap();
    let mut assets = Assets::placeholder();
    assets.originals = Originals::of(&vfs);
    (dir, scope, game, assets)
}

fn names(s: &mut SaveLoadScreen, ctx: &Ctx) -> Vec<String> {
    let mut names: Vec<_> = s.list(ctx).unwrap().rows().iter().map(|r| r.entry.name.clone()).collect();
    names.sort();
    names
}

/// Ablation: the `Mode::Save` and `resume` guards in `gather`.
#[test]
fn originals_are_offered_to_load_and_never_to_save_over_or_to_a_room() {
    let (dir, _scope, mut game, assets) = world("modes");
    let ctx = &Ctx { game: &mut game, assets: &assets };
    assert_eq!(names(&mut SaveLoadScreen::new(Mode::Load), ctx), ["old.sav", "york"]);
    assert_eq!(names(&mut SaveLoadScreen::new(Mode::Save), ctx), ["york"]);
    assert_eq!(names(&mut SaveLoadScreen::for_resume(), ctx), ["york"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablations: the `original` tests on the bin press and on `Key::Delete`.
#[test]
fn an_original_has_no_bin_and_the_delete_key_leaves_it() {
    let (dir, _scope, mut game, assets) = world("bin");
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut s = SaveLoadScreen::new(Mode::Load);
    for (name, asks) in [("old.sav", false), ("york", true)] {
        let i = s.list(ctx).unwrap().rows().iter().position(|r| r.entry.name == name).unwrap();
        let bin: Rect = bin_box(row_box(Mode::Load, i));
        for event in [Event::Click { x: bin.x + 4, y: bin.y + 4 }, Event::KeyDown(Key::Delete)] {
            s.handle(event, ctx);
            assert_eq!(s.list(ctx).unwrap().asking(), asks.then_some(Ask::Delete(i)), "{name}");
            s.handle(Event::KeyDown(Key::Escape), ctx);
            if !asks {
                s = SaveLoadScreen::new(Mode::Load);
                let r = row_box(Mode::Load, i);
                s.handle(Event::Click { x: r.x + 4, y: r.y + 4 }, ctx);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: the `NoLayout` arm of `why`.
#[test]
fn an_original_without_its_executable_says_what_it_needs() {
    let (dir, _scope, mut game, assets) = world("exe");
    let ctx = &Ctx { game: &mut game, assets: &assets };
    let Facts::Bad(why) = Facts::read(&dir.join("install/OLD.SAV"), ctx, &assets.palette) else { panic!("loaded") };
    assert_eq!(why.text(), "Cannot be loaded: needs Lords2.exe 1.03");
    let _ = std::fs::remove_dir_all(&dir);
}
