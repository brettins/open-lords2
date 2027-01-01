//! #495, C257.

use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::{Event, Key, Rect};
use l2_game::screen::{Ctx, Screen, Transition};
use l2_game::screens::choice_box::ChoiceBox;
use l2_game::screens::{exit_menu::ExitMenuScreen, leave::LeaveScreen, net_halt::{self, NetHaltScreen}, net_wait::{self, NetWaitScreen}};
use l2_game::shell::{font, Pen, BOX_SET};
use l2_view::Canvas;

pub fn keeps_its_words_and_list_apart(screen: &mut dyn Screen, ctx: &Ctx, layout: &ChoiceBox, lines: i32, who: &str) {
    let (mut bare, mut full) = (Canvas::screen(), Canvas::screen());
    let (x, y, cols, rows) = layout.window();
    Pen::for_screen(ctx).window(&mut bare, x, y, cols, rows, BOX_SET);
    screen.draw(ctx, &mut full);
    let ink = bare.diff_pixels(&full);
    let (left, top, right, bottom) = (x + 0x10, y + 0x10, x + cols * 16 - 0x10, y + rows * 16 - 0x18);
    let out: Vec<_> = ink.iter().filter(|p| p.0 < left || p.0 >= right || p.1 < top || p.1 >= bottom).collect();
    assert!(out.is_empty(), "{who}: {} pixels off the parchment, first {:?}", out.len(), out[0]);

    // The rolls' edge lines are row 14 of the window and row 0 of its last cell.
    let (first, last) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
    let (above, below) = (first - y - 15, y + rows * 16 - 16 - last - 1);
    assert!(above == below && (9..=16).contains(&above), "{who}: {above} over the heading, {below} under the list");

    let list = layout.list().y;
    assert!(ink.iter().all(|p| !(list - 8..list).contains(&p.1)), "{who}: text within 8 of the list at y {list}");
    assert!(full.pixels.iter().all(|&p| p != font::HIGHLIGHT), "{who}: red ink");

    let inked = |r: Rect| ink.iter().filter(|p| r.contains(p.0, p.1)).count();
    assert!(inked(Rect::new(left, top, 200, 0x24)) > 300, "{who}: no heading");
    let names = layout.names_box();
    let (text_y, step) = names.map_or((layout.text_y(), Pen::for_screen(ctx).line_step()), |b| (b.y + 8, 20));
    for i in 0..lines {
        let row = Rect::new(left + 0x10, text_y + i * step, 0x120, 16);
        assert!(inked(row) > 60, "{who}: line {i} of the text is not drawn");
    }
    if let Some(b) = names {
        assert!(inked(Rect::new(b.x + b.w - 8, b.y + 1, 7, b.h - 2)) == 0, "{who}: a name meets the box's edge");
        assert!(inked(Rect::new(b.x, b.y, b.w, 1)) as i32 > b.w / 2, "{who}: the names have no box");
    }
    for r in layout.rects() {
        assert!(inked(Rect::new(r.x, r.y, 80, r.h)) > 100, "{who}: no label at y {}", r.y);
        assert!(inked(Rect::new(r.x + r.w - 40, r.y, 32, r.h)) > 100, "{who}: no arrow at y {}", r.y);
    }
}

/// Ablations in `choice_box.rs`: `spare / 2` 0 (one gap is larger than the other); `COLS` 0x10 (the words cross the edge); `GAP` 0 (the list
/// meets the text); `EDGE` -16 (the list meets the bottom roll); in `draw`, the `heading`, the text's
/// `body`, the row's `body` or the `system_frame` call
/// dropped, or its ink `HIGHLIGHT`.
#[test]
fn the_leave_box_keeps_its_words_and_list_apart_and_on_the_parchment() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for hosting in [false, true] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        let ctx = Ctx { game: &mut game, assets: &assets };
        let layout = LeaveScreen::layout(&ctx);
        keeps_its_words_and_list_apart(&mut LeaveScreen::new(), &ctx, &layout, 1, &format!("hosting {hosting}"));
    }
}

/// C468. Ablation: `BARE_DY` `TEXT_DY` in `choice_box.rs` (a hole between the heading and the list).
#[test]
fn the_exit_box_is_as_even_with_no_text() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = Game::new(1);
    let ctx = Ctx { game: &mut game, assets: &assets };
    let mut exit = ExitMenuScreen::default();
    let layout = exit.layout(&ctx);
    keeps_its_words_and_list_apart(&mut exit, &ctx, &layout, 0, "exit");
    assert_eq!((layout.window(), layout.list().y), ((0x40, 0x70, 0x16, 15), 0x70 + 0x39), "C468's box");
}

/// Ablation: `LABEL_DX` 0x90 in `choice_box.rs` (a label meets its arrow).
#[test]
fn every_label_stops_short_of_its_arrow() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for hosting in [false, true] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        let ctx = Ctx { game: &mut game, assets: &assets };
        let pen = Pen::for_screen(&ctx);
        let arrow = LeaveScreen::rects(&ctx)[0].w - 40;
        let stopped = [net_halt::CONTINUE, net_halt::LEAVE, net_halt::ROOM, net_wait::COMPUTER];
        for label in LeaveScreen::CHOICES.iter().map(|c| c.label()).chain(stopped) {
            let w = pen.width_in(l2_game::shell::Face::Body, label);
            assert!(w + 8 <= arrow, "{label}: {w} px, arrow at {arrow}");
        }
    }
}

/// C359: in every box the rows are as far from the frame above as below, and no key answers one.
/// Ablations in `choice_box.rs`: `ROW_DY` 0; `NAME_DY` 0; a `KeyDown(Key::Enter)` in `answer`.
#[test]
fn the_rows_sit_midway_in_their_frame_and_take_no_key() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for (kind, hosting) in [(0, true), (0, false), (1, true), (1, false), (2, true)] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        (game.net.waiting, game.net.halted) = (vec!["Matilda".into()], Some("Richard ended the game.".into()));
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let (mut screen, layout): (Box<dyn Screen>, _) = match kind {
            0 => (Box::new(LeaveScreen::new()), LeaveScreen::layout(&ctx)),
            1 => (Box::new(NetWaitScreen::new()), NetWaitScreen::layout(&ctx)),
            _ => (Box::new(NetHaltScreen::new()), NetHaltScreen::layout(&ctx)),
        };
        let who = format!("{}, hosting {hosting}", screen.title(&ctx));
        let mut c = Canvas::screen();
        screen.draw(&ctx, &mut c);
        // Parchment is 0x14..=0x1F; the two columns inside the frame's own lines are left out.
        let gaps = |b: Rect| {
            let inked = |y: i32| (b.x + 2..b.x + b.w - 2).any(|x| !matches!(c.pixels[y as usize * c.width + x as usize], 0x14..=0x1F));
            let ys: Vec<i32> = (b.y + 1..b.y + b.h - 1).filter(|&y| inked(y)).collect();
            (ys[0] - b.y - 1, b.y + b.h - 2 - ys[ys.len() - 1])
        };
        let (above, below) = gaps(layout.list());
        assert_eq!(above, below, "{who}: above and below the rows");
        if let Some((above, below)) = layout.names_box().map(gaps) {
            assert!((above - below).abs() <= 2, "{who}: {above} above the name, {below} below");
        }
        for key in [Key::Down, Key::Up, Key::Enter] {
            assert_eq!(screen.handle(Event::KeyDown(key), &mut ctx), Transition::Stay, "{who}: {key:?}");
        }
        assert!(ctx.game.leaving.is_none() && ctx.game.net.after_halt.is_none() && !ctx.game.net.computer_plays, "{who}: a key answered");
    }
}

/// #728: two realms handed over at once each have a line, and the scroll fits them evenly.
/// Ablations in `net/status.rs`: `taken` cleared before the `push` in `ToComputer::run`; the `lines()` split; `TEXT_DY` 16; `fit` `cols`.
#[test]
fn the_takeover_line_sits_midway_in_its_scroll() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for two in [false, true] {
        let mut game = Game::new(1);
        for (r, shield, who) in [(2, 5, "Maximilian Woods"), (3, 2, "Ann")].into_iter().take(1 + usize::from(two)) {
            let realm = &mut game.kingdom.realms[r as usize];
            (realm.in_play, realm.is_human, realm.shield_index) = (true, true, shield);
            game.player_names[r as usize] = l2_game::text::PlayerName::new(who);
            game.seats.push((l2_net::PlayerSlot::new(r), r));
        }
        game.multiplayer = true;
        for r in [2, 3].into_iter().take(1 + usize::from(two)) {
            game.issue(l2_game::command::ToComputer { realm: r });
        }
        l2_game::net::tell_who_took(&mut game, &assets);
        let said = game.net.notice.clone().expect("a line").0;
        let want = ["The Countess now plays Maximilian Woods's realm.", "The Knight now plays Ann's realm."];
        assert_eq!(said, want[..1 + usize::from(two)].join("\n"));

        let ctx = Ctx { game: &mut game, assets: &assets };
        let mut full = Canvas::screen();
        l2_game::net::draw_status(&ctx, &mut full, 0);
        let drawn = Canvas::screen().diff_pixels(&full);
        let side = |f: fn(&(i32, i32)) -> i32| (drawn.iter().map(f).min().unwrap(), drawn.iter().map(f).max().unwrap() + 1);
        let ((x0, x1), (y0, y1)) = (side(|p| p.0), side(|p| p.1));
        let mut bare = Canvas::screen();
        Pen::for_screen(&ctx).window(&mut bare, x0, y0, (x1 - x0 + 15) / 16, (y1 - y0 + 15) / 16, BOX_SET);
        let ink = bare.diff_pixels(&full);
        let end = |f: fn(&(i32, i32)) -> i32| (ink.iter().map(f).min().unwrap(), ink.iter().map(f).max().unwrap() + 1);
        let ((l, r), (t, b)) = (end(|p| p.0), end(|p| p.1));
        let pen = Pen::for_screen(&ctx);
        let wide = said.lines().flat_map(|s| pen.wrap(s, 288)).map(|s| pen.width_in(l2_game::shell::Face::Body, &s)).max().unwrap();
        assert!((wide - (r - l)).abs() <= 3, "two {two}: {} px of text, {wide} a line for each realm", r - l);
        // The rolls' edge lines, as above.
        let (above, below) = (t - y0 - 15, y1 - 16 - b);
        assert!((above - below).abs() <= 1 && (8..=12).contains(&above), "two {two}: {above} above, {below} below");
        assert!(((l - x0) - (x1 - r)).abs() <= 3, "two {two}: {} left, {} right", l - x0, x1 - r);
    }
}
