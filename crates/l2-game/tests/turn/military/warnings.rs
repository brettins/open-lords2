//! `Diplo_Offend` (`0x004A1EE1`) enqueues its letters itself, whoever calls it. C397.
use super::*;
use l2_game::engagement::Answer;
use l2_game::turn;
use l2_kingdom::diplomacy::group;
use l2_kingdom::map::flags;

fn letters_from_lords(g: &l2_game::Game) -> Vec<u16> {
    g.messages.waiting().iter().filter(|r| r.from != 0).map(|r| r.group).collect()
}

/// The player's 1,200 men against 120 of realm 2, whose standing towards him was -15.
fn beat_realm_two(g: &mut Game) -> l2_kingdom::realm::Pair {
    let mine = army(g, 1, 5, 10);
    let theirs = army(g, 2, 6, 10);
    let u = g.kingdom.campaign.units.get_mut(mine).unwrap();
    (u.men, u.troops[0]) = (1_200, 1_200);
    g.kingdom.realms[2].pair_mut(1).standing = -15;
    g.order_unit_move(mine, (6, 10), 0).expect("a road");
    g.messages.reset();

    for _ in 0..64 {
        if turn::pending_question(g).is_some() {
            break;
        }
        turn::tick_units_only(g);
    }
    turn::answer_battle(g, Answer::Decline);

    assert!(g.kingdom.campaign.units.get(theirs).is_none(), "the player won");
    *g.kingdom.realms[2].pair(1)
}

/// `Unit_CrossField` (`0x0046673C`) takes 10 and `Unit_BurnDwelling` (`0x00468AE2`) 20.
/// Ablation: `out.posted.push` in `step_one`'s offence arm.
#[test]
fn trampling_a_lords_field_brings_his_first_warning() {
    let mut g = with_a_map();
    g.kingdom.campaign.map.set_flags(6, 20, flags::FARMLAND);
    g.kingdom.campaign.map.set_terrain(6, 20, 8);
    g.kingdom.realms[2].pair_mut(1).standing = -25;
    let id = army(&mut g, 1, 5, 20);
    g.order_unit_move(id, (6, 20), 0).expect("one tile");
    g.messages.reset();

    march(&mut g);

    assert_eq!(g.kingdom.realms[2].pair(1).standing, -30);
    assert_eq!(letters_from_lords(&g), [group::WARNING_FIRST]);
}

/// `Battle_ReturnToCampaign` (`0x004AB383`) takes 20 off the loser. Ablation: `post_letters` in `turn::engine::battle::record`.
#[test]
fn beating_a_lords_army_brings_his_first_warning() {
    let mut g = with_a_map();
    let pair = beat_realm_two(&mut g);
    assert_eq!((pair.standing, pair.warnings_sent), (-30, 1));
    assert_eq!(letters_from_lords(&g), [group::WARNING_FIRST]);
}

/// `Realm_RecountStrength` comes first (`004a0000.c:4761`), and `Diplo_Offend` tests `strength != 0`: a lord who falls
/// with his last army resents nobody. Ablation: the `offend` block above `recount_realm` in `record`.
#[test]
fn a_lord_who_falls_with_his_last_army_sends_no_warning() {
    let mut g = with_a_map();
    g.kingdom.counties[2].owner = 0;
    let pair = beat_realm_two(&mut g);
    assert!(!g.kingdom.realms[2].in_play || g.kingdom.realms[2].strength == 0);
    assert_eq!((pair.standing, pair.warnings_sent), (-15, 0));
    assert!(!letters_from_lords(&g).contains(&group::WARNING_FIRST));
}
