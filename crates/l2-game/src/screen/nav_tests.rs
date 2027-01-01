//! C469: every pixel of a picture is where the pointer finds it.

use super::*;

/// 1920x1080, 2560x1440, 3840x2160, 3840x2400 and a 640 frame.
const WINDOWS: [(i32, u32); 5] = [(960, 2), (853, 3), (960, 4), (768, 5), (640, 2)];

fn navs() -> impl Iterator<Item = Nav> {
    WINDOWS.into_iter().flat_map(|(fw, k)| {
        [(true, false), (false, true), (true, true)].map(|(menus, panel)| Nav { ratio: Ratio::zoomed(k), menus, panel, fw })
    })
}

fn ink(x: i32, y: i32) -> u8 {
    ((x * 7 + y * 13).rem_euclid(251) + 1) as u8
}

fn fill(art: &mut Canvas, c: Clip) {
    for y in c.y0..c.y1 {
        for x in c.x0..c.x1 {
            art.put(x, y, ink(x, y));
        }
    }
}

/// What shows on the screen's pixels of each frame pixel, `k` by `k`.
struct Shown(Vec<u8>, usize, usize);

impl Shown {
    fn of(nav: &Nav, c: &Canvas) -> Shown {
        let k = WINDOWS.iter().filter(|w| w.0 == nav.fw).find(|w| Ratio::zoomed(w.1) == nav.ratio).unwrap().1 as usize;
        let palette = l2_formats::Palette::from_entries(std::array::from_fn(|i| [i as u8, 0, 0]));
        let mut rgba = vec![0; c.width * c.height * k * k * 4];
        c.to_rgba_at(&palette, k, &mut rgba);
        Shown(rgba.chunks_exact(4).map(|p| p[0]).collect(), c.width * k, k)
    }

    fn has(&self, x: i32, y: i32, want: u8) -> bool {
        let Shown(px, row, k) = self;
        (0..k * k).any(|i| px[(y as usize * k + i / k) * row + x as usize * k + i % k] == want)
    }
}

fn frame(nav: &Nav) -> Canvas {
    let mut c = Canvas::new(nav.fw as usize, HEIGHT);
    c.pixels.fill(0);
    c
}

/// Ablation, run: 0 for `dy` in `panel_place`'s full-size arm.
#[test]
fn the_panel_answers_where_it_is_drawn_and_nowhere_else() {
    for nav in navs() {
        let mut c = frame(&nav);
        nav.on_the_panel(&mut c, |a| fill(a, Clip::new(PANEL_X, TOP_BAR, WIDTH as i32, CANVAS_H)));
        let shown = Shown::of(&nav, &c);
        for (x, y) in (0..CANVAS_H).flat_map(|y| (0..nav.fw).map(move |x| (x, y))) {
            let want = nav.on_panel(x, y).map_or(0, |(ax, ay)| ink(ax, ay));
            assert!(shown.has(x, y, want), "{nav:?} at {x},{y}");
        }
        assert_eq!(nav.panel_in_frame().y0, nav.bar_h(), "{nav:?}: it hangs from the bar");
    }
}

/// Ablation, run: `round.contains` for `true` in `for_box`, and the map beside the box reads as the box.
#[test]
fn a_box_answers_where_it_is_drawn_and_stays_off_the_bar_and_the_panel() {
    let round = Clip::new(48, 120, 432, 344);
    for nav in navs().filter(|n| n.menus) {
        let at = nav.box_place(round);
        let mut art = Canvas::noting(WIDTH, HEIGHT);
        fill(&mut art, round);
        let mut c = frame(&nav);
        nav.stamp(&mut c, &art, at);
        let shown = Shown::of(&nav, &c);
        for (x, y) in (0..CANVAS_H).flat_map(|y| (0..nav.fw).map(move |x| (x, y))) {
            let (ax, ay) = nav.for_box(at, round, x, y);
            let want = if round.contains(ax, ay) { ink(ax, ay) } else { 0 };
            assert!(shown.has(x, y, want), "{nav:?} at {x},{y}");
            let own = nav.on_bar(x, y).is_none() && nav.on_panel(x, y).is_some();
            assert_eq!(ax >= PANEL_X && ay >= TOP_BAR, own, "{nav:?} at {x},{y}: the panel's or not");
            assert!(!round.contains(ax, ay) || !own, "{nav:?}: clear of the panel");
        }
    }
}

/// The map never answers for the bar's or the panel's controls. Ablation, run: `+ UNDER` out of `for_map`.
#[test]
fn a_place_on_the_map_is_no_control_of_the_bar_or_the_panel() {
    for nav in navs() {
        let (top, panel) = (nav.around().top, nav.panel_in_frame());
        for (x, y) in (0..CANVAS_H).flat_map(|y| (0..nav.fw).map(move |x| (x, y))) {
            let (ax, ay) = nav.for_map(x, y);
            let map = ay >= UNDER || ax < PANEL_X && ay >= TOP_BAR;
            // A part-row or part-column at an edge may be either.
            let near = y == top || (x - panel.x0).abs() <= 1 || (y - panel.y1).abs() <= 1;
            assert!(near || map == (y >= top && !panel.contains(x, y)), "{nav:?} at {x},{y}: {ax},{ay}");
            if map {
                assert_eq!((ax, ay % UNDER), (x - Frame::wide_origin(nav.fw), y));
            }
        }
    }
}
