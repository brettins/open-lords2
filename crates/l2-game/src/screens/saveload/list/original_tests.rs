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

/// The save of ours loads and the original, with no `Lords2.exe`, cannot, so the status tells which was opened.
/// Ablations: `row` and `bare` in `entry_named`.
#[test]
fn the_1996_box_opens_the_row_clicked_and_takes_a_bare_name() {
    let (dir, _scope, mut game, assets) = world("clash");
    game.prefs.save_list = false;
    let ctx = &mut Ctx { game: &mut game, assets: &assets };
    let mut open = |click: Option<usize>, typed: &str| {
        let mut s = SaveLoadScreen::new(Mode::Load);
        assert!(s.list(ctx).is_none());
        let names: Vec<_> = s.entries.iter().map(|e| (e.name.clone(), e.original)).collect();
        if let Some(i) = click {
            let r = SaveLoadScreen::row_rect(i);
            s.handle(Event::Click { x: r.x + 4, y: r.y + 4 }, ctx);
        }
        if !typed.is_empty() {
            (0..12).for_each(|_| drop(s.handle(Event::KeyDown(Key::Delete), ctx)));
        }
        typed.chars().for_each(|c| drop(s.handle(Event::Text(c), ctx)));
        s.handle(Event::KeyDown(Key::Enter), ctx);
        let status = format!("{:?}", s.status());
        let went = (0..5).map(|_| s.update(ctx)).any(|t| matches!(t, crate::screen::Transition::Resume(_)));
        (names, went, status)
    };
    let (_, went, status) = open(None, "old");
    assert!(!went && !status.contains("IS NOT A SAVED GAME"), "{status}");
    saves::write("old.sav", &Game::new(1)).unwrap();
    let (.., status) = open(None, "gone");
    assert!(status.contains("\\\"gone\\\" IS NOT A SAVED GAME"), "{status}");
    let (names, went, _) = open(Some(0), "");
    assert!(went, "{names:?}");
    let (names, went, _) = open(Some(1), "");
    assert!(names[1].1 && !went, "{names:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `siege-sieging.sav` has a catapult's crew on one side and an oil pot's on the other. Ablations: `men_of_side` in
/// `side_men` and in `fight`.
#[test]
fn the_counts_leave_out_engine_and_oil_pot_crews() {
    let save: l2_formats::save::Save = l2_testkit::fixture!("siege-sieging.sav");
    let mut game = crate::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT).expect("loads");
    assert_eq!(crate::screens::battlefield::side_men(game.battle.as_ref().unwrap()), (43, 149));
    let assets = Assets::placeholder();
    let known = Known::of(&Ctx { game: &mut game, assets: &assets }, &assets.palette);
    let mut men: Vec<u32> = known.fight.expect("a battle").sides.iter().map(|s| s.men).collect();
    men.sort();
    assert_eq!(men, [43, 149]);
}
