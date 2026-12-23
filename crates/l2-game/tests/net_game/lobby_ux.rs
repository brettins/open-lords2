//! net-join-blocks, net-player-ux: a join never freezes the window, a failed one
//! says why in the player's words, and a host is told where it is reached.

use crate::seats::setup;
use l2_game::net::{self, Driver, Identity, Link, Phase, Request};
use l2_game::screen::Screen;
use l2_game::screens::lobby::{Item, LobbyScreen};
use l2_game::Game;
use l2_kingdom::tables::Tables;
use std::time::{Duration, Instant};

fn joiner(address: String) -> Game {
    let mut game = Game::new(1);
    game.net.identity = Some(Identity { name: "Matilda".into(), shield: 4, setup: setup(), map_file: None });
    game.net.requests.push(Request::Join { address });
    game
}

/// Runs the lobby until it fails; the longest single pass is returned.
fn until_failed(game: &mut Game, driver: &mut Option<Driver>) -> (String, Duration) {
    let mut longest = Duration::ZERO;
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(10) {
        let pass = Instant::now();
        let _ = net::lobby(driver, game, None, Tables::DEFAULT);
        longest = longest.max(pass.elapsed());
        if let Phase::Failed(why) = &game.net.phase {
            return (why.clone(), longest);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the join never failed; phase {:?}", game.net.phase);
}

/// Ablation: `connect` called on the UI thread in `Driver::join` (a pass
/// blocks for the connect); `Phase::Connecting` in `net::lobby`.
#[test]
fn a_join_to_a_closed_port_connects_off_the_ui_thread_and_says_why_it_failed() {
    // [I] below the ephemeral range: a freed ephemeral port went to another test's listener.
    let port = 1;
    let mut game = joiner(format!("127.0.0.1:{port}"));
    let mut driver: Option<Driver> = None;
    let _ = net::lobby(&mut driver, &mut game, None, Tables::DEFAULT);
    assert!(matches!(game.net.phase, Phase::Connecting(_)), "{:?}", game.net.phase);
    let mut screen = LobbyScreen::new();
    let assets = l2_game::game::Assets::placeholder();
    screen.update(&mut l2_game::screen::Ctx { game: &mut game, assets: &assets });
    assert_eq!(screen.items(&game.net), vec![Item::Back], "only Back while connecting");
    assert!(LobbyScreen::message(&game.net)[0].starts_with("Connecting to 127.0.0.1:"));
    let (why, longest) = until_failed(&mut game, &mut driver);
    assert!(longest < Duration::from_millis(250), "one pass held the window {longest:?}");
    assert!(why.contains("refused the connection") || why.starts_with("No answer from"), "{why}");
}

/// Ablation: `bad` in `connect` (the resolver's own text reaches the screen).
#[test]
fn a_join_to_something_that_is_not_an_address_says_how_to_type_one() {
    let mut game = joiner("the castle".into());
    let (why, _) = until_failed(&mut game, &mut None);
    assert!(why.starts_with("\"the castle\" is not an address."), "{why}");
    assert!(LobbyScreen::message(&game.net).join(" ").contains("192.168.1.20:4712"));
}

/// Ablation: `link.reach = d.reach()` in `net::lobby`; `reach_of`'s loopback arm.
#[test]
fn a_host_is_shown_the_address_others_type() {
    let mut game = Game::new(1);
    game.net.identity = Some(Identity { name: "Richard".into(), shield: 4, setup: setup(), map_file: None });
    game.net.requests.push(Request::Host { addr: crate::loopback::ANY_PORT });
    let mut driver: Option<Driver> = None;
    let _ = net::lobby(&mut driver, &mut game, None, Tables::DEFAULT);
    assert_eq!(game.net.phase, Phase::Lobby);
    let bound = driver.as_ref().and_then(|d| d.local_addr()).expect("listening");
    assert_eq!(game.net.reach, vec![bound]);
    let said = LobbyScreen::message(&game.net).join(" ");
    assert!(said.starts_with(&format!("Others join at {bound}.")), "{said}");
    assert!(said.contains("firewall"), "{said}");
    let lan: std::net::SocketAddr = "192.168.1.20:4712".parse().unwrap();
    let link = Link { phase: Phase::Lobby, hosting: true, reach: vec![lan], ..Link::default() };
    assert!(LobbyScreen::message(&link)[0].starts_with("Others join at 192.168.1.20:4712."));
}

/// Ablation: `link.port = d.port()` in `net::lobby`; the `PortMap` arms of
/// `LobbyScreen::message` (C252).
#[test]
fn a_host_is_told_what_its_router_did_with_the_port() {
    use l2_game::net::PortMap;
    let lan: std::net::SocketAddr = "192.168.1.20:4712".parse().unwrap();
    let at = |port: PortMap| {
        let link = Link { phase: Phase::Lobby, hosting: true, reach: vec![lan], port, ..Link::default() };
        LobbyScreen::message(&link).join(" ")
    };
    assert!(at(PortMap::Asking).contains("Asking your router to open port 4712"), "{}", at(PortMap::Asking));
    let open = at(PortMap::Open { public: "203.0.113.7:4712".parse().unwrap(), via: "NAT-PMP", lifetime: 7200 });
    assert!(open.starts_with("On your network, others join at 192.168.1.20:4712. Over the internet, at 203.0.113.7:4712 (NAT-PMP opened the port for 2 hours)."), "{open}");
    assert!(open.contains("firewall"));
    let shut = at(PortMap::Shut("no router answered NAT-PMP or UPnP".into()));
    assert!(shut.contains("Over the internet: no router answered NAT-PMP or UPnP. Forward TCP port 4712"), "{shut}");
    assert_eq!(Link::default().port, PortMap::Off);
}

/// Ablation: the `link.auto` block in `net::lobby` (C253).
#[test]
fn players_n_readies_a_joiner_and_starts_the_host_at_n_seats() {
    let mut host = Game::new(1);
    host.net.identity = Some(Identity { name: "Richard".into(), shield: 4, setup: setup(), map_file: None });
    host.net.auto = Some(2);
    host.net.requests.push(Request::Host { addr: crate::loopback::ANY_PORT });
    let mut hd: Option<Driver> = None;
    let _ = net::lobby(&mut hd, &mut host, None, Tables::DEFAULT);
    let bound = hd.as_ref().and_then(|d| d.local_addr()).expect("listening");
    let mut joiner = Game::new(1);
    joiner.net.identity = Some(Identity { name: "John".into(), shield: 2, setup: setup(), map_file: None });
    joiner.net.auto = Some(1);
    joiner.net.requests.push(Request::Join { address: bound.to_string() });
    let mut jd: Option<Driver> = None;
    let until = Instant::now() + Duration::from_secs(10);
    let (mut hs, mut js) = (None, None);
    while Instant::now() < until && (hs.is_none() || js.is_none()) {
        hs = hs.or(net::lobby(&mut hd, &mut host, None, Tables::DEFAULT));
        js = js.or(net::lobby(&mut jd, &mut joiner, None, Tables::DEFAULT));
        assert!(!matches!(joiner.net.phase, Phase::Failed(_)), "{:?}", joiner.net.phase);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(hs.is_some(), "host never started: {:?}", host.net.roster);
    assert_eq!(hs.map(|s| s.seed), js.map(|s| s.seed), "both seats start the same game");
}

/// #35 UX: each build refusal fits the Join page's status line, which runs from
/// `STATUS_Y` 0xCC to "Playing as" at `WHO_Y` 0xF4, `WIDTH` 0x180 wide (`join.rs`).
/// Ablation: a longer sentence in `net::build`.
#[test]
fn a_build_refusal_fits_above_playing_as() {
    let Some(assets) = crate::seats::assets() else { l2_testkit::skip!("no install") };
    let pen = l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None };
    let line = assets.shell.body.as_ref().map_or(16, |f| f.line);
    for short in [
        l2_game::net::words::no_seat(l2_net::NoSeat::Name),
        l2_game::net::words::no_seat(l2_net::NoSeat::Full),
        l2_game::net::words::refusal(&l2_net::LobbyError::Incompatible(vec![l2_net::Mismatch::Ruleset { ours: 1, theirs: 2 }])),
    ] {
        assert_eq!(pen.wrap(&short, 0x180).len(), 1, "{short}");
    }
    let (old, new) = ("lords2 0.2.0 save 36.12", "lords2 0.2.0 save 37.12");
    let cases = [
        net::build::refused_build(new, old),
        net::build::refused_build(old, new),
        net::build::refused_build("lords2 0.3.0 save 37.12", old),
        net::build::refused_build(new, "lords2 0.2.0"),
        net::build::refused_protocol(7, 6),
        net::build::refused_protocol(6, 7),
        net::build::refused_build("lords2 0.3.1 save 37.12", "lords2 0.3.0 save 37.12"),
        net::build::refused_build("lords2 0.1.0-pre.2", "lords2 0.1.0-pre.1"),
        l2_game::net::words::no_seat(l2_net::NoSeat::Name),
        l2_game::net::words::no_seat(l2_net::NoSeat::Full),
        l2_game::net::words::refusal(&l2_net::LobbyError::Incompatible(vec![l2_net::Mismatch::Ruleset { ours: 1, theirs: 2 }])),
    ];
    for s in cases {
        let lines = pen.wrap(&s, 0x180);
        assert!(lines.len() as i32 * line <= 0xF4 - 0xCC, "{} lines: {lines:?}", lines.len());
        let last = lines.last().expect("a line");
        assert!(lines.len() == 1 || last.trim().contains(' '), "a lone word ends {s:?}: {lines:?}");
    }
}

/// #367. Ablation: `NAME_X` back to `LEFT + 0x50`; `CODE_Y` back to 0x66; a drop capital taller than the gap.
#[test]
fn the_join_label_clears_its_plate_and_the_room_clears_its_heading() {
    let Some(assets) = crate::seats::assets() else { l2_testkit::skip!("no install") };
    let label = assets.shell.body.as_ref().map_or(0, |f| f.width(l2_game::screens::lobby::WHO_LABEL));
    let left = l2_game::screens::lobby::LEFT;
    assert!(left + label < l2_game::screens::lobby::NAME_X, "'Playing as' ends at {}", left + label);
    for first in ('A'..='Z').chain('a'..='z').chain('0'..='9') {
        let bottom = l2_game::screens::lobby::heading_bottom(&assets.shell, &format!("{first}x"));
        // `[I]` from the captured frame, #367: the Y's tail runs about 2 px under `Font::height`, so 4 px keeps a gap.
        let overhang = 4;
        assert!(bottom + overhang <= l2_game::screens::lobby::CODE_Y, "{first}: the drop capital ends at {bottom}");
    }
}

/// #123. Ablation: the `turned_away` assignment in `Driver::pump`, or its reset on `Joined`.
#[test]
fn the_host_is_told_of_a_refused_join_and_a_taken_one_clears_it() {
    let mut host = Game::new(1);
    host.net.identity = Some(Identity { name: "Richard".into(), shield: 4, setup: setup(), map_file: None });
    host.net.requests.push(Request::Host { addr: crate::loopback::ANY_PORT });
    let mut hd: Option<Driver> = None;
    let _ = net::lobby(&mut hd, &mut host, None, Tables::DEFAULT);
    let bound = hd.as_ref().and_then(|d| d.local_addr()).expect("listening");
    let knock = |name: &str, host: &mut Game, hd: &mut Option<Driver>, done: &dyn Fn(&Game) -> bool| {
        let mut guest = Game::new(1);
        guest.net.identity = Some(Identity { name: name.into(), shield: 2, setup: setup(), map_file: None });
        guest.net.requests.push(Request::Join { address: bound.to_string() });
        let mut gd: Option<Driver> = None;
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until && !done(host) {
            let _ = net::lobby(hd, host, None, Tables::DEFAULT);
            let _ = net::lobby(&mut gd, &mut guest, None, Tables::DEFAULT);
            std::thread::sleep(Duration::from_millis(5));
        }
        (guest, gd)
    };
    let (mut twin, mut kept) = knock("Richard", &mut host, &mut hd, &|h| h.net.turned_away.is_some());
    assert_eq!(host.net.turned_away.as_deref(), Some("Refused Richard: name taken"));
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && !matches!(twin.net.phase, Phase::Failed(_)) {
        let _ = net::lobby(&mut kept, &mut twin, None, Tables::DEFAULT);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(matches!(twin.net.phase, Phase::Failed(_)), "{:?}", twin.net.phase);
    let (_ok, _kept) = knock("Matilda", &mut host, &mut hd, &|h| h.net.turned_away.is_none());
    assert!(host.net.turned_away.is_none(), "a join taken clears the line");
    assert_eq!(host.net.roster.len(), 2);
}

/// #123: the room's refusal line and the entry page's build line fit their width, and sit
/// inside the window below the content they follow. Ablation: `BUILD_Y` past 0x180; a longer line; `one_row` returning its line.
#[test]
fn the_refusal_line_and_the_build_line_fit() {
    let Some(assets) = crate::seats::assets() else { l2_testkit::skip!("no install") };
    let pen = l2_game::shell::Pen { assets: &assets.shell, ink: &assets.ink, chrome: assets.chrome.as_ref(), shadow: None, caps: None };
    let line = assets.shell.body.as_ref().map_or(16, |f| f.line);
    let longest = l2_game::net::words::turned_away("Bartholomew", "the computer took over");
    for s in [longest, l2_game::net::build::yours()] {
        assert_eq!(pen.wrap(&s, 0x180).len(), 1, "{s}");
    }
    let wide = l2_game::net::words::turned_away(&"W".repeat(l2_net::MAX_NAME), "the computer took over");
    assert!(pen.wrap(&wide, 0x180).len() > 1, "the test name must be too wide for one row");
    let cut = l2_game::screens::lobby::one_row(&pen, &wide);
    assert_eq!(pen.wrap(&cut, 0x180).len(), 1, "{cut}");
    assert!(cut.ends_with(".: the computer took over"), "{cut}");
    assert_eq!(l2_game::screens::lobby::one_row(&pen, "Refused Matilda: game full"), "Refused Matilda: game full");
    let high = line;
    let window_foot = 0x40 + 0x14 * 16;
    for (seated, blocked) in [(1, false), (2, true), (5, true), (5, false)] {
        let y = l2_game::screens::lobby::turned_y(0xC4, seated, high, blocked);
        assert!(y + high <= window_foot, "{seated} seated, blocked {blocked}: line at {y}");
        assert!(seated < 5 || y >= 0x13C + 0x18, "five rows leave no gap above the buttons: {y}");
    }
    assert!(l2_game::screens::lobby::BUILD_Y + line <= window_foot, "the build line stays inside the window");
}
