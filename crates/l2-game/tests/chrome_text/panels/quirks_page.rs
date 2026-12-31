use super::*;
use l2_game::screens::options::{self, quirk_line, OptionsScreen, Page, QUIRK_LIST_X, QUIRK_LOCK, QUIRK_SCROLL, QUIRK_TEXT_RIGHT};
use l2_game::shell::Face;

fn pen(assets: &l2_game::game::Assets) -> l2_game::shell::Pen<'_> {
    l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None }
}

/// Issues #110, #111, #276: every unlocked row fits whole in `Fntl2_9.pl8`.
/// Ablation: `FINE`'s `right` 0x40 less; B294's summary naming the raids at length.
#[test]
fn every_quirk_row_fits_left_of_the_arrows_and_ok() {
    let (_, assets) = world!();
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    assert!(QUIRK_TEXT_RIGHT < QUIRK_SCROLL[0].0, "the text column reaches the arrows");
    // C444: drawn fine the column is narrower on the frame and twice as many pixels wide.
    let fine = OptionsScreen::quirk_list_area(true).w * l2_view::fine::FINE as i32;
    let room = fine.min(OptionsScreen::quirk_list_area(false).w) - (QUIRK_LIST_X - OptionsScreen::quirk_list_area(false).x);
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
        assert!(w + 4 + 16 <= OptionsScreen::quirk_list_area(false).w, "{} is {w} px", s.heading());
    }
}

/// #303, C444: every bug's explanation and each note fit the pane at either size, and the choices' words their buttons.
/// Ablation: either `pane` two lines shorter; `CHOICE`'s widths 0x20 less.
#[test]
fn every_explanation_fits_the_pane_and_the_choices_their_buttons() {
    let (_, assets) = world!();
    let pen = pen(&assets);
    let counts = "Now: 88 of 88 bugs fixed, 88 of 88 rules changed.";
    for fine in [false, true] {
        let pane = OptionsScreen::quirk_pane(fine);
        let notes = [options::QUIRK_NOTE, options::QUIRK_NOTE_ONLINE, options::QUIRK_NOTE_ALONE];
        let mut pages: Vec<Vec<String>> = notes.iter().map(|n| n.iter().copied().chain([counts]).map(String::from).collect()).collect();
        pages.extend(options::quirk_rows().into_iter().map(|r| options::quirk_words(r).to_vec()));
        for words in pages {
            let lines = OptionsScreen::quirk_pane_lines(fine, &words, &pen);
            let room = (pane.h - 8) / 13;
            assert!(lines.len() as i32 <= room, "fine {fine}: {} lines of {room}: {}", lines.len(), words[0]);
        }
    }
    for (i, words) in options::CHOICE_WORDS.into_iter().enumerate() {
        let (w, r) = (pen.width_in(Face::Small, words), OptionsScreen::choice_hit(i));
        assert!(w + 12 <= r.w, "{words} is {w} px of {}", r.w);
    }
    let title = Page::Quirks.heading_at().0 + pen.width_in(Face::Heading, options::TITLE);
    assert!(title + 8 <= OptionsScreen::choice_hit(0).x, "the title ends at {title}");
}
