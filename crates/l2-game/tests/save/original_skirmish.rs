//! #545: an original save taken inside a skirmish. None is on hand, so each test turns a campaign
//! battle's save into one, block by block, as `Skirmish_Setup` (`0x0042B7F7`) and *Go* leave them.
use l2_formats::save::{Save, UNIT_BASE, UNIT_STRIDE};
use l2_game::game::Assets;
use l2_game::screen::{Ctx, Screen, ScreenId, Transition};
use l2_game::screens::battlefield::BattlefieldScreen;
use l2_game::Game;
use l2_kingdom::tables::Tables;
use l2_sim::{SIDE_A, SIDE_B};

const SEASON: u32 = 0x0057_C934;
const KIND: u32 = 0x0053_E91C;
const ROW: u32 = 0x0056_D590;
const LOCAL_ARMY: u32 = 0x0055_3EFC;
const FOE_ARMY: u32 = 0x0055_3F34;
/// `g_battleMen`: figures from 1, owner `+0x2C`.
const MEN: u32 = 0x0055_4480;
const MAN_STRIDE: u32 = 0x1B0;

struct Patch {
    exe: Vec<u8>,
    bytes: Vec<u8>,
    save: Save,
}

impl Patch {
    fn at(&self, va: u32) -> usize {
        self.save.layout().offset_of(va).expect("a saved address")
    }

    fn set(&mut self, va: u32, value: i32) {
        let o = self.at(va);
        self.bytes[o..o + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn open(&self) -> Save {
        Save::open(&self.exe, &self.bytes).expect("the same length")
    }
}

fn unit(index: usize) -> u32 {
    UNIT_BASE + (index * UNIT_STRIDE) as u32
}

fn campaign_battle(name: &str) -> Option<Patch> {
    let exe = l2_testkit::executable()?;
    let path = l2_testkit::find(&l2_testkit::fixtures_dir()?, name)?;
    let bytes = std::fs::read(path).expect("the fixture reads");
    let save = Save::open(&exe, &bytes).expect("a save");
    Some(Patch { exe, bytes, save })
}

/// `name`'s battle as row `row` of category `kind`; the local player is realm 1 and attacks.
/// `g_season` 0 is what a skirmish holds when no campaign was played first.
fn skirmish_of(name: &str, kind: i32, row: i32) -> Option<Patch> {
    let mut p = campaign_battle(name)?;
    let save = &p.save;
    let (a, b) = (save.i32_at(0x0056_8210).unwrap(), save.i32_at(0x0056_8218).unwrap());
    let foe_was = save.unit(b as usize).unwrap().owner;
    let records = [a, b].map(|n| {
        let o = p.at(unit(n as usize));
        p.bytes[o..o + UNIT_STRIDE].to_vec()
    });
    for (n, record) in [(1, 0), (2, 1), (3, 0), (4, 1)] {
        let o = p.at(unit(n));
        p.bytes[o..o + UNIT_STRIDE].copy_from_slice(&records[record]);
        p.bytes[o] = record as u8 + 1;
    }
    for i in 1..=80 {
        let o = p.at(MEN + i * MAN_STRIDE + 0x2C);
        if p.bytes[o] == foe_was {
            p.bytes[o] = 2;
        }
    }
    let globals = [
        (0x0057_A0F0, 1),
        (0x0056_8210, 1),
        (0x0056_8218, 2),
        (KIND, kind),
        (ROW, row),
        (0x0053_EF5C, 2),
        (LOCAL_ARMY, 1),
        (FOE_ARMY, 2),
        (0x0056_D5CC, 2),
        (SEASON, 0),
    ];
    globals.into_iter().for_each(|(va, v)| p.set(va, v));
    Some(p)
}

macro_rules! skirmish {
    ($($arg:expr),*) => {
        match skirmish_of($($arg),*) {
            Some(p) => p,
            None => l2_testkit::skip!("no fixture or no Lords2.exe"),
        }
    };
}

fn load(p: &Patch) -> Game {
    l2_game::scenario::from_save(&p.open(), Tables::DEFAULT).expect("loads")
}

fn alive(game: &Game) -> Vec<(u8, u8)> {
    let r = &game.battle.as_ref().expect("a battle").runner;
    r.fighters.iter().filter(|f| r.sim.figures[f.sim].is_alive()).map(|f| (f.x, f.y)).collect()
}

/// `DAT_0057A0F0`, block 201; the men stand where the save has them, and the *Before* armies are
/// records 3 and 4. Ablations: `live.skirmish = true`, `lay_over`, and `begin` in `saved_skirmish::resume`;
/// the `saved_skirmish::resume` arm of `scenario::from_save` (season 0 is refused).
#[test]
fn a_skirmish_save_loads_as_a_skirmish_and_ends_on_the_ratings_sheet() {
    let p = skirmish!("battle-during.sav", 0, 3);
    let campaign = l2_testkit::fixture!("battle-during.sav");
    let campaign = l2_game::scenario::from_save(&campaign, Tables::DEFAULT).expect("loads");
    let mut game = load(&p);
    assert_eq!(alive(&game), alive(&campaign), "every man where the save put him");
    let live = game.battle.as_ref().unwrap();
    assert!(live.skirmish);
    assert_eq!((live.attacker, live.defender, live.castle_level), (1, 2, None));
    assert_eq!(game.battle_master.local_side(), SIDE_B);
    let last = game.battle_master.last;
    assert_eq!((last.mine.0.troops, last.theirs.0.troops), ([128, 0, 0, 25, 0, 25, 0], [122, 0, 0, 0, 0, 60, 0]));
    assert_eq!(last.realms, (1, 2));
    assert_eq!(game.kingdom.realms[2].shield_index, p.open().realm(2).unwrap().shield_index);

    let dir = std::env::temp_dir().join(format!("l2-545-{}", std::process::id()));
    let _saves = l2_game::saves::scoped_dir(&dir);
    assert!(game.issue(l2_game::command::BattleOrder { op: l2_game::battlefield::BattleOp::Autocalc }));
    let assets = Assets::placeholder();
    let t = BattlefieldScreen::new().update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(t, Transition::Replace(ScreenId::Ratings));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `Skirmish_SetupEnemyLord` (`0x0042BA40`): a local player who defends owns record 2.
/// Ablation: `side` as `SIDE_B` in `saved_skirmish::resume`.
#[test]
fn a_defenders_save_puts_him_on_the_defending_side() {
    let mut p = skirmish!("battle-during.sav", 1, 0);
    p.set(LOCAL_ARMY, 2);
    p.set(FOE_ARMY, 1);
    let game = load(&p);
    assert_eq!(game.battle_master.local_side(), SIDE_A);
    assert_eq!(game.battle_master.last.mine.0.men, 182);
}

/// `Battle_EnterScreen` (`0x00477C89`): `g_castleLevel = DAT_0056D590`, the list row. The siege engines are in the unit records.
/// Ablation: `level` as `None` in `saved_skirmish::resume`.
#[test]
fn a_skirmish_siege_is_fought_at_its_own_castle() {
    let p = skirmish!("siege-sieging.sav", 2, 7);
    let campaign = l2_testkit::fixture!("siege-sieging.sav");
    let campaign = l2_game::scenario::from_save(&campaign, Tables::DEFAULT).expect("loads");
    let game = load(&p);
    let live = game.battle.as_ref().unwrap();
    assert_eq!((live.skirmish, live.castle_level), (true, Some(7)));
    assert!(live.runner.siege.skirmish);
    assert_eq!(alive(&game), alive(&campaign));
}

/// Category 3, whose `.skr` file no block names: the marker tables come from blocks 90 and 91.
/// Ablation: the `battle_markers` line, or the homes in `saved_skirmish::ground`.
#[test]
fn a_skirmish_from_a_file_keeps_the_saves_ground_and_markers() {
    let p = skirmish!("battle-during.sav", 3, 0);
    let live = load(&p).battle.expect("a battle");
    let field = &live.runner.field;
    assert_eq!(field.enemy_end[1], [(5, 22), (73, 16), (43, 16), (49, 16)]);
    assert_eq!(field.rally[0][1], [(31, 42), (31, 39), (36, 39)]);
    assert_eq!((field.home_side0, field.home_side4), ((42, 42), (23, 7)));
    let save = p.open();
    let terrain: Vec<u8> = (0..6400).map(|c| save.u8_at(0x0054_40E0 + c * 8).unwrap()).collect();
    assert_eq!(field.cells.iter().map(|c| c.terrain).collect::<Vec<_>>(), terrain);
}

/// `Battlefield_BuildRandom` (`0x0047AAA3`): row 3 is sheet 3 of `batfiel2.pl8`, and 13 in category 1.
/// Ablation: the category 0 and 1 arm of `saved_skirmish::ground`.
#[test]
fn an_open_field_keeps_the_homes_of_its_own_row() {
    use l2_sim::terrain::FieldSheets;
    let fields = [0, 1].map(|kind| (kind, skirmish_of("battle-during.sav", kind, 3)));
    // The skirmish sheets alone, so that no campaign field in this process changes.
    l2_game::batfield::publish_from(|name| {
        (name == FieldSheets::SKIRMISH_FILE).then(|| l2_testkit::read_install(name)).flatten()
    });
    let mut homes = Vec::new();
    for (kind, p) in fields {
        let Some(p) = p else { l2_testkit::skip!("no fixture or no Lords2.exe") };
        let built = l2_game::batfield::skirmish_field(kind as usize, 3, 0);
        let live = load(&p).battle.expect("a battle");
        let field = &live.runner.field;
        assert_eq!((field.home_side0, field.home_side4), (built.home_side0, built.home_side4));
        homes.push((built.home_side0, built.home_side4));
    }
    assert_ne!(homes[0], homes[1], "the two rows are different fields");
}

/// Blocks 92, 93, 23, 191, 186 to 189 and 192, which `Battle_EnterScreen` (`0x00477C89`) leaves as loaded.
/// `SEED` draws lane 3, group 1; a new `Game` has 0, 0. Ablations: `saved_selectors`, `resumed: true`, the
/// playlist, `keep_ai` and the `kingdom.season` line in `saved_skirmish::resume`.
#[test]
fn the_computer_goes_on_with_the_plans_it_was_saved_with() {
    let mut p = skirmish!("siege-sieging.sav", 2, 7);
    let budget = p.at(0x0055_3080 + p.save.i32_at(0x0056_53F8).unwrap() as u32);
    p.bytes[budget] = 77;
    p.set(SEASON, 3);
    assert_eq!(keeps_its_plans(&mut p), (3, 77));
}

/// The same blocks in a campaign's battle and siege (#553). Ablations: `resumed` false in `resume_fight`, `keep_ai` in
/// `saved_battle::resume`, `season` in `open_fight`.
#[test]
fn a_campaign_battle_goes_on_with_the_computers_plans_too() {
    for name in ["battle-during.sav", "siege-sieging.sav"] {
        let mut p = match campaign_battle(name) {
            Some(p) => p,
            None => l2_testkit::skip!("no fixture or no Lords2.exe"),
        };
        let season = p.save.i32_at(SEASON).unwrap() as u8;
        assert!((1..=4).contains(&season));
        assert_eq!(keeps_its_plans(&mut p).0, season, "{name}");
    }
}

/// Returns `Ai`'s season and engagement budget.
fn keeps_its_plans(p: &mut Patch) -> (u8, i32) {
    let plans = [(0x0055_3070, 5), (0x0055_3F28, 6), (0x0056_D89C, 1), (0x0052_2F70, 31), (0x0052_2F74, 42)];
    plans.into_iter().for_each(|(va, v)| p.set(va, v));
    let mut last = (0, 0);
    for (lane, group) in [(2, 0), (1, 1)] {
        p.set(0x0056_D6B0, lane);
        p.set(0x0053_F654, group);
        let game = load(p);
        let ai = &game.battle.as_ref().unwrap().runner.ai;
        assert_eq!((ai.approach_lane, ai.rally_group), (lane as usize, group as usize));
        assert_eq!((ai.commit_counter, ai.engagement_count), (5, 6));
        assert_eq!((ai.rally_request, ai.rally_x, ai.rally_y), (true, 31, 42));
        assert_eq!(game.kingdom.season, ai.season, "the next skirmish reads it too");
        last = (ai.season, ai.engagement_budget);
    }
    last
}

/// A finished campaign battle leaves `DAT_0057A0F0` clear and a save from the map holds phase 0.
/// Ablation: the first `if` of `saved_skirmish::resume`.
#[test]
fn a_campaign_save_is_still_a_campaign() {
    for name in ["battle-during.sav", "battle-before.sav"] {
        let save: Save = l2_testkit::fixture!(name);
        let game = l2_game::scenario::from_save(&save, Tables::DEFAULT).expect("loads");
        assert!(game.battle.as_ref().is_none_or(|b| !b.skirmish), "{name}");
        assert!(game.kingdom.campaign.units.iter().count() > 0, "{name}");
    }
}
