//! #160: the census. Every command in `commands!` has a row: payloads a seat may
//! not send, or the reason it names nothing to check.

use super::*;
use l2_kingdom::divide::{SplitBasket, SplitInto};
use l2_kingdom::field::FieldType;
use l2_kingdom::industry::MapToggle;
use l2_kingdom::levy::LevyBasket;
use l2_kingdom::siege::Engine;
use l2_kingdom::tables::Commodity;
use l2_kingdom::trade::Good;
use l2_kingdom::unit::{Unit, UnitKind};
use crate::net::digest;

const OPT_OUT: &[(&str, &str)] = &[
    ("PayForHelp", "pays the sender's own ally the price the world holds"),
    ("SetQuirk", "any seat's options page; #15's online fixes are refused in `SetQuirk::run`"),
    ("RankRealms", "recounts every realm; names nothing"),
    ("EndTurn", "the sender's own turn"),
    ("AnswerBattle", "`concerns` in its run; the chooser is #160's battle step"),
    ("TakeTheField", "`take_the_field` tests the seat"),
    ("FinishBattle", "`concerns` in its run; battle-over is #160's battle step"),
    ("DismissReport", "`concerns` in its run"),
    ("BattleOrder", "`concerns` in its run; the ops' indices are #160's battle step"),
    ("BeginMove", "rebuilds the shared move-cost map; names nothing"),
];

struct World {
    game: Game,
    mine: usize,
    mine2: usize,
    rival: usize,
}

/// Slot 0 (the host) plays realm 1, slot 1 realm 2; county 1 is realm 1's, 2 realm 2's.
fn world() -> World {
    let mut game = Game::new(5);
    game.kingdom.set_county_count(3);
    game.kingdom.counties[1].owner = 1;
    game.kingdom.counties[2].owner = 2;
    game.seats = vec![(PlayerSlot::new(0), 1), (PlayerSlot::new(1), 2)];
    let mut spawn = |owner, x| game.kingdom.campaign.units.spawn(Unit::new(UnitKind::Army, owner, x, 10)).unwrap();
    let (mine, mine2, rival) = (spawn(2, 10), spawn(2, 11), spawn(1, 20));
    World { game, mine, mine2, rival }
}

fn hostile(w: &World) -> Vec<GameCommand> {
    let (mine, rival) = (w.mine, w.rival);
    let levy = LevyBasket::default();
    let castle = |county, tile| SplitInto::Castle { county, tile };
    vec![
        OrderCastle { county: 1, castle: 1 }.into(),
        OrderCastle { county: 17, castle: 1 }.into(),
        MoveUnit { unit: mine, dest: (20, 10), merge: rival }.into(),
        MoveUnit { unit: mine, dest: (20, 10), merge: 70_000 }.into(),
        ValidateSiegeLink { unit: rival }.into(),
        Trade { qty: -10, good: Good::Grain, merchant: 0, county: 1 }.into(),
        Trade { qty: 10, good: Good::Grain, merchant: 0, county: 99 }.into(),
        FormAlliance { offerer: 6 }.into(),
        FormAlliance { offerer: 0 }.into(),
        OrderEngine { unit: rival, engine: Engine::BatteringRam, delta: -1 }.into(),
        LiftSiege { unit: rival }.into(),
        SendSupplies { from: 1, to: 2, grain: 500, cattle: 5 }.into(),
        SendSupplies { from: 17, to: 2, grain: 500, cattle: 5 }.into(),
        SendSupplies { from: 2, to: 40, grain: 1, cattle: 0 }.into(),
        ToggleOption { option: GameOption::AdvancedFarming }.into(),
        SetTaxRate { county: 1, rate: 5 }.into(),
        SetRation { county: 200, level: 4 }.into(),
        SetRationSplit { county: 1, split: 10, sweep: true }.into(),
        RaiseArmy { county: 1, basket: levy.clone(), happiness_cost: 0, hire: None }.into(),
        RaiseArmy { county: 30, basket: levy, happiness_cost: 0, hire: None }.into(),
        SplitArmy { army: rival, basket: SplitBasket::default(), into: SplitInto::Field }.into(),
        SplitArmy { army: mine, basket: SplitBasket::default(), into: castle(2, (1, 250)) }.into(),
        SplitArmy { army: mine, basket: SplitBasket::default(), into: castle(50, (1, 1)) }.into(),
        LeaveCastle { unit: rival }.into(),
        DisbandArmy { army: rival }.into(),
        MoveUnit { unit: rival, dest: (5, 5), merge: 0 }.into(),
        MoveUnit { unit: mine, dest: (5, 64), merge: 0 }.into(),
        MoveLabour { county: 1, from: 0, to: 1, icons: 1 }.into(),
        BalanceLabour { county: 1, cluster: 0, fill: true }.into(),
        BalanceAllLabour { county: 33 }.into(),
        PaintField { county: 1, tile: 0, kind: FieldType::Fallow }.into(),
        PaintField { county: 9000, tile: 0, kind: FieldType::Fallow }.into(),
        ToggleIndustry { county: 1, what: MapToggle::Industry(Commodity::Stone) }.into(),
        ToggleIndustry { county: 99, what: MapToggle::Industry(Commodity::Stone) }.into(),
        SendLetter { to: 6, kind: 1, gold: 0, county: 0, text: String::new() }.into(),
        SendLetter { to: 1, kind: 0, gold: -5, county: 0, text: String::new() }.into(),
        PostLetter { to: 9, kind: 1, gold: 0, county: 0 }.into(),
        PostLetter { to: 3, kind: 0, gold: -100, county: 0 }.into(),
        GiftReply { from: 6, gold: 0 }.into(),
        EndAllianceReply { with: 255 }.into(),
        SetWeaponType { county: 1, weapon: 0 }.into(),
        SetWeaponType { county: 99, weapon: 0 }.into(),
        SetIndustryShare { county: 1, share: 50 }.into(),
        SetIndustryShare { county: 99, share: 50 }.into(),
        ToComputer { realm: 1 }.into(),
    ]
}

fn name(cmd: &GameCommand) -> String {
    format!("{cmd:?}").split('(').next().unwrap_or_default().to_string()
}

/// A command added to `commands!` without a row here fails.
#[test]
fn every_command_has_a_census_row() {
    let w = world();
    let sent: Vec<String> = hostile(&w).iter().map(name).collect();
    for &n in GameCommand::NAMES {
        let opted = OPT_OUT.iter().any(|&(o, _)| o == n);
        assert!(sent.iter().any(|s| s == n) != opted, "{n}: a hostile payload or an opt-out, not both");
    }
    for (n, why) in OPT_OUT {
        assert!(GameCommand::NAMES.contains(n) && !why.is_empty(), "{n}");
    }
}

/// Ablation: `self.refusal(command)` in `Game::apply`; each `Claim` arm of `admits`.
#[test]
fn a_seat_naming_what_is_not_its_own_changes_nothing() {
    let mut w = world();
    for cmd in hostile(&w) {
        let before = (digest(&w.game), w.game.net.refused);
        w.game.apply(PlayerSlot::new(1), &cmd);
        assert_eq!(w.game.net.refused, before.1 + 1, "admitted: {cmd:?}");
        assert_eq!(digest(&w.game), before.0, "changed the world: {cmd:?}");
    }
}

/// Ablation: `OwnCounty`/`OwnUnit` testing a rival's instead of the sender's.
#[test]
fn a_seat_naming_its_own_is_admitted() {
    let mut w = world();
    let (mine, mine2) = (w.mine, w.mine2);
    w.game.player = 2;
    let own: Vec<GameCommand> = vec![
        OrderCastle { county: 2, castle: 1 }.into(),
        MoveUnit { unit: mine, dest: (11, 10), merge: mine2 }.into(),
        MoveUnit { unit: mine, dest: (63, 63), merge: 0 }.into(),
        SendSupplies { from: 2, to: 1, grain: 1, cattle: 0 }.into(),
        PostLetter { to: 1, kind: 0, gold: 0, county: 0 }.into(),
        ToggleOption { option: GameOption::Exploration }.into(),
    ];
    for cmd in own {
        assert_eq!(w.game.refusal(&cmd), None, "{cmd:?}");
    }
    w.game.player = 1;
    assert_eq!(w.game.refusal(&ToComputer { realm: 2 }.into()), None, "the host's");
}

/// [D] CNEW-garrison-lifecycle: a march's `+0x152` merge target is claimed as the sender's, since
/// `Unit_EnterOccupiedTile` (`0x004658C1`) merges one owner's armies only. Its ablation: the
/// `OwnUnit(o.merge)` push in `admit.rs`.
#[test]
fn a_march_that_names_a_rivals_army_to_merge_is_refused() {
    let mut w = world();
    w.game.player = 2;
    let cmd: GameCommand = MoveUnit { unit: w.mine, dest: (20, 10), merge: w.rival }.into();
    assert_eq!(w.game.refusal(&cmd), Some(Claim::OwnUnit(w.rival)));
}
