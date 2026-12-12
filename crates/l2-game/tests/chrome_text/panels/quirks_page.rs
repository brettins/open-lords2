use super::*;
use l2_game::screens::options::{self, quirk_line, OptionsScreen, QUIRK_LIST_X, QUIRK_LOCK, QUIRK_SCROLL, QUIRK_TEXT_RIGHT};
use l2_game::shell::Face;

fn pen(assets: &l2_game::game::Assets) -> l2_game::shell::Pen<'_> {
    l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None }
}

/// Issues #110, #111, #276: every unlocked row fits whole in `Fntl2_9.pl8`.
/// Ablation: `QUIRK_LIST_X` 0x80 further right; B294's summary back to naming the raids at length.
#[test]
fn every_quirk_row_fits_left_of_the_arrows_and_ok() {
    let (_, assets) = world!();
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    assert!(QUIRK_TEXT_RIGHT < QUIRK_SCROLL[0].0, "the text column reaches the arrows");
    for row in options::quirk_rows() {
        let summary = options::quirk_summary(row);
        let whole = format!("{}  {summary}", row.entry);
        let line = quirk_line(row.entry, summary, "", QUIRK_TEXT_RIGHT - QUIRK_LIST_X, |s| small.width(s));
        assert_eq!(line, whole, "{} is cut: {} px", row.entry, QUIRK_LIST_X + small.width(&whole));
    }
}

/// Issue #110: a locked row keeps its lock and ends left of the arrows. Ablation: the lock appended uncut.
#[test]
fn a_locked_row_gives_up_its_summary_not_its_lock() {
    let (_, assets) = world!();
    let small = assets.shell.small.as_ref().expect("Fntl2_9.pl8");
    for q in l2_kingdom::Quirk::ALL.iter().filter(|q| q.fixed_online()) {
        let line = quirk_line(q.entry(), q.summary(), QUIRK_LOCK, QUIRK_TEXT_RIGHT - QUIRK_LIST_X, |s| small.width(s));
        assert!(line.starts_with(q.entry()) && line.ends_with(QUIRK_LOCK), "{line}");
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

/// #276: the note and every bug's explanation fit the strip's lines whole, at either size.
/// Ablation: a third sentence on any `detail`; `strip_lines` one fewer in either `QuirkLay`.
#[test]
fn the_note_and_every_explanation_fit_the_strip() {
    let (_, assets) = world!();
    let pen = pen(&assets);
    for (fine, k) in [(false, 1), (true, l2_view::fine::FINE as i32)] {
        let fits = |what: &str, s: &str| {
            let lines = pen.wrap_in(Face::Small, s, OptionsScreen::quirk_strip_area(fine).w * k);
            let room = options::quirk_lay(fine).strip_lines;
            assert!(lines.len() <= room, "fine {fine}: {what} takes {} lines: {lines:?}", lines.len());
        };
        // #300. Ablation: a third sentence on `QUIRK_NOTE_ONLINE` or `QUIRK_NOTE_ALONE`.
        for note in [options::QUIRK_NOTE, options::QUIRK_NOTE_ONLINE, options::QUIRK_NOTE_ALONE] {
            fits("the note", note);
        }
        for row in options::quirk_rows() {
            fits(row.entry, &options::quirk_strip(row));
        }
    }
}
