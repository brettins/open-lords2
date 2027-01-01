//! #495, C257.

use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::{Event, Key, Rect};
use l2_game::screen::{Ctx, Screen, Transition};
use l2_game::screens::choice_box::{ChoiceBox, STEP};
use l2_game::screens::{diplomacy::MENU_FRAME, leave::LeaveScreen, net_halt::NetHaltScreen, net_wait::NetWaitScreen};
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

    let list = layout.list().y;
    assert!(ink.iter().all(|p| !(list - 8..list).contains(&p.1)), "{who}: text within 8 of the list at y {list}");
    assert!(full.pixels.iter().all(|&p| p != font::HIGHLIGHT), "{who}: red ink");

    let inked = |r: Rect| ink.iter().filter(|p| r.contains(p.0, p.1)).count();
    assert!(inked(Rect::new(left, top, 200, 0x1C)) > 300, "{who}: no heading");
    let names = layout.names_box();
    let (text_y, step) = names.map_or((y + 0x30, Pen::for_screen(ctx).line_step()), |b| (b.y + 8, 20));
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

/// Ablations in `choice_box.rs`: `COLS` 0x10 (the words cross the edge); `GAP` 0 (the list
/// meets the text); `FOOT` 0 (the list meets the bottom roll); in `draw`, the `heading`, the text's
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

/// Ablation: `LABEL_DX` 0x50 in `choice_box.rs` (the host's "Save, then end the game" meets its arrow).
#[test]
fn every_leave_label_stops_short_of_its_arrow() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for hosting in [false, true] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        let ctx = Ctx { game: &mut game, assets: &assets };
        let pen = Pen::for_screen(&ctx);
        for (c, r) in LeaveScreen::choices(&ctx).iter().zip(LeaveScreen::rects(&ctx)) {
            let w = pen.width_in(l2_game::shell::Face::Body, c.label());
            assert!(w + 8 <= r.w - 40, "{}: {w} px, arrow at {}", c.label(), r.w - 40);
        }
    }
}

/// C359: every row is a label and the diplomacy menu's arrow; the arrow keys move one, and the pointer puts it back.
/// Ablations in `choice_box.rs`: `STEP` 0 in `draw`; the `Pointer` arm of `Pick::answer`; `Pick` opening on `Some(0)`.
#[test]
fn no_row_is_marked_until_an_arrow_key_is_pressed() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    const ARROW_DX: i32 = 264;
    type Box = (std::boxed::Box<dyn Screen>, fn(&Ctx) -> ChoiceBox);
    let boxes: [Box; 3] = [
        (std::boxed::Box::new(LeaveScreen::new()), LeaveScreen::layout),
        (std::boxed::Box::new(NetWaitScreen::new()), NetWaitScreen::layout),
        (std::boxed::Box::new(NetHaltScreen::new()), NetHaltScreen::layout),
    ];
    for (mut screen, layout) in boxes {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, true);
        (game.net.waiting, game.net.halted) = (vec!["Matilda".into()], Some("Richard ended the game.".into()));
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let who = screen.title(&ctx);
        let rows = layout(&ctx).rects();
        // How far each row's arrow stands from its place.
        let arrows = |screen: &mut dyn Screen, ctx: &Ctx| {
            let mut c = Canvas::screen();
            screen.draw(ctx, &mut c);
            let step = |r: &Rect| {
                [0, STEP].into_iter().find(|by| {
                    let mut with = c.clone();
                    Pen::for_screen(ctx).system_frame(&mut with, MENU_FRAME, layout(ctx).list().x + ARROW_DX - by, r.y);
                    with.pixels == c.pixels
                })
            };
            rows.iter().map(step).collect::<Vec<_>>()
        };
        let plain = vec![Some(0); rows.len()];
        let on = |i: usize| (0..rows.len()).map(|k| Some(if k == i { STEP } else { 0 })).collect::<Vec<_>>();
        assert_eq!(arrows(&mut *screen, &ctx), plain, "{who}: as it opens");
        assert_eq!(screen.handle(Event::KeyDown(Key::Enter), &mut ctx), Transition::Stay, "{who}: Enter answers an unseen row");
        screen.handle(Event::KeyDown(Key::Down), &mut ctx);
        assert_eq!(arrows(&mut *screen, &ctx), on(0), "{who}: Down");
        screen.handle(Event::KeyDown(Key::Up), &mut ctx);
        assert_eq!(arrows(&mut *screen, &ctx), on(rows.len() - 1), "{who}: Up");
        screen.handle(Event::Pointer { x: rows[0].x + 4, y: rows[0].y + 4 }, &mut ctx);
        assert_eq!(arrows(&mut *screen, &ctx), plain, "{who}: the pointer marks a row");
        assert!(ctx.game.leaving.is_none() && ctx.game.net.after_halt.is_none() && !ctx.game.net.computer_plays, "{who}: answered");
    }
}
