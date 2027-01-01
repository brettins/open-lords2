//! A network game from the lobby's `Start`. `docs/netcode.md` D-3a, D-3b, D-5, D-12.

use super::Setup;
use crate::game::{Assets, Game};
use crate::scenario::{self, Error};
use crate::text::{PlayerName, PLAYER_NAME_LEN};
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::tables::Tables;
use l2_kingdom::Quirks;
use l2_net::{Canonical, Hello, PlayerSlot, Start, PROTOCOL_VERSION};

/// #29: `l2_kingdom::save` is the digest's kingdom half; `crate::save` is what a resync ships.
pub fn engine() -> String {
    format!("lords2 {} save {}.{}", env!("CARGO_PKG_VERSION"), l2_kingdom::save::VERSION, crate::save::VERSION)
}

/// What two peers must hold identically, refused on mismatch (D-12).
/// `[I]` the ruleset is the resolved `Tables`, which is where a mod lands.
pub fn hello(tables: &Tables, seed: u64, slot: PlayerSlot) -> Hello {
    Hello {
        protocol: PROTOCOL_VERSION,
        // #29: the digest and a resync are the save encodings, so their versions are the build's.
        engine: engine(),
        ruleset_hash: Canonical::hash_of(tables),
        seed,
        slot,
    }
}

/// #300: the rule fixes a network game plays: the host's, from its roster, plus
/// every [`l2_net::Quirk::fixed_online`] bug. Identical on every peer because it has one source.
pub fn fixes(roster: &l2_net::Roster) -> Quirks {
    Quirks::from_bits(roster.fixes).online()
}

/// `[I]` the roster's k-th seat, in slot order, plays realm k + 1; C263: in a
/// resumed game, the realm the host seated it on.
pub fn seats(start: &Start) -> Vec<(PlayerSlot, u8)> {
    if !start.save.is_empty() {
        return super::resume::seats(start);
    }
    let players = start.roster.players.iter().take(MAX_REALMS - 1);
    players.enumerate().map(|(k, p)| (p.slot, k as u8 + 1)).collect()
}

/// `SetupScreen::new_game`'s sequence with every input from `start`: the host's
/// map and options, the seed, each seat's shield and name, and the unseated
/// realms' gold. `me` picks only `Game::player`; the fixes are [`fixes`].
pub fn new_game(
    assets: &Assets,
    start: &Start,
    me: PlayerSlot,
    tables: Tables,
) -> Result<Game, Error> {
    if !start.save.is_empty() {
        return super::resume::build(assets, start, me, tables);
    }
    let setup = Setup::decode(&start.setup).ok_or_else(|| Error::Missing {
        name: "Start".into(),
        detail: "the host's setup did not decode".into(),
    })?;
    let seats = seats(start);
    // [V] NetCmd_ReadStartGame 0x004419F9: every peer commits what the host sent
    // (NetCmd_WriteSetupOptions 0x004420AD), never its own. [D] #300: the quirk set is ours and travels the same way.
    let settings = setup.settings(seats.len(), fixes(&start.roster));
    let mut people = [0u8; MAX_REALMS];
    for (p, &(_, realm)) in start.roster.players.iter().zip(&seats) {
        people[realm as usize] = p.shield;
    }
    let local = seats.iter().find(|(s, _)| *s == me).map_or(1, |&(_, r)| r);
    let seed = scenario::new_game_seed(assets.wall_clock, Some(start));
    let map = match Setup::map_file(&start.setup) {
        Some(file) => host_map(assets, file)?.slot,
        None => setup.map as usize,
    };
    let mut game = scenario::new_seated_game(assets, map, &settings, &people, local, seed, tables)?;
    // FUN_0049C995 0x0049C995 :5760-5763, from the host's process, not this one's.
    crate::setup::carry_chosen_gold(&mut game, start.unseated_gold, settings.gold);
    settings.apply_to(&mut game);
    // [D] battle_markers start at 0, not this process's: peers must agree (docs/netcode.md).
    name_the_lords(&mut game, assets, start, &seats);
    game.last_report = Some(game.kingdom.start_new_game());
    game.seats = seats;
    game.multiplayer = true;
    // FUN_00432B05 0x00432B05 00430000.c:574: `DAT_0055302c = 2` after Net_JoinGame, host and joiner. [V]
    game.game_type = crate::victory::GameType::Custom;
    Ok(game)
}

/// #48: the map file in `Start::setup`, which [`adopt_map`] has loaded on this peer.
fn host_map<'a>(assets: &'a Assets, file: &[u8]) -> Result<&'a crate::game::custom_maps::CustomMap, Error> {
    use crate::game::custom_maps::{by_id, id_of};
    by_id(assets.custom_maps(), id_of(file)).ok_or_else(|| Error::Missing {
        name: "Start".into(),
        detail: "the host's custom map is not loaded".into(),
    })
}

/// #48: the host's custom map joins this peer's maps before the world is built from it.
/// `Ok(true)` when this peer did not have it.
pub fn adopt_map(assets: &mut Assets, start: &Start) -> Result<bool, String> {
    let Some(file) = Setup::map_file(&start.setup) else { return Ok(false) };
    if host_map(assets, file).is_ok() {
        return Ok(false);
    }
    let refused = assets.add_custom_maps(vec![("from the host.l2map".into(), file.to_vec())]);
    match refused.first() {
        Some(why) => Err(format!("The host's map could not be loaded: {why}")),
        None => Ok(true),
    }
}

/// `Player_SetHuman` (`0x0049BAE9`) per seat, with its roster name; the rest
/// `Eng_Seek(7, lord)`, sixteen bytes — as `SetupScreen::name_the_lords`.
fn name_the_lords(game: &mut Game, assets: &Assets, start: &Start, seats: &[(PlayerSlot, u8)]) {
    for realm in 0..MAX_REALMS {
        let seated = seats.iter().find(|&&(_, r)| r as usize == realm);
        let name: String = match seated.and_then(|&(s, _)| start.roster.get(s)) {
            Some(p) => p.name.clone(),
            None => crate::shell::lord_title(&assets.shell, game.kingdom.realms[realm].lord),
        };
        game.player_names[realm] = realm_name(&name);
    }
}

/// A room name is up to `l2_net::MAX_NAME` long; a realm keeps the first [`PLAYER_NAME_LEN`].
pub(super) fn realm_name(name: &str) -> PlayerName {
    PlayerName::new(&name.chars().take(PLAYER_NAME_LEN).collect::<String>())
}

#[cfg(test)]
mod tests {
    /// #29. Ablation: either save `VERSION` in `engine`.
    #[test]
    fn builds_with_different_save_formats_do_not_share_a_lobby() {
        let e = super::engine();
        let want = format!(" save {}.{}", l2_kingdom::save::VERSION, crate::save::VERSION);
        assert!(e.ends_with(&want), "{e}");
    }
}
