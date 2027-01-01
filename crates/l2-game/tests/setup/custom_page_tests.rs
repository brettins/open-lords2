use super::*;
use l2_game::screens::setup::{MAP_LIST_ROW, MAP_LIST_X, MAP_LIST_Y};

macro_rules! fresh {
    () => {{
        let Some(dir) = l2_testkit::install_dir() else {
            l2_testkit::skip!("no game install, so no L2_maps.dat and no L2.eng");
        };
        let platform = Platform::builder().base(&dir).build().expect("the install mounts");
        let assets = Assets::load(&platform.vfs).expect("assets load");
        let settings = SetupOptions::new().commit(1, l2_kingdom::Quirks::FAITHFUL);
        let game = scenario::new_game(&assets, 0, &settings, 1, 1, scenario::SEED, Tables::DEFAULT)
            .expect("England builds");
        (game, assets)
    }};
}

fn deal(screen: &SetupScreen, assets: &Assets) -> Vec<(usize, u8, u8)> {
    screen.cards(assets).iter().map(|c| (c.realm, c.shield, c.lord)).collect()
}

/// FUN_0041FBCB after Realms_AssignLords, read live (l2h 2026-12-02): England deals The Knight,
/// The Baron, The Bishop and The Countess to shields 2..5, Nobles "two" leaves one lord, and
/// Scotland resets Nobles to five and deals group 1. Ablate: the `dealt.lord[r] != 0` filter.
#[test]
fn page_seven_deals_one_card_per_seated_realm() {
    let (mut game, assets) = fresh!();
    let mut screen = SetupScreen::new(SetupPage::Custom);
    tick(&mut screen, &mut game, &assets);
    assert_eq!(deal(&screen, &assets), [(1, 1, 0), (2, 2, 1), (3, 3, 2), (4, 4, 4), (5, 5, 3)]);
    let names: Vec<&str> =
        screen.cards(&assets)[1..].iter().map(|c| assets.shell.text(7, c.lord as usize)).collect();
    assert_eq!(names, ["The Knight", "The Baron", "The Bishop", "The Countess"]);

    choose(&mut screen, &mut game, &assets, option::NOBLES, 0);
    assert_eq!(deal(&screen, &assets), [(1, 1, 0), (2, 2, 1)]);

    click(&mut screen, &mut game, &assets, MAP_LIST_X + 8, MAP_LIST_Y + MAP_LIST_ROW + 4);
    assert_eq!(screen.map(), 1, "Scotland");
    assert_eq!(deal(&screen, &assets), [(1, 1, 0), (2, 2, 4), (3, 3, 2), (4, 4, 3), (5, 5, 1)]);
}

/// Realms_AssignLords 0x0049CAAA reads group 0 when g_multiplayer != 0 (C390): the host's setup
/// page shows Scotland's lords as its network game deals them. Ablate: `multiplayer: self.network`.
#[test]
fn a_hosts_setup_page_deals_scotland_from_group_zero() {
    let (mut game, assets) = fresh!();
    let mut screen = SetupScreen::new(SetupPage::Custom);
    screen.set_network(true);
    tick(&mut screen, &mut game, &assets);
    click(&mut screen, &mut game, &assets, MAP_LIST_X + 8, MAP_LIST_Y + MAP_LIST_ROW + 4);
    assert_eq!(screen.map(), 1, "Scotland");
    assert_eq!(deal(&screen, &assets), [(1, 1, 0), (2, 2, 1), (3, 3, 2), (4, 4, 4), (5, 5, 3)]);
}

/// FUN_0041F6C7 pushes ink 0x3F for every caption: a pointer on Cancel lights none of them.
/// Ablate: the old `self.colour(12 + MAP_LIST_ROWS + i)`, which lit Defaults here.
#[test]
fn the_three_captions_never_take_the_hover_ink() {
    let (mut game, assets) = fresh!();
    let mut screen = SetupScreen::new(SetupPage::Custom);
    tick(&mut screen, &mut game, &assets);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    screen.handle(Event::Pointer { x: 200, y: 200 }, &mut ctx);
    let mut canvas = l2_view::Canvas::new(640, 480);
    screen.draw(&ctx, &mut canvas);
    let lit = (0xA5..0x18D)
        .flat_map(|x| (0xC2..0xD8).map(move |y| (x, y)))
        .filter(|&(x, y)| canvas.at(x, y) == l2_game::shell::font::HIGHLIGHT)
        .count();
    assert_eq!(lit, 0, "no caption is drawn in 0xF9");
}

/// .data 0x4DCD28: Start is 243..319 by 181..236, x2 and y2 exclusive in FUN_0040E3EE.
/// Ablate: CUSTOM_HIT_Y back to 0xC6 - 4.
#[test]
fn start_answers_over_the_original_rectangle() {
    let (mut game, assets) = fresh!();
    let mut screen = SetupScreen::new(SetupPage::Custom);
    tick(&mut screen, &mut game, &assets);
    let before = game.kingdom.clone();
    click(&mut screen, &mut game, &assets, 250, 236);
    assert_eq!(game.kingdom, before, "y 236 is below the button");
    let t = click(&mut screen, &mut game, &assets, 250, 181);
    assert_eq!(t, Transition::Push(ScreenId::Campaign), "y 181 is its top row");
}

/// #96: no Screen_HandleInput setup arm tests a key. Ablate: restoring ours/setup-key-activate,
/// whose Enter opens a page from the title.
#[test]
fn the_menus_take_no_keys_but_escape() {
    let (mut game, assets) = fresh!();
    let mut screen = SetupScreen::new(SetupPage::Title);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    use l2_game::input::Key;
    for k in [Key::Down, Key::Up, Key::Enter, Key::Space] {
        assert_eq!(screen.handle(Event::KeyDown(k), &mut ctx), Transition::Stay, "{k:?}");
        assert_eq!(screen.page(), SetupPage::Title, "{k:?} moved the page");
    }
    assert_eq!(screen.handle(Event::KeyDown(Key::Escape), &mut ctx), Transition::Push(ScreenId::Confirm(l2_game::screens::confirm::Ask::QuitSetup)));
}

/// 004b0000.c:7438-7445 and 00420000.c:7456: an open list closes unchanged on a left press off it
/// or a right release, and a press on another box opens that box's list. Ablate: the Dropdown
/// branch in `handle_page`, or `self.under = self.page` unguarded in `Action::Open`.
#[test]
fn an_open_list_closes_off_itself_and_switches_on_another_box() {
    let (mut game, assets) = fresh!();
    let mut screen = SetupScreen::new(SetupPage::Custom);
    tick(&mut screen, &mut game, &assets);
    let before = screen.options().get(0);
    let open = |s: &mut SetupScreen, g: &mut Game, i: usize| {
        let (x, y, _) = OPTION_CELLS[i];
        click(s, g, &assets, x + 8, y + 8);
        assert_eq!(s.page(), SetupPage::Dropdown, "box {i} opened its list");
    };
    open(&mut screen, &mut game, 0);
    click(&mut screen, &mut game, &assets, 20, 470);
    assert_eq!((screen.page(), screen.options().get(0)), (SetupPage::Custom, before), "a press off the list");

    open(&mut screen, &mut game, 0);
    tick(&mut screen, &mut game, &assets);
    tick(&mut screen, &mut game, &assets);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    screen.handle(Event::RightClick { x: 300, y: 300 }, &mut ctx);
    assert_eq!(screen.page(), SetupPage::Custom, "a right release");

    open(&mut screen, &mut game, 0);
    open(&mut screen, &mut game, 11);
    click(&mut screen, &mut game, &assets, 20, 470);
    assert_eq!(screen.page(), SetupPage::Custom, "the second list closes back to page 7, not to a list");
}
