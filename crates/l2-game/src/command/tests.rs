use super::*;
use l2_kingdom::divide::{SplitBasket, SplitInto};
use l2_kingdom::field::FieldType;
use l2_kingdom::industry::MapToggle;
use l2_kingdom::levy::LevyBasket;
use l2_kingdom::siege::Engine;
use l2_kingdom::tables::Commodity;
use l2_kingdom::trade::Good;
use l2_kingdom::unit::{Mercenaries, TroopType};
use l2_net::{decode_all, Canonical, CodecError, Quirk};

fn samples() -> Vec<GameCommand> {
    let mut levy = LevyBasket::default();
    levy.slots[3].chosen = 40;
    levy.slots[7].available = -2;
    let mut split = SplitBasket::default();
    split.parent[6] = 12;
    split.daughter[0] = 300;
    split.mercenaries = Some(Mercenaries { band: 9, troop: TroopType::Knight, men: 200 });
    vec![
        OrderCastle { county: 7, castle: 3 }.into(),
        ValidateSiegeLink { unit: 5 }.into(),
        Trade { qty: -40, good: Good::Mail, merchant: 70_000, county: 12 }.into(),
        PayForHelp {}.into(),
        FormAlliance { offerer: 4 }.into(),
        OrderEngine { unit: 3, engine: Engine::BatteringRam, delta: -1 }.into(),
        LiftSiege { unit: 8 }.into(),
        SendSupplies { from: 2, to: 30, grain: 1000, cattle: -1 }.into(),
        ToggleOption { option: GameOption::FightHumansOnly }.into(),
        SetQuirk { quirk: *Quirk::ALL.last().unwrap(), reproduced: true }.into(),
        RankRealms {}.into(),
        SetTaxRate { county: 1, rate: 5 }.into(),
        SetRation { county: 2, level: 4 }.into(),
        SetRationSplit { county: 3, split: 77, sweep: true }.into(),
        RaiseArmy { county: 4, basket: levy, happiness_cost: -3, hire: Some(11) }.into(),
        SplitArmy { army: 9, basket: split, into: SplitInto::Castle { county: 6, tile: (1, 250) } }
            .into(),
        LeaveCastle { unit: 10 }.into(),
        DisbandArmy { army: 11 }.into(),
        MoveUnit { unit: 12, dest: (64, 3), merge: 70_000 }.into(),
        MoveLabour { county: 1, from: 2, to: 9, icons: -4 }.into(),
        BalanceLabour { county: 1, cluster: 6, fill: false }.into(),
        BalanceAllLabour { county: 33 }.into(),
        PaintField { county: 5, tile: 9000, kind: FieldType::Reclaiming }.into(),
        ToggleIndustry { county: 5, what: MapToggle::Industry(Commodity::Stone) }.into(),
        EndTurn {}.into(),
        AnswerBattle { answer: Answer::Decline }.into(),
        TakeTheField {}.into(),
        FinishBattle {}.into(),
        DismissReport {}.into(),
        BattleOrder { op: BattleOp::Formation { unit: 7, formation: Formation::Column } }.into(),
        SendLetter { to: 2, kind: 1, gold: -1, county: 9, text: "Thou art; a knave".into() }.into(),
        PostLetter { to: 4, kind: 0, gold: 70_000, county: 3 }.into(),
        GiftReply { from: 3, gold: 301 }.into(),
        EndAllianceReply { with: 5 }.into(),
        SetWeaponType { county: 6, weapon: 4 }.into(),
        SetIndustryShare { county: 7, share: 55 }.into(),
        ToComputer { realm: 3 }.into(),
        BeginMove {}.into(),
        ProceedSiege { unit: 9 }.into(),
    ]
}

#[test]
fn every_battle_order_round_trips() {
    use BattleOp::*;
    let ops = [
        Pick { lo: (1, 2), hi: (200, 3), commit: true },
        Drop { figure: 300 },
        Clear,
        Recall { figures: vec![4, 70_000] },
        Order { cell: (9, 8), target: Some(12), woodland: true },
        Order { cell: (0, 0), target: None, woodland: false },
        Formation { unit: 1, formation: l2_sim::runner::Formation::Line },
        Pause,
        Charge,
        Sally,
        Autocalc,
        Retreat,
        SkipOutcome,
        Command { men: vec![3, 80], verb: Verb::AttackMove, at: (79, 0), target: Some(1000), queue: true },
        Command { men: vec![], verb: Verb::Stop, at: (0, 0), target: None, queue: false },
    ];
    for op in ops {
        let cmd: GameCommand = super::BattleOrder { op }.into();
        let bytes = Canonical::bytes_of(&cmd);
        assert_eq!(decode_all::<GameCommand>(&bytes).expect("decodes"), cmd);
    }
}

use crate::battlefield::{BattleOp, Verb};
use l2_sim::runner::Formation;

/// C311: tag 1, `CombineArmies`, is retired and decodes as a bad tag.
const RETIRED: &[u8] = &[1];

#[test]
fn every_variant_round_trips_byte_identically() {
    let all = samples();
    let mut tags = (0u8..).filter(|t| !RETIRED.contains(t));
    for cmd in all.iter() {
        assert_eq!(Some(cmd.tag()), tags.next(), "one sample per live tag, in tag order");
        let bytes = Canonical::bytes_of(cmd);
        let back: GameCommand = decode_all(&bytes).expect("decodes");
        assert_eq!(&back, cmd);
        assert_eq!(Canonical::bytes_of(&back), bytes);
    }
    for past in RETIRED.iter().copied().chain(tags.next()) {
        assert!(matches!(decode_all::<GameCommand>(&[past]), Err(CodecError::BadTag { .. })));
    }
}

#[test]
fn every_value_of_every_enum_field_round_trips() {
    let mut all: Vec<GameCommand> = Vec::new();
    all.extend(GAME_OPTIONS.map(|option| ToggleOption { option }.into()));
    all.extend(Quirk::ALL.iter().map(|&quirk| SetQuirk { quirk, reproduced: false }.into()));
    all.extend(l2_kingdom::trade::ALL_GOODS.map(|good| {
        Trade { qty: 1, good, merchant: 1, county: 1 }.into()
    }));
    all.extend(l2_kingdom::siege::ENGINES.map(|engine| {
        OrderEngine { unit: 1, engine, delta: 1 }.into()
    }));
    all.push(ToggleIndustry { county: 1, what: MapToggle::Castle }.into());
    all.push(AnswerBattle { answer: Answer::TakeTheField }.into());
    all.push(SplitArmy { army: 1, basket: SplitBasket::default(), into: SplitInto::Field }.into());
    for cmd in all {
        let back: GameCommand = decode_all(&Canonical::bytes_of(&cmd)).expect("decodes");
        assert_eq!(back, cmd);
    }
}

#[test]
fn a_truncated_command_is_refused() {
    let bytes = Canonical::bytes_of(&GameCommand::from(SetTaxRate { county: 1, rate: 5 }));
    assert!(decode_all::<GameCommand>(&bytes[..bytes.len() - 1]).is_err());
}

fn owned_county() -> Game {
    let mut g = Game::new(7);
    g.kingdom.set_county_count(2);
    g.kingdom.counties[1].owner = 1;
    g.kingdom.counties[1].tax_rate = 1;
    g
}

#[test]
fn apply_from_the_local_slot_is_issue() {
    let (mut a, mut b) = (owned_county(), owned_county());
    let order = SetTaxRate { county: 1, rate: 4 };
    assert!(a.issue(order.clone()));
    b.apply(local(), &order.into());
    assert_eq!(a.kingdom.counties[1].tax_rate, 4);
    assert_eq!(b.kingdom.counties[1].tax_rate, 4);
    assert_eq!(b.player, 1);
}

#[test]
fn a_slot_without_a_seat_changes_nothing() {
    let mut g = owned_county();
    g.apply(PlayerSlot::new(1), &SetTaxRate { county: 1, rate: 4 }.into());
    assert_eq!(g.kingdom.counties[1].tax_rate, 1);
}

#[test]
fn rank_realms_is_the_courts_recount() {
    let mut g = owned_county();
    g.kingdom.realms[1].gold = 5000;
    let t = g.kingdom.tables;
    let want = g.kingdom.realms[1].compute_score(&t);
    assert_ne!(want, g.kingdom.realms[1].score);
    crate::screens::nobles::recount(&mut g);
    assert_eq!(g.kingdom.realms[1].score, want);
}


pub(super) fn seated_question(attacker_owner: u8, defender_owner: u8) -> Game {
    let mut g = Game::new(5);
    g.kingdom.set_county_count(3);
    g.seats = vec![(PlayerSlot::new(0), 1), (PlayerSlot::new(1), 2)];
    (g.kingdom.realms[1].is_human, g.kingdom.realms[2].is_human) = (true, true);
    let q = crate::turn::Question {
        attacker: 0,
        defender: 1,
        county: 1,
        is_siege: false,
        attacker_owner,
        defender_owner,
        attacker_men: 100,
        defender_men: 80,
        attacker_roster: [0; l2_kingdom::unit::TROOP_TYPES],
        defender_roster: [0; l2_kingdom::unit::TROOP_TYPES],
        choice_owner: attacker_owner,
        castle_level: None,
    };
    crate::turn::suspend_on(&mut g, q);
    g
}

/// Ablation: `concerns` in `AnswerBattle::run`.
#[test]
fn a_bystander_seat_cannot_answer_anothers_battle() {
    let mut g = seated_question(1, 3);
    g.apply(PlayerSlot::new(1), &AnswerBattle { answer: Answer::Decline }.into());
    assert!(crate::turn::pending_question(&g).is_some(), "seat 2 answered realm 1's battle");
}

/// Ablation: each clause of `concerns`.
#[test]
fn a_battle_concerns_its_sides_seats_only() {
    let mut g = seated_question(1, 3);
    let mut as_realm = |realm: u8, sides| {
        g.player = realm;
        super::turn::concerns(&g, sides)
    };
    assert!(as_realm(1, Some((1, 3))), "the attacker's seat");
    assert!(as_realm(1, Some((3, 1))), "the defender's seat");
    assert!(!as_realm(2, Some((1, 3))), "a bystander seat");
    assert!(as_realm(2, Some((3, 4))), "no seated side: anyone's");
    assert!(as_realm(2, None), "nothing pending");
    g.seats.truncate(1);
    g.player = 2;
    assert!(super::turn::concerns(&g, Some((1, 3))), "single player is unguarded");
}

/// Ablate `Verb::from_tag` in the decoder (`unwrap_or` a default): a made-up verb is accepted.
#[test]
fn a_command_with_an_unknown_verb_does_not_decode_and_every_verb_has_its_own_tag() {
    let op = BattleOp::Command { men: vec![1], verb: Verb::Merge, at: (1, 2), target: None, queue: false };
    let mut bytes = Canonical::bytes_of(&GameCommand::from(super::BattleOrder { op }));
    let verb_at = bytes.iter().position(|&b| b == Verb::Merge.tag()).expect("the verb byte");
    bytes[verb_at] = 200;
    assert!(decode_all::<GameCommand>(&bytes).is_err());
    let tags: Vec<u8> = [Verb::Move, Verb::AttackMove, Verb::Stop, Verb::Hold, Verb::Line, Verb::Column, Verb::Merge]
        .iter()
        .map(|v| v.tag())
        .collect();
    assert_eq!(tags, (0..7).collect::<Vec<u8>>());
}

/// Issue #15, #300. Ablation: the `lockstep` return in `SetQuirk::run`.
#[test]
fn a_lockstep_game_keeps_the_fixes_it_started_with() {
    let exploit = Quirk::SplitShortfallGoesUneaten;
    let mut g = Game::new(7);
    g.kingdom.options.quirks = g.kingdom.options.quirks.online();
    g.net.lockstep = true;
    SetQuirk { quirk: exploit, reproduced: true }.run(&mut g);
    assert!(g.kingdom.options.quirks.is_fixed(exploit), "refused online");
    SetQuirk { quirk: Quirk::HarvestIgnoresLabourCap, reproduced: false }.run(&mut g);
    assert!(g.kingdom.options.quirks.reproduces(Quirk::HarvestIgnoresLabourCap), "the host's set holds");
    g.net.lockstep = false;
    SetQuirk { quirk: exploit, reproduced: true }.run(&mut g);
    assert!(g.kingdom.options.quirks.reproduces(exploit), "single player keeps the toggle");
    // Ablation: the `own_fixes` arm of `SetQuirk::run`.
    g.net.own_fixes = Some(l2_net::Quirks::FAITHFUL.online());
    SetQuirk { quirk: Quirk::HarvestIgnoresLabourCap, reproduced: false }.run(&mut g);
    assert!(g.own_quirks().is_fixed(Quirk::HarvestIgnoresLabourCap), "a box ticked alone reaches the player's own set too");
}

/// Ablation: the `game.battle` copy in `SetQuirk::run`; the lockstep return before it.
#[test]
fn a_tick_reaches_the_live_battle_but_not_a_network_battle() {
    use l2_sim::runner::{Army, BattleRunner};
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let army = |owner| Army { troops: &[(l2_sim::Troop::Swordsmen, 4u16)], owner, human: true };
    let runner = BattleRunner::deploy_armies(field, 7, army(1), army(2));
    let mut g = Game::new(7);
    g.battle = Some(Box::new(crate::battlefield::LiveBattle::new(runner, 0, 0, 1, None, 1, 1)));
    let q = Quirk::BoxWrapsPastLastColumn;
    g.battle.as_mut().unwrap().runner.ai.quirks = g.kingdom.options.quirks;
    SetQuirk { quirk: q, reproduced: false }.run(&mut g);
    assert!(g.battle.as_ref().unwrap().runner.ai.quirks.is_fixed(q), "a tick in a battle reaches it");
    g.net.lockstep = true;
    SetQuirk { quirk: q, reproduced: true }.run(&mut g);
    assert!(g.battle.as_ref().unwrap().runner.ai.quirks.is_fixed(q), "a network battle keeps the host's set");
}

/// Ablation: the B275 `refresh_estimates` loop in `SetQuirk::run`.
#[test]
fn pressing_the_b275_switch_refreshes_the_grain_forecast() {
    let mut g = Game::new(7);
    g.kingdom.set_county_count(1);
    g.kingdom.season_next = 2;
    let c = &mut g.kingdom.counties[1];
    (c.owner, c.population, c.pop_band, c.fertility) = (1, 500, 2, 0);
    (c.crop[1], c.fields_grain, c.fields_grain_sown, c.fields_grain_standing) = (1_000, 1, 2, 1);
    c.labour[l2_kingdom::tables::JOB_GRAIN_FARMING] = 10_000;
    let tile = l2_kingdom::map::index(10, 10);
    c.set_field_tile(0, Some(tile));
    g.kingdom.campaign.map.terrain[tile] = 7;
    g.kingdom.refresh_estimates(1);
    assert_eq!(g.kingdom.counties[1].grain_grown_expected, 500, "reproduced: +0x202");
    SetQuirk { quirk: Quirk::LostFieldCutsCropAgain, reproduced: false }.run(&mut g);
    assert_eq!(g.kingdom.counties[1].grain_grown_expected, 1_000, "fixed: +0x206");
}
