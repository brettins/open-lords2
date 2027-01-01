use super::*;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

fn two_armies() -> (Kingdom, usize, usize) {
    let mut k = Kingdom::new(1);
    k.realms[1].in_play = true;
    let mut a = Unit::new(UnitKind::Army, 1, 33, 17);
    a.troops[TroopType::Pikeman.index()] = 100;
    a.men = 100;
    let ai = k.campaign.units.spawn(a).unwrap();
    let mut d = Unit::new(UnitKind::Army, l2_kingdom::levy::OWNERLESS, 36, 17);
    d.troops[TroopType::Peasant.index()] = 50;
    d.men = 50;
    let di = k.campaign.units.spawn(d).unwrap();
    (k, ai, di)
}

/// `Battle_Start` (`0x004778A0`, `00470000.c:3104-3118`), multiplayer arm: the
/// lane steps 0..3 and the group 0..1 from the last battle's, which the
/// campaign carries. Ablation: drop the write-back in `begin_fight_in` and the
/// second battle opens at (1, 1) again.
#[test]
fn a_network_game_steps_the_selectors_from_the_last_battle() {
    let (mut k, a, d) = two_armies();
    k.campaign.battle_selectors = (3, 1);
    let seed = l2_sim::runner::DEFAULT_SEED;
    let r = begin_fight_in(&mut k, a, d, None, seed, true).unwrap();
    assert_eq!((r.session().lane, r.session().rally), (0, 0));
    assert_eq!(k.campaign.battle_selectors, (0, 0));
    begin_fight_in(&mut k, a, d, None, seed, true).unwrap();
    begin_fight_in(&mut k, a, d, None, seed, true).unwrap();
    assert_eq!(k.campaign.battle_selectors, (2, 0));
}

/// The single-player arm draws, and what it drew is what the campaign keeps.
#[test]
fn a_solo_game_keeps_the_draw() {
    let (mut k, a, d) = two_armies();
    k.campaign.battle_selectors = (3, 1);
    let r = begin_fight(&mut k, a, d, None, 7).unwrap();
    let s = r.session();
    assert_eq!(s.lane & 1, s.rally, "one value, masked twice");
    assert_eq!(k.campaign.battle_selectors, (s.lane as u8, s.rally as u8));
}

/// An open field's marker tables are what the campaign keeps for the next castle field.
/// Ablation: drop the `battle_markers` write-back in `begin_fight_in`.
#[test]
fn the_campaign_keeps_the_last_open_fields_marker_tables() {
    let (mut k, a, d) = two_armies();
    let r = begin_fight(&mut k, a, d, None, 7).unwrap();
    assert_ne!(r.session().markers, Default::default());
    assert_eq!(k.campaign.battle_markers, r.session().markers);
}

/// The tables are `.bss`, zeroed once per process: a new game and a skirmish read the last
/// battle's. Ablation: empty `carry_battle_markers`.
#[test]
fn a_new_game_and_a_skirmish_read_the_last_battles_marker_tables() {
    let markers = ([[(9, 70); 4], [(40, 5); 4]], [[[(12, 34); 3]; 2], [[(56, 78); 3]; 2]]);
    let mut fresh = crate::Game::new(2);
    crate::setup::carry_battle_markers(&mut fresh, (markers, (0, 0), 0));
    assert_eq!(crate::setup::skirmish_session(&fresh).markers, markers);
}

/// `Battle_Start` 00470000.c:3104-3118 steps the selectors from process globals, and
/// `g_battleCounty` is one too. Ablation: drop `lane, rally` from `skirmish_session`.
#[test]
fn a_new_game_and_a_skirmish_carry_the_selectors_and_the_battle_county() {
    let mut fresh = crate::Game::new(2);
    crate::setup::carry_battle_markers(&mut fresh, (Default::default(), (3, 1), 17));
    let s = crate::setup::skirmish_session(&fresh);
    // Game_NewGame 00490000.c:3362 zeroes the lane; the rally group survives.
    assert_eq!((s.lane, s.rally), (0, 1));
    assert_eq!(fresh.kingdom.campaign.battle_county, 17);
}

/// Siege_RestoreCastleDamage 0x004787A4: `castleDegraded != 2` leaves the fresh scores, 2
/// restores the county's. Ablation: `Some(SiegeScars::default())` on the else arm.
#[test]
fn a_first_assault_keeps_the_fresh_scores_and_a_repeat_takes_the_countys() {
    let (mut k, a, d) = two_armies();
    let mut r = begin_fight_in(&mut k, a, d, Some(0), 7, false).unwrap();
    let fresh = r.castle_damage();
    assert!(fresh.approach_score != 0 || fresh.ramparts_breached != 0, "{fresh:?}");
    k.counties[5].siege_scars.approach_score = 9;
    restore_last_siege(&mut k, 5, &mut r);
    assert_eq!(r.castle_damage(), fresh);
    assert_eq!(k.counties[5].siege_scars.approach_score, 0, "the else arm zeroes the county's");
    k.counties[5].castle_degraded = l2_kingdom::siege::CASTLE_DEGRADED_DAMAGED;
    k.counties[5].siege_scars.approach_score = 9;
    restore_last_siege(&mut k, 5, &mut r);
    assert_eq!(r.castle_damage().approach_score, 9);
}

/// `Battlefield_BuildCastle` 00470000.c:5344, `castleDegraded == 2`: the last siege's cells are on the field the
/// armies are raised on. Ablation: `&[]` for `ruins` in `begin_fight_in`, the guard in `ruins_of`, or the write in
/// `resolve_battle`.
#[test]
fn a_repeat_assault_opens_on_the_last_ones_field() {
    let (mut k, a, d) = two_armies();
    k.campaign.units.get_mut(a).unwrap().besieging_county = 5;
    let mut first = begin_fight_in(&mut k, a, d, Some(3), 7, false).unwrap();
    let water = |r: &l2_sim::BattleRunner| r.field.cells.iter().filter(|c| c.surface == l2_sim::siege::SURFACE_WATER).count();
    let whole = water(&first);
    let ditch = first.field.cells.iter().position(|c| c.surface == l2_sim::siege::SURFACE_WATER).unwrap();
    l2_sim::siege::fill_moat_cell(&mut first.field, &mut first.siege, ditch);
    let (left, mut after) = (first.castle_ruins(), k.clone());
    resolve_fought(&mut after, a, d, 5, Some(3), 7, first).unwrap();
    assert_eq!(after.counties[5].castle_ruins, left);

    k.counties[5].castle_ruins = left;
    let fresh = begin_fight_in(&mut k, a, d, Some(3), 7, false).unwrap();
    assert_eq!(water(&fresh), whole, "not in repair: the block is not read");
    k.counties[5] = after.counties[5].clone();
    let again = begin_fight_in(&mut k, a, d, Some(3), 7, false).unwrap();
    assert_eq!(water(&again), whole - 1);
    assert_eq!(again.field.cells[ditch].surface, l2_sim::siege::SURFACE_FILLED);
}

/// B358. Ablation: the `EngineMarksOutliveTheSiege` test in `ruins_of`, either way.
#[test]
fn an_engine_left_behind_blocks_the_next_assault_unless_fixed() {
    for reproduced in [true, false] {
        let (mut k, a, d) = two_armies();
        k.options.quirks.set_reproduced(l2_net::Quirk::EngineMarksOutliveTheSiege, reproduced);
        k.campaign.units.get_mut(a).unwrap().besieging_county = 5;
        let mut first = begin_fight_in(&mut k, a, d, Some(3), 7, false).unwrap();
        first.field.mark_engine(10, 70, true);
        k.counties[5].castle_ruins = first.castle_ruins();
        k.counties[5].castle_degraded = l2_kingdom::siege::CASTLE_DEGRADED_DAMAGED;
        let again = begin_fight_in(&mut k, a, d, Some(3), 7, false).unwrap();
        let blocked = again.field.cells[70 * l2_sim::terrain::DIM + 10].flags & 0x80 != 0;
        assert_eq!(blocked, reproduced);
    }
}

/// Every campaign battle writes `g_battleCounty`. Ablation: drop the write in `resolve_battle`.
#[test]
fn a_campaign_battle_leaves_its_county_for_the_next_skirmish() {
    let (mut k, a, d) = two_armies();
    resolve(&mut k, Attack::Battle { attacker: a, defender: d }, 12, Answer::TakeTheField, 7);
    assert_eq!(k.campaign.battle_county, 12);
}

/// B295 (#32): `Battle_Start` (`0x004778A0`) leaves `g_aiRallyRequest` and its point as the last battle
/// left them; fixed, every battle starts with none. Ablation: the `reproduces` guard in `begin_fight_in`.
#[test]
fn a_rally_request_outlives_its_battle_unless_fixed() {
    for (reproduced, carried) in [(true, (true, 33, 41)), (false, (false, 0, 0))] {
        let (mut k, a, d) = two_armies();
        k.options.quirks.set_reproduced(l2_net::Quirk::AiRallyOutlivesBattle, reproduced);
        k.campaign.ai_rally = (true, 33, 41);
        let r = begin_fight(&mut k, a, d, None, 7).unwrap();
        assert_eq!((r.ai.rally_request, r.ai.rally_x, r.ai.rally_y), carried, "reproduced {reproduced}");
    }
}

/// The request a battle ends with is what the next one reads. Ablation: the write-back in `conclude_fight`.
#[test]
fn a_battle_hands_its_rally_request_to_the_campaign() {
    let (mut k, a, d) = two_armies();
    let mut r = begin_fight(&mut k, a, d, None, 7).unwrap();
    (r.ai.rally_request, r.ai.rally_x, r.ai.rally_y) = (true, 12, 34);
    conclude_fight(&mut k, a, d, r);
    assert_eq!(k.campaign.ai_rally, (true, 12, 34));
}

/// `UnitOrder_FieldFoot` (`0x0048ACD2`, `00480000.c:4370`) and `UnitOrder_FieldMelee` (`0x0048B02B`, `:4459`): an odd `g_season`
/// sends every computer unit to one point, an even one to two points by turns [V]. Ablations: `season` in `open_fight`; `runner.ai.season` in `deploy_prepared`.
#[test]
fn the_season_says_whether_the_computers_units_march_to_one_point() {
    use l2_sim::ai::Action;
    for (season, points) in [(1, 1), (2, 2), (3, 1), (4, 2)] {
        let (mut k, a, d) = two_armies();
        k.season = season;
        let unit = k.campaign.units.get_mut(a).unwrap();
        unit.troops[TroopType::Peasant.index()] = 200;
        unit.men = 300;
        // `Battle_UpdateStrengthAdvantage` weighs the computer's men against a player's.
        k.campaign.units.get_mut(d).unwrap().owner_is_human = true;
        let mut r = begin_fight(&mut k, a, d, None, 7).unwrap();
        let mut ends = std::collections::BTreeSet::new();
        for _ in 0..1_500 {
            r.run(1);
            ends.extend(r.ai.last_action.iter().filter_map(|a| if let Action::ToEnemyEnd(p) = a { Some(*p) } else { None }));
        }
        assert_eq!(ends.len(), points, "season {season}: {ends:?}");
    }
}

/// A skirmish reads the last campaign's `g_season` [V]. Ablation: `season` in `skirmish_session`.
#[test]
fn a_skirmish_reads_the_last_campaigns_season() {
    let mut game = crate::Game::new(2);
    game.kingdom.season = 3;
    assert_eq!(crate::setup::skirmish_session(&game).season, 3);
}

/// `g_season` (`0x0057C934`) is `.bss`: a skirmish before any campaign reads 0. Ablation: the `season` line in `scenario::title_world`.
#[test]
fn a_skirmish_before_any_campaign_reads_no_season() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = crate::game::Assets::load(&platform.vfs).expect("assets load");
    let tables = l2_kingdom::tables::Tables::DEFAULT;
    let game = crate::scenario::title_world(&assets, l2_net::Quirks::default(), tables).expect("the title world");
    assert_eq!(crate::setup::skirmish_session(&game).season, 0);
}
