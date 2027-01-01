use super::*;
use l2_kingdom::units_tick::{Contact, Encounter};
use l2_kingdom::SeasonReport;
use crate::engagement::{Answer, BattleReport, SiegePhase};
use crate::game::Game;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnStep {
    Done(Box<TurnOutcome>),
    /// **The turn is suspended, and the player is being asked.** *"A Battle is
    /// to be fought. Will you take the field?"* — `L2.eng` group 80, screen
    /// `0x12`.
    Ask(Question),
    /// *"The Battle is decided."* — `L2.eng` group 81, screen `0x13`.
    Report(Box<BattleReport>),
    /// The original's turn is spread over frames by construction: `Turn_Tick`
    /// is called once per frame from the main loop, `Units_Tick` right after
    /// it, and three of the seven phases do nothing but **wait for the units
    /// they started to stop moving**. Those waits are not bookkeeping — they
    /// are the pacing, and they are what makes a march something a player can
    /// watch. `docs/decisions.md` C35 established where the mover is dispatched
    /// from; this is the other half of the same fact, which is that the
    /// dispatch happens *many times*.
    Running,
    Stuck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question {
    pub attacker: usize,
    pub defender: usize,
    pub county: u8,
/// A siege assault. `L2.eng` group 80 index 7 is
    /// *"The Siege commences."* where a field battle draws index 0.
    pub is_siege: bool,
    pub attacker_owner: u8,
    pub defender_owner: u8,
    pub attacker_men: i32,
    pub defender_men: i32,
    pub attacker_roster: crate::engagement::Roster,
    pub defender_roster: crate::engagement::Roster,
    /// **Whose choice it is** — `g_battleChoiceOwner`, which picks between
    /// `L2.eng` group 80's indices 1, 2 and 3 and decides whether the two thumb
    /// widgets are drawn at all.
    ///
    /// **`[I]` on which of two humans holds the choice**, which cannot arise
    /// until there are two: the attacker is taken to hold it, because the
    /// attacker is the side that pressed. The three strings and the "no buttons
    /// for a bystander" rule are `[V]`.
    pub choice_owner: u8,
    pub castle_level: Option<u8>,
}

impl Question {
    pub fn side_of(&self, player: u8) -> Option<bool> {
        if player == self.attacker_owner {
            Some(true)
        } else if player == self.defender_owner {
            Some(false)
        } else {
            None
        }
    }
}

#[cfg(test)]
pub(crate) fn suspend_on(game: &mut Game, question: Question) {
    game.turn =
        Some(TurnProgress { idle: true, question: Some(question), ..TurnProgress::default() });
}

#[cfg(test)]
pub(crate) fn leave_unread(game: &mut Game, report: BattleReport) {
    game.turn = Some(TurnProgress { unseen: Some(report), ..TurnProgress::default() });
}

pub fn pending_question(game: &Game) -> Option<Question> {
    game.turn.as_ref().and_then(|p| p.question)
}

pub fn pending_report(game: &Game) -> Option<&BattleReport> {
    game.turn.as_ref().and_then(|p| p.unseen.as_ref())
}

/// The battle screen `0x13` shows on this seat.
pub fn report_shown(game: &Game) -> Option<&BattleReport> {
    game.net.reports.first().or_else(|| pending_report(game))
}

pub fn turn_in_flight(game: &Game) -> bool {
    game.turn.is_some()
}

/// The person's `aiStep == 999`: from `Turn_End` (`0x0043AC23`) to the wrap into
/// phase 1, whose `Turn_BeginPlayersTurn` (`0x0049B6D3`) clears it [V]; not in the
/// phases 1-3 that open his turn.
pub fn players_turn_ended(game: &Game) -> bool {
    game.turn.as_ref().is_some_and(|p| !p.idle && !p.opening)
}

/// Phases 1-3 are running ahead of the person's phase 4: `Turn_Tick` (`0x0049A010`)
/// waits for him only in phase 4 [V].
pub fn turn_opening(game: &Game) -> bool {
    game.turn.as_ref().is_some_and(|p| p.opening)
}

/// `g_turnPhase` 1 to 3, the frames before [`open_turn`](super::open_turn) has run included.
pub fn before_players_phase(game: &Game) -> bool {
    turn_opening(game) || (game.turn.is_none() && game.kingdom.turn.phase != l2_kingdom::phase::Phase::PlayersTurn)
}

/// Screen_FrameInput 0x0042FF10 :6795 / Map_Click :7669 gate shut. Single player: the
/// `DAT_0055403C != 0 && DAT_00553018 == 0` clause, open unless F12 shut it
/// ([`crate::turn_clock::TurnClock::f12`]) [V]. A network game shuts it from End Turn to
/// phases 1-3 [D] netcode. C249.
pub fn map_input_shut(game: &Game) -> bool {
    if game.networked() {
        turn_in_flight(game) && !turn_opening(game)
    } else {
        game.turn_clock.force_close(false)
    }
}

/// `Screen_DrawMenuBar` (`0x00419C78`) draws one banner per realm under
///
/// `Turn_End` (`0x0043AC23`) writes it for the local player the instant End
/// Turn is clicked, `FUN_004479E9` writes it for a remote seat,
/// `AI_RunTurnStep` parks an AI realm on it when that realm is finished, and
/// `Turn_BeginPlayersTurn` (`0x0049B6D3`) clears every living realm back to 0.
///
/// `Turn_End` also raises `DAT_0056D6A0`, which is half of
/// `Screen_DrawMenuBar`'s own repaint guard — the button forces the bar to
/// repaint so that the shield goes. The guard is `aiStep < 999`, literal: our
/// machine waits in phase 4 as the original does.
pub fn realm_turn_ended(game: &Game, realm: usize) -> bool {
    match game.kingdom.realms.get(realm) {
        // 0x00419C78: banner iff `strength != 0 && aiStep < 999` [V].
        Some(r) => r.strength == 0 || r.ai_step >= l2_kingdom::AI_STEP_DONE,
        None => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Resume {
    Start,
    Answer(Answer),
    Dismiss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Stage {
    #[default]
    Begin,
    Phase,
    Tail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tail {
    pub(super) contacts: Vec<Contact>,
    pub(super) report: Option<SeasonReport>,
    pub(super) battle: Option<Encounter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnProgress {
    pub(super) idle: bool,
    /// Phases 1-3 ahead of phase 4, not an End Turn's wind-on.
    pub(super) opening: bool,
    pub(super) ticks: u32,
    pub(super) steps: usize,
    pub(super) contacts: Vec<Contact>,
    pub(super) pending_battles: Vec<Encounter>,
    pub(super) granted: bool,
    pub(super) stage: Stage,
    pub(super) siege: Option<SiegePhase>,
    pub(super) question: Option<Question>,
    pub(super) pending_assault: Option<l2_kingdom::siege::Assault>,
    pub(super) sorties: Vec<Encounter>,
    pub(super) tail: Option<Tail>,
    pub(super) reports: Vec<BattleReport>,
    pub(super) unseen: Option<BattleReport>,
}

impl TurnProgress {
    pub fn battle_reports(&self) -> &[BattleReport] {
        &self.reports
    }
}

