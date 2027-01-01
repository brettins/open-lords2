use super::*;
use l2_game::shell::{font, Pen};
use l2_game::update::{plate, Notice};

/// C471: the update box's words and button keep 12 pixels to the stone's rim, a cell in, and sit in its middle.
/// Ablation, run: `PAD` 20; `ROWS` 5; `+ 3` out of `top`.
#[test]
fn the_update_boxs_words_keep_clear_of_the_rim() {
    let (_game, assets) = world!();
    let pen = Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None };
    let v = || "0.4.2-rc.1".to_string();
    for notice in [
        Notice::Out { version: v() },
        Notice::Updated { version: "0.4.2".into() },
        Notice::Updated { version: v() },
        Notice::InDownloads { version: v() },
        Notice::Stopped { have: v() },
        Notice::Starting { version: v() },
        Notice::Ready { version: v() },
        Notice::Downloading { version: v(), done: 1, total: 1 },
        Notice::PutBack { version: v(), have: "0.4.2".into(), started: true, retry: false },
        Notice::PutBack { version: v(), have: "0.4.2".into(), started: false, retry: true },
    ] {
        let mut canvas = Canvas::screen();
        plate::draw(&mut canvas, &pen, &notice, false);
        let button = notice.button().map(|_| plate::BUTTON);
        let ink: Vec<(i32, i32)> = (0..480)
            .flat_map(|y| (0..640).map(move |x| (x, y)))
            .filter(|&(x, y)| canvas.at(x as usize, y as usize) == font::TEXT && !button.is_some_and(|b| b.contains(x, y)))
            .filter(|&(x, y)| x >= 160 + 16 && x < 480 - 16 && y >= 256 + 16)
            .collect();
        let (top, bottom) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
        let (left, right) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
        let one = notice.button().is_none() && notice.lines(|l| pen.width_in(l2_game::shell::Face::Small, l) <= 264).len() == 1;
        let foot = 256 + if one { 5 } else { 6 } * 16 - 16;
        let (above, below) = (top - (256 + 16), foot - 1 - bottom);
        assert!((above - below).abs() <= 3 && above >= 12, "{notice:?}: {above} above, {below} below");
        assert!(left >= 160 + 28 && right < button.map_or(480 - 28, |b| b.x), "{notice:?}: {left}..{right}");
    }
}
