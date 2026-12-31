//! A join by code with the join-code service turned off (`--relay ""`, C254). Its own binary:
//! `relay::configure` holds for the process, and `DEFAULT_RELAY` is the live service.

use l2_game::net::{self, relay, Driver, Identity, Phase, Request};
use l2_game::setup::SetupOptions;
use l2_game::Game;
use l2_kingdom::tables::Tables;

/// Red on ablation of `link.phase = Phase::Failed(why)` after the requests in `net::lobby`.
#[test]
fn the_lobby_says_to_type_an_address() {
    relay::configure("");
    let mut game = Game::new(1);
    let setup = net::Setup { map: 0, options: SetupOptions::new() };
    game.net.identity = Some(Identity { name: "Matilda".into(), shield: 4, setup, map_file: None });
    game.net.requests.push(Request::Join { address: "abcdef".into() });
    let mut driver: Option<Driver> = None;
    let _ = net::lobby(&mut driver, &mut game, None, Tables::DEFAULT);
    assert_eq!(game.net.phase, Phase::Failed(relay::NOT_CONFIGURED.into()));
    assert!(driver.is_none());
}
