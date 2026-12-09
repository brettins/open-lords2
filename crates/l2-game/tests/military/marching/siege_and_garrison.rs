#![allow(unused_imports)]
use super::*;
use super::selection_and_orders::*;
use super::merging::*;
use super::movement_and_turn::*;
use super::rendering::*;
use super::*;
use super::battle_part::*;
use super::raising::*;
use super::division::*;
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::battlefield as bf;
use l2_game::screens::{armoury, army, battle, divide, info, map};
use l2_game::Game;
use l2_kingdom::map::{flags, CampaignMap, MAP_DIM, MAP_TILES};
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::MercenaryBands;
use l2_view::campaign;

#[test]
fn clicking_a_besieging_army_opens_the_siege_screen() {
    let (mut g, a, mut m) = on_the_map();
    let (camp, _) = adjacent_pair(|x| x < 30);
    g.kingdom.counties[2].castle_type = 2;
    let garrison = army_at(&mut g, 2, 2, 120, (camp.0, camp.1 + 2));
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 2)]).unwrap();

    let id = army_at(&mut g, 1, 1, 400, camp);
    g.kingdom.campaign.units.get_mut(id).unwrap().besieging_county = 2;
    g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = id as u8;

    click(&mut m, &mut g, &a, pixel(camp.0, camp.1).unwrap());
    assert_eq!(
        m.top_id(),
        Some(ScreenId::Siege(id)),
        "a besieging army is a siege, not a march order",
    );
}

#[test]
fn a_besieger_whose_garrison_has_gone_takes_orders_instead_of_opening_the_siege() {
    let (mut g, a, mut m) = on_the_map();
    let (camp, there) = adjacent_pair(|x| x < 30);
    let id = army_at(&mut g, 1, 1, 400, camp);
    g.kingdom.campaign.units.get_mut(id).unwrap().besieging_county = 2;

    click(&mut m, &mut g, &a, pixel(camp.0, camp.1).unwrap());
    assert_eq!(m.top_id(), Some(ScreenId::Campaign), "no siege screen: the link was stale");
    assert_eq!(
        g.kingdom.campaign.units.get(id).unwrap().besieging_county,
        0,
        "and the click is what cleared it",
    );
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| u.moving), "orders taken");
}

/// `Army_LeaveCastle`'s body `FUN_00437535` (`0x004374C4`) ends
/// `if (unit.besiegedBy && Battle_BeginFromCampaign(unit, unit.besiegedBy))
/// g_battleCounty = county;` — the marching garrison is `g_battleArmyA`, the
/// besieger `g_battleArmyB`,
/// occupant's. It used to march out onto its besieger and fight nothing.
#[test]
fn a_garrison_that_marches_out_onto_its_besieger_raises_the_battle_prompt() {
    let (mut g, a, mut m) = on_the_map();
    let (keep, camp) = adjacent_pair(|x| x < 30);
    g.kingdom.counties[1].castle_type = 2;

    let garrison = army_at(&mut g, 1, 1, 200, keep);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 1)]).unwrap();

    let besieger = army_at(&mut g, 2, 2, 300, camp);
    g.kingdom.campaign.units.get_mut(besieger).unwrap().besieging_county = 1;
    g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = besieger as u8;

    let out = g.leave_castle(garrison);
    assert!(
        matches!(out, l2_kingdom::conquest::LeftCastle::Marched { sortie: Some(b), .. }
            if b == besieger),
        "she marched, carrying the besieger: {out:?}",
    );

    let q = l2_game::turn::pending_question(&g).expect("the sortie is on the table");
    assert_eq!((q.attacker, q.defender), (garrison, besieger), "the marcher attacks");
    assert_eq!(q.county, 1, "g_battleCounty is the county left");
    assert!(!q.is_siege, "a field battle: Battle_BeginFromCampaign clears g_battleIsSiege");

    run_until(&mut m, &mut g, &a, "the sortie prompt", |m, _| {
        m.top_id() == Some(ScreenId::BattlePrompt)
    });
    assert!(
        g.kingdom.campaign.units.get(garrison).is_some()
            && g.kingdom.campaign.units.get(besieger).is_some(),
        "and nothing is resolved while the question stands",
    );
}

/// `County_MakeIndependent` (`0x004AC3C6`) ends `if (garrison) FUN_00437535(garrison, county)`, so
/// the besieged garrison of a county that goes independent marches out onto its besieger as
/// `Army_LeaveCastle` does. Ablation: `raise_sorties` without its loop.
#[test]
fn a_besieged_garrison_whose_county_goes_independent_raises_the_sortie_prompt() {
    let (mut g, _, _) = on_the_map();
    let (keep, camp) = adjacent_pair(|x| x < 30);
    g.kingdom.counties[1].castle_type = 2;
    let garrison = army_at(&mut g, 1, 1, 200, keep);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 1)]).unwrap();
    let besieger = army_at(&mut g, 2, 2, 300, camp);
    g.kingdom.campaign.units.get_mut(besieger).unwrap().besieging_county = 1;
    g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = besieger as u8;

    let sortie = g.kingdom.make_county_independent(1).expect("the garrison was besieged");
    assert!(l2_game::turn::pending_question(&g).is_none(), "the kingdom fights nothing itself");
    l2_game::turn::raise_sorties(&mut g, &[sortie]);

    let q = l2_game::turn::pending_question(&g).expect("the sortie is on the table");
    assert_eq!((q.attacker, q.defender, q.county), (garrison, besieger, 1));
    assert!(!q.is_siege, "a field battle, as for `Army_LeaveCastle`");
}

/// `0x004DC5A8` record 0 is `Army_LeaveCastle` (`0x004374C4`) where the field
/// table has the move button. Ablation: make the `(0, true)` arm in the info
/// panel's button match `(9, true)` and the garrison stays in.
#[test]
fn the_garrisoned_panels_first_button_marches_the_garrison_out() {
    let (mut g, a, mut m) = on_the_map();
    let (keep, _) = adjacent_pair(|x| x < 30);
    g.kingdom.counties[1].castle_type = 2;
    let garrison = army_at(&mut g, 1, 1, 200, keep);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 1)]).unwrap();

    m.push(ScreenId::Info(info::Target::Unit(garrison)));
    click(&mut m, &mut g, &a, info_button(0));

    let u = g.kingdom.campaign.units.get(garrison).expect("she marched, not died");
    assert_eq!(u.garrison_county(), 0, "unit.garrisonCounty = 0");
    assert_eq!(g.kingdom.counties[1].garrison_unit(), 0, "county.garrisonUnit = 0");
    assert_ne!(u.tile(), keep, "Map_FindFreeTileNear moved her off the keep");
    assert_eq!(m.top_id(), Some(ScreenId::Campaign), "g_screenId = 0");
    assert!(g.begin_move_order.is_none(), "and it is not the move button");
}


/// `Panel_MoveButton` (`0x004371CE`): a `+0x199` besieger gets `Ui_OpenConfirm(0xd, …,
/// Map_BeginMoveSelection)` first, and `Unit_OrderMove` (`0x004A98FE`)'s `Siege_Break` lifts the
/// siege only when the march is given. CNEW-garrison-lifecycle. Its ablation: the `LiftSiege` arm in the info panel.
#[test]
fn the_move_button_asks_to_lift_the_siege_and_the_march_lifts_it() {
    let (mut g, a, mut m) = on_the_map();
    let (camp, there) = adjacent_pair(|x| x < 30);
    g.kingdom.counties[2].castle_type = 2;
    let garrison = army_at(&mut g, 2, 2, 120, (camp.0, camp.1 + 2));
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 2)]).unwrap();
    let id = army_at(&mut g, 1, 1, 400, camp);
    g.kingdom.campaign.units.get_mut(id).unwrap().besieging_county = 2;
    g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = id as u8;

    m.push(ScreenId::Info(info::Target::Unit(id)));
    click(&mut m, &mut g, &a, info_button(0));
    let lift = l2_game::screens::confirm::Ask::LiftSiege { unit: id };
    assert_eq!(m.top_id(), Some(ScreenId::Confirm(lift)));
    assert_eq!(g.kingdom.campaign.units.get(id).map(|u| u.besieging_county), Some(2), "not yet");

    press_and_wait(&mut m, &mut g, &a, on(l2_game::screens::battlefield::CONFIRM_YES));
    tick(&mut m, &mut g, &a);
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| u.moving), "the march is given");
    assert_eq!(g.kingdom.campaign.units.get(id).map(|u| u.besieging_county), Some(0));
    assert_eq!(g.kingdom.campaign.units.get(garrison).map(|u| u.besieged_by), Some(0));
}

/// `FUN_004A60B9` (`0x004A60B9`) turns an AI garrison out of a county it lost onto its human
/// besieger; the question waits, and no unit steps on that frame, so a battle the sweep would meet
/// is not settled behind it. [D] CNEW-garrison-lifecycle. Its ablation: the `turn_in_flight` return in `wind`.
#[test]
fn an_ai_sortie_that_asks_stops_the_frames_sweep() {
    let (mut g, _, _) = on_the_map();
    let (keep, camp) = ((40u8, 20u8), (41u8, 20u8));
    g.kingdom.counties[2].castle_type = 2;
    let garrison = army_at(&mut g, 2, 2, 200, keep);
    {
        let u = g.kingdom.campaign.units.get_mut(garrison).unwrap();
        (u.mission, u.dest_county) = (l2_kingdom::ai_army::Mission::GARRISON, 2);
    }
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 2)]).unwrap();
    g.kingdom.counties[2].owner = 1;
    let besieger = army_at(&mut g, 1, 2, 300, camp);
    g.kingdom.campaign.units.get_mut(besieger).unwrap().besieging_county = 2;
    g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = besieger as u8;
    let (here, there) = adjacent_pair(|x| x < 30);
    let marcher = army_at(&mut g, 1, 1, 100, here);
    g.order_unit_move(marcher, (there.0, there.1 + 6), 0).expect("open ground");
    let before = g.kingdom.campaign.units.get(marcher).map(|u| (u.tile(), u.sub_tile, u.path.len()));
    g.kingdom.realms[2].ai_step = l2_kingdom::ai::AiStep::MoveArmies.counter();
    g.kingdom.turn.ai_cursor = 2;

    let wound = l2_game::turn::wind(&mut g);

    let q = l2_game::turn::pending_question(&g).expect("the sortie asks");
    assert_eq!((q.attacker, q.defender), (garrison, besieger));
    assert!(matches!(wound, l2_game::turn::Wound::Idle { stepped: 0 }), "{wound:?}");
    let after = g.kingdom.campaign.units.get(marcher).map(|u| (u.tile(), u.sub_tile, u.path.len()));
    assert_eq!(after, before, "nothing stepped behind the question");
}
