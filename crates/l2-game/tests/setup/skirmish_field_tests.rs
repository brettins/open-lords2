//! The battlefield picture at the top right of pages 12 and 13.
use super::skirmish_tests::{self, page12};
use super::*;
use l2_sim::terrain::DIM;
use l2_view::sheet::Sheet;
use l2_view::Canvas;

/// `FUN_00498DCB` `0x00498DCB`, 00490000.c:4046: `Overview_SetSheets(…, 0x1D2, 0xB, 2)`.
const AT: (usize, usize) = (0x1D2, 0x0B);

fn paint(s: &mut SetupScreen, game: &mut Game, assets: &Assets) -> Canvas {
    let mut canvas = Canvas::new(640, 480);
    s.draw(&Ctx { game, assets }, &mut canvas);
    canvas
}

fn sheet(name: &str) -> Sheet {
    let path = l2_testkit::find(&install().unwrap(), name).unwrap_or_else(|| panic!("{name}"));
    Sheet::new(std::fs::read(path).unwrap()).unwrap()
}

/// How many of the first `rows` cell rows' 2 x 2 blocks are not the cell's own frame of `names`.
fn wrong(c: &Canvas, field: &l2_sim::Battlefield, names: [&str; 2], rows: usize) -> usize {
    let sheets = names.map(sheet);
    let bad = |i: &usize| {
        let (x, y) = (i % DIM, i / DIM);
        let cell = field.at(x, y);
        let f = sheets[usize::from(cell.tileset() != 0)].frame(cell.gfx as usize).expect("a frame");
        (0..4).any(|p| c.at(AT.0 + x * 2 + p % 2, AT.1 + y * 2 + p / 2) != f.indices[p])
    };
    (0..rows * DIM).filter(bad).count()
}

fn page(game: &mut Game, assets: &Assets) -> SetupScreen {
    let mut s = page12(game, assets);
    let mut troops = skirmish_tests::table();
    troops.rows.iter_mut().flatten().flatten().for_each(|n| *n = [40, 0, 0, 0, 0, 40, 0, 0, 0, 0, 0]);
    s.set_troops(troops);
    s
}

const BAT: [&str; 2] = ["T2XBAT1.PL8", "T2XBAT1.PL8"];
const STN: [&str; 2] = ["T2XSTN1.PL8", "T2XSTN2.PL8"];
const WOD: [&str; 2] = ["T2XWOD1.PL8", "T2XWOD2.PL8"];

/// `FUN_0042051C` `0x0042051C`, 00420000.c:119, over `FUN_0042B9C4`'s field: what the page shows
/// is what *Go* raises, in the sheets of 00490000.c:4031-4044. `DAT_004D4B58` is 0 to row 3.
/// Ablation: `draw_field_picture` in `draw_page`; `p.shows` always true; `STONE_SKIRMISH[3] = 1`.
#[test]
fn the_page_shows_the_field_go_raises() {
    let (mut game, assets) = world!();
    let picks: [(usize, usize, [&str; 2]); 7] =
        [(0, 0, BAT), (0, 5, BAT), (1, 2, BAT), (2, 0, WOD), (2, 3, WOD), (2, 4, STN), (2, 5, STN)];
    let mut s = page(&mut game, &assets);
    for (kind, row, names) in picks {
        s.skirmish_mut().choose_kind(kind);
        s.skirmish_mut().pick_row(row);
        let shown = paint(&mut s, &mut game, &assets);
        click(&mut s, &mut game, &assets, 600, 440);
        let field = game.battle.take().expect("a battle").runner.field;
        assert_eq!(wrong(&shown, &field, names, DIM), 0, "category {kind} row {row}");
    }
}

/// The swap `FUN_0043DD83` and the handicap `FUN_0043DAF3` do not call `FUN_0042B9C4`.
/// Ablation: `seed()` for `field_seed()` in `raise_field`.
#[test]
fn the_swap_and_the_handicap_keep_the_field() {
    let (mut game, assets) = world!();
    let mut s = page(&mut game, &assets);
    let before = paint(&mut s, &mut game, &assets);
    s.skirmish_mut().swap_sides();
    s.skirmish_mut().handicap(1);
    click(&mut s, &mut game, &assets, 600, 440);
    let field = game.battle.take().expect("a battle").runner.field;
    assert_eq!(wrong(&before, &field, BAT, DIM), 0);
}

/// `FUN_0042150B` `0x0042150B`, 00420000.c:510, draws it on page 13 too; `Ui_DrawBox` covers it
/// from y 100. A picked `.skr` (`FUN_00434174`, 00430000.c:1394) shows on return, in the field's
/// sheets [D]. Ablation: `SetupPage::SkirmishFile` in `draw_page`; `file` in `FieldPicture::shows`.
#[test]
fn the_file_page_shows_it_and_a_picked_file_replaces_it() {
    let (mut game, assets) = world!();
    if assets.shell.skr("user.skr").is_none() {
        l2_testkit::skip!("no USER.SKR in this install");
    }
    let mut s = page(&mut game, &assets);
    s.skirmish_mut().choose_kind(2);
    s.skirmish_mut().pick_row(4);
    let page12 = paint(&mut s, &mut game, &assets);
    let mut file_page = SetupScreen::new(SetupPage::SkirmishFile);
    *file_page.skirmish_mut() = s.skirmish().clone();
    let page13 = paint(&mut file_page, &mut game, &assets);
    for y in AT.1..100 {
        for x in AT.0..AT.0 + 160 {
            assert_eq!(page13.at(x, y), page12.at(x, y), "({x}, {y})");
        }
    }
    s.skirmish_mut().choose_file("none.skr");
    paint(&mut s, &mut game, &assets);
    s.skirmish_mut().choose_file("user.skr");
    let shown = paint(&mut s, &mut game, &assets);
    click(&mut s, &mut game, &assets, 600, 440);
    let field = game.battle.take().expect("a battle").runner.field;
    assert_eq!(wrong(&shown, &field, BAT, DIM), 0);
}
