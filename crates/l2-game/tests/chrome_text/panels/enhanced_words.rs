use super::*;
use l2_game::screens::menubar::{self, MENUS};
use l2_game::screens::options::{Label, Page, ENHANCED_HEADING};
use l2_game::shell::Face;

/// C471: each label ends before its arrow, each word before the torn edge, and the last row's before the OK.
/// Ablation, run: Keep mouse in game as the last row of `ENHANCED`; "Keep the mouse in the game" as its label.
#[test]
fn the_enhanced_rows_fit_their_places() {
    let (_game, assets) = world!();
    let pen = l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None };
    let (x, _, cols, ..) = Page::Enhanced.window();
    let (edge, ok) = (x + cols * 16 - 8, Page::Enhanced.close_hit());
    assert!(Page::Enhanced.heading_at().0 + pen.width_in(Face::Heading, ENHANCED_HEADING) < edge);
    for row in Page::Enhanced.rows() {
        let Label::Ours(label) = row.label else { panic!("{:?} is ours", row.setting) };
        assert!(row.label_at.0 + pen.body_width(label) < row.widget_at.0, "{label}");
        let words: &[&str] = match label {
            "Mode" => &["Enhanced", "Classic", "Custom"],
            "Battle controls" => &["Modern", "Classic"],
            "Keep mouse in game" => &["Yes", "No", "Unavailable"],
            _ => &["Yes", "No", "On", "Off"],
        };
        let beside_ok = row.label_at.1 + 16 > ok.y;
        for word in words {
            assert!(row.state_x + pen.body_width(word) < if beside_ok { ok.x } else { edge }, "{label}: {word}");
        }
    }
}

/// C471: our two items on the Options plate are about as wide as the original's longest. Ablation, run: "Classic or Enhanced" for "Enhanced".
#[test]
fn our_options_items_keep_to_the_menus_width() {
    let (mut game, assets) = world!();
    let ctx = Ctx { game: &mut game, assets: &assets };
    let pen = l2_game::shell::Pen::for_screen(&ctx);
    let widths: Vec<i32> = (0..MENUS[1].items.len()).map(|i| pen.body_width(&menubar::item_text(&ctx, 1, i))).collect();
    let (theirs, ours) = widths.split_at(5);
    let longest = theirs.iter().max().unwrap();
    assert!(ours.iter().all(|w| *w <= longest + longest / 8), "{widths:?}");
}
