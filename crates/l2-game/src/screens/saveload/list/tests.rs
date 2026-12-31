//! C410. Each test names the line whose removal it fails on.

use super::*;
use crate::game::Assets;
use crate::input::{Event, Key};
use crate::saves::{self, ScopedDir};
use crate::Game;
use std::path::PathBuf;

/// A folder of `n` saves, `save00` the newest.
struct World {
    dir: PathBuf,
    _scope: ScopedDir,
    game: Game,
    assets: Assets,
}

impl World {
    fn new(tag: &str, n: usize) -> World {
        let dir = std::env::temp_dir().join(format!("l2-savelist-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let scope = saves::scoped_dir(&dir);
        let now = std::time::SystemTime::now();
        for i in 0..n {
            let name = format!("save{i:02}");
            let path = saves::write(&name, &Game::new(1)).expect("write a save");
            let file = std::fs::File::options().append(true).open(path).expect("open it");
            file.set_modified(now - std::time::Duration::from_secs(60 * i as u64)).expect("date it");
        }
        World { dir, _scope: scope, game: Game::new(1), assets: Assets::placeholder() }
    }

    fn open(&mut self, mode: Mode) -> SaveList {
        SaveList::open(mode, Place::Game, &saves::list(), &mut Ctx { game: &mut self.game, assets: &self.assets })
    }

    fn send(&mut self, l: &mut SaveList, e: Event) -> Answer {
        l.event(e, &mut Ctx { game: &mut self.game, assets: &self.assets })
    }

    fn click(&mut self, l: &mut SaveList, r: crate::input::Rect) -> Answer {
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        let a = self.send(l, Event::Click { x, y });
        let b = self.send(l, Event::Release { x, y });
        if a == Answer::Stay { b } else { a }
    }

    fn names(&self) -> Vec<String> {
        saves::list().into_iter().map(|e| e.name).collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const ENTER: Event = Event::KeyDown(Key::Enter);
const ESCAPE: Event = Event::KeyDown(Key::Escape);

/// Ablation: `rows.sort_by` in `SaveList::open`.
#[test]
fn the_newest_save_is_first_and_chosen() {
    let mut w = World::new("order", 0);
    for (name, age) in [("alpha", 200), ("beta", 0), ("gamma", 100)] {
        let path = saves::write(name, &Game::new(1)).expect("write");
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
        std::fs::File::options().append(true).open(path).unwrap().set_modified(at).unwrap();
    }
    let l = w.open(Mode::Load);
    let names: Vec<&str> = l.rows().iter().map(|r| r.entry.name.as_str()).collect();
    assert_eq!(names, ["beta", "gamma", "alpha"]);
    assert_eq!(l.selected(), Some(0));
}

/// Ablation: `self.ask = Some(Ask::Delete(i))` replaced by `self.yes()` in `click`.
#[test]
fn a_save_is_deleted_only_after_the_question() {
    let mut w = World::new("delete", 3);
    let mut l = w.open(Mode::Load);
    w.click(&mut l, bin_box(row_box(Mode::Load, 1)));
    assert_eq!(l.asking(), Some(Ask::Delete(1)));
    assert_eq!(w.names().len(), 3);
    assert_eq!(w.send(&mut l, ESCAPE), Answer::Stay, "Escape answers no and leaves the box open");
    assert_eq!((l.asking(), w.names().len()), (None, 3));
    assert_eq!(w.send(&mut l, ESCAPE), Answer::Close);

    w.click(&mut l, bin_box(row_box(Mode::Load, 1)));
    w.send(&mut l, ENTER);
    assert_eq!(w.names(), ["save00", "save02"]);
    assert_eq!((l.rows().len(), l.selected()), (2, Some(1)));
}

/// Ablation: the `s.min(..)` in `yes`, and the last row's delete leaves a row chosen past the end.
#[test]
fn deleting_the_last_row_chooses_the_one_above_and_an_empty_list_chooses_none() {
    let mut w = World::new("last", 2);
    let mut l = w.open(Mode::Load);
    w.send(&mut l, Event::KeyDown(Key::Down));
    for left in [Some(0), None] {
        w.send(&mut l, Event::KeyDown(Key::Delete));
        w.send(&mut l, ENTER);
        assert_eq!(l.selected(), left);
    }
    assert!(!l.can_go());
    assert_eq!(w.send(&mut l, ENTER), Answer::Stay);
}

/// Ablation: the `self.named(&name)` match in `go`.
#[test]
fn saving_over_a_save_asks_and_a_new_name_does_not() {
    let mut w = World::new("over", 2);
    let mut l = w.open(Mode::Save);
    w.click(&mut l, row_box(Mode::Save, 1));
    assert_eq!(l.name(), "save01");
    assert_eq!(w.send(&mut l, ENTER), Answer::Stay);
    assert_eq!(l.asking(), Some(Ask::Replace(1)));
    assert_eq!(w.send(&mut l, ENTER), Answer::Save("save01".into()));

    w.click(&mut l, row_box(Mode::Save, 0));
    w.send(&mut l, Event::Text('n'));
    assert_eq!(l.name(), "n", "the name was selected, so typing replaces it");
    assert_eq!(l.selected(), None);
    assert_eq!(w.send(&mut l, ENTER), Answer::Save("n".into()));
}

/// Ablation: the `a == b` half of `named`.
#[test]
#[cfg(target_os = "linux")]
fn names_that_differ_in_case_alone_stay_two_saves() {
    let mut w = World::new("case", 0);
    for name in ["york", "York"] {
        saves::write(name, &w.game).expect("write");
    }
    let mut l = w.open(Mode::Save);
    for i in 0..2 {
        w.click(&mut l, row_box(Mode::Save, i));
        assert_eq!((l.selected(), l.name()), (Some(i), l.rows()[i].entry.name.clone()));
    }
}

/// C257. Ablation: the `now != row.saved` block in `yes`.
#[test]
fn a_save_written_again_under_the_question_is_not_deleted_unseen() {
    let mut w = World::new("moved", 1);
    let mut l = w.open(Mode::Load);
    w.send(&mut l, Event::KeyDown(Key::Delete));
    let file = std::fs::File::options().append(true).open(&l.rows()[0].entry.path).unwrap();
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
    w.send(&mut l, ENTER);
    assert_eq!((l.asking(), w.names().len()), (Some(Ask::Delete(0)), 1));
    w.send(&mut l, ENTER);
    assert_eq!(w.names().len(), 0);
}

/// Ablation: the `matches!(.., Facts::Known(_))` in `can_go`.
#[test]
fn a_save_that_cannot_be_read_has_no_thumb_up_and_can_be_deleted() {
    let mut w = World::new("bad", 1);
    std::fs::write(w.dir.join("broken.l2sav"), b"not a save").unwrap();
    let mut l = w.open(Mode::Load);
    let i = l.rows().iter().position(|r| r.entry.name == "broken").expect("listed");
    assert!(matches!(l.rows()[i].facts, Facts::Bad(Why::Damaged)));
    w.click(&mut l, row_box(Mode::Load, i));
    assert_eq!((l.selected(), l.can_go()), (Some(i), false));
    let r = row_box(Mode::Load, i);
    assert_eq!(w.send(&mut l, Event::DoubleClick { x: r.x + 9, y: r.y + 9 }), Answer::Stay);
    w.send(&mut l, Event::KeyDown(Key::Delete));
    w.send(&mut l, ENTER);
    assert_eq!(w.names(), ["save00"]);
}

/// Ablation: the `clamp` in `scroll`; the scroll-into-view in `select`.
#[test]
fn a_long_list_scrolls_to_both_ends_and_keeps_the_chosen_row_in_view() {
    let mut w = World::new("scroll", 14);
    let mut l = w.open(Mode::Load);
    w.send(&mut l, Event::Wheel(-9));
    assert_eq!(l.top, 4);
    assert!(l.rows()[13].facts_read(), "the rows scrolled to are read");
    w.send(&mut l, Event::Wheel(9));
    assert_eq!(l.top, 0);
    for _ in 0..20 {
        w.send(&mut l, Event::KeyDown(Key::Down));
    }
    assert_eq!((l.selected(), l.top), (Some(13), 4));
    let (rail, grip) = (rail_box(Mode::Load), grip_box(Mode::Load, 4, 14));
    assert_eq!(grip.y + grip.h, rail.y + rail.h, "at the end the bar touches the bottom");
}

/// Ablation: the `taken` search in `suggest`.
#[test]
fn a_suggested_name_is_legal_and_not_taken() {
    let mut w = World::new("suggest", 0);
    let first = w.open(Mode::Save).name();
    assert!(saves::is_valid_name(&first), "{first:?}");
    saves::write(&first, &w.game).expect("write");
    assert_eq!(w.open(Mode::Save).name(), format!("{first} 2"));
}

/// Ablation: `STONE` made `BOX`, and the heading and the county counts stand on the stone's edge.
#[test]
fn every_part_is_inside_the_box_and_clear_of_the_others() {
    let inside = |r: crate::input::Rect| {
        assert!(r.x >= BOX.0 && r.y >= BOX.1 && r.x + r.w <= BOX.0 + BOX.2 * 16 && r.y + r.h <= BOX.1 + BOX.3 * 16, "{r:?}");
    };
    let apart = |a: crate::input::Rect, b: crate::input::Rect| {
        assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?}");
    };
    for mode in [Mode::Load, Mode::Save] {
        let l = list_box(mode);
        for r in [l, up_box(mode), down_box(), rail_box(mode), YES, NO] {
            inside(r);
        }
        for r in [up_box(mode), down_box(), rail_box(mode), YES, NO] {
            apart(l, r);
        }
        assert!(SIDE_X > rail_box(mode).x + ARROW);
        let last = row_box(mode, page_rows(mode) - 1);
        assert!(last.y + last.h <= l.y + l.h);
    }
    apart(NAME_BOX, list_box(Mode::Save));
    apart(YES, NO);
    apart(ASK_YES, ASK_NO);
    let bevel = 12 + 8;
    let (x, y, w, h) = (STONE.0 + bevel, STONE.1 + bevel, STONE.2 * 16 - 2 * bevel, STONE.3 * 16 - 2 * bevel);
    assert!(HEAD.0 >= x && HEAD.1 >= y && SIDE_R <= x + w && STATUS.1 + 12 <= y + h);
    apart(ASK_LIST, ASK_YES);
    for r in [ASK_LIST, ASK_YES, ASK_NO] {
        assert!(r.x >= ASK_BOX.0 + bevel && r.x + r.w <= ASK_BOX.0 + ASK_BOX.2 * 16 - bevel && r.y + r.h <= ASK_BOX.1 + ASK_BOX.3 * 16 - bevel);
    }
    assert_eq!((ASK_BOX.0 * 2 + ASK_BOX.2 * 16, ASK_BOX.1 * 2 + ASK_BOX.3 * 16), (640, 480), "in the middle");
}

/// Ablation: `RIM` made 0; the `filter` in `rimmed`.
#[test]
fn the_black_line_follows_what_the_box_paints() {
    let mut plate = l2_view::Canvas::new(80, 80);
    plate.fill_rect(14, 14, 40, 40, 9);
    let mut canvas = l2_view::Canvas::new(80, 80);
    canvas.pixels.fill(7);
    super::art::rimmed(&mut canvas, plate);
    let row: Vec<u8> = (0..80).map(|x| canvas.pixels[30 * 80 + x]).collect();
    let black = crate::shell::font::TEXT;
    assert_eq!(row[11..14], [7, black, black]);
    assert!(row[14..54].iter().all(|&p| p == 9));
    assert_eq!(row[54..57], [black, black, 7]);
}
