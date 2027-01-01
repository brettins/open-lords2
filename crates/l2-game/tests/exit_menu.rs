//! C468: leaving a game for the main menu. `FUN_0043441C`'s yes ends the program, except on the old Sierra service [V]; `confirm_box.rs` has that side.

use l2_game::game::Assets;
use l2_game::input::{Event, Key, Rect};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::confirm::{Ask, MENU_WIDGETS};
use l2_game::screens::exit_menu::{save_name, ExitMenuScreen};
use l2_game::screens::setup::SetupPage;
use l2_game::{press, saves, scenario, setup, Game};
use l2_kingdom::tables::Tables;

const TITLE: ScreenId = ScreenId::Setup(SetupPage::Title);

struct Table {
    m: Machine,
    game: Game,
    assets: Assets,
    dir: std::path::PathBuf,
    _scope: saves::ScopedDir,
}

impl Table {
    fn new(tag: &str) -> Option<Table> {
        let platform = l2_mods::Platform::builder().base(l2_testkit::install_dir()?).build().expect("the install mounts");
        let assets = Assets::load(&platform.vfs).expect("assets load");
        let settings = setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
        let mut game = scenario::new_game(&assets, 1, &settings, 1, 1, scenario::SEED, Tables::DEFAULT).expect("a map");
        game.prefs.exit_to_menu = true;
        game.unsaved = true;
        game.prefs.tip_screens = false;
        let dir = std::env::temp_dir().join(format!("l2-exit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _scope = saves::scoped_dir(&dir);
        let mut m = Machine::new(TITLE);
        m.push(ScreenId::Campaign);
        Some(Table { m, game, assets, dir, _scope })
    }

    fn send(&mut self, event: Event) {
        self.m.handle(event, &mut Ctx { game: &mut self.game, assets: &self.assets });
    }

    fn escape(&mut self) -> Option<ScreenId> {
        self.send(Event::KeyDown(Key::Escape));
        self.m.top_id()
    }

    fn close(&mut self) -> bool {
        self.m.holds_close(&Ctx { game: &mut self.game, assets: &self.assets })
    }

    fn click(&mut self, r: Rect) {
        self.send(Event::Click { x: r.x + 4, y: r.y + 4 });
        for _ in 0..press::DELAYED_FRAMES {
            self.m.update(&mut Ctx { game: &mut self.game, assets: &self.assets });
        }
    }

    fn row(&mut self, i: usize) {
        let r = ExitMenuScreen::rects(&Ctx { game: &mut self.game, assets: &self.assets })[i];
        self.click(r);
    }

    fn names(&self) -> Vec<String> {
        saves::list().into_iter().map(|e| e.name).collect()
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Ablations: `exit_menu::ask` in `Machine::handle`; `*ctx.game = title` in `to_menu`.
#[test]
fn exit_without_saving_goes_to_the_title_and_takes_nothing_along() {
    let Some(mut t) = Table::new("plain") else { l2_testkit::skip!("no game install") };
    t.game.kingdom.realms[1].gold = 77_777;
    t.game.messages.enqueue(l2_game::message::Record { group: 0x123, ..Default::default() }, 1);
    t.game.begin_move_order = Some(1);
    l2_game::turn::open_turn(&mut t.game);
    assert!(l2_game::turn::turn_in_flight(&t.game));
    assert_eq!(t.escape(), Some(ScreenId::ExitToMenu));
    t.row(1);
    assert_eq!(t.m.ids(), vec![TITLE]);
    assert!(!t.m.should_quit());
    assert!(t.names().is_empty());
    let g = &t.game;
    assert!(!l2_game::turn::turn_in_flight(g) && g.battle.is_none() && g.begin_move_order.is_none());
    assert!(g.messages.waiting().is_empty() && g.messages.open().is_none());
    assert_ne!(g.kingdom.realms[1].gold, 77_777);
    assert!(g.prefs.exit_to_menu, "the player's own settings stay");
}

/// Ablations: the `saves::write` arm; `.find(free)` in `save_name`, and the second save writes over the first.
#[test]
fn save_and_exit_writes_a_save_of_its_own_that_loads_back() {
    let Some(mut t) = Table::new("save") else { l2_testkit::skip!("no game install") };
    let first = save_name(&t.game);
    saves::write(&first, &Game::new(3)).expect("a save of that name");
    t.game.kingdom.realms[1].gold = 4321;
    t.escape();
    t.row(0);
    assert_eq!(t.m.ids(), vec![TITLE]);
    assert_eq!(t.names(), vec![first.clone(), format!("{first} 2")]);
    let back = saves::read(&format!("{first} 2"), Tables::DEFAULT).expect("it loads");
    assert_eq!(back.kingdom.realms[1].gold, 4321);
}

/// Ablation: `self.failed = true; … Transition::Stay`, and the game is gone unsaved.
#[test]
fn a_save_that_fails_keeps_the_game() {
    let Some(mut t) = Table::new("fail") else { l2_testkit::skip!("no game install") };
    std::fs::write(&t.dir, b"a file where the folder goes").expect("writes");
    t.escape();
    t.row(0);
    assert_eq!(t.m.top_id(), Some(ScreenId::ExitToMenu));
    let _ = std::fs::remove_file(&t.dir);
}

/// Ablations: `game.unsaved` in `ask`; `self.unsaved = true` in `Game::issue`; `Ask::ToMenu` in `answer`.
#[test]
fn with_nothing_to_save_only_the_thumbs_ask() {
    let Some(mut t) = Table::new("thumbs") else { l2_testkit::skip!("no game install") };
    let asked = ScreenId::Confirm(Ask::ToMenu);
    t.game.unsaved = false;
    assert_eq!(t.escape(), Some(asked));
    assert_eq!(t.escape(), Some(ScreenId::Campaign), "Escape again is No");
    t.game.issue(l2_game::command::SetTaxRate { county: t.game.selected, rate: 3 });
    assert_eq!(t.escape(), Some(ScreenId::ExitToMenu), "an order since");
    t.row(2);
    assert_eq!(t.m.top_id(), Some(ScreenId::Campaign));
    t.game.unsaved = false;
    t.escape();
    t.click(MENU_WIDGETS[0].rect);
    assert_eq!((t.m.ids(), t.m.should_quit()), (vec![TITLE], false));
}

/// Ablation: the `lockstep` arm in `ask`.
#[test]
fn a_network_game_keeps_its_own_box() {
    let Some(mut t) = Table::new("net") else { l2_testkit::skip!("no game install") };
    t.game.net.lockstep = true;
    assert_eq!(t.escape(), Some(ScreenId::Leave));
}

/// Ablation: `speak` in `ExitMenuScreen::update`.
#[test]
fn the_box_speaks_the_exit_prompt() {
    let Some(mut t) = Table::new("voice") else { l2_testkit::skip!("no game install") };
    t.escape();
    t.m.update(&mut Ctx { game: &mut t.game, assets: &t.assets });
    assert_eq!(t.game.spoken.1, l2_game::audio::names::speech::CONFIRM_PROMPT[0]);
}

/// C474. Ablations: `self.push` in `Machine::holds_close`; `asked` there.
#[test]
fn closing_the_window_asks_once() {
    let Some(mut t) = Table::new("close") else { l2_testkit::skip!("no game install") };
    assert!(t.close());
    assert_eq!(t.m.top_id(), Some(ScreenId::ExitToMenu));
    assert!(!t.close(), "a second close closes");
    t.escape();
    assert!(t.close(), "back in the game it asks again");
}

/// Ablations: `exit_to_menu`, `net.lockstep` and `is_map` in `Machine::holds_close`.
#[test]
fn the_window_closes_unasked_in_classic_and_on_the_title() {
    let Some(mut t) = Table::new("close-classic") else { l2_testkit::skip!("no game install") };
    t.game.prefs.exit_to_menu = false;
    assert!(!t.close());
    t.game.net.lockstep = true;
    assert!(t.close(), "other people are playing");
    assert_eq!(t.m.top_id(), Some(ScreenId::Leave));
    t.game.net.lockstep = false;
    t.game.prefs.exit_to_menu = true;
    t.m = Machine::new(TITLE);
    assert!(!t.close());
}
