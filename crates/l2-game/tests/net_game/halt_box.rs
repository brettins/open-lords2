//! The owner's dropped game (2026-10-11): the stopped box could not be closed and
//! nothing under it answered. A real pair, the host ends the game (C260), and the
//! joiner's screens are driven as a player drives them.

use crate::kit;
use crate::leave_box::keeps_its_words_and_list_apart;
use crate::live_tcp::{pair, Peer};
use crate::seats::assets;
use l2_game::input::{Event, Key};
use l2_game::net::{continue_alone, AfterHalt};
use l2_game::screen::{Ctx, Machine, Screen, ScreenId};
use l2_game::screens::leave::LeaveScreen;
use l2_game::screens::net_halt::NetHaltScreen;
use l2_game::screens::setup::SetupPage;
use l2_game::game::Game;
use l2_view::Canvas;

fn halted() -> Option<Peer> {
    let mut peers = pair()?;
    for _ in 0..60 {
        peers.iter_mut().for_each(|p| p.live.pump(&mut p.game));
    }
    peers[0].live.leave();
    let [_, mut a] = peers;
    for _ in 0..2_000 {
        a.live.pump(&mut a.game);
        if a.game.net.halted.is_some() {
            return Some(a);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the survivor never halted");
}

/// Ablations: the `NetHalt` push in `Machine::update`; `Transition::Stay` for a
/// click outside the buttons; `continue_alone`'s `Link::default()`.
#[test]
fn the_stopped_box_takes_every_click_and_continue_alone_keeps_the_game_running() {
    kit::big_stack(stopped_box);
}

fn stopped_box() {
    let Some(mut a) = halted() else { l2_testkit::skip!("no install") };
    let assets = assets().unwrap();
    let mut m = Machine::new(ScreenId::Campaign);
    let mut ctx = Ctx { game: &mut a.game, assets: &assets };
    m.update(&mut ctx);
    assert_eq!(m.top_id(), Some(ScreenId::NetHalt), "the halt opens the box");
    let said = ctx.game.net.halted.clone().unwrap();
    assert_eq!(said, "Richard ended the game.");

    let mut canvas = Canvas::screen();
    m.draw(&ctx, &mut canvas);
    let [alone, leave] = NetHaltScreen::buttons(&ctx);
    assert!(leave.y + leave.h <= 480 && alone.y + alone.h < leave.y, "{alone:?} {leave:?}");

    let stack = m.ids();
    for e in [Event::Click { x: 30, y: 8 }, Event::Click { x: 600, y: 300 }, Event::KeyDown(Key::Escape)] {
        m.handle(e, &mut ctx);
        m.update(&mut ctx);
        assert_eq!(m.ids(), stack, "{e:?} reached under the box");
    }

    m.handle(Event::Click { x: alone.x + 4, y: alone.y + 4 }, &mut ctx);
    assert_eq!(ctx.game.net.after_halt, Some(AfterHalt::Alone));
    assert!(!m.ids().contains(&ScreenId::NetHalt));
    continue_alone(ctx.game);
    assert!(!ctx.game.net.lockstep && ctx.game.net.halted.is_none() && !ctx.game.multiplayer);

    // The screen the stopped world had opened under the box (a battle prompt here) now
    // answers as in any single-player game.
    let top = m.top_id();
    for _ in 0..200 {
        m.update(&mut ctx);
    }
    assert!(!m.ids().contains(&ScreenId::NetHalt), "the box came back");
    assert_eq!(m.top_id(), top, "something replaced the screen the player was answering");
}

/// mp-seat-polish (3): after the host's *Save, then end*, with a tip up, the room (C342), then the
/// title, options and load pages present in their own palettes on every frame. Ablations: `SetupScreen::palette`
/// returning `None` (the campaign palette, as the one 2026-10-12 shot showed);
/// `tips.unhost()` in `leave::to_front_end` (a tip host over the title takes every click).
#[test]
fn the_front_end_after_the_hosts_end_presents_in_its_own_palette() {
    kit::big_stack(front_end_palette);
}

fn front_end_palette() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("palette");
    let (mut seats, _) = kit::game(&assets, 2);
    let mut m = Machine::new(ScreenId::Campaign);
    let frame = |seats: &mut Vec<kit::Seat>, m: &mut Machine, e: Option<Event>| {
        kit::run(seats, &assets, 1);
        let mut ctx = Ctx { game: &mut seats[0].game, assets: &assets };
        if let Some(e) = e {
            m.handle(e, &mut ctx);
        }
        m.update(&mut ctx);
        m.ids()
    };
    while !seats[0].game.tips.hosting() {
        frame(&mut seats, &mut m, None);
    }
    m.push(ScreenId::Leave);
    let end = LeaveScreen::rects(&Ctx { game: &mut seats[0].game, assets: &assets })[0];
    let mut seen = Vec::new();
    let click = |x, y| Event::Click { x, y };
    for (e, palette) in [
        (click(end.x + 4, end.y + 4), "Custom.256"),
        (Event::KeyDown(Key::Escape), "Gateway.256"),
        (click(320, 103), "Gateway.256"),
        (click(320, 138), "Gateway.256"),
    ] {
        frame(&mut seats, &mut m, Some(e));
        for _ in 0..60 {
            let ids = frame(&mut seats, &mut m, None);
            let shown = (m.palette_name(), m.live_palette().is_some(), m.fade());
            assert_eq!(shown, (Some(palette), false, None), "{ids:?}");
            seen.push(ids);
        }
    }
    assert_eq!(seen.last().unwrap(), &vec![ScreenId::Setup(SetupPage::Load)]);
}

/// C342: a host that ended the game is in the room; one that is lost has none. Ablations: the
/// `net.room` arm in `answer`; `game.net.room = true` in `Live::report`.
#[test]
fn the_stopped_boxs_way_out_is_the_room_when_the_host_ended_the_game_else_the_title() {
    kit::big_stack(way_out);
}

fn way_out() {
    let Some(mut a) = halted() else { l2_testkit::skip!("no install") };
    let assets = assets().unwrap();
    let title = ScreenId::Setup(SetupPage::Title);
    assert!(a.game.net.room, "the host said Ended");
    for (room, want) in [(false, vec![title]), (true, vec![title, ScreenId::Lobby])] {
        a.game.net.room = room;
        a.game.net.after_halt = None;
        let mut m = Machine::new(ScreenId::Campaign);
        let mut ctx = Ctx { game: &mut a.game, assets: &assets };
        m.update(&mut ctx);
        let [_, out] = NetHaltScreen::buttons(&ctx);
        m.handle(Event::Click { x: out.x + 4, y: out.y + 4 }, &mut ctx);
        assert_eq!(ctx.game.net.after_halt, Some(AfterHalt::Leave));
        assert_eq!(m.ids(), want);
    }
}

/// Reasons from `words::ended`, `words::no_seat` and `Live::report`, one with a 16-character name (`NAME_MAX_TYPED`).
/// Ablations: `NetHaltScreen::draw`'s `HEADING` as `""`; `halted` not read in `layout`; `selected` as 1 in `draw`;
/// the `Pointer` arm.
#[test]
fn the_stopped_box_holds_a_long_reason_on_the_parchment() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for (why, lines) in [
        ("Richard ended the game.", 1),
        ("The connection to Bartholomew Wynn's game was lost.", 2),
        ("That game went on without you: the computer plays your realm now.", 2),
        ("The connection to the other players failed (a packet from player 3 repeats a command's sequence number).", 3),
    ] {
        let mut game = Game::new(1);
        game.net.halted = Some(why.into());
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let (layout, mut s) = (NetHaltScreen::layout(&ctx), NetHaltScreen::new());
        keeps_its_words_and_list_apart(&mut s, &ctx, &layout, lines, why);
        let (_, y, _, rows) = layout.window();
        assert!(y + rows * 16 <= 480, "{why}: the box ends at {}", y + rows * 16);

        let draw = |s: &mut NetHaltScreen, ctx: &Ctx| {
            let mut c = Canvas::screen();
            s.draw(ctx, &mut c);
            c
        };
        let first = draw(&mut s, &ctx);
        let [_, out] = NetHaltScreen::buttons(&ctx);
        s.handle(Event::Pointer { x: out.x + 4, y: out.y + 4 }, &mut ctx);
        assert!(!first.diff_pixels(&draw(&mut s, &ctx)).is_empty(), "the outline does not follow the pointer");
    }
}
