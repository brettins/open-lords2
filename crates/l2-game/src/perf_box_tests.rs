use super::*;
use std::time::Instant;

/// Ablation, run: `hidden` answering `Some` keeps the clocks running after the box is off.
#[test]
fn the_box_off_leaves_no_timer_running() {
    assert!(Perf::new(None).shown().hidden().is_none());
}

/// A drawn frame's mean and most, from two of them.
/// Ablation, run: `cost` without its division gives the sum.
#[test]
fn the_lines_give_the_seconds_mean_and_most() {
    let mut perf = Perf::new(None);
    let from = |ms: u64| (Instant::now() - std::time::Duration::from_millis(ms), 0);
    perf.end(Span::Draw, from(100));
    perf.end(Span::Draw, from(300));
    let s = perf.second(None);
    let (mean, most) = s.cost(Span::Draw);
    assert!((200.0..250.0).contains(&mean) && (300.0..350.0).contains(&most), "{mean} {most}");
    assert_eq!(lines(Some(&s))[0], "FRAMES       2 A SECOND");
    assert_eq!(lines(Some(&s)).len(), 5, "no CPU line where the system does not say");
    assert_eq!(lines(None), ["MEASURING"]);
}

/// The box stands on the frame's first shown column and leaves the canvas's origin as it was.
/// Ablation, run: `draw` without taking the origin puts the box at column 320.
#[test]
fn the_box_is_drawn_at_the_shown_edge() {
    let grey: Vec<u8> = (0..=255u8).flat_map(|i| [i / 4; 3]).collect();
    let palette = l2_formats::Palette::from_bytes(&grey).expect("768 bytes");
    let mut canvas = Canvas::new(960, 480);
    canvas.clear(99);
    canvas.origin = 160;
    draw(&mut canvas, &palette, 160, &lines(None));
    assert_eq!(canvas.origin, 160);
    let row = &canvas.pixels[TOP as usize * 960..][..960];
    assert_eq!(row.iter().position(|&p| p != 99), Some(160));
}
