//! `[D]` #123: what a refused or turned-away player reads, and what the host reads of it.
//! The lobby is not the original's (`docs/netcode.md` §7). `L2.eng` groups 224 and 258 carry
//! the defeat and leaving letters; the lines here are ours.

use super::build;
use core::cmp::Ordering;
use crate::game::Game;
use l2_net::{LobbyError, Mismatch, NoSeat, PlayerSlot};

/// `[D]` #241: this seat's realm is out of play (`ai::steps` clears `in_play` at no strength).
pub fn fallen(game: &Game, slot: PlayerSlot) -> bool {
    game.realm_of(slot).is_some_and(|r| !game.kingdom.realms[r as usize].in_play)
}

/// `[D]` #241: why a joiner's game stopped when the host's goodbye is `Ended`.
pub fn ended(host: &str) -> String {
    format!("{host} ended the game.")
}

/// `[D]` #359: why a joiner's game stopped when the host's goodbye is `Left`.
pub fn host_left(host: &str) -> String {
    format!("{host} left the game.")
}

/// `[D]` #241: the host's line when a joiner goes; a fallen realm has nothing for the computer to play,
/// and one left in a battle waits (C388).
pub fn left(who: &str, alone: bool) -> String {
    if alone { format!("{who} left.") } else { format!("{who} left. The computer now plays their realm.") }
}

/// `[D]` C342: the host's line when a joiner's own game is over and it stays for the room.
pub fn resting(who: &str) -> String {
    format!("{who} waits in the lobby.")
}

/// `[D]` #172: the host's line when a joiner's refused tick costs it its seat.
pub fn removed(who: &str, fallen: bool) -> String {
    if fallen { format!("{who} was removed.") } else { format!("{who} was removed. The computer now plays their realm.") }
}

/// `[D]` #241: the line when the computer takes a realm; none for one that has fallen.
pub fn handed_over(who: &str, fallen: bool) -> Option<String> {
    (!fallen).then(|| format!("The computer now plays {who}'s realm."))
}

/// `[D]` #123: the joiner's words for a refusal; the host sent the list, so `ours` is the host's.
pub fn refusal(e: &LobbyError) -> String {
    let LobbyError::Incompatible(why) = e else { return e.to_string() };
    if why.is_empty() {
        return "The host refused the join.".into();
    }
    for m in why {
        match m {
            Mismatch::Protocol { ours, theirs } => return build::refused_protocol(*theirs, *ours),
            Mismatch::Engine { ours, theirs } => return build::refused_build(theirs, ours),
            Mismatch::Ruleset { .. } => return "The host has different mods: you need the same.".into(),
            _ => {}
        }
    }
    e.to_string()
}

/// C260, #123: `[D]` ours, in the joining player's words.
pub fn no_seat(why: NoSeat) -> String {
    match why {
        NoSeat::Retired => "That game went on without you: the computer plays your realm now.".into(),
        NoSeat::Started => "That game has already started without you.".into(),
        NoSeat::Name => "That name is taken: choose another.".into(),
        NoSeat::Full => "That game is full.".into(),
    }
}

/// `[D]` C260: the host's world did not load here.
pub fn seat_lost(why: &str) -> String {
    format!("Your seat could not be taken back: {why}.")
}

/// `[D]` #123: the host's line for a join it turned away. `why` is [`lobby_refusal`]'s or [`late_refusal`]'s reason.
pub fn turned_away(who: &str, why: &str) -> String {
    let who = crate::text::shown_name(who);
    let who = if who.is_empty() { "Someone" } else { who };
    let who: String = who.chars().take(l2_net::MAX_NAME).collect();
    format!("{REFUSED} {who}: {why}")
}

const REFUSED: &str = "Refused";

/// `[D]` #123: whether `line` is a [`turned_away`] line.
pub fn is_turned_away(line: &str) -> bool {
    line.strip_prefix(REFUSED).is_some_and(|rest| rest.starts_with(' '))
}

/// `[D]` #123: whose copy is older, from the host's side; `ours` is the host's, `theirs` the joiner's.
pub fn mismatch(why: &[Mismatch]) -> &'static str {
    for m in why {
        match m {
            Mismatch::Protocol { ours, theirs } => {
                return if theirs < ours { "their copy is older" } else { "your copy is older" };
            }
            Mismatch::Engine { ours, theirs } => {
                return match build::newer(theirs, ours) {
                    Some(Ordering::Less) => "their copy is older",
                    Some(Ordering::Greater) => "your copy is older",
                    _ => "a different copy",
                };
            }
            Mismatch::Ruleset { .. } => return "different mods",
            _ => {}
        }
    }
    "a different copy"
}

/// `[D]` #123: the host's reason for a join the lobby refused before Start.
pub fn lobby_refusal(e: &LobbyError, who: &str) -> Option<&'static str> {
    match e {
        LobbyError::Incompatible(why) => Some(mismatch(why)),
        LobbyError::BadName(_) if who.is_empty() || who.len() > l2_net::MAX_NAME => Some("name not allowed"),
        LobbyError::BadName(_) => Some("name taken"),
        LobbyError::Full => Some("game full"),
        _ => None,
    }
}

/// `[D]` #123: the host's reason for a join after Start.
pub fn late_refusal(why: &Result<NoSeat, &[Mismatch]>) -> &'static str {
    match why {
        Ok(NoSeat::Retired) => "the computer took over",
        Ok(_) => "game started",
        Err(ms) => mismatch(ms),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #123. Ablation: the `Name` arm of `no_seat`, or the `Ruleset` arm of `refusal`.
    #[test]
    fn a_refused_joiner_reads_why() {
        assert_eq!(no_seat(NoSeat::Name), "That name is taken: choose another.");
        assert_eq!(no_seat(NoSeat::Full), "That game is full.");
        let mods = LobbyError::Incompatible(vec![Mismatch::Ruleset { ours: 1, theirs: 2 }]);
        assert!(refusal(&mods).contains("different mods"));
        assert_eq!(refusal(&LobbyError::Incompatible(Vec::new())), "The host refused the join.");
    }

    /// #241. Ablation: the `fallen` arms of `left` and `handed_over`.
    #[test]
    fn a_fallen_realm_is_not_called_quit_or_handed_over() {
        assert_eq!(left("Matilda", true), "Matilda left.");
        assert_eq!(left("Matilda", false), "Matilda left. The computer now plays their realm.");
        assert_eq!(handed_over("Matilda", true), None);
        assert_eq!(handed_over("Matilda", false).as_deref(), Some("The computer now plays Matilda's realm."));
    }

    /// #241. Ablation: the `in_play` read in `fallen`.
    #[test]
    fn a_realm_is_fallen_when_it_is_out_of_play() {
        let mut game = Game::new(1);
        let slot = PlayerSlot::new(1);
        game.seats = vec![(slot, 3)];
        game.kingdom.realms[3].in_play = true;
        assert!(!fallen(&game, slot));
        game.kingdom.realms[3].in_play = false;
        assert!(fallen(&game, slot));
    }

    /// #123. Ablation: the `Engine` arm of `mismatch`.
    #[test]
    fn the_host_reads_whose_copy_is_older() {
        let engine = |ours: &str, theirs: &str| vec![Mismatch::Engine { ours: ours.into(), theirs: theirs.into() }];
        let (old, new) = ("lords2 0.2.0 save 36.12", "lords2 0.2.0 save 37.12");
        assert_eq!(mismatch(&engine(new, old)), "their copy is older");
        assert_eq!(mismatch(&engine(old, new)), "your copy is older");
        assert_eq!(mismatch(&engine("lords2 0.2.0 save 37.11", old)), "a different copy");
        assert_eq!(mismatch(&[Mismatch::Protocol { ours: 12, theirs: 11 }]), "their copy is older");
        assert_eq!(turned_away("", "name taken"), "Refused Someone: name taken");
        assert_eq!(turned_away("Matilda", "game full"), "Refused Matilda: game full");
        assert!(is_turned_away(&turned_away("Matilda", "game full")));
        assert!(!is_turned_away("Matilda is back."));
        assert_eq!(turned_away(&"W".repeat(500), "x").len(), "Refused : x".len() + l2_net::MAX_NAME);
    }

    /// `[D]` #123. Ablation: the length arm of `lobby_refusal`.
    #[test]
    fn a_bad_name_is_not_called_taken() {
        let bad = LobbyError::BadName(String::new());
        assert_eq!(lobby_refusal(&bad, "Matilda"), Some("name taken"));
        assert_eq!(lobby_refusal(&bad, ""), Some("name not allowed"));
        assert_eq!(lobby_refusal(&bad, &"W".repeat(l2_net::MAX_NAME + 1)), Some("name not allowed"));
    }
}
