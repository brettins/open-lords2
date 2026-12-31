use super::*;

/// An empty rack is inert. `FUN_004358B0`'s guard is `basket[id].available > 0`
/// — the stock the realm owns —
/// open a screen at all, which is the same fact the picture states by not
/// drawing it.
#[test]
fn a_rack_the_realm_has_no_weapons_for_does_not_open() {
    let (mut g, a, mut m) = on_the_map();
    g.kingdom.realms[1].weapons = [0; 6];
    press(&mut m, &mut g, &a, 'r');
    tick(&mut m, &mut g, &a);
    set_levy(&mut m, &mut g, &a, 30);
    press_and_wait(&mut m, &mut g, &a, on(army::continue_button(false)));

    for h in &armoury::RACK_HOTSPOTS {
        click(&mut m, &mut g, &a, ((h.0 + h.2) / 2, (h.1 + h.3) / 2));
        assert_eq!(m.top_id(), Some(ScreenId::Armoury(1)), "rack {} opened on an empty armoury", h.4);
    }
    click(&mut m, &mut g, &a, on(armoury::CREATE_BOX));
    assert_eq!(g.kingdom.campaign.units.len(), 1);
    let (_, unit) = g.kingdom.campaign.units.iter().next().expect("the army");
    assert_eq!(unit.troops[TroopType::Peasant.index()], 300, "the pitchfork default");
}

/// The two size guards and the message each stands for. `FUN_00435B4D` refuses
/// a levy of nothing (`0xA8`) and a levy under fifty (`0x94`), and both
/// refusals leave the world
/// armoury**, which is where the button is.
#[test]
fn a_levy_of_nothing_and_a_levy_under_fifty_are_both_refused() {
    for percent in [0, 4] {
        let (mut g, a, mut m) = on_the_map();
        press(&mut m, &mut g, &a, 'r');
        tick(&mut m, &mut g, &a);
        set_levy(&mut m, &mut g, &a, percent);
        press_and_wait(&mut m, &mut g, &a, on(army::continue_button(false)));
        click(&mut m, &mut g, &a, on(armoury::CREATE_BOX));
        // `Army_RaiseConfirm` `00430000.c:3120`/`:3123` enqueue, then `:3134`
        // `g_screenId = 0` closes on the refusal too.
        assert_eq!(m.top_id(), Some(ScreenId::Campaign), "{percent} %: the screen closes");
        g.messages.pull();
        let want = if percent == 0 { 0xA8 } else { 0x94 };
        assert_eq!(g.messages.open().map(|r| r.group), Some(want), "{percent} %: the scroll");
        assert_eq!(g.kingdom.campaign.units.len(), 0, "{percent} %: and nothing was raised");
        assert_eq!(g.kingdom.counties[1].population, 1_000, "{percent} %: nobody left");
    }
}

/// **Cancel is not a refusal.** `FUN_00435AE8`'s id 3 calls `Army_RaiseConfirm` curtains
/// with `g_confirmAnswer = 0`, whose first arm is `g_screenId = 0;
/// Gfx_LoadCountyMode()` — the map, no army, no message.
#[test]
fn cancel_on_the_armoury_leaves_for_the_map_and_raises_nothing() {
    let (mut g, a, mut m) = on_the_map();
    press(&mut m, &mut g, &a, 'r');
    tick(&mut m, &mut g, &a);
    set_levy(&mut m, &mut g, &a, 40);
    press_and_wait(&mut m, &mut g, &a, on(army::continue_button(false)));
    click(&mut m, &mut g, &a, on(armoury::CANCEL_BOX));
    assert_eq!(m.top_id(), Some(ScreenId::Campaign));
    assert_eq!(g.kingdom.campaign.units.len(), 0, "nothing was raised");
    assert_eq!(g.kingdom.counties[1].population, 1_000, "and nobody left the county");
}

/// #621. `Sidebar_Button` (`0x0043AE30`) hotspots 1 and 3, 00430000.c:6232 and :6249, and
/// `Castle_OpenScreen` (`0x00436A88`), 00430000.c:3752: `Msg_Enqueue(0, g_localPlayer, 0x70, …)` [V];
/// hotspots 2 and 5 have no owner test. Ablation: delete `no_right_of_rule` in the map's sidebar arm.
#[test]
fn the_army_supplies_and_castle_buttons_refuse_a_county_not_yours_with_a_message() {
    for (i, refused) in [true, false, true, true, false].into_iter().enumerate() {
        let (mut g, a, mut m) = on_the_map();
        g.selected = 2;
        let before = g.messages.queued();
        send(&mut m, &mut g, &a, l2_game::screens::map::SIDEBAR_BUTTONS[i].rect().click());
        assert_eq!(m.top_id() == Some(ScreenId::Campaign), refused, "button {i}");
        assert_eq!(g.messages.queued() - before, usize::from(refused), "button {i}");
        if refused {
            let last = g.messages.waiting().last().map(|r| (r.to, r.group));
            assert_eq!(last, Some((1, l2_game::message::group::NO_RIGHT_OF_RULE)), "button {i}");
        }
    }
}
