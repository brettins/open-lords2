//! C470, B395: the click blocks of the menu bar's words and of a drop-down's rows.

use super::*;
use crate::game::{Assets, Game};
use crate::input::Event;
use crate::screen::{Ctx, Machine, ScreenId};
use crate::shell::font;

fn map() -> (Game, Assets) {
    let mut g = Game::new(7);
    g.player = 1;
    g.kingdom.realms[1].in_play = true;
    (g, Assets::placeholder())
}

/// Every x from the frame's left edge to the end of *Help*'s block opens a menu on rows 0, 1, 12 and 23, and
/// *Options* and *Help* have as much room on the left as on the right.
/// Ablation, run: `titles` for `title_blocks` in `title_at` fails at (0, 0); drop the `title_at` test from
/// `Machine::edge_ends_input` and (0, 0) fails too.
#[test]
fn every_pixel_of_the_words_part_of_the_bar_opens_a_menu() {
    for fw in [640, 853] {
        let (mut g, mut a) = map();
        a.frame_w = fw;
        let mut ctx = Ctx { game: &mut g, assets: &a };
        let (t, left) = (titles(&ctx), bar_left(&ctx));
        let blocks = title_blocks(&t, left);
        for (b, t) in blocks.iter().zip(&t).skip(1) {
            let word_end = t.x + t.w - font::SPACE_ADVANCE;
            assert_eq!(t.x - b.x, b.x + b.w - word_end, "frame {fw}: {b:?} is lopsided about {t:?}");
        }
        let end = blocks[2].x + blocks[2].w - left;
        for y in [0, 1, 12, 23, 24] {
            for x in 0..=end {
                let mut m = Machine::new(ScreenId::Campaign);
                m.handle(Event::Pointer { x, y }, &mut ctx);
                m.handle(Event::Click { x, y }, &mut ctx);
                let want = blocks.iter().position(|b| b.contains(x + left, y)).map(ScreenId::MenuBar);
                assert_eq!(want.is_some(), x < end && y < 24, "frame {fw}: the blocks leave ({x}, {y})");
                assert_eq!(m.top_id().filter(|id| matches!(id, ScreenId::MenuBar(_))), want, "frame {fw}: ({x}, {y})");
            }
        }
    }
}

/// The edge test lets a word's press through on the battlefield too, and not one past *Help*.
/// Ablation, run: `&& !battle` on the `title_at` test in `Machine::edge_ends_input`.
#[test]
fn a_battles_words_answer_on_the_top_row() {
    let mut g = crate::screens::battlefield::modern_screen_tests::game(crate::game::BattleControls::Modern);
    let a = Assets::placeholder();
    for (x, top) in [(20, ScreenId::MenuBar(0)), (400, ScreenId::Battlefield)] {
        let mut m = Machine::new(ScreenId::Battlefield);
        let mut ctx = Ctx { game: &mut g, assets: &a };
        m.handle(Event::Pointer { x, y: 0 }, &mut ctx);
        m.handle(Event::Click { x, y: 0 }, &mut ctx);
        assert_eq!(m.top_id(), Some(top), "x {x}");
    }
}

/// The pointer on *File*'s top row still scrolls the map, as at any other edge.
/// Ablation, run: `dir` returning `None` there.
#[test]
fn the_top_row_over_a_word_still_scrolls() {
    let (mut g, a) = map();
    let mut ctx = Ctx { game: &mut g, assets: &a };
    let mut m = Machine::new(ScreenId::Campaign);
    m.handle(Event::Pointer { x: 20, y: 0 }, &mut ctx);
    m.update(&mut ctx);
    assert_eq!(ctx.game.scroll_dir, Some(l2_view::campaign::Dir::N));
}

/// A drop-down's rows meet, run the plate's width, and hold their own highlight; the picked row is the lit one.
/// Ablation, run: `ITEM_PITCH - 5` for the height in `row_rect` and the rows part.
#[test]
fn a_drop_downs_rows_leave_no_gap() {
    let (mut g, a) = map();
    let mut ctx = Ctx { game: &mut g, assets: &a };
    let t = titles(&ctx);
    for menu in 0..3 {
        let rows = rows(ctx.game, menu);
        let plate = plate_rect_of(&t, menu, rows.len());
        let (first, last) = (row_rect(&t, menu, rows[0].0), row_rect(&t, menu, rows[rows.len() - 1].0));
        assert!(first.y >= plate.y && last.y + last.h <= plate.y + plate.h, "menu {menu}: a row leaves the plate");
        for (i, r) in rows.iter().enumerate() {
            let r = row_rect(&t, menu, r.0);
            let lit = BAR_Y + rows[i].0 + HIGHLIGHT_DY;
            assert_eq!((lit - r.y, r.y + r.h - lit - HIGHLIGHT_H), (2, 2), "menu {menu} row {i}: off its highlight");
            for (x, y) in [(plate.x, r.y), (plate.x + plate.w - 1, r.y + r.h - 1)] {
                let mut s = DropdownScreen::new(menu);
                crate::screen::Screen::handle(&mut s, Event::Pointer { x, y }, &mut ctx);
                assert_eq!(s.hover(), Some(i), "menu {menu}: ({x}, {y})");
            }
        }
    }
}
