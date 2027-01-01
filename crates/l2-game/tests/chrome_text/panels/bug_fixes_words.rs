use super::*;
use l2_game::screens::options::{self, Label, Page, Setting};

/// #153: the Advanced row's label ends before its arrow and its widest count before the OK.
/// Ablation: "The original game's bugs fixed" as the label.
#[test]
fn the_bug_fixes_words_fit_their_places() {
    let (_game, assets) = world!();
    let pen = l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None };

    let row = Page::Advanced.rows().iter().find(|r| matches!(r.setting, Setting::OriginalBugs)).expect("the row");
    let Label::Ours(label) = row.label else { panic!("the row is ours") };
    assert_eq!(pen.wrap(label, row.widget_at.0 - 4 - row.label_at.0).len(), 1, "{label}");
    let total = options::quirk_rows().len();
    let ok = Page::Advanced.close_hit();
    for widest in [format!("{total} kept"), "All kept".into(), "Fixed".into()] {
        assert_eq!(pen.wrap(&widest, ok.x - 4 - row.state_x).len(), 1, "{widest}");
    }
}
