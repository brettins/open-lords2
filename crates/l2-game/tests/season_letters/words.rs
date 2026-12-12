use l2_game::game::Assets;
use l2_game::message::{category, Record};
use l2_game::screen::Ctx;
use l2_game::screens::message::castle_lines;

/// CLAUDE.md rule 6: the window's words are the install's `L2.eng`, and
/// `season_letters::TEXT` is the same strings for an install without one.
#[test]
fn every_season_letter_is_the_install_s_words_and_our_transcription_is_them() {
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so no L2.eng");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = Assets::load(&platform.vfs).expect("assets load");
    for (group, words) in l2_game::season_letters::TEXT {
        for (i, want) in words.iter().enumerate() {
            assert_eq!(assets.shell.text(*group as usize, i), *want, "L2.eng {group}/{i}");
        }
        assert_eq!(assets.shell.text(*group as usize, words.len()), "", "group {group} has no more");
    }
}

/// With no `L2.eng` the transcription is what the window says.
#[test]
fn without_the_file_the_transcription_stands_in() {
    let assets = Assets::placeholder();
    for (group, words) in l2_game::season_letters::TEXT {
        for (i, want) in words.iter().enumerate() {
            assert_eq!(l2_game::arrival::words(&assets.shell, *group, i), *want, "{group}/{i}");
        }
    }
}

/// `Msg_DrawWindow` (`0x0047309E`) category `0x12`, `00470000.c:1665-1692`: which noun,
/// number and closing paragraph of group 163.
#[test]
fn the_castle_letter_picks_its_lines_as_the_original_does() {
    let mut g = super::world();
    let a = Assets::placeholder();
    let letter = |variant| Record { to: 1, group: 0xA3, variant, category: category::CASTLE, county: 2, ..Record::default() };
    let mut lines = |ty: u8, building: u8, variant: i32| {
        g.kingdom.counties[2].castle_type = ty;
        g.kingdom.counties[2].castle_building = building;
        castle_lines(&Ctx { game: &mut g, assets: &a }, &letter(variant))
    };
    assert_eq!(lines(2, 0, 0), (5, 150, 2), "a first castle: its free archers");
    assert_eq!(lines(4, 1, 0), (6, 150, 3), "a stronger one: 200 less the 50 already there");
    assert_eq!(lines(1, 4, 0), (5, 0, 4), "a lesser one");
    assert_eq!(lines(4, 1, 1), (0, 0, 7), "a repair says only that");
}
