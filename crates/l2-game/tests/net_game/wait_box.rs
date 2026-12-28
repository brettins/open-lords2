//! #513, C359.

use crate::leave_box::keeps_its_words_and_list_apart;
use crate::seats::assets;
use l2_game::game::Game;
use l2_game::screen::Ctx;
use l2_game::screens::net_wait::NetWaitScreen;
use l2_game::text::{NAME_MAX_PIXELS, NAME_MAX_TYPED};

/// 15 and 16 characters; the name field takes 0x10 (`Edit_Begin(…, 0x10, 0xC0, …)`).
const LONG: [&str; 4] = ["Maximilian Woods", "Lady Gwendolyn W", "Bartholomew Wynn", "William Mowbray"];

fn some(n: usize) -> Vec<String> {
    LONG[..n].iter().map(|s| s.to_string()).collect()
}

/// Ablations: `more` 0 in `ChoiceBox::new` (the list covers the text); the names put back in
/// `NetWaitScreen::heading` (they run off the parchment); `Y` 0xD0 in `choice_box.rs` (the box
/// passes y 480); `names(&net.quiet)` dropped in `NetWaitScreen::text`.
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
        for away in 1..=if hosting { 4 } else { 3 } {
            for lost in 0..=away {
                let mut game = Game::new(1);
                (game.net.lockstep, game.net.hosting) = (true, hosting);
                (game.net.waiting, game.net.quiet) = (some(lost), some(away)[lost..].to_vec());
                let ctx = Ctx { game: &mut game, assets: &assets };
                let layout = NetWaitScreen::layout(&ctx);
                let who = format!("hosting {hosting}, {lost} of {away} lost");
                keeps_its_words_and_list_apart(&mut NetWaitScreen::new(), &ctx, &layout, &who);
                let (_, y, _, rows) = layout.window();
                assert!(y + rows * 16 <= 480, "{who}: the box ends at {}", y + rows * 16);
                let said = NetWaitScreen::text(&ctx);
                assert!(some(away).iter().all(|n| said.contains(n.as_str())), "{who}: {said}");
            }
        }
    }
}

/// Ablation: `join(", ")` made `join(" and ")` in `net_wait::names`.
#[test]
fn three_names_are_a_list() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = Game::new(1);
    game.net.waiting = ["Matilda", "John", "Maud"].map(String::from).to_vec();
    let ctx = Ctx { game: &mut game, assets: &assets };
    let said = NetWaitScreen::text(&ctx);
    assert!(said.starts_with("Matilda, John and Maud lost the connection."), "{said}");
}
