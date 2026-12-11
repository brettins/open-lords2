use super::*;
use l2_game::screens::options::{self, quirk_line, QUIRK_LOCK, QUIRK_SCROLL, QUIRK_TEXT_RIGHT};

const LIST_X: i32 = 0x30;

/// Issues #110, #111: every unlocked row fits whole in `Fntl2_14.pl8`, in any slot, the two beside
/// the OK included. Ablation: B294's summary back to naming the raids at length.
#[test]
fn every_quirk_row_fits_left_of_the_arrows_and_ok() {
    let (_, assets) = world!();
    let body = assets.shell.body.as_ref().expect("Fntl2_14.pl8");
    assert!(QUIRK_TEXT_RIGHT < QUIRK_SCROLL[0].0, "the text column reaches the arrows");
    for row in options::quirk_rows() {
        let summary = options::quirk_summary(row);
        let whole = format!("{}  {summary}", row.entry);
        let line = quirk_line(row.entry, summary, "", QUIRK_TEXT_RIGHT - LIST_X, |s| body.width(s));
        assert_eq!(line, whole, "{} is cut: {} px", row.entry, LIST_X + body.width(&whole));
    }
}

/// Issue #110: a locked row keeps its lock and ends left of the arrows. Ablation: the lock appended uncut.
#[test]
fn a_locked_row_gives_up_its_summary_not_its_lock() {
    let (_, assets) = world!();
    let body = assets.shell.body.as_ref().expect("Fntl2_14.pl8");
    for q in l2_kingdom::Quirk::ALL.iter().filter(|q| q.fixed_online()) {
        let line = quirk_line(q.entry(), q.summary(), QUIRK_LOCK, QUIRK_TEXT_RIGHT - LIST_X, |s| body.width(s));
        assert!(line.starts_with(q.entry()) && line.ends_with(QUIRK_LOCK), "{line}");
        assert!(LIST_X + body.width(&line) <= QUIRK_TEXT_RIGHT, "{line} ends past x {QUIRK_TEXT_RIGHT}");
        assert!(!line.contains(",..."), "{line} cut after a comma");
    }
}


/// #153: every group heading, centred with a rule either side, fits the list's span with
/// at least 16 px of rule per side. Ablation: a heading of a sentence.
#[test]
fn every_group_heading_fits_between_its_rules() {
    let (_, assets) = world!();
    let body = assets.shell.body.as_ref().expect("Fntl2_14.pl8");
    for s in l2_kingdom::Section::ALL {
        let w = body.width(s.heading());
        assert!(w + 2 * (8 + 16) <= QUIRK_TEXT_RIGHT - 0x20, "{} is {w} px", s.heading());
    }
}
