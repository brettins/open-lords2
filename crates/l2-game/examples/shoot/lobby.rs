use crate::common::*;
use crate::{save_png, save_presented};
use l2_game::net::{Link, Phase};
use l2_net::{Player, PlayerSlot, Roster};

/// #300: the lobby's room as a joiner and as a host see it.
pub fn lobby_room() {
    let (mut game, assets) = world!();
    let seat = |i: u8, name: &str, ready| {
        Player { slot: PlayerSlot::new(i), name: name.into(), ready, is_host: i == 0, shield: i + 1, realm: 0 }
    };
    let players = vec![seat(0, "Richard", true), seat(1, "Matilda", false), seat(2, "Edmund", true)];
    for (name, me, code) in [("lobby_host", 0, Some("K7M2QX".to_string())), ("lobby_joiner", 1, None)] {
        let roster = Roster { players: players.clone(), ..Roster::default() };
        let me = Some(PlayerSlot::new(me));
        game.net = Link { phase: Phase::Lobby, hosting: code.is_some(), roster, me, code, ..Link::default() };
        let mut screen = l2_game::screens::lobby::LobbyScreen::new();
        screen.update(&mut Ctx { game: &mut game, assets: &assets });
        let canvas = draw(&mut screen, &mut game, &assets);
        save_png(&canvas, &assets, name);
    }
    let (fw, mut wide) = (1138usize, assets);
    wide.frame_w = fw as i32;
    let mut m = Machine::new(ScreenId::Lobby);
    m.update(&mut Ctx { game: &mut game, assets: &wide });
    let mut canvas = Canvas::new(fw, 480);
    m.draw(&Ctx { game: &mut game, assets: &wide }, &mut canvas);
    save_presented(&m, &canvas, &wide, &format!("lobby_joiner_wide_{fw}"));
}
