//! C263: a four-seat game saved, then continued from the lobby: Matilda back, John's
//! realm to Eleanor, who is new, Geoffrey's to the computer. Real TCP on 127.0.0.1.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::net::{self, Phase, Request, Resume};
use l2_kingdom::tables::Tables;
use l2_net::PlayerSlot;
use std::time::{Duration, Instant};

/// Ablations: the `installs` lookup in `net::own_seat` (the save names the host alone,
/// Matilda arrives unseated); `realm.is_human = seated(..)` in `resume::build`
/// (Geoffrey's realm stays human); `rebuild_move_cost` in `resume::build` (B108);
/// #29's `forget_offers` loop in `resume::build`; C451's `from_the_save` there; the lord, the names and
/// `seat_lords` there.
#[test]
fn a_saved_game_continues_with_its_players_seated_by_install_and_a_newcomer_placed() {
    kit::big_stack(resume);
}

fn resume() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("resume");
    let (mut first, _) = kit::game(&assets, 4);
    let realms: Vec<u8> = first.iter().map(|s| s.game.player).collect();
    net::own_seat(&mut first[0].game);
    first[0].game.kingdom.realms[realms[2] as usize].pair_mut(realms[0]).gift_offered = 300;
    assert_eq!(first[0].game.owners.len(), 4, "the save names every seat's install");
    kit::a_letter_each(&mut first[0].game, &realms[..2]);
    // John's realm had gone to the Bishop.
    let given = &mut first[0].game.kingdom.realms[realms[2] as usize];
    (given.is_human, given.lord) = (false, 4);
    first[0].game.player_names[realms[2] as usize] = l2_game::text::PlayerName::EMPTY;
    let bytes = l2_game::save::encode(&first[0].game);
    let turns = first[0].game.turns_played;
    drop(first);

    let saved = l2_game::save::decode(&bytes, Tables::DEFAULT).expect("the save reads");
    let resume = Resume::of(&saved, bytes, &assets.shell);
    // #728. Ablation: `realm_name` replaced by the kept name there.
    let bishop = resume.saved.iter().find(|r| r.realm == realms[2]).unwrap();
    assert_eq!(bishop.name, "The Bishop", "the room's list has a blank row");
    // #300. Ablation: `fixes` in `Resume::of`.
    assert_eq!(resume.fixes, saved.kingdom.options.quirks.online());
    // #172. Ablation: `without_owners` in `Resume::of`.
    assert!(l2_game::save::decode(&resume.save, Tables::DEFAULT).unwrap().owners.is_empty(), "Start's save names no install");
    assert!(resume.saved.iter().any(|r| r.owner != [0; 16]), "the host's room still seats by install");
    let fixes = resume.fixes;
    let mut own = l2_kingdom::Quirks::FAITHFUL;
    own.set_reproduced(l2_kingdom::Quirk::AiUnrestDeadBand, false);
    assert_ne!(own.online(), fixes);
    let (host, port) = kit::host_fixing(&assets, Some(resume), own);
    let mut seats = vec![host, Seat::joiner("Eleanor", 9, port), Seat::joiner("Matilda", 1, port)];
    let t0 = Instant::now();
    while seats[0].game.net.roster.len() < 3 {
        assert!(t0.elapsed() < Duration::from_secs(30), "the room never filled");
        seats.iter_mut().for_each(|s| s.pump(&assets));
        std::thread::sleep(Duration::from_millis(1));
    }
    let roster = &seats[0].game.net.roster;
    // #300. Ablation: `|r| r.fixes` in `net::link::lobby`'s Host arm.
    assert_eq!(roster.fixes, fixes.bits(), "a continued game keeps the save's fixes, not the host's own");
    let seat_of = |name: &str| roster.players.iter().find(|p| p.name == name).map(|p| (p.slot, p.realm)).unwrap();
    assert_eq!(seat_of("Richard").1, realms[0], "the host's install claims its realm");
    assert_eq!(seat_of("Matilda").1, realms[1], "Matilda's install claims hers");
    let (eleanor, unseated) = seat_of("Eleanor");
    assert_eq!(unseated, 0, "a new install waits for the host");
    seats[0].game.net.requests.push(Request::Assign { slot: eleanor, realm: realms[2] });
    kit::start(&mut seats, &assets, 3);

    let mut seated = realms[..3].to_vec();
    seated.sort_unstable();
    for s in &seats {
        let g = &s.game;
        assert_eq!(g.turns_played, turns, "the world is the save's");
        let c = &g.kingdom.campaign;
        assert!(c.move_cost == c.map.cost_map(), "every seat builds the cost map the save leaves out");
        let human: Vec<u8> = (1..6u8).filter(|&r| g.kingdom.realms[r as usize].is_human).collect();
        assert_eq!(human, seated, "Geoffrey's realm {} is the computer's", realms[3]);
        let lords: Vec<u8> = seated.iter().map(|&r| g.kingdom.realms[r as usize].lord).collect();
        assert_eq!(lords, [0; 3], "a seated player shares the realm with a lord");
        assert_ne!(g.kingdom.realms[realms[3] as usize].lord, 0, "nobody plays Geoffrey's realm");
        assert_eq!(g.player_names[realms[2] as usize].as_str(), "Eleanor", "Eleanor plays as John");
        assert!(g.kingdom.realms.iter().all(|r| r.pairs.iter().all(|p| p.gift_offered == 0)), "a saved offer's reply is lost");
    }
    assert_eq!(seats[1].game.player, realms[2], "Eleanor plays John's realm");
    assert_eq!(seats[2].game.player, realms[1]);
    kit::reads_its_own_letters(&seats[2].game);
    assert_eq!(seats[0].game.realm_of(PlayerSlot::new(0)), Some(realms[0]));
    kit::until(&mut seats, &assets, "a season passes", |s| s.iter().all(|x| x.game.turns_played > turns));
    for s in &seats {
        assert!(s.game.net.halted.is_none() && s.game.net.phase == Phase::Started, "{:?}", s.game.net.halted);
    }
    kit::agree(&seats);
}
