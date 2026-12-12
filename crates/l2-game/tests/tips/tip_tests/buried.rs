use super::*;
use l2_game::message::Record;
use l2_game::screens::map::SIDEBAR_BUTTONS;

/// A letter up on the map, then the ARMY button: the map's push cuts the scroll off the stack
/// with `g_messageGroup` still set, and `Tip_Update` (`0x00476AA7`) posts 209 before `Msg_Pump`.
fn a_letter_then_the_army_button() -> (Game, Assets, Machine) {
    let (mut g, a, mut m) = campaign();
    g.prefs.tips_once = false;
    g.tips = Tips::having_read(0b100_0111);
    let mine = 1u8;
    g.kingdom.counties[mine as usize].owner = g.player;
    g.selected = mine;
    for _ in 0..25 {
        tick(&mut m, &mut g, &a);
    }
    assert_eq!((m.ids(), g.tips.delay()), (vec![ScreenId::Campaign], 0), "armed, nothing posted on the map");
    let letter = Record { to: g.player, group: 0x70, category: 0, ..Record::default() };
    assert!(g.messages.enqueue(letter, g.player));
    tick(&mut m, &mut g, &a);
    assert_eq!(m.top_id(), Some(ScreenId::Message), "the letter is up");
    let b = SIDEBAR_BUTTONS[0].rect();
    send(&mut m, &mut g, &a, Event::Click { x: b.x + b.w / 2, y: b.y + b.h / 2 });
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::RaiseArmy(mine)], "the map's push took the scroll");
    (g, a, m)
}

/// #217: an undrawn tip host took every click on Raise Army. Ablate the re-seat in
/// `Machine::pump_messages`: the letter stays open with no scroll on the stack, for ever.
#[test]
fn a_letter_open_when_a_tip_posts_keeps_its_scroll() {
    let (mut g, a, mut m) = a_letter_then_the_army_button();
    tick(&mut m, &mut g, &a);
    assert!(g.tips.hosting(), "the armoury tip posted over Raise Army");
    assert_eq!(open_group(&g), Some(0x70), "the letter is still g_messageGroup");
    assert_eq!(m.top_id(), Some(ScreenId::Message), "and it has a scroll to be read and closed on");
    send(&mut m, &mut g, &a, right_click());
    tick(&mut m, &mut g, &a);
    // FUN_00476E21 0x00476E21 runs on any dismissal on 0x27, a tip's or not: the host goes with the letter.
    assert_eq!(open_group(&g), None);
    assert_eq!(g.messages.waiting().iter().map(|r| r.group).collect::<Vec<_>>(), [209], "209 waits for the map");
    assert!(!g.tips.hosting());
    assert_eq!(m.top_id(), Some(ScreenId::RaiseArmy(g.selected)), "Raise Army answers again");
}
