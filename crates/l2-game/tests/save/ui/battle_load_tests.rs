use super::*;
use l2_game::battlefield::LiveBattle;
use l2_game::screens::setup::SetupPage;
use l2_kingdom::unit::{Unit, UnitKind};
use l2_sim::runner::{Army, BattleRunner};
use l2_sim::Troop;

const NAME: &str = "fight";

/// A world with a battle in flight, on a field built from no asset.
fn fighting() -> Game {
    let mut game = furnished(0x5409);
    let units = &mut game.kingdom.campaign.units;
    let mut spawn = |owner| units.spawn(Unit::new(UnitKind::Army, owner, 10, 10)).expect("a unit slot");
    let (attacker, defender) = (spawn(1), spawn(2));
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 12u16)], owner: 1, human: true },
        Army { troops: &[(Troop::Peasants, 8u16)], owner: 2, human: false },
    );
    game.battle = Some(Box::new(LiveBattle::new(runner, attacker, defender, 1, None, 1, 1)));
    game
}

fn skirmishing() -> Game {
    let mut game = fighting();
    game.battle.as_deref_mut().expect("a battle").skirmish = true;
    game
}

/// The stack after `save` is loaded by the in-game box over `open`, without the new game's own tip and message.
fn loaded_over(tag: &str, save: &Game, open: &[ScreenId], mut game: Game) -> Vec<ScreenId> {
    let _own = Saves::new(tag);
    saves::write(NAME, save).expect("write");
    let assets = Assets::placeholder();
    let mut m = Machine::new(open[0]);
    for &id in &open[1..] {
        m.push(id);
    }
    m.push(ScreenId::SaveLoad(Mode::Load));
    load_typed(&mut m, &mut game, &assets);
    m.ids().into_iter().filter(|id| !matches!(id, ScreenId::Tip | ScreenId::Message)).collect()
}

const PAGE: ScreenId = ScreenId::Setup(SetupPage::Skirmish);

fn load_typed(m: &mut Machine, game: &mut Game, assets: &Assets) {
    let mut events: Vec<Event> = [Event::KeyDown(Key::Backspace); 12].to_vec();
    events.extend(NAME.chars().map(Event::Text));
    events.push(Event::KeyDown(Key::Enter));
    drive(m, game, assets, &events);
    settle(m, game, assets);
}

/// #453, `FUN_004976A1` (`0x004976A1`): `g_battlePhase == 2` lands on `0x29` from the title too. [V]
/// Ablation, run: `landing`'s `Some(_)` arm set to `Landing::Map` leaves the map on top.
#[test]
fn a_mid_battle_save_loaded_from_the_title_lands_on_the_battlefield_over_the_map() {
    let _own = Saves::new("title-battle");
    saves::write(NAME, &fighting()).expect("write");
    let (mut game, assets) = bare();
    let setup = ScreenId::Setup(SetupPage::Load);
    let mut m = Machine::new(setup);
    load_typed(&mut m, &mut game, &assets);

    assert!(game.battle.is_some(), "the save's battle was read");
    let ids = m.ids();
    assert_eq!(ids[1..], [ScreenId::Campaign, ScreenId::Battlefield], "{ids:?}");

    let frame = |g: &Game| g.battle.as_deref().expect("a battle").runner.tick;
    game.battle.as_deref_mut().expect("a battle").paused = false;
    let before = frame(&game);
    for _ in 0..20 {
        m.update(&mut Ctx { game: &mut game, assets: &assets });
    }
    assert!(frame(&game) > before, "the battle runs");
}

/// #453: the in-game load box leaves one `Campaign` under the battlefield.
/// Ablation, run: `of_a_game` in `Machine::land` made always false leaves two `Campaign`s.
#[test]
fn a_mid_battle_save_loaded_in_game_lands_on_the_battlefield_over_the_map() {
    let _own = Saves::new("in-game-battle");
    saves::write(NAME, &fighting()).expect("write");
    let (mut game, assets) = bare();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::SaveLoad(Mode::Load));
    load_typed(&mut m, &mut game, &assets);
    assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::Battlefield]);
}

/// #453. Ablation, run: `usize::from(front)` dropped from `Machine::land` loses the setup page below the map.
#[test]
fn a_save_with_no_battle_loaded_from_the_title_lands_on_the_map() {
    let _own = Saves::new("title-map");
    saves::write(NAME, &furnished(0x5409)).expect("write");
    let (mut game, assets) = bare();
    let mut m = Machine::new(ScreenId::Setup(SetupPage::Load));
    load_typed(&mut m, &mut game, &assets);
    let ids = m.ids();
    assert_eq!(ids[1], ScreenId::Campaign, "{ids:?}");
    assert!(!ids.contains(&ScreenId::Battlefield), "{ids:?}");
}

/// #453, `Battle_CheckOutcome` (`0x00477DFC`): a skirmish, `DAT_0057A0F0`, ends in the front end. [V]
/// Ablation, run: `landing`'s `b.skirmish` arm dropped puts `Campaign` under the battlefield.
#[test]
fn a_skirmish_save_loaded_from_the_title_has_no_map_under_it() {
    let _own = Saves::new("title-skirmish");
    saves::write(NAME, &skirmishing()).expect("write");
    let (mut game, assets) = bare();
    let mut m = Machine::new(ScreenId::Setup(SetupPage::Load));
    load_typed(&mut m, &mut game, &assets);
    assert_eq!(m.ids()[1..], [ScreenId::Battlefield]);
}

/// #456, `FUN_004976A1` (`0x004976A1`): `g_battlePhase == 0` is screen 0 whatever was open. [V]
/// Ablation, run: `landing`'s `None` arm set to `Transition::Pop` ends on the skirmish page.
#[test]
fn a_campaign_save_loaded_from_a_skirmish_lands_on_its_map() {
    let ids = loaded_over("skirmish-map", &furnished(0x5409), &[PAGE, ScreenId::Battlefield], skirmishing());
    assert_eq!(ids, [PAGE, ScreenId::Campaign]);
}

/// #456. Ablation, run: `Battlefield` dropped from `of_a_game` in `Machine::land` leaves the skirmish's
/// battlefield under the map.
#[test]
fn a_mid_battle_campaign_save_loaded_from_a_skirmish_has_its_map_under_the_battlefield() {
    let ids = loaded_over("skirmish-battle", &fighting(), &[PAGE, ScreenId::Battlefield], skirmishing());
    assert_eq!(ids, [PAGE, ScreenId::Campaign, ScreenId::Battlefield]);
}

/// #456, `Battle_CheckOutcome` (`0x00477DFC`): a skirmish ends in the front end. [V]
/// Ablation, run: `landing`'s `b.skirmish` arm dropped keeps `Campaign` under the battlefield.
#[test]
fn a_skirmish_save_loaded_from_a_campaign_has_no_map_under_it() {
    let map = [PAGE, ScreenId::Campaign];
    assert_eq!(loaded_over("map-skirmish", &skirmishing(), &map, furnished(1)), [PAGE, ScreenId::Battlefield]);
    let battle = [PAGE, ScreenId::Campaign, ScreenId::Battlefield];
    assert_eq!(loaded_over("battle-skirmish", &skirmishing(), &battle, fighting()), [PAGE, ScreenId::Battlefield]);
}

/// #456: `g_screenId = 0` closes what was open over the map. [V]
/// Ablation, run: the last `truncate(at)` in `Machine::land` dropped leaves the panel and the box up.
#[test]
fn a_load_over_a_county_panel_lands_on_the_bare_map() {
    let open = [ScreenId::Campaign, ScreenId::Village(1)];
    assert_eq!(loaded_over("panel", &furnished(0x5409), &open, furnished(1)), [ScreenId::Campaign]);
}
