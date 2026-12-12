use super::*;
use l2_game::screens::options::{self, Label, Page, Setting};

/// #153: the note is one line left of the arrows; the Advanced row's label ends
/// before its arrow and its widest count before the OK.
/// Ablation: a longer `QUIRK_NOTE` or `QUIRK_NOTE_ONLINE` (#300); "Fixes for the original game's bugs" as the label.
#[test]
fn the_bug_fixes_words_fit_their_places() {
    let (_game, assets) = world!();
    let pen = l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None };
    let (ax, _, _) = options::QUIRK_SCROLL[0];
    for words in [options::QUIRK_NOTE, options::QUIRK_NOTE_ONLINE, options::QUIRK_NOTE_ALONE] {
        let note = pen.wrap(words, ax - 8 - 0x20);
        assert_eq!(note.len(), 1, "{note:?}");
    }

    let row = Page::Advanced.rows().iter().find(|r| matches!(r.setting, Setting::OriginalBugs)).expect("the row");
    let Label::Ours(label) = row.label else { panic!("the row is ours") };
    assert_eq!(pen.wrap(label, row.widget_at.0 - 4 - row.label_at.0).len(), 1, "{label}");
    let total = options::quirk_rows().len();
    let ok = Page::Advanced.close_hit();
    let widest = format!("{} of {total}", total - 1);
    assert_eq!(pen.wrap(&widest, ok.x - 4 - row.state_x).len(), 1, "{widest}");
}
