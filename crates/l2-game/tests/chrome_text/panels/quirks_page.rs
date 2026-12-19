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
        let line = quirk_line(summary, "", QUIRK_TEXT_RIGHT - QUIRK_LIST_X, |s| small.width(s));
        assert_eq!(line, summary, "{} is cut: {} px", row.entry, QUIRK_LIST_X + small.width(summary));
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

/// #303: the note fits its lines at either size, and every bug's box stays on the list and the
/// note, clear of its own row, wherever the list is scrolled.
/// Ablation: `strip_lines` one fewer in either `QuirkLay`; `quirk_tip_at` with `under` alone; `longest` as the row's own width.
#[test]
fn the_note_fits_and_every_explanation_box_stays_on_the_page() {
    let (_, assets) = world!();
    let pen = pen(&assets);
    let rows = options::quirk_rows();
    for (fine, k) in [(false, 1), (true, l2_view::fine::FINE as i32)] {
        let (list, strip, lay) = (OptionsScreen::quirk_list_area(fine), OptionsScreen::quirk_strip_area(fine), options::quirk_lay(fine));
        // #300. Ablation: a third sentence on `QUIRK_NOTE_ONLINE` or `QUIRK_NOTE_ALONE`.
        for words in [options::QUIRK_NOTE, options::QUIRK_NOTE_ONLINE, options::QUIRK_NOTE_ALONE] {
            let note = pen.wrap_in(Face::Small, words, strip.w * k);
            assert!(note.len() <= lay.strip_lines, "fine {fine}: the note takes {} lines", note.len());
        }
        let items = options::quirk_items();
        let line = |i: usize| quirk_line(options::quirk_summary(rows[i]), "", (QUIRK_TEXT_RIGHT - QUIRK_LIST_X) * k, |s| pen.width_in(Face::Small, s));
        for top in 0..=items.len().saturating_sub(lay.lines) {
            let view = || items.iter().skip(top).take(lay.lines).enumerate().filter_map(|(slot, it)| match it {
                options::QuirkItem::Bug(i) => Some((slot, *i)),
                options::QuirkItem::Heading(_) => None,
            });
            let longest = view().map(|(_, i)| pen.width_in(Face::Small, &line(i))).max().unwrap();
            for ((slot, i), over) in view().flat_map(|v| [(v, false), (v, true)]) {
                let (at, words) = OptionsScreen::quirk_tip(fine, top, slot, longest, over, &options::quirk_strip(rows[i]), &pen);
                let r = OptionsScreen::quirk_hit(fine, top, slot);
                let what = format!("fine {fine}, top {top}, over {over}: {} at {at:?}", rows[i].entry);
                assert!(at.x >= list.x * k && at.x + at.w <= (list.x + list.w) * k, "{what}");
                assert!(at.y >= list.y * k && at.y + at.h <= (strip.y + strip.h) * k, "{what}");
                let beside = at.x >= r.x * k + QUIRK_LIST_X - list.x + longest;
                assert!(beside || at.y >= (r.y + r.h) * k || at.y + at.h <= r.y * k, "{what} covers its row");
                // #303: drawn fine the box is beside every row in view, and covers none.
                assert!(beside || !fine, "{what} is not beside the rows");
                assert!(words.iter().all(|w| pen.width_in(Face::Small, w) <= options::TIP_W), "{what}");
            }
        }
    }
}
