use super::*;
use l2_game::input::Key;
use l2_game::screen::Screen;
use l2_game::screens::diplomacy::{refusal, Refusal};
use l2_game::screens::map::SIDEBAR_BUTTONS;
use l2_game::screens::setup::{item_rect, SetupPage, SetupScreen};
use l2_game::screens::supplies::SuppliesScreen;
use l2_game::tip::{self, View};
use l2_game::tooltip::Tooltips;
use l2_kingdom::diplomacy::Kind;

/// B63. Ablation: `over_the_village` returning `depth`.
#[test]
fn a_screen_opened_over_the_village_closes_to_the_village() {
    let (mut g, a, mut m) = world(&["village_stays_open"]);
    m.push(ScreenId::Village(1));
    let b = SIDEBAR_BUTTONS[1].rect();
    send(&mut m, &mut g, &a, Event::Click { x: b.x + 4, y: b.y + 4 });
    assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::Village(1), ScreenId::Court]);
    send(&mut m, &mut g, &a, Event::RightClick { x: 320, y: 240 });
    assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::Village(1)]);
}

/// B81. Ablation: `tell_player` in `SuppliesScreen::dispatch`.
#[test]
fn a_cart_with_nowhere_to_stand_is_told() {
    let (mut g, a, _) = world(&["lost_shipment_is_told"]);
    // Transport_Spawn 0x004292AF's other refusal: no free unit slot.
    let cart = l2_kingdom::unit::Unit::new(l2_kingdom::unit::UnitKind::Transport, 2, 60, 60);
    while g.kingdom.campaign.units.spawn(cart.clone()).is_some() {}
    g.kingdom.counties[1].grain = 500;
    let mut s = SuppliesScreen::new(2);
    let mut ctx = Ctx { game: &mut g, assets: &a };
    s.update(&mut ctx);
    for e in [Event::Click { x: 336, y: 358 }, Event::Release { x: 336, y: 358 }] {
        s.handle(e, &mut ctx);
    }
    for _ in 0..20 {
        s.update(&mut ctx);
    }
    assert!(g.messages.pull(), "nothing was said");
    let group = g.messages.open().expect("open").group;
    assert_eq!(l2_game::arrival::words(&a.shell, group, 0), "Supplies not sent.");
    assert_eq!(g.kingdom.counties[1].grain, 500);
}

/// B89. Ablation: `Refusal::Ours` in `refusal`.
#[test]
fn a_county_of_your_own_is_refused_as_yours() {
    let (mut g, a, _) = world(&["own_county_has_its_own_refusal"]);
    let got = refusal(&Ctx { game: &mut g, assets: &a }, 2, Kind::AskAttack, 1);
    assert_eq!(got, Some(Refusal::Ours));
    let said = l2_game::arrival::words(&a.shell, Refusal::Ours.group(), 1);
    assert!(said.starts_with("This county is ours, my Lord."), "{said}");
}

/// B13. Ablation: `self.levy.percent = levy.settled`.
#[test]
fn the_levy_slider_stands_at_what_the_county_gives() {
    let (mut g, _, _) = world(&[]);
    g.kingdom.counties[1].happiness = 20;
    g.levy.county = 1;
    g.set_levy_percent(100);
    let men = g.levy.men;
    assert_eq!(g.levy.percent, 100, "the original's slider");
    g.presentation_quirks.levy_slider_shows_the_levy = true;
    g.set_levy_percent(100);
    assert!(g.levy.percent < 100, "{}", g.levy.percent);
    assert_eq!(g.levy.men, men, "the same men either way");
    // Ablation: `self.levy.percent` for `asked` in `open_levy`.
    let low = g.levy.percent;
    g.kingdom.counties[2].owner = 1;
    assert!(g.open_levy(2));
    assert!(g.levy.percent > low, "a happier county gives more of the 100 asked");
}

/// B101. Ablation: `view.invasion_waits` in `tip::update`.
#[test]
fn the_invasion_tip_waits_for_the_one_already_up() {
    let (mut g, _, _) = world(&["invasion_tip_waits"]);
    let view = |screen| View { enabled: true, in_play: true, screen: Some(screen), invasion_waits: true, ..View::default() };
    while g.tips.delay() > 0 {
        tip::update(&mut g.tips, &view(0x04));
    }
    assert!(tip::show(&mut g, 200));
    g.tips.note_incursions(&[l2_kingdom::units_tick::Incursion { unit: 1, owner: 1, county: 2 }], 1);
    assert_eq!(tip::tick(&mut g, &view(0x27)), None);
    l2_game::message::dismiss(&mut g);
    g.tips.restore();
    let seen = (0..40).find_map(|_| tip::tick(&mut g, &view(0x04)));
    assert_eq!(seen, Some(211));
}

/// B107. Ablation: `self.rests_again` in `Tooltips::frame`.
#[test]
fn a_tool_tip_moved_off_wants_its_rest_again() {
    let mut t = Tooltips::new();
    t.rests_again = true;
    let mut frame = |changed| {
        t.frame(true, changed, (10, 10), |_, _| 14);
        t.shown().is_some()
    };
    frame(true);
    let rest = (1..200).find(|_| frame(false)).expect("it shows");
    (0..rest).for_each(|_| assert!(frame(false), "it stays up"));
    assert!(!frame(true));
    assert_eq!((1..200).find(|_| frame(false)), Some(rest));
}

/// B79. Ablation: `select_seed` in `SetupScreen::open_name`.
#[test]
fn a_short_name_takes_the_place_of_the_old_one() {
    let (mut g, a, _) = world(&["typing_replaces_the_name"]);
    let mut m = SetupScreen::new(SetupPage::Title);
    let mut ctx = Ctx { game: &mut g, assets: &a };
    for i in [0, 3] {
        let r = item_rect(i);
        m.handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
    }
    assert_eq!((m.page(), m.name().as_str()), (SetupPage::Shield, "Player1"));
    for c in "Ed".chars() {
        m.handle(Event::KeyDown(Key::letter(c)), &mut ctx);
        m.handle(Event::Text(c), &mut ctx);
    }
    assert_eq!(m.name(), "Ed");
}

/// B360. Ablation: `period_us(..).is_none()` in `says_paused`.
#[test]
fn speed_0_says_that_the_game_is_paused() {
    use l2_game::screen::pace::says_paused;
    let (mut g, _, _) = world(&["stopped_game_says_so"]);
    assert!(!says_paused(&g));
    g.prefs.game_speed = 0;
    assert!(says_paused(&g));
    g.presentation_quirks.even_game_speed = true;
    assert!(!says_paused(&g), "B280's scale stops nothing");
    g.presentation_quirks.even_game_speed = false;
    g.net.lockstep = true;
    assert!(!says_paused(&g), "a network game runs on its session's tick");
}

/// B97. Ablation: `ForecastAtFullStaffing` in `SetQuirk::run`.
#[test]
fn a_tick_redraws_the_industry_forecasts() {
    use l2_game::command::{Order, SetQuirk};
    let (mut g, _, _) = world(&[]);
    g.kingdom.options.advanced_farming = true;
    let stone = l2_kingdom::tables::Commodity::Stone.index();
    let job = g.kingdom.tables.commodity[stone].job;
    let c = &mut g.kingdom.counties[1];
    c.pop_band = 20;
    c.labour[job] = 100;
    let i = &mut c.industry[stone];
    (i.enabled, i.has_resource, i.capacity, i.last_efficiency) = (true, true, 200, 40);
    let mut forecast = |reproduced| {
        SetQuirk { quirk: l2_net::Quirk::ForecastAtFullStaffing, reproduced }.run(&mut g);
        g.kingdom.counties[1].industry[stone].next_season
    };
    let (kept, fixed) = (forecast(true), forecast(false));
    assert!(kept < fixed, "{kept} kept, {fixed} fixed");
    assert_eq!(forecast(true), kept);
}

/// C249: phases 1 to 3 of a network game close no panel. Ablation: `opening` in `close_on_turn_end`.
#[test]
fn a_network_panel_opened_before_the_players_phase_stays() {
    use l2_game::turn_clock::{Frame, TurnState};
    let (mut g, a, mut m) = world(&[]);
    g.multiplayer = true;
    g.kingdom.turn.phase = l2_kingdom::phase::Phase::NeutralCounties;
    let now = Frame::of(&g);
    g.turn_clock.tick(Frame { turn: TurnState::Ended, ..now });
    assert!(g.turn_clock.force_close(true));
    m.push(ScreenId::Court);
    tick(&mut m, &mut g, &a, 1);
    assert_eq!(m.top_id(), Some(ScreenId::Court));
}
