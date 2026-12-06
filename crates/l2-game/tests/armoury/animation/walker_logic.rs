#![allow(unused_imports)]
use super::*;
use super::sheet_validation::*;
use super::rendering::*;
use super::*;
use super::hit_map::*;
use super::rack::*;
use super::screenshots::*;
use std::path::PathBuf;
use l2_game::game::Assets;
use l2_game::input::{Event, Rect};
use l2_game::scenario;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::armoury;
use l2_game::Game;
use l2_kingdom::tables::{Tables, WEAPON_TYPE_COUNT};
use l2_view::Canvas;


/// `g_armouryWalkStopX` (`0x004DE6F0`) is where `Armoury_DrawWalker` stops him.
///
/// `g_armouryWallItems` (`0x004D2D88`) is where `Armoury_DrawWallItems` hangs
/// the weapon. Neither table refers to the other and nothing in the binary
/// derives one from the other — so their agreement is evidence, in the sense
/// `CLAUDE.md` means it.
///
/// **The probe is the wall item's own rectangle out of the sheet**, not
/// anything computed from the stop position, which is the trap
/// `docs/agents.md` records against animation offsets specifically: ablate
/// `WALKER_STOP_X` to zeros and every slot but the crossbow fails, because
/// nothing in the assertion mentions the constant under test.
#[test]
fn the_soldier_stops_under_the_weapon_he_has_come_for() {
    let (_g, assets) = world!();
    let items = assets.shell.sheet(armoury::items_sheet(1)).expect("arm_it_r.pl8");
    for slot in 1..=WEAPON_TYPE_COUNT {
        let (frame, wx, _wy) = armoury::WALL[slot - 1];
        let item = items.frame(frame).expect("a wall item");
        let (item_l, item_r) = (wx, wx + item.width as i32);

        let sheet = assets
            .shell
            .sheet(armoury::walker_sheet(1, slot as u8))
            .expect("the red soldier's sheet");
        let man = sheet.frame(0).expect("his first frame");
        let stop = armoury::WALKER_STOP_X[slot];
        let (man_l, man_r) = (stop, stop + man.width as i32);

        assert!(
            man_l < item_r && item_l < man_r,
            "slot {slot}: he stops at {man_l}..{man_r} and the weapon hangs at \
             {item_l}..{item_r} - he is not standing under it",
        );
    }
}

#[test]
fn a_soldier_walks_over_and_takes_the_weapon() {
    let (mut g, a) = world!();
    g.prefs.tip_screens = false;
    let county = own_county(&g);
    g.selected = county;
    let realm = g.player as usize;

    let stocked: Vec<u8> = (0..WEAPON_TYPE_COUNT)
        .filter(|&s| g.kingdom.realms[realm].weapons[s] > 0)
        .map(|s| s as u8 + 1)
        .collect();
    assert!(!stocked.is_empty(), "the fixture's realm has an armoury");
    let first = stocked[0];

    let mut m = Machine::new(ScreenId::Campaign);
    let send = |m: &mut Machine, g: &mut Game, e: Event| {
        let mut ctx = Ctx { game: g, assets: &a };
        m.handle(e, &mut ctx);
    };
    let tick = |m: &mut Machine, g: &mut Game| {
        let mut ctx = Ctx { game: g, assets: &a };
        m.update(&mut ctx);
    };

    send(&mut m, &mut g, l2_game::screens::map::SIDEBAR_BUTTONS[0].rect().click());
    tick(&mut m, &mut g);
    send(
        &mut m,
        &mut g,
        Event::Click {
            x: l2_game::screens::army::SLIDER_X + 40,
            y: l2_game::screens::army::base(false) + 0x20,
        },
    );
    let cont = l2_game::screens::army::continue_button(false);
    send(&mut m, &mut g, Event::Click { x: cont.centre_x(), y: cont.y + cont.h / 2 });
    for _ in 0..l2_game::press::DELAYED_FRAMES {
        let mut ctx = Ctx { game: &mut g, assets: &a };
        m.update(&mut ctx);
    }
    assert_eq!(m.top_id(), Some(ScreenId::Armoury(county)));

    // Open the first rack. **Nobody walks yet** — the latch was just set, so
    // `FUN_004AABD8`'s `latch < chosen` is false.
    let at = grid_box(&a, first).expect("the weapon has a region");
    send(&mut m, &mut g, Event::Click { x: at.centre_x(), y: at.y + at.h / 2 });
    assert_eq!(m.top_id(), Some(ScreenId::Rack(county, first)));
    assert!(!g.levy.walker.active, "opening a rack sends nobody");

    let plus = armoury::button_box(0);
    send(&mut m, &mut g, Event::Click { x: plus.centre_x(), y: plus.y + plus.h / 2 });
    assert_eq!(g.levy.basket.troops()[first as usize], 1);
    assert!(!g.levy.walker.active, "assigning a man does not send him yet");

    match stocked.get(1) {
        Some(&second) => {
            let at = grid_box(&a, second).expect("the second weapon has a region");
            send(&mut m, &mut g, Event::Click { x: at.centre_x(), y: at.y + at.h / 2 });
            assert_eq!(m.top_id(), Some(ScreenId::Rack(county, second)));
        }
        None => {
            send(
                &mut m,
                &mut g,
                Event::Click { x: armoury::RACK_OK.centre_x(), y: armoury::RACK_OK.y + 12 },
            );
            send(&mut m, &mut g, Event::Click { x: at.centre_x(), y: at.y + at.h / 2 });
        }
    }

    let w = g.levy.walker;
    assert!(w.active, "a soldier set off");
    assert_eq!(w.slot, first, "and he is of the type just equipped");
    assert_eq!(w.x, armoury::WALKER_START_X, "starting off the left edge");

    let stop = armoury::WALKER_STOP_X[first as usize];
    let mut walked_in = false;
    let mut pickup: Vec<usize> = Vec::new();
    let mut carried: Vec<usize> = Vec::new();
    for _ in 0..4000 {
        tick(&mut m, &mut g);
        let w = g.levy.walker;
        if !w.active {
            break;
        }
        if w.x < stop {
            assert!(w.frame < armoury::WALK_PHASES as usize, "walking in, empty-handed");
            walked_in = true;
        } else if w.frame >= armoury::CARRY_FIRST {
            carried.push(w.frame);
        } else {
            pickup.push(w.frame);
        }
    }

    assert!(walked_in, "he walked in");
    assert!(!g.levy.walker.active, "and the walk ended");
    assert!(
        pickup.contains(&armoury::PICKUP_FIRST) && pickup.contains(&armoury::PICKUP_LAST),
        "he played the whole pickup, {:?}",
        pickup.first().zip(pickup.last()),
    );
    let mut phases: Vec<usize> = carried.iter().map(|f| f - armoury::CARRY_FIRST).collect();
    phases.sort_unstable();
    phases.dedup();
    assert_eq!(
        phases.len(),
        armoury::WALK_PHASES as usize,
        "and carried it out through all eight phases",
    );
}

/// `Tick_Pulses` (`0x004BBC80`) sets `stamp = now`, so a 20 ms gate is two 16 ms frames (C179).
/// Ablation: step the walker on every frame in `step_walker` and he walks four pixels a frame.
#[test]
fn a_pulse_is_two_of_our_ticks_because_tick_pulses_resets_its_stamp() {
    let mut g = Game::new(1);
    g.levy.walker.latch(1, 0);
    assert!(g.levy.walker.start(1, 1), "one man was assigned, so he sets off");
    let x0 = g.levy.walker.x;
    let mut walked = Vec::new();
    for _ in 0..8 {
        g.pulses.frame(l2_game::TICK_MS);
        armoury::step_walker(&mut g);
        walked.push(g.levy.walker.x - x0);
    }
    assert_eq!(walked, vec![0, 4, 4, 8, 8, 12, 12, 16], "four pixels on every second tick");
    assert_eq!(g.pulses.torch, 1, "and one 80 ms pulse in eight ticks");
    assert_eq!(g.pulses.weapon, 1);

    for _ in 0..92 {
        g.pulses.frame(l2_game::TICK_MS);
    }
    assert_eq!(g.pulses.torch, 12);
    assert_eq!(g.pulses.weapon, 12);
}

/// **`FUN_004AABD8`'s three guards, each one ablated by taking it away.**
#[test]
fn nobody_walks_for_the_peasants_for_an_untouched_rack_or_over_another_walk() {
    let mut walker = armoury::Walker::default();

    walker.latch(0, 0);
    assert!(!walker.start(0, 5), "slot 0 has nothing on the wall");

    walker.latch(2, 7);
    assert!(!walker.start(2, 7), "no man was assigned, so nobody walks");
    assert!(walker.start(2, 8), "one was, so he does");

    walker.latch(3, 0);
    assert!(!walker.start(3, 4), "one soldier at a time");
    assert_eq!(walker.slot, 2, "the first one is still walking");
}

