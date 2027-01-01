//! #160: the census rows that need a battle. Realm 1 (slot 0) attacks and chooses;
//! realm 2 (slot 1) holds army B, the garrison.

use super::*;
use crate::battlefield::{BattleOp, LiveBattle};
use crate::net::digest;
use l2_kingdom::unit::{Unit, UnitKind};
use l2_sim::runner::{Army, BattleRunner, Formation};
use l2_sim::Troop;

pub(super) struct Row {
    pub world: fn() -> Game,
    pub slot: u8,
    pub cmd: GameCommand,
}

fn question() -> Game {
    super::tests::seated_question(1, 2)
}

fn battle() -> Game {
    let mut g = Game::new(5);
    g.kingdom.set_county_count(3);
    g.seats = vec![(PlayerSlot::new(0), 1), (PlayerSlot::new(1), 2)];
    (g.kingdom.realms[1].is_human, g.kingdom.realms[2].is_human) = (true, true);
    let mut spawn = |owner| g.kingdom.campaign.units.spawn(Unit::new(UnitKind::Army, owner, 10, 10)).unwrap();
    let (attacker, defender) = (spawn(1), spawn(2));
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 12u16)], owner: 1, human: true },
        Army { troops: &[(Troop::Peasants, 8u16)], owner: 2, human: true },
    );
    g.battle = Some(Box::new(LiveBattle::new(runner, attacker, defender, 1, Some(3), 1, 1)));
    g
}

/// `FUN_0043BBE7` refuses a castle below level 3 (`0x6F`).
fn low_castle() -> Game {
    let mut g = battle();
    g.battle.as_deref_mut().expect("a battle").castle_level = Some(2);
    g
}

fn figure_of(g: &Game, realm: u8) -> usize {
    let r = &g.battle.as_deref().expect("a battle").runner;
    (0..r.fighters.len()).find(|&f| r.sim.figures[r.fighters[f].sim].owner == realm).expect("a figure")
}

fn unit_of(g: &Game, realm: u8) -> usize {
    let r = &g.battle.as_deref().expect("a battle").runner;
    (1..=l2_sim::unit::MAX_UNITS).find(|&u| r.owns_unit(realm, u)).expect("a unit")
}

fn order(target: usize) -> GameCommand {
    BattleOrder { op: BattleOp::Order { cell: (1, 1), target: Some(target), woodland: false } }.into()
}

fn op(op: BattleOp) -> GameCommand {
    BattleOrder { op }.into()
}

pub(super) fn rows() -> Vec<Row> {
    let g = battle();
    let row = |world, slot, cmd| Row { world, slot, cmd };
    vec![
        row(question, 1, AnswerBattle { answer: Answer::Decline }.into()),
        row(battle, 1, FinishBattle {}.into()),
        row(battle, 1, op(BattleOp::Autocalc)),
        row(battle, 1, op(BattleOp::Retreat)),
        row(battle, 0, op(BattleOp::Sally)),
        row(low_castle, 1, op(BattleOp::Sally)),
        row(battle, 1, order(60_000)),
        row(battle, 1, order(figure_of(&g, 2))),
        row(battle, 1, op(BattleOp::Formation { unit: unit_of(&g, 1), formation: Formation::Line })),
    ]
}

/// Ablation: each battle arm of `admits`.
#[test]
fn a_seat_overstepping_its_part_in_a_battle_changes_nothing() {
    for Row { world, slot, cmd } in rows() {
        let mut g = world();
        let before = digest(&g);
        g.apply(PlayerSlot::new(slot), &cmd);
        assert_eq!(g.net.refused, 1, "admitted from slot {slot}: {cmd:?}");
        assert_eq!(digest(&g), before, "changed the world: {cmd:?}");
    }
}

/// Ablation: `choice == 1` in `chooses`; `b.autocalc` in `BattleOver`.
#[test]
fn each_seat_may_play_its_own_part() {
    let mut g = battle();
    let own = [
        (1, op(BattleOp::Autocalc)),
        (1, op(BattleOp::Retreat)),
        (2, op(BattleOp::Sally)),
        (2, order(figure_of(&g, 1))),
        (2, op(BattleOp::Formation { unit: unit_of(&g, 2), formation: Formation::Line })),
    ];
    for (realm, cmd) in own {
        g.player = realm;
        assert_eq!(g.refusal(&cmd), None, "realm {realm}: {cmd:?}");
    }
    assert_eq!(g.refusal(&FinishBattle {}.into()), Some(Claim::BattleOver));
    g.battle.as_deref_mut().expect("a battle").autocalc = true;
    assert_eq!(g.refusal(&FinishBattle {}.into()), None, "after Autocalc, either side settles");
    let b = g.battle.as_deref_mut().expect("a battle");
    (b.autocalc, b.mode, b.outcome_ticks) = (false, crate::battlefield::Mode::Outcome, crate::battlefield::OUTCOME_FRAMES + 1);
    assert_eq!(g.refusal(&FinishBattle {}.into()), Some(Claim::BattleOver), "over: the other side waits");
    g.player = 1;
    assert_eq!(g.refusal(&FinishBattle {}.into()), None, "over: the chooser settles");
    let mut q = question();
    q.player = 1;
    assert_eq!(q.refusal(&AnswerBattle { answer: Answer::Decline }.into()), None, "the chooser answers");
}

/// #160: the defender's seat reads 2, so its Retreat and Autocalc do nothing. Ablation:
/// `choice_view` in `battle_choice` returning the shared value.
#[test]
fn only_the_choosing_seat_has_the_battles_choice() {
    let g = battle();
    assert_eq!(crate::command::battle_choice(&g, 1), 1, "the attacker's seat chooses");
    assert_eq!(crate::command::battle_choice(&g, 2), 2, "the defender's seat");
    assert_eq!(crate::command::battle_choice(&g, 3), 0, "a bystander");
}

/// C431: the question stands while its battle is fought. Ablation: `game.battle.is_none()` in `AnswerBattle`.
#[test]
fn an_answer_that_arrives_during_the_battle_settles_nothing() {
    let mut g = battle();
    crate::turn::suspend_on(&mut g, crate::turn::pending_question(&question()).expect("asked"));
    g.apply(PlayerSlot::new(0), &AnswerBattle { answer: Answer::Decline }.into());
    assert!(crate::turn::pending_question(&g).is_some());
}
