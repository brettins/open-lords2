//! #513, C359.

use crate::leave_box::keeps_its_words_and_list_apart;
use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::net_wait::NetWaitScreen;
use l2_game::shell::Pen;
use l2_game::text::{NAME_MAX_PIXELS, NAME_MAX_TYPED};
use l2_view::Canvas;

/// 15 and 16 characters; the name field takes 0x10 (`Edit_Begin(…, 0x10, 0xC0, …)`).
pub const LONG: [&str; 4] = ["Maximilian Woods", "Lady Gwendolyn W", "Bartholomew Wynn", "William Mowbray"];

/// C386: Down picks the first choice; the box opens with none.
fn picked(ctx: &mut Ctx) -> NetWaitScreen {
    let mut screen = NetWaitScreen::new();
    screen.handle(Event::KeyDown(Key::Down), ctx);
    screen
}

fn some(n: usize) -> Vec<String> {
    LONG[..n].iter().map(|s| s.to_string()).collect()
}

/// Ablations: `text_h` 0 in `choice_box.rs` (the list covers the names); the names put back in
/// `NetWaitScreen::heading` (they run off the parchment); `Y` 0xF0 in `choice_box.rs` (the box
/// passes y 480); `.chain(&ctx.game.net.quiet)` dropped in `NetWaitScreen::names`;
/// `inset(canvas, b)` or
/// `player_name` dropped, or `down` 0, in `ChoiceBox::draw` (the names print over each other).
#[test]
fn the_wait_box_holds_every_name_on_the_parchment() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut bare = Game::new(1);
    let ctx = Ctx { game: &mut bare, assets: &assets };
    let pen = l2_game::shell::Pen::for_screen(&ctx);
    for name in LONG {
        assert!(name.len() <= NAME_MAX_TYPED && pen.body_width(name) <= NAME_MAX_PIXELS, "{name}");
    }
    for hosting in [false, true] {
        for away in 1..=4 {
            for lost in 0..=away {
                let mut game = Game::new(1);
                (game.net.lockstep, game.net.hosting) = (true, hosting);
                (game.net.waiting, game.net.quiet) = (some(lost), some(away)[lost..].to_vec());
                let mut ctx = Ctx { game: &mut game, assets: &assets };
                let layout = NetWaitScreen::layout(&ctx);
                let who = format!("hosting {hosting}, {lost} of {away} lost");
                keeps_its_words_and_list_apart(&mut picked(&mut ctx), &ctx, &layout, away as i32, &who);
                let (_, y, _, rows) = layout.window();
                assert!(y + rows * 16 <= 480, "{who}: the box ends at {}", y + rows * 16);
                assert_eq!(NetWaitScreen::names(&ctx), some(away), "{who}");
            }
        }
    }
}

/// The wire carries 32 characters of a name, twice the lobby field's.
/// Ablation: the `while` in `Pen::player_name`.
#[test]
fn a_name_longer_than_the_field_is_cut_at_the_box() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = Game::new(1);
    game.net.waiting = vec!["W".repeat(32)];
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let layout = NetWaitScreen::layout(&ctx);
    keeps_its_words_and_list_apart(&mut picked(&mut ctx), &ctx, &layout, 1, "a long name");
}

/// Code page 437's 0x82, an e with an accent, is blank in `Fnt_8.pl8`; `_` has no glyph and measures 0.
/// Ablations in `Pen::player_name`: the face always `Eight`; the `4 *` term.
#[test]
fn a_name_shows_every_letter_and_stays_inside_the_box() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let ctx = Ctx { game: &mut Game::new(1), assets: &assets };
    let ink = |s: &str, width: i32| {
        let mut c = Canvas::screen();
        Pen::for_screen(&ctx).player_name(&mut c, 0, 0, s, width, 1);
        (0..c.pixels.len()).filter(|&i| c.pixels[i] != 0).map(|i| i % 640).collect::<Vec<_>>()
    };
    assert!(ink("\u{82}", 200).len() > 8, "an e with an accent is blank");
    let long = ink(&"_W".repeat(16), 100);
    assert!(!long.is_empty() && long.iter().all(|&x| x < 100), "drawn to {:?}", long.iter().max());
}
