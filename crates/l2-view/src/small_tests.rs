use super::*;
use l2_formats::Palette;

fn shown(c: &Canvas, k: usize) -> Vec<u8> {
    let pal = Palette::from_entries(std::array::from_fn(|i| [i as u8, 0, 0]));
    let mut rgba = vec![0u8; c.width * k * c.height * k * 4];
    c.to_rgba_at(&pal, k, &mut rgba);
    rgba.chunks_exact(4).map(|p| p[0]).collect()
}

/// A 6 x 4 picture with a notch: its drawn pixels are 10.., the notch is not drawn.
fn art() -> Canvas {
    let mut a = Canvas::noting(6, 4);
    for (x, y) in (0..4).flat_map(|y| (0..6).map(move |x| (x, y))) {
        if (x, y) != (0, 0) && (x, y) != (5, 2) {
            a.put(x, y, (10 + y * 6 + x) as u8);
        }
    }
    a
}

/// C469: at every scale each pixel of the art is a whole square of screen pixels, and a pixel that was not drawn
/// shows the frame, to the screen pixel. Ablations, run: `on` set for a pixel's first block alone; `shown` ignored in
/// `rows_to_rgba`; `plane_size` without its phase.
#[test]
fn small_art_is_whole_squares_and_its_gaps_show_the_frame() {
    for k in 2..=6usize {
        let (r, side) = (Ratio::zoomed(k as u32), k.div_ceil(2));
        for to in [(0, 0), (3, 2), (4, 3)] {
            let mut c = Canvas::new(13, 9);
            c.pixels.iter_mut().enumerate().for_each(|(i, p)| *p = 100 + i as u8);
            let was = shown(&c, k);
            let a = art();
            c.small_stamp(r, &a, Clip::new(0, 0, 6, 4), to);
            let now = shown(&c, k);
            let w = 13 * k;
            // The plane ends flush with the frame's right edge.
            let cut = w.div_ceil(side) * side - w;
            for (i, (&was, &now)) in was.iter().zip(&now).enumerate() {
                let (px, py) = (((i % w + cut) / side) as i32 - to.0, (i / w / side) as i32 - to.1);
                let inside = (0..6).contains(&px) && (0..4).contains(&py) && ![(0, 0), (5, 2)].contains(&(px, py));
                let want = if inside { a.at(px as usize, py as usize) } else { was };
                assert_eq!(now, want, "k {k} to {to:?} at {}, {}", i % w, i / w);
            }
        }
    }
}

/// C469: a write to the frame after a stamp covers it; a stamp after that brings none of the first one back.
/// Ablations, run: `touch_run` without `small`; `small_stamp` without the clearing loop.
#[test]
fn what_is_drawn_last_covers_the_rest() {
    let r = Ratio::zoomed(4);
    let mut c = Canvas::new(12, 8);
    c.small_stamp(r, &art(), Clip::new(0, 0, 6, 4), (4, 4));
    c.fill_rect(0, 0, 12, 8, 7);
    assert!(shown(&c, 4).iter().all(|&p| p == 7));
    let mut dot = Canvas::noting(6, 4);
    dot.put(0, 0, 99);
    c.small_stamp(r, &dot, Clip::new(0, 0, 6, 4), (4, 4));
    let now = shown(&c, 4);
    assert_eq!((now.iter().filter(|&&p| p == 99).count(), now.iter().filter(|&&p| p == 7).count()), (4, now.len() - 4));
}

/// Ablation, run: `origin` out of `drawn_box`.
#[test]
fn the_box_round_what_was_drawn_is_in_the_canvas_own_coordinates() {
    let mut a = Canvas::noting(40, 20);
    assert_eq!(a.drawn_box(), None);
    (a.origin, a.origin_y) = (10, 2);
    a.fill_rect(-3, 1, 5, 4, 0);
    a.put(9, 3, 1);
    assert_eq!(a.drawn_box(), Some(Clip::new(-3, 1, 10, 5)));
}
