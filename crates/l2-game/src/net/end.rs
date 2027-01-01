//! C257: between ticks, the app carries out what this seat asked of its network
//! game: the season's save on the host, and a leave. `[D]` ours closes the
//! connections through `Live::leave` (C260): a joiner's realm goes to the computer.
//! C342: a game that is over, or that the host ends, goes to the room instead.

use super::{Driver, Identity, Live, Phase, Setup};
use crate::game::Game;
use crate::screens::leave::Leaving;
use l2_kingdom::victory::Outcome;
use l2_net::{Lobby, Pcg32, PlayerSlot};

/// C257: the save records each seat's realm and install; C263 seats a resumed game by
/// them. A joiner knows only its own install (C260's `Join`s reach the host).
pub fn own_seat(game: &mut Game) {
    let install = |slot| game.net.installs.iter().find(|&&(s, _)| s == slot).map(|&(_, i)| i);
    let mut owners: Vec<(u8, super::InstallId)> =
        game.seats.iter().filter_map(|&(slot, realm)| install(slot).map(|i| (realm, i))).collect();
    if !owners.iter().any(|&(r, _)| r == game.player) {
        owners.push((game.player, game.prefs.install));
    }
    owners.sort();
    game.owners = owners;
}

/// C257, C447: the season's and the battle's saves this tick left, if any.
pub(super) fn save_due(game: &mut Game) {
    if let Some(Err(e)) = crate::saves::write_season(game) {
        eprintln!("network autosave: {e}");
    }
    // Before the link goes: `write_battle` picks the host's name by it.
    if let Some(Err(e)) = crate::saves::write_battle(game) {
        eprintln!("battle autosave: {e}");
    }
}

pub fn end_session(live: &mut Option<Live>, driver: &mut Option<Driver>, game: &mut Game) -> bool {
    save_due(game);
    let Some(leaving) = game.leaving.take() else { return false };
    // C402: taken before `restore_own`, which would change the rules of a world the others play.
    let world = live.as_ref().filter(|l| leaving == Leaving::Over && game.outcome() == Outcome::Lost && l.others_play()).map(|_| game.clone());
    super::restore_own(game);
    match (leaving, live.take()) {
        (Leaving::ToRoom | Leaving::Over, Some(l)) => {
            *driver = Some(to_the_room(l, game, world));
            return true;
        }
        (_, Some(mut l)) => l.leave(),
        (_, None) => {}
    }
    game.net = super::Link::default();
    true
}

/// C342: the session ends and its connections carry over to the room. C402: with `world`, the
/// session runs on behind it.
fn to_the_room(l: Live, game: &mut Game, world: Option<Game>) -> Driver {
    let old = std::mem::take(&mut game.net);
    game.net.roster = old.roster;
    let mut identity = old.identity.unwrap_or_else(|| Identity {
        name: crate::text::DEFAULT_PLAYER_NAME.into(),
        shield: 1,
        setup: Setup { map: game.map_slot as u8, options: game.prefs.kept.setup },
        map_file: None,
    });
    let tables = game.kingdom.tables;
    let slot = PlayerSlot::new(0);
    let hosting = old.hosting;
    let last = old.origin.map(|o| o.start);
    let first = old.me.unwrap_or(slot);
    // [D] C403: a player who took over goes on with the game's options, not their own.
    if let Some(played) = last.as_ref().filter(|_| hosting && first != slot).and_then(|s| Setup::decode(&s.setup)) {
        identity.setup = played;
        identity.map_file = last.as_ref().and_then(|s| Setup::map_file(&s.setup)).map(Into::into);
    }
    let lobby = if hosting {
        // `[D]` the next seed is drawn from the last one.
        let seed = Pcg32::from_seed(last.as_ref().map_or(game.turns_played as u64, |s| s.seed)).next_u64();
        // C263: a continued game's map is the save's, not the setup page's.
        if last.as_ref().is_some_and(|s| !s.save.is_empty()) {
            identity.setup.map = game.map_slot as u8;
            identity.map_file = last.as_ref().and_then(|s| Setup::map_file(&s.setup)).map(Into::into);
        }
        let setup = identity.setup.encode_with(identity.map_file.as_deref());
        let (hello, fixes) = (super::hello(&tables, seed, slot), game.own_quirks().online());
        super::driver::host_lobby(hello, &identity.name, identity.shield, &setup, game.chosen_gold, fixes)
            .map(|l| l.with_far_battles(game.prefs.battle_zoomed_out))
    } else {
        Lobby::join(super::hello(&tables, 0, slot), identity.name.clone()).map_err(|e| e.to_string())
    };
    let lobby = lobby.expect("the name the last game was joined with");
    let host = game.net.roster.host().map(|p| p.name.clone());
    let next = match world {
        Some(world) => Driver::behind(l, world, lobby, first),
        None if hosting => Driver::reopen(l.into_room(game), lobby, &old.installs, first),
        None => Driver::go_back(l.into_room(game), lobby),
    };
    game.net = super::Link {
        identity: Some(identity),
        phase: Phase::Lobby,
        hosting,
        others_play: next.is_behind(),
        back_to: host.filter(|_| !hosting),
        by_code: old.by_code,
        ..super::Link::default()
    };
    next
}
