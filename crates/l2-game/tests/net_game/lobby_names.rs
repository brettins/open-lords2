//! #389, #238: a padded name is shown without its spaces; a click on a saved-realm row works before the room is drawn.

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::net::{Link, Phase, Request};
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::lobby::{blocker, heading, settings_lines, waiting_for, LobbyScreen};
use l2_game::text::DEFAULT_PLAYER_NAME;
use l2_game::Game;
use l2_net::{Player, PlayerSlot, Roster, SavedRealm};

fn player(slot: u8, name: &str, is_host: bool, ready: bool) -> Player {
    Player { slot: PlayerSlot::new(slot), name: name.into(), ready, is_host, shield: slot + 1, realm: 0 }
}

fn room(hosting: bool, me: u8, players: Vec<Player>) -> Game {
    let mut game = Game::new(1);
    game.net = Link {
        phase: Phase::Lobby,
        hosting,
        roster: Roster { players, ..Roster::default() },
        me: Some(PlayerSlot::new(me)),
        ..Link::default()
    };
    game
}

/// Red on ablation of `shown_name` in `host_name`: the heading and settings line keep the padding.
#[test]
fn a_joiner_reads_the_hosts_default_name_without_its_padding() {
    let game = room(false, 1, vec![player(0, DEFAULT_PLAYER_NAME, true, true), player(1, "Player2", false, false)]);
    assert_eq!(heading(&game.net, false), "Player1's game");
    let lines = settings_lines(&game.net).expect("a joiner reads the host's settings");
    assert_eq!(lines[0], "Player1's settings:");
}

/// Red on ablation of `shown_name` in `waiting_for` or in `blocker`.
#[test]
fn the_start_caption_names_a_padded_seat_without_its_padding() {
    let mut game = room(true, 0, vec![player(0, "Richard", true, true), player(1, "Bob            ", false, false)]);
    assert_eq!(waiting_for(&game.net).as_deref(), Some("Bob"));
    game.net.roster.players[1].ready = true;
    game.net.roster.players[0].realm = 1;
    game.net.roster.saved = vec![SavedRealm { realm: 3, name: "Baron".into(), shield: 3, owner: [0; 16] }];
    assert_eq!(blocker(&game.net).as_deref(), Some("Choose a realm for Bob"));
}

/// #238. Red on ablation of `roster_top`'s use in `handle`'s click arm (the click reads a top of 0).
#[test]
fn a_click_on_a_saved_realm_before_the_room_is_drawn_picks_that_row() {
    let assets = Assets::placeholder();
    let mut players = vec![player(0, "Richard", true, true), player(1, "John", false, true)];
    players[0].realm = 1;
    let mut game = room(true, 0, players);
    let realm = |realm, name: &str| SavedRealm { realm, name: name.into(), shield: realm, owner: [0; 16] };
    game.net.roster.saved = vec![realm(1, "Richard"), realm(3, "Baron")];
    let mut fresh = LobbyScreen::new();
    fresh.update(&mut Ctx { game: &mut game, assets: &assets });
    let top = fresh.roster_top(&Ctx { game: &mut game, assets: &assets });
    fresh.handle(Event::Click { x: 0x90, y: top + 22 + 5 }, &mut Ctx { game: &mut game, assets: &assets });
    let john = Request::Assign { slot: PlayerSlot::new(1), realm: 3 };
    assert_eq!(game.net.requests, vec![john]);
}

/// Red on ablation of `shown_name` in `turned_away`: the host's refusal line keeps the padding.
#[test]
fn the_refusal_line_names_a_default_named_joiner_without_its_padding() {
    let line = l2_game::net::words::turned_away(DEFAULT_PLAYER_NAME, "That game is full.");
    assert_eq!(line, "Refused Player1: That game is full.");
}
