//! C414: what the Classic or Enhanced cards show, with the install's fonts and battle art.

use crate::common::{crop, draw, find_body, find_font_text, find_heading};
use l2_game::game::Experience;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::experience::{card, ExperienceScreen, IN_USE};
use l2_game::shell::font::{Font, Style, SHADOW, SHADOW_GATEWAY, TEXT};
use l2_view::fine::Ratio;
use l2_view::Canvas;

/// How many of a card's pixels on the ring `k` in from its edge are in the outline's ink.
fn ring(canvas: &Canvas, e: Experience, k: i32) -> (usize, usize) {
    let r = card(e);
    let (x0, y0, x1, y1) = (r.x + k, r.y + k, r.x + r.w - 1 - k, r.y + r.h - 1 - k);
    let mut at: Vec<(i32, i32)> = (x0..=x1).flat_map(|x| [(x, y0), (x, y1)]).collect();
    at.extend((y0..=y1).flat_map(|y| [(x0, y), (x1, y)]));
    (at.iter().filter(|&&(x, y)| canvas.at(x as usize, y as usize) == TEXT).count(), at.len())
}

fn outlined(canvas: &Canvas, e: Experience, k: i32) -> bool {
    let (ink, all) = ring(canvas, e, k);
    ink == all
}

/// Ablations, run: `SMALL_BASE_ROW` 12; `BASELINE_DROP` 0; `body.height(rest)` and the capital's own height in place of `BASELINE_DROP` in `storybook`; the
/// `E` is three rows deeper than the `C`, and "nhanced" goes down with it.
#[test]
fn the_rest_of_each_name_and_in_use_stand_on_one_line() {
    let (mut game, assets) = world!();
    Experience::Classic.apply(&mut game.prefs);
    let canvas = draw(&mut ExperienceScreen::new(false), &mut game, &assets);
    let cards = crop(&canvas, 0, card(Experience::Classic).y, 640, card(Experience::Classic).h);
    let y = |s| find_body(&cards, &assets, s, TEXT).unwrap_or_else(|| panic!("{s} is drawn")).1;
    assert_eq!(y("lassic"), y("nhanced"));
    let foot = |f: &Font| {
        let mut probe = Canvas::new(32, 40);
        f.draw(&mut probe, 0, 0, "l", &Style { colour: 1, shadow: None, caps: None });
        (0..40).rev().find(|&row| (0..32).any(|x| probe.at(x, row as usize) == 1)).expect("an l")
    };
    let (head, body) = (assets.shell.heading.as_ref().unwrap(), assets.shell.body.as_ref().unwrap());
    let capital = find_heading(&cards, &assets, "C", 1).expect("the capital").1;
    assert_eq!(y("lassic") + foot(body), capital + foot(head), "on the capital's baseline");
    let small = assets.shell.small.as_ref().unwrap();
    let in_use = find_font_text(&cards, small, IN_USE, TEXT).expect("in use").1;
    assert_eq!(in_use + foot(small), capital + foot(head), "In use too");
}

/// Ablations, run: `self.selected` for `in_use` in `outlined`; `OUTLINE` 1.
#[test]
fn the_card_in_use_has_the_thick_outline_and_the_one_under_the_pointer_a_thin_one() {
    let (mut game, assets) = world!();
    for used in Experience::ALL {
        let other = Experience::ALL[1 - used as usize];
        used.apply(&mut game.prefs);
        let mut screen = ExperienceScreen::new(false);
        let r = card(other);
        screen.handle(Event::Pointer { x: r.x + 9, y: r.y + 9 }, &mut Ctx { game: &mut game, assets: &assets });
        let canvas = draw(&mut screen, &mut game, &assets);
        assert!((0..3).all(|k| outlined(&canvas, used, k)), "{used:?} is in use");
        assert!(outlined(&canvas, other, 0) && !outlined(&canvas, other, 1), "{other:?} is only pointed at");
    }
    game.prefs.wide = !game.prefs.wide;
    let canvas = draw(&mut ExperienceScreen::new(false), &mut game, &assets);
    assert!(Experience::ALL.iter().all(|&e| !outlined(&canvas, e, 0)), "neither is in use");
}

/// Ablations, run: `frame_w` 640 for both.
#[test]
fn the_pictures_are_a_narrow_and_a_wide_battle_and_leave_the_players_game_alone() {
    let (mut game, assets) = world!();
    let digest = l2_kingdom::save::checksum(&game.kingdom);
    let canvas = draw(&mut ExperienceScreen::new(false), &mut game, &assets);
    let bare = draw(&mut ExperienceScreen::new(false), &mut game, &l2_game::game::Assets::placeholder());
    assert!(canvas.has_fine() && !bare.has_fine(), "no battle art, no picture");
    let right_edge = |e| {
        let r = card(e);
        let c = crop(&canvas, r.x, r.y + 60, r.w, 1);
        (4..r.w - 4).rev().find(|&x| c.at(x as usize, 0) == TEXT).expect("the picture's frame")
    };
    assert_eq!(right_edge(Experience::Enhanced) - right_edge(Experience::Classic), (852 - 640) / 4);
    assert!(game.battle.is_none());
    assert_eq!(l2_kingdom::save::checksum(&game.kingdom), digest);
}

/// Ablation, run: `body: head.flat()` in `pens_over`; `CARD_W` 210.
#[test]
fn the_cards_words_are_plain_embossed_and_fit() {
    let (mut game, assets) = world!();
    let plain = assets.shell.small.as_ref().unwrap();
    for (first, shadow) in [(false, SHADOW), (true, SHADOW_GATEWAY)] {
        let canvas = draw(&mut ExperienceScreen::new(first), &mut game, &assets);
        for e in Experience::ALL {
            let r = card(e);
            let shown = crop(&canvas, r.x, r.y, r.w, r.h);
            for line in e.lines() {
                let (x, y) = find_font_text(&shown, plain, &line, TEXT).unwrap_or_else(|| panic!("{line} is drawn"));
                assert!(x + plain.width(&line) <= r.w - 4, "{line} fits inside the outline");
                let mut again = crop(&canvas, r.x, r.y, r.w, r.h);
                plain.draw(&mut again, x, y, &line, &Style { colour: TEXT, shadow: Some(shadow), caps: None });
                assert!(again.pixels == shown.pixels, "{line}");
            }
        }
    }
}

/// #516: with *Minimap box* off the battle outlines the view on its overview, and so does the picture.
/// Ablation, run: no `step_overview` in `Picture::of`.
#[test]
fn the_classic_picture_has_the_views_chequered_outline() {
    let (mut game, mut assets) = world!();
    assets.window_scale = 2;
    let mut canvas = draw(&mut ExperienceScreen::new(false), &mut game, &assets);
    let r = card(Experience::Classic);
    let plane = canvas.fine_plane();
    let at = |x: i32, y: i32| plane.at(x as usize, y as usize);
    // The minimap right of the lake; the ground's own colours are read off the rows below the view.
    let xs = || (r.x + 152) * 2..(r.x + 172) * 2;
    let ground: Vec<u8> = ((r.y + 50) * 2..(r.y + 58) * 2).flat_map(|y| xs().map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
    let side = xs().any(|x| {
        ((r.y + 18) * 2..(r.y + 44) * 2).any(|y| !ground.contains(&at(x, y)) && (1..12).all(|k| at(x, y + k) == at(x, y)))
    });
    assert!(side, "no outline");
}

/// #639: at scales 1, 2, 3 and 5 the pictures are the same battle, each of their pixels whole screen pixels.
/// Ablations, run: `battle.picture` left `None`; `Ratio::FINE` at 3; no remake in `draw`.
#[test]
fn the_pictures_are_made_for_the_windows_scale() {
    let (mut game, mut assets) = world!();
    let palette = assets.palette.clone();
    let mut screen = ExperienceScreen::new(false);
    let mut means = Vec::new();
    for k in [1u32, 2, 3, 5] {
        assets.window_scale = k;
        let canvas = draw(&mut screen, &mut game, &assets);
        let ratio = Ratio::zoomed(k);
        let on = |f: &Option<Box<l2_view::fine::Fine>>| f.as_ref().filter(|f| f.on.contains(&true)).map(|f| f.ratio);
        assert_eq!(on(&canvas.fine).or(on(&canvas.field)), Some(ratio), "scale {k}");
        assert_eq!(k as i32 * ratio.den % ratio.num, 0, "scale {k}: whole screen pixels");
        let (w, r) = (canvas.width * k as usize, card(Experience::Enhanced));
        let mut rgba = vec![0u8; w * canvas.height * k as usize * 4];
        canvas.to_rgba_at(&palette, k as usize, &mut rgba);
        // The lower left of the picture, a 16 x 16 block at a time.
        for (bx, by) in (0..8).flat_map(|x| (3..7).map(move |y| (x, y))) {
            let (x0, y0) = ((r.x + 20 + bx * 16) as usize * k as usize, (r.y + 20 + by * 16) as usize * k as usize);
            let n = 16 * k as usize;
            let sum: u32 = (0..n * n).flat_map(|i| (0..3).map(move |c| (i, c))).map(|(i, c)| u32::from(rgba[((y0 + i / n) * w + x0 + i % n) * 4 + c])).sum();
            means.push((k, bx, by, sum / (n * n * 3) as u32));
        }
    }
    let (first, rest) = means.split_at(32);
    for (i, &(k, bx, by, m)) in rest.iter().enumerate() {
        assert!(m.abs_diff(first[i % 32].3) < 12, "scale {k}, block {bx} {by}: {m} against {}", first[i % 32].3);
    }
}
