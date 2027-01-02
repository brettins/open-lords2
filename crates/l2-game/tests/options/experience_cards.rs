//! C414: what the Classic or Enhanced cards show, with the install's fonts and battle art.

use crate::common::{crop, draw, find_body, find_font_text, find_heading};
use l2_game::game::Experience;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::experience::{card, ExperienceScreen};
use l2_game::shell::font::{Font, Style, SHADOW_GATEWAY, TEXT};
use l2_view::fine::Ratio;
use l2_view::Canvas;

fn ground(canvas: &Canvas, assets: &l2_game::game::Assets, e: Experience) -> u32 {
    let palette = assets.shell.palette("Gateway.256").expect("the title's palette");
    let r = card(e);
    let at = |x: i32, y: i32| palette.rgb(canvas.at(x as usize, y as usize)).iter().map(|c| u32::from(*c)).sum::<u32>();
    let all: Vec<u32> = (r.y + 6..r.y + r.h - 6).flat_map(|y| [4, 6, 8, r.w - 8, r.w - 6].map(|dx| at(r.x + dx, y))).collect();
    all.iter().sum::<u32>() / all.len() as u32
}

/// Ablations, run: `BASELINE_DROP` 0; `body.height(rest)` and the capital's own height in place of `BASELINE_DROP` in `storybook`; the
/// `E` is three rows deeper than the `C`, and "nhanced" goes down with it.
#[test]
fn the_rest_of_each_name_stands_on_one_line() {
    let (mut game, assets) = world!();
    Experience::Classic.apply(&mut game.prefs);
    let canvas = draw(&mut ExperienceScreen::new(), &mut game, &assets);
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
}

/// C477. Ablation: `press_in`'s call; the `Event::Pointer` arm.
#[test]
fn the_card_under_the_pointer_is_pressed_in() {
    let (mut game, assets) = world!();
    let mut screen = ExperienceScreen::new();
    for lit in Experience::ALL {
        let r = card(lit);
        screen.handle(Event::Pointer { x: r.x + 9, y: r.y + 9 }, &mut Ctx { game: &mut game, assets: &assets });
        let canvas = draw(&mut screen, &mut game, &assets);
        let [on, off] = [lit, Experience::ALL[1 - lit as usize]].map(|e| ground(&canvas, &assets, e));
        assert!(on * 10 < off * 9, "{lit:?}: {on} against {off}");
    }
}

/// Ablations, run: `frame_w` 640 for both.
#[test]
fn the_pictures_are_a_narrow_and_a_wide_battle_and_leave_the_players_game_alone() {
    let (mut game, assets) = world!();
    let digest = l2_kingdom::save::checksum(&game.kingdom);
    let canvas = draw(&mut ExperienceScreen::new(), &mut game, &assets);
    let bare = draw(&mut ExperienceScreen::new(), &mut game, &l2_game::game::Assets::placeholder());
    assert!(canvas.has_fine() && !bare.has_fine(), "no battle art, no picture");
    let width = |e| {
        let r = card(e);
        let c = crop(&canvas, r.x, r.y + 60, r.w, 1);
        let mut frame = (4..r.w - 4).filter(|&x| c.at(x as usize, 0) == TEXT);
        let left = frame.next().expect("the picture's frame");
        frame.last().expect("its right edge") - left
    };
    assert_eq!(width(Experience::Enhanced) - width(Experience::Classic), (852 - 640) / 4);
    assert!(game.battle.is_none());
    assert_eq!(l2_kingdom::save::checksum(&game.kingdom), digest);
}

/// Ablation, run: `body: head.flat()` in `pens_over`; `CARD_W` 210.
#[test]
fn the_cards_words_are_plain_embossed_and_fit() {
    let (mut game, assets) = world!();
    let plain = assets.shell.small.as_ref().unwrap();
    let canvas = draw(&mut ExperienceScreen::new(), &mut game, &assets);
    for e in Experience::ALL {
        let r = card(e);
        let shown = crop(&canvas, r.x, r.y, r.w, r.h);
        for line in e.lines() {
            let (x, y) = find_font_text(&shown, plain, line, TEXT).unwrap_or_else(|| panic!("{line} is drawn"));
            assert!(x + plain.width(line) <= r.w - 16 && x >= 16, "{line} keeps the card's gap");
            let mut again = crop(&canvas, r.x, r.y, r.w, r.h);
            plain.draw(&mut again, x, y, line, &Style { colour: TEXT, shadow: Some(SHADOW_GATEWAY), caps: None });
            assert!(again.pixels == shown.pixels, "{line}");
        }
    }
}

/// #516: the battle outlines the view on its overview, and so does the picture.
/// Ablation, run: no `step_overview` in `Picture::of`.
#[test]
fn the_classic_picture_has_the_views_chequered_outline() {
    let (mut game, mut assets) = world!();
    assets.window_scale = 2;
    let mut canvas = draw(&mut ExperienceScreen::new(), &mut game, &assets);
    let r = card(Experience::Classic);
    let plane = canvas.fine_plane();
    let at = |x: i32, y: i32| plane.at(x as usize, y as usize);
    // The minimap right of the lake; the ground's own colours are read off the rows below the view.
    let xs = || (r.x + 179) * 2..(r.x + 199) * 2;
    let ground: Vec<u8> = ((r.y + 52) * 2..(r.y + 60) * 2).flat_map(|y| xs().map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
    let side = xs().any(|x| {
        ((r.y + 20) * 2..(r.y + 46) * 2).any(|y| !ground.contains(&at(x, y)) && (1..12).all(|k| at(x, y + k) == at(x, y)))
    });
    assert!(side, "no outline");
}

/// #639: at scales 1, 2, 3 and 5 the pictures are the same battle, each of their pixels whole screen pixels.
/// Ablations, run: `battle.picture` left `None`; `Ratio::FINE` at 3; no remake in `draw`.
#[test]
fn the_pictures_are_made_for_the_windows_scale() {
    let (mut game, mut assets) = world!();
    let palette = assets.palette.clone();
    let mut screen = ExperienceScreen::new();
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

/// C477: at every window size the longest line of each column fits, and a bug pointed at is explained.
/// Ablation: `room` in `lines` 8 wider; the `Event::Pointer` arm of `Info::handle`; `fit`'s body.
#[test]
fn more_infos_lines_fit_their_columns() {
    use l2_game::screens::experience::info::{Info, Line, LIST};
    let (mut game, mut assets) = world!();
    let mut open = Info::new(&Ctx { game: &mut game, assets: &assets });
    for k in [1u32, 2, 3] {
        assets.window_scale = k;
        let fine = if l2_game::screens::options::quirk_fine(&assets) { 2 } else { 1 };
        let ctx = Ctx { game: &mut game, assets: &assets };
        let mut info = Info::new(&ctx);
        open.handle(Event::Wheel(-99));
        open.fit(&ctx);
        assert_eq!((open.lines().len(), open.view()), (info.lines().len(), info.view()), "a resize to scale {k}");
        assert!(open.top() + open.view() <= open.lines().len());
        let plain = assets.shell.small.as_ref().unwrap();
        for line in info.lines() {
            let Line::Row(cells, _) = line else { continue };
            assert!(plain.width(&cells[0]) < (LIST.w - 208 - 6) * fine, "{}", cells[0]);
            assert!(cells[1..].iter().all(|c| plain.width(c) < 104 * fine), "{cells:?}");
        }
        let bug = info.lines().iter().position(|l| matches!(l, Line::Row(_, Some(_)))).expect("a bug");
        assert!(bug < info.view() && info.pointed().is_none());
        let y = (LIST.y..LIST.y + LIST.h).find(|&y| {
            info.handle(Event::Pointer { x: LIST.x + 20, y });
            info.pointed().is_some()
        });
        assert!(y.is_some(), "scale {k}: no bug answers the pointer");
    }
}
