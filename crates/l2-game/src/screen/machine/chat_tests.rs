//! C386: the chat line's keys, `Chat_Toggle` (`0x0043600C`) and `Chat_Close` (`0x004360F2`).

use crate::game::{Assets, Game};
use crate::input::{Event, Key};
use crate::net::chat::{Line, HEARD_LIFE, TYPING_LIFE};
use crate::screen::{Ctx, Machine, ScreenId};

const ENTER: Event = Event::KeyDown(Key::Enter);

struct Desk {
    m: Machine,
    game: Game,
    assets: Assets,
}

impl Desk {
    fn new(root: ScreenId) -> Desk {
        let mut game = Game::new(1);
        game.net.lockstep = true;
        Desk { m: Machine::new(root), game, assets: Assets::placeholder() }
    }
    fn send(&mut self, e: Event) {
        self.m.handle(e, &mut Ctx { game: &mut self.game, assets: &self.assets });
    }
    fn text(&mut self, s: &str) {
        for c in s.chars() {
            self.send(Event::KeyDown(Key::letter(c)));
            self.send(Event::Text(c));
        }
    }
    fn typing(&self) -> Option<String> {
        self.game.net.chat.typing.as_ref().map(|f| f.text())
    }
    fn heard(&mut self) {
        self.game.net.chat.hear(Line { name: "Matilda".into(), shield: 2, text: "Hello".into() });
    }
}

/// Ablations: `net.lockstep` in `chat_has_keys`; `self.send` in `toggle`; the blank test in `Talk::send`.
#[test]
fn enter_opens_the_line_and_sends_it_in_a_network_game_only() {
    let mut d = Desk::new(ScreenId::Campaign);
    d.text("w");
    assert_eq!(d.typing(), None, "no line until Enter");
    d.send(ENTER);
    d.send(Event::Text('\r'));
    d.text("Hello, W");
    assert_eq!(d.typing().as_deref(), Some("Hello, W"));
    d.send(ENTER);
    assert_eq!((d.typing(), d.game.net.chat.is_up()), (None, false), "closed");
    assert_eq!(d.game.net.chat.say, ["Hello, W"]);
    d.send(ENTER);
    d.send(ENTER);
    assert_eq!(d.game.net.chat.say.len(), 1, "a blank line is not sent");
    d.game.net.lockstep = false;
    d.send(ENTER);
    assert_eq!(d.typing(), None, "g_multiplayer == 0");
}

/// Ablation: `!self.chat_typing(game)` in `scroll_dir`; the `None` arm of `toggle` when a line was heard.
#[test]
fn w_scrolls_the_map_under_a_line_heard_and_types_once_enter_answers_it() {
    let mut d = Desk::new(ScreenId::Campaign);
    d.game.prefs.wasd_pan = true;
    d.m.hold_pan_key('w', true);
    d.heard();
    assert!(d.m.scroll_dir(&d.game, 640).is_some(), "a line heard leaves W to the map");
    d.send(ENTER);
    assert!(d.game.net.chat.heard.is_some(), "the line being answered stays");
    assert_eq!(d.m.scroll_dir(&d.game, 640), None);
    d.send(Event::KeyDown(Key::End));
    assert!(d.m.scroll_dir(&d.game, 640).is_some() && !d.game.net.chat.is_up(), "VK_END: Chat_Close");
}

/// Ablation: `is_map` in `chat_has_keys`.
#[test]
fn a_box_over_the_map_takes_the_keys_and_escape_still_opens_the_leave_box() {
    let mut d = Desk::new(ScreenId::Court);
    d.send(ENTER);
    assert_eq!(d.typing(), None, "g_screenId is neither 0 nor 0x29");
    let mut d = Desk::new(ScreenId::Campaign);
    d.send(ENTER);
    d.text("Wait");
    d.send(Event::KeyDown(Key::Escape));
    assert_eq!(d.m.top_id(), Some(ScreenId::Leave));
    d.text("x");
    assert_eq!(d.typing().as_deref(), Some("Wait"), "the box has the keyboard");
}

/// Ablations: `!opens` in `chat_event`; its `typing.is_none()` (the open line loses its keys).
#[test]
fn enter_opens_no_line_while_an_army_is_picked_up() {
    let mut d = Desk::new(ScreenId::Campaign);
    let army = l2_kingdom::unit::Unit::new(l2_kingdom::UnitKind::Army, 1, 10, 10);
    d.game.begin_move_order = d.game.kingdom.campaign.units.spawn(army);
    d.m.update(&mut Ctx { game: &mut d.game, assets: &d.assets });
    assert_eq!(d.m.top_screen_byte(&d.game), Some(0x10));
    d.send(ENTER);
    assert_eq!(d.typing(), None, "g_screenId is 0x10");
    d.game.net.chat.typing = Some(crate::net::chat::game_field());
    d.game.net.chat.left = TYPING_LIFE;
    d.game.prefs.wasd_pan = true;
    d.m.hold_pan_key('w', true);
    assert_eq!(d.m.scroll_dir(&d.game, 640), None, "W is a letter");
    d.text("w");
    d.send(ENTER);
    assert_eq!(d.game.net.chat.say, ["w"], "an open line sends on 0x10 too");
}

/// The waiting box opens in mid-line, and its choices leave the game or give a realm away.
/// Ablations: `NetWait` and `NetHalt` in `chat_has_keys`; `typing.is_none()` in `chat_frame`; `selected` as `Some(0)` in `NetWaitScreen::new`.
#[test]
fn a_box_that_opens_by_itself_does_not_take_the_enter_of_a_line_being_typed() {
    for over in [ScreenId::NetWait, ScreenId::NetHalt] {
        let mut d = Desk::new(ScreenId::Campaign);
        d.send(ENTER);
        d.text("Wai");
        if over == ScreenId::NetWait {
            d.game.net.waiting = vec!["Matilda".into()];
        } else {
            d.game.net.halted = Some("Matilda left.".into());
        }
        [1, 2].iter().for_each(|&r| d.game.kingdom.realms[r].in_play = true);
        d.m.keep_halt_on_top(&d.game);
        d.m.chat_frame(&mut d.game);
        assert_eq!(d.m.top_id(), Some(over));
        d.text("t");
        d.send(ENTER);
        assert_eq!((d.game.net.chat.say.clone(), d.typing()), (vec!["Wait".to_string()], None), "{over:?}");
        assert!(d.game.net.requests.is_empty() && d.game.leaving.is_none() && d.game.net.after_halt.is_none());
        assert_eq!(d.m.top_id(), Some(over), "still there to answer");
        if over == ScreenId::NetWait {
            d.game.net.hosting = true;
            d.send(ENTER);
            assert!(!d.game.net.computer_plays, "no choice picked yet");
            d.send(Event::KeyDown(Key::Down));
            d.send(ENTER);
            assert!(d.game.net.computer_plays, "the first, once picked");
        }
    }
}

/// Ablation: the `Key::End` arm in `chat_event`.
#[test]
fn end_closes_the_chat_under_a_box_too() {
    let mut d = Desk::new(ScreenId::Court);
    d.heard();
    d.send(Event::KeyDown(Key::End));
    assert!(!d.game.net.chat.is_up(), "VK_END is Chat_Close on every screen");
}

/// Ablations: `self.left -= 1`; `self.left = TYPING_LIFE` on a character; `chat_hushed` in `chat_frame`, and its `MenuBar`.
#[test]
fn the_line_goes_after_its_frames_and_waits_out_the_armoury() {
    let mut d = Desk::new(ScreenId::Campaign);
    let frames = |d: &mut Desk, n: u32| (0..n).for_each(|_| d.m.chat_frame(&mut d.game));
    d.heard();
    frames(&mut d, HEARD_LIFE - 1);
    assert!(d.game.net.chat.is_up());
    frames(&mut d, 1);
    assert!(d.game.net.chat.heard.is_none() && !d.game.net.chat.is_up());
    d.send(ENTER);
    frames(&mut d, 4000);
    d.text("a");
    assert_eq!(d.game.net.chat.left, TYPING_LIFE);
    d.game.net.chat.close();
    for (over, why) in [(ScreenId::Armoury(1), "0x0A"), (ScreenId::MenuBar(0), "a menu opens where the lines are")] {
        let mut d = Desk::new(over);
        d.heard();
        frames(&mut d, HEARD_LIFE * 2);
        assert_eq!(d.game.net.chat.left, HEARD_LIFE, "{why}");
    }
}

/// Ablations: `under` in `net::status`'s notice and in its `wait_glyph`.
#[test]
fn a_notice_and_the_wait_glyph_go_under_the_chat_lines() {
    let mut d = Desk::new(ScreenId::Campaign);
    let row = |d: &mut Desk| {
        let mut c = l2_view::Canvas::screen();
        d.m.draw(&Ctx { game: &mut d.game, assets: &d.assets }, &mut c);
        c.pixels[640 * 0x18..640 * 0x38].to_vec()
    };
    d.heard();
    let plain = row(&mut d);
    d.game.net.notice = Some(("Resynced with the host.".into(), 5));
    d.game.net.stalled = true;
    assert!(row(&mut d) == plain, "drawn over the chat line");
    d.game.net.chat.close();
    assert!(row(&mut d) != plain, "back in its own place");
}

/// Ablation: `own` in `draw_chat`.
#[test]
fn the_typed_line_starts_with_this_seats_shield() {
    let mut d = Desk::new(ScreenId::Campaign);
    let player = |slot: u8, shield| l2_net::Player {
        slot: l2_net::PlayerSlot::new(slot), name: "P".into(), ready: true, is_host: slot == 0, shield, realm: slot,
    };
    d.game.net.roster = l2_net::Roster { players: vec![player(0, 4), player(1, 3)], ..Default::default() };
    d.game.net.me = Some(l2_net::PlayerSlot::new(1));
    d.send(ENTER);
    let mut c = l2_view::Canvas::screen();
    d.m.draw(&Ctx { game: &mut d.game, assets: &d.assets }, &mut c);
    // The second row's swatch, inside its rim.
    assert_eq!(Some(c.at(12, 0x18 + 0x10 + 7)), l2_view::chrome::realm_pen(3));
}
