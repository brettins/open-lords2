use super::*;
use l2_game::battlefield::LiveBattle;
use l2_sim::runner::{Army, BattleRunner};
use l2_sim::Troop;

const FIX: &str = "letters_wait_to_be_read";

fn fight(g: &mut Game) {
    let runner = BattleRunner::deploy_armies(
        l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1),
        0x5EED,
        Army { troops: &[(Troop::Peasants, 40)], owner: 2, human: false },
        Army { troops: &[(Troop::Peasants, 40)], owner: 1, human: true },
    );
    let mut live = LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
    live.paused = true;
    g.battle = Some(Box::new(live));
}

fn open_group(g: &Game) -> Option<u16> {
    g.messages.open().map(|r| r.group)
}

/// B357. Ablation: `put_back` in `set_letter_aside`; or `else if waits { return }` in `pump_messages`, and 131 opens
/// on the field.
#[test]
fn letters_open_and_posted_in_a_battle_are_read_after_it() {
    let (mut g, a, mut m) = world(&[FIX]);
    post(&mut g, 130, category::NOTICE);
    tick(&mut m, &mut g, &a, 4);
    assert_eq!(open_group(&g), Some(130));

    fight(&mut g);
    m.push(ScreenId::Battlefield);
    post(&mut g, 131, category::NOTICE);
    for _ in 0..12 {
        tick(&mut m, &mut g, &a, 1);
        assert_eq!((m.top_id(), open_group(&g)), (Some(ScreenId::Battlefield), None));
    }
    assert_eq!(g.messages.queued(), 2);

    g.battle = None;
    let mut m = Machine::new(ScreenId::Campaign);
    tick(&mut m, &mut g, &a, 4);
    assert_eq!(open_group(&g), Some(130), "the one that was open comes first");
    l2_game::message::dismiss(&mut g);
    tick(&mut m, &mut g, &a, 4);
    assert_eq!(open_group(&g), Some(131));
}

/// B357. Ablation: the last `set_letter_aside` of `pump_messages`.
#[test]
fn a_letter_under_another_screen_comes_back_when_it_closes() {
    let (mut g, a, mut m) = world(&[FIX]);
    post(&mut g, 130, category::NOTICE);
    tick(&mut m, &mut g, &a, 4);
    m.push(ScreenId::Court);
    tick(&mut m, &mut g, &a, 3);
    assert_eq!((m.top_id(), open_group(&g)), (Some(ScreenId::Court), None));
    send(&mut m, &mut g, &a, Event::RightClick { x: 320, y: 240 });
    tick(&mut m, &mut g, &a, 4);
    assert_eq!(open_group(&g), Some(130));
}

/// B357: a floating tip is not kept. Ablation: `ENDING | TIP` in `set_letter_aside`.
#[test]
fn a_floating_tip_does_not_come_back() {
    let (mut g, a, mut m) = world(&[FIX]);
    post(&mut g, 230, category::TIP);
    tick(&mut m, &mut g, &a, 2);
    assert_eq!(open_group(&g), Some(230));
    m.push(ScreenId::Court);
    tick(&mut m, &mut g, &a, 2);
    assert!(g.messages.is_empty());
}

/// B302. Ablation: `record.group = group::FINAL_VICTORY` in `post_capture`.
#[test]
fn the_last_county_brings_the_final_victory_letter() {
    use l2_kingdom::conquest::Capture;
    let (mut g, _, _) = world(&["final_county_has_its_letter"]);
    let taken = |held_before| Capture {
        new_owner: 1, old_owner: 2, county: 2, held_before, peak_before: held_before, governable: true, penalty: 0, garrison: None,
    };
    let mut told = |held| {
        l2_game::arrival::post_captures(&mut g, &[Some(taken(held))]);
        assert!(g.messages.pull());
        let group = open_group(&g);
        g.messages.reset();
        group
    };
    assert_eq!(told(1), Some(124), "two of two");
    assert_eq!(told(0), Some(123), "one of two is still the last but one");
}
