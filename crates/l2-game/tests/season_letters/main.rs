//! #257: each `Msg_Enqueue` (`0x00472BC5`) of a `Season_Advance` (`0x00448440`) pass, forced
//! in a turn the engine runs frame by frame, and read off the ring the window pulls from.
//! Ablation for every `told` below: `season_letters::post` in `turn/engine/tick.rs`.

use l2_game::message::{category, Record};
use l2_game::Game;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::tables::Weather;

mod fade;
mod held;
mod scroll;
mod window;
mod words;

/// Realm 1 is the seat and holds counties 1 and 2; realms 2..=5 hold 9..=12.
fn world() -> Game {
    let mut g = Game::new(0x5EA5);
    g.player = 1;
    g.prefs.tip_screens = false;
    g.kingdom.set_county_count(12);
    l2_testkit::chain_neighbours!(g.kingdom);
    for id in 1..=12usize {
        let c = &mut g.kingdom.counties[id];
        c.population = 500;
        c.happiness = 70;
        c.grain = 60_000;
    }
    g.kingdom.counties[1].owner = 1;
    g.kingdom.counties[2].owner = 1;
    for realm in 1..=5usize {
        if realm > 1 {
            g.kingdom.counties[7 + realm].owner = realm as u8;
        }
        let r = &mut g.kingdom.realms[realm];
        r.in_play = true;
        r.strength = 3;
        r.gold = 5_000;
        r.lord = realm as u8 - 1;
    }
    g.kingdom.realms[1].is_human = true;
    l2_kingdom::conquest::recount_realm_counties(&g.kingdom.counties, &mut g.kingdom.realms);
    // Summer next: `Weather_UpdateAll` turns Drought to Frost in seasons 4 and 1.
    g.kingdom.season_next = 2;
    g
}

fn army(g: &mut Game, owner: u8, county: u8, men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, county * 4, 4);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u.county = county;
    u.home_county = county;
    u.owner_is_human = owner == 1;
    g.kingdom.campaign.units.spawn(u).expect("a free slot")
}

/// The board has no map to march on: the AI realms have had their steps.
fn ai_turns_over(g: &mut Game) {
    g.kingdom.turn.players_turn_open = true;
    for realm in g.kingdom.realms.iter_mut() {
        realm.ai_step = l2_kingdom::AI_STEP_DONE;
    }
    g.kingdom.realms[1].ai_step = 1;
}

/// One turn through the interactive engine, which leaves the ring undrained; the system
/// letters on it, in order.
fn season(g: &mut Game) -> Vec<Record> {
    ai_turns_over(g);
    let mut step = l2_game::turn::begin_turn(g);
    for _ in 0..l2_game::turn::MAX_TICKS {
        match step {
            l2_game::turn::TurnStep::Done(_) => {
                let mut ring: Vec<Record> = g.messages.open().copied().into_iter().collect();
                ring.extend(g.messages.waiting());
                return ring.into_iter().filter(|r| r.from == 0).collect();
            }
            l2_game::turn::TurnStep::Running => {}
            other => panic!("nobody is at war: {other:?}"),
        }
        step = l2_game::turn::tick_turn(g);
    }
    panic!("the turn never came round");
}

fn told(ring: &[Record], group: u16) -> Record {
    *ring
        .iter()
        .find(|r| r.group == group)
        .unwrap_or_else(|| panic!("no letter {group:#x} on the ring: {:?}", groups(ring)))
}

fn groups(ring: &[Record]) -> Vec<u16> {
    ring.iter().map(|r| r.group).collect()
}

fn men(g: &Game, unit: usize) -> Option<i32> {
    g.kingdom.campaign.units.get(unit).map(|u| u.men)
}

/// `Wages_PayAll` (`0x004ACBD4`) `004a0000.c:5314-5345`, one stage a test.
fn unpaid(stage: u8) -> (Game, usize, Vec<Record>) {
    let mut g = world();
    let unit = army(&mut g, 1, 1, 400);
    g.kingdom.realms[1].gold = 0;
    g.kingdom.realms[1].bankrupt_stage = stage;
    let ring = season(&mut g);
    (g, unit, ring)
}

#[test]
fn unpaid_troops_are_warned_of_once() {
    let (g, unit, ring) = unpaid(0);
    assert_eq!(g.kingdom.realms[1].bankrupt_stage, 1);
    assert_eq!(men(&g, unit), Some(400), "nobody leaves on the first season");
    let r = told(&ring, 0x10E);
    assert_eq!((r.to, r.category, r.county, r.spare), (1, category::NOTICE, 0, 0));
}

#[test]
fn angry_troops_desert_for_three_seasons() {
    for stage in 1..=3u8 {
        let (g, unit, ring) = unpaid(stage);
        assert_eq!(g.kingdom.realms[1].bankrupt_stage, stage + 1);
        assert!(men(&g, unit).is_some_and(|m| m < 400), "Realm_DesertArmies 0x004AD0E8");
        assert_eq!(told(&ring, 0x11F).to, 1);
    }
}

#[test]
fn the_fourth_unpaid_season_is_the_last_warning() {
    let (g, unit, ring) = unpaid(4);
    assert_eq!(g.kingdom.realms[1].bankrupt_stage, 5);
    assert!(men(&g, unit).is_some_and(|m| m < 400));
    assert_eq!(told(&ring, 0x10F).to, 1);
}

#[test]
fn mutiny_destroys_the_armies_and_says_so() {
    let (g, unit, ring) = unpaid(5);
    assert_eq!(g.kingdom.realms[1].bankrupt_stage, 0);
    assert_eq!(men(&g, unit), None, "Realm_DestroyArmies 0x004AD316");
    assert_eq!(told(&ring, 0x110).to, 1);
    assert!(!groups(&ring).contains(&0x111), "0x111 is the other realms' copy");
}

#[test]
fn a_rival_mutiny_is_reported_with_the_rivals_name_and_his_warnings_are_not() {
    let mut g = world();
    let unit = army(&mut g, 3, 10, 400);
    g.kingdom.realms[3].gold = 0;
    g.kingdom.realms[3].bankrupt_stage = 5;
    let warned = army(&mut g, 4, 11, 400);
    g.kingdom.realms[4].gold = 0;
    let ring = season(&mut g);
    assert_eq!(men(&g, unit), None);
    assert_eq!(g.kingdom.realms[4].bankrupt_stage, 1);
    assert!(men(&g, warned).is_some());
    let r = told(&ring, 0x111);
    assert_eq!((r.to, r.spare, r.county), (1, 3, 0), "+0x13 names the lord in the heading");
    for silent in [0x10E, 0x110] {
        assert!(!groups(&ring).contains(&silent), "{silent:#x} was addressed to another realm");
    }
}

/// `Army_Starve` (`0x004ACE5E`) `004a0000.c:5379-5398`.
fn hungry(starvation: i32) -> (Game, usize, Vec<Record>) {
    let mut g = world();
    g.kingdom.options.armies_eat = true;
    g.kingdom.counties[2].grain = 0;
    let unit = army(&mut g, 1, 2, 400);
    g.kingdom.campaign.units.get_mut(unit).expect("the army").starvation = starvation;
    let ring = season(&mut g);
    (g, unit, ring)
}

#[test]
fn an_army_with_no_food_is_unfed_then_starving_then_gone() {
    let (g, unit, ring) = hungry(0);
    assert_eq!(men(&g, unit), Some(400));
    let r = told(&ring, 0x116);
    assert_eq!((r.to, r.category, r.county), (1, category::COUNTY_TALL, 2));

    let (g, unit, ring) = hungry(1);
    assert!(men(&g, unit).is_some_and(|m| m < 400), "Army_Desert");
    assert_eq!(told(&ring, 0x117).county, 2);

    let (g, unit, ring) = hungry(4);
    assert_eq!(men(&g, unit), None, "Army_Destroy");
    assert_eq!(told(&ring, 0x118).county, 2);
}

/// `Weather_UpdateAll` (`0x00449889`) `00440000.c:7208-7219`: the owner must be the seat.
#[test]
fn drought_and_flood_are_told_to_the_county_s_own_lord_only() {
    let mut g = world();
    g.kingdom.options.advanced_farming = true;
    g.kingdom.counties[1].dryness = l2_kingdom::weather::DRYNESS_MAX;
    g.kingdom.counties[2].dryness = l2_kingdom::weather::DRYNESS_MIN;
    g.kingdom.counties[10].dryness = l2_kingdom::weather::DRYNESS_MAX;
    let ring = season(&mut g);
    assert_eq!(g.kingdom.counties[1].weather, Weather::Drought);
    assert_eq!(g.kingdom.counties[2].weather, Weather::Flooding);
    assert_eq!(g.kingdom.counties[10].weather, Weather::Drought);
    let r = told(&ring, 0x8F);
    assert_eq!((r.to, r.category, r.county), (1, category::NOTICE, 0), "the site passes no county");
    told(&ring, 0x90);
    assert_eq!(groups(&ring).iter().filter(|g| **g == 0x8F).count(), 1, "county 10 is realm 3's");
}

/// `Unrest_UpdateAll` (`0x0044AA41`) `00440000.c:7566-7601`.
fn restless(happiness: i32, warned: bool, unrest: u8) -> (Game, Vec<Record>) {
    let mut g = world();
    let c = &mut g.kingdom.counties[2];
    c.happiness = happiness;
    c.unrest_warned = warned;
    c.unrest = unrest;
    let ring = season(&mut g);
    (g, ring)
}

#[test]
fn an_unhappy_county_warns_once_then_counts_up() {
    let (g, ring) = restless(0, false, 0);
    assert!(g.kingdom.counties[2].unrest_warned);
    let r = told(&ring, 0x92);
    assert_eq!((r.to, r.category, r.county), (1, category::COUNTY_NOTICE, 2));

    for (before, group) in [(0u8, 0x96u16), (1, 0x97), (2, 0x98)] {
        let (g, ring) = restless(0, true, before);
        assert_eq!(g.kingdom.counties[2].unrest, before + 1);
        assert_eq!(told(&ring, group).county, 2);
    }
}

/// `County_RaiseRevolt` (`0x004AC185`) clears the owner after `0x99` is enqueued, and
/// enqueues nothing itself.
#[test]
fn revolution_is_told_to_the_lord_who_just_lost_the_county() {
    let (g, ring) = restless(0, true, 3);
    assert_eq!(g.kingdom.counties[2].owner, 0, "County_MakeIndependent");
    assert!(g.kingdom.campaign.units.iter().any(|(_, u)| u.kind == UnitKind::PeasantMob));
    let r = told(&ring, 0x99);
    assert_eq!((r.to, r.county), (1, 2), "to the owner when it was raised, not realm 0");
}

/// `Territory_SecedeMinorBlocks` (`0x0044AE51`) `00440000.c:7683-7689`.
#[test]
fn a_county_cut_off_secedes_and_the_letter_names_it() {
    let mut g = world();
    g.kingdom.counties[5].owner = 1;
    g.kingdom.counties[5].population = 100;
    let ring = season(&mut g);
    assert_eq!(g.kingdom.counties[5].owner, 0);
    let r = told(&ring, 0x7F);
    assert_eq!((r.to, r.county), (1, 5));
}

#[test]
fn two_counties_cut_off_are_lands_dividing() {
    let mut g = world();
    for id in [4usize, 6] {
        g.kingdom.counties[id].owner = 1;
        g.kingdom.counties[id].population = 100;
    }
    g.kingdom.counties[11].owner = 3;
    g.kingdom.counties[11].population = 100;
    g.kingdom.counties[10].population = 900;
    let ring = season(&mut g);
    assert_eq!((g.kingdom.counties[4].owner, g.kingdom.counties[6].owner), (0, 0));
    assert_eq!(g.kingdom.counties[11].owner, 3, "10 and 11 touch");
    assert_eq!(told(&ring, 0x80).county, 0);
    assert!(!groups(&ring).contains(&0x7F));
}

/// `Castle_BuildTick` (`0x004508DE`) `00450000.c:357-362`: variant 1 for a repair.
#[test]
fn a_finished_castle_is_announced_and_a_repair_says_so() {
    for (degraded, variant) in [(1u8, 0), (l2_kingdom::siege::CASTLE_DEGRADED_DAMAGED, 1)] {
        let mut g = world();
        let c = &mut g.kingdom.counties[2];
        c.castle_type = 1;
        c.castle_degraded = degraded;
        c.castle_work_total = 100;
        c.castle_work_left = 0;
        let ring = season(&mut g);
        assert_eq!(g.kingdom.counties[2].castle_degraded, 0);
        let r = told(&ring, 0xA3);
        assert_eq!((r.to, r.category, r.county, r.variant), (1, category::CASTLE, 2, variant));
    }
}
