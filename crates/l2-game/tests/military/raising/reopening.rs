use super::*;
use l2_game::input::Event;

const IRISH: u8 = 2;

fn close(m: &mut Machine, g: &mut Game, a: &Assets) {
    let (x, y) = on(army::OK);
    send(m, g, a, Event::Release { x, y });
    assert_eq!(m.top_id(), Some(ScreenId::Campaign));
}

/// #618. `Levy_SetPercent`, `Levy_Seed`, `DAT_0055446C = 0`, `Sidebar_Button` (`0x0043AE30`),
/// 00430000.c:6221-6225 [V].
/// Ablation: delete `open_levy` in the map's sidebar arm, or `set_levy_percent`, `seed_levy_basket`
/// or `hire = false` in `open_levy`.
#[test]
fn reopening_on_the_same_county_works_the_levy_out_again_and_clears_the_hire_tick() {
    let (mut g, a, mut m) = on_the_map();
    g.kingdom.counties[1].mercenary_offer = IRISH;
    press(&mut m, &mut g, &a, 'r');
    click(&mut m, &mut g, &a, (army::SLIDER_X + 30, army::base(true) + 0x20));
    send(&mut m, &mut g, &a, Event::Release { x: army::SLIDER_X + 30, y: army::base(true) + 0x20 });
    press_and_wait(&mut m, &mut g, &a, on(army::hire_yes(true)));
    let cost = g.levy.happiness_cost;
    assert_eq!((g.levy.men, g.levy.hire), (300, true));
    close(&mut m, &mut g, &a);

    g.kingdom.counties[1].population = 2_000;
    g.kingdom.counties[1].levy_surcharge = 15;
    g.kingdom.realms[1].weapons[0] = 7;
    press(&mut m, &mut g, &a, 'r');
    assert_eq!(m.top_id(), Some(ScreenId::RaiseArmy(1)));
    assert_eq!(g.levy.percent, 30, "the slider is not reset");
    assert_eq!(g.levy.men, 600);
    assert_eq!(g.levy.happiness_cost, cost + 15);
    assert_eq!(g.levy.basket.unequipped(), 600);
    assert_eq!(g.levy.basket.slots[1].available, 7);
    assert!(!g.levy.hire);
}

/// `Armoury_Button` id 2 (`0x00435AE8`) writes `g_screenId = 0x17` and no levy global,
/// 00430000.c:3086-3089 [V]. Ablation: call `open_levy` in `CHANGE_BOX`'s arm.
#[test]
fn change_in_the_armoury_keeps_the_hire_tick() {
    let (mut g, a, mut m) = on_the_map();
    g.kingdom.counties[1].mercenary_offer = IRISH;
    press(&mut m, &mut g, &a, 'r');
    press_and_wait(&mut m, &mut g, &a, on(army::hire_yes(true)));
    press_and_wait(&mut m, &mut g, &a, on(army::continue_button(true)));
    click(&mut m, &mut g, &a, on(armoury::CHANGE_BOX));
    assert_eq!(m.top_id(), Some(ScreenId::RaiseArmy(1)));
    tick(&mut m, &mut g, &a);
    assert!(g.levy.hire);
}
