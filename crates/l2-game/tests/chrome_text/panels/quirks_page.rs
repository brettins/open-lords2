use super::*;
use l2_game::screens::options::{self, quirk_line, OptionsScreen, Page, QUIRK_LIST_X, QUIRK_LOCK, QUIRK_SCROLL, QUIRK_TEXT_RIGHT};
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::shell::Face;

fn pen(assets: &l2_game::game::Assets) -> l2_game::shell::Pen<'_> {
    l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None }
}

/// Issues #110, #111, #276: every unlocked row fits whole in `Fntl2_9.pl8`.
/// Ablation: `FINE`'s `w` 0x40 less; B294's summary naming the raids at length.
#[test]
fn every_quirk_row_fits_left_of_the_arrows_and_ok() {
    let (_, assets) = world!();
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    assert!(QUIRK_TEXT_RIGHT < QUIRK_SCROLL[0].0, "the text column reaches the arrows");
    // C444: drawn fine a column is narrower on the frame and twice as many pixels wide.
    let fine = OptionsScreen::quirk_hit(true, 0, 1).w * l2_view::fine::FINE as i32;
    let room = fine.min(OptionsScreen::quirk_hit(false, 0, 1).w) - (QUIRK_LIST_X - OptionsScreen::quirk_list_area(false).x);
    for row in options::quirk_rows() {
        let summary = options::quirk_summary(row);
        assert_eq!(quirk_line(summary, "", room, |s| small.width(s)), summary, "{}: {} px of {room}", row.entry, small.width(summary));
    }
}

/// Issue #110: a locked row keeps its lock and ends left of the arrows. Ablation: the lock appended uncut.
#[test]
fn a_locked_row_gives_up_its_summary_not_its_lock() {
    let (_, assets) = world!();
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    for q in l2_kingdom::Quirk::ALL.iter().filter(|q| q.fixed_online()) {
        let line = quirk_line(q.summary(), QUIRK_LOCK, QUIRK_TEXT_RIGHT - QUIRK_LIST_X, |s| small.width(s));
        assert!(line.starts_with(&q.summary()[..8]) && line.ends_with(QUIRK_LOCK), "{line}");
        assert!(!line.contains(q.entry()), "{line} carries its code");
        assert!(QUIRK_LIST_X + small.width(&line) <= QUIRK_TEXT_RIGHT, "{line} ends past x {QUIRK_TEXT_RIGHT}");
        assert!(!line.contains(",..."), "{line} cut after a comma");
    }
}

/// #153, #276: every group heading leaves at least 16 px of rule to its right.
/// Ablation: a heading of a sentence.
#[test]
fn every_group_heading_leaves_room_for_its_rule() {
    let (_, assets) = world!();
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    for s in l2_kingdom::Section::ALL {
        let w = small.width(s.heading());
        assert!(QUIRK_LIST_X - OptionsScreen::quirk_list_area(false).x + w + 4 + 16 <= OptionsScreen::quirk_list_area(false).w, "{} is {w} px", s.heading());
    }
}

/// C444: every bug's tip, at any place in view, is inside the window's frame and never over its own row, the arrows or OK; the choices' words
/// fit their buttons. Ablation: `foot - h`, `top - 2 - h` or `indent` in `quirk_tip`; `CHOICE`'s widths 0x20 less.
#[test]
fn every_tip_is_inside_the_window_and_off_its_row() {
    let (_, assets) = world!();
    let pen = pen(&assets);
    let (wx, wy, cols, rows, _) = Page::Quirks.window();
    let items = options::quirk_items();
    for fine in [false, true] {
        let (k, view) = (if fine { 2 } else { 1 }, options::quirk_lay(fine).view().min(items.len()));
        for (at, row) in options::quirk_rows().into_iter().enumerate() {
            let at = items.iter().position(|it| *it == options::QuirkItem::Bug(at)).unwrap();
            for top in at.saturating_sub(view - 1)..=at.min(items.len() - view) {
                let r = OptionsScreen::quirk_hit(fine, top, at - top);
                let (t, lines) = OptionsScreen::quirk_tip(fine, top, at - top, &options::quirk_words(row), &pen);
                let says = format!("fine {fine}, top {top}, {}: {t:?}", row.entry);
                assert!(t.x >= (wx + 8) * k && t.x + t.w <= (wx + cols * 16 - 8) * k, "{says}");
                assert!(t.y >= (wy + 16) * k && t.y + t.h <= (wy + rows * 16 - 16) * k, "{says}");
                assert!(t.y >= (r.y + r.h) * k || t.y + t.h <= r.y * k || t.x >= (r.x + r.w) * k || t.x + t.w <= r.x * k, "{says} covers its row");
                let shut = Page::Quirks.close_hit();
                assert!(t.x + t.w <= QUIRK_SCROLL[0].0.min(shut.x) * k, "{says} is under an arrow or OK");
                assert!(lines.iter().all(|(y, s)| y + 14 <= t.h && pen.width_in(Face::Small, s) < t.w), "{says}");
            }
        }
    }
    for (i, words) in options::CHOICE_WORDS.into_iter().enumerate() {
        let (w, r) = (pen.width_in(Face::Small, words), OptionsScreen::choice_hit(i));
        assert!(w + 12 <= r.w, "{words} is {w} px of {}", r.w);
    }
    let title = Page::Quirks.heading_at().0 + pen.width_in(Face::Heading, options::TITLE);
    assert!(title + 8 <= OptionsScreen::choice_hit(0).x, "the title ends at {title}");
}

/// C444: the tip is up only while a bug is highlighted. Ablation: the `plate` in `draw_list`; `self.hover` kept by `point_again`.
#[test]
fn a_bug_is_explained_only_while_it_is_pointed_at() {
    let (mut game, mut assets) = world!();
    for scale in [1, 2] {
        assets.window_scale = scale;
        let mut screen = OptionsScreen::new(Page::Quirks);
        let plates = |screen: &mut OptionsScreen, game: &mut l2_game::Game| {
            let mut canvas = l2_view::Canvas::new(640, 480);
            screen.draw(&Ctx { game, assets: &assets }, &mut canvas);
            canvas.pixels.iter().filter(|p| **p == l2_game::tooltip::FILL).count()
        };
        let none = plates(&mut screen, &mut game);
        let r = OptionsScreen::quirk_hit(scale == 2, 0, 3);
        for (x, more) in [(r.x + 40, true), (4, false)] {
            screen.handle(Event::Pointer { x, y: r.y + 1 }, &mut Ctx { game: &mut game, assets: &assets });
            assert_eq!(plates(&mut screen, &mut game) > none + 100, more, "scale {scale}, x {x}");
        }
    }
}

/// C444: a group's box is full, a bar or empty. Ablation: the heading's `check_box`; the `None` arm there.
#[test]
fn a_groups_box_shows_all_part_or_none_of_it() {
    let (mut game, assets) = world!();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let r = OptionsScreen::quirk_hit(false, 0, 0);
    let rows = options::quirk_rows();
    let group: Vec<_> = rows.iter().copied().filter(|q| q.section == rows[0].section).collect();
    for (kept, want) in [(0, [true, true]), (1, [false, true]), (group.len(), [false, false])] {
        for (i, row) in group.iter().enumerate() {
            options::set_quirk(*row, i < kept, &mut game);
        }
        let mut canvas = l2_view::Canvas::new(640, 480);
        screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
        let ink = [3, 6].map(|dy| canvas.at(r.x as usize + 6, r.y as usize + dy) == l2_game::shell::font::TEXT);
        assert_eq!(ink, want, "{kept} of {} kept", group.len());
    }
}
