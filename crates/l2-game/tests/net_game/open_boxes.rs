//! C431: a letter or a report open on one seat holds no other, over TCP on 127.0.0.1.

use crate::live_tcp::connect;
use crate::seats::{assets, two_worlds};
use l2_game::command as cmd;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::message::{category, Record};
use l2_game::net::Live;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::battle::{ANSWER_FRAMES, REPORT_FRAMES};
use l2_game::{turn, Game};
use l2_kingdom::unit::{Unit, UnitKind};
use l2_net::{PlayerSlot, TcpTransport};

pub(crate) struct Seat {
    pub(crate) game: Game,
    pub(crate) live: Live,
    pub(crate) screens: Machine,
}

impl Seat {
    fn new(mut game: Game, t: TcpTransport, i: u8) -> Seat {
        game.net.me = Some(PlayerSlot::new(i));
        game.prefs.tip_screens = false;
        let live = Live::new(t, &mut game, 0xC431).expect("a seat");
        Seat { game, live, screens: Machine::new(ScreenId::Campaign) }
    }

    /// One frame as `App::about_to_wait` runs it; whether the map asked to be drawn.
    fn frame(&mut self, assets: &Assets) -> bool {
        self.live.pump(&mut self.game);
        self.screens.take_dirty();
        self.screens.update(&mut Ctx { game: &mut self.game, assets });
        self.screens.is_dirty()
    }

    pub(crate) fn close(&mut self, assets: &Assets) {
        let mut ctx = Ctx { game: &mut self.game, assets };
        self.screens.handle(Event::RightClick { x: 320, y: 240 }, &mut ctx);
    }

    fn at(&self, unit: usize) -> (u8, u8) {
        self.game.kingdom.campaign.units.get(unit).map_or((0, 0), |u| (u.x, u.y))
    }

    pub(crate) fn tick(&self) -> u32 {
        self.live.session.tick().0
    }
}

pub(crate) struct Table {
    pub(crate) seats: Vec<Seat>,
    pub(crate) assets: Assets,
    attacker: usize,
    foe: (u8, u8),
    walker: usize,
    far: (u8, u8),
}

pub(crate) fn army(game: &mut Game, realm: u8, at: (u8, u8), men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, realm, at.0, at.1);
    (u.men, u.troops[0]) = (men, men);
    u.county = game.kingdom.campaign.map.county_at(at.0, at.1);
    u.home_county = u.county;
    u.owner_is_human = true;
    game.kingdom.campaign.units.spawn(u).expect("a free slot")
}

/// Alike on both worlds: realm 1's army at its town with a small one of `foe_realm`'s a tile off,
/// and realm 2's walker at its own town with a march of some tiles ahead.
pub(crate) fn table(foe_realm: u8) -> Option<Table> {
    let mut assets = assets()?;
    let (mut ga, mut gb) = two_worlds(&mut assets);
    let mut staged = [&mut ga, &mut gb].map(|g| {
        let town = |r: u8| {
            let k = &g.kingdom;
            let c = k.county_ids().find(|&c| k.counties[c].owner == r).expect("a county");
            (g.anchor_x[c] as i32, g.anchor_y[c] as i32)
        };
        let (mine, theirs) = (town(1), town(2));
        let free = |g: &Game, (cx, cy): (i32, i32), d: i32| {
            let ring = (-d..=d).flat_map(|y| (-d..=d).map(move |x| (x, y)));
            ring.filter(|&(x, y)| x.abs().max(y.abs()) == d)
                .map(|(x, y)| ((cx + x) as u8, (cy + y) as u8))
                .filter(|&(x, y)| g.kingdom.campaign.map.county_at(x, y) != 0 && g.kingdom.campaign.units.at(x, y).is_none())
                .collect::<Vec<_>>()
        };
        let from = (mine.0 as u8, mine.1 as u8);
        let attacker = army(g, 1, from, 400);
        let routes = |g: &Game, unit: usize, to: (u8, u8)| {
            let c = &g.kingdom.campaign;
            let direct = l2_kingdom::movement::Routing::Direct;
            l2_kingdom::movement::order_move(&c.map, &mut c.units.clone(), unit, to, direct).is_some_and(|steps| steps > 0)
        };
        let foe = free(g, mine, 1).into_iter().find(|&t| (t.0 == from.0 || t.1 == from.1) && routes(g, attacker, t)).expect("a tile");
        army(g, foe_realm, foe, 40);
        let walker = army(g, 2, (theirs.0 as u8, theirs.1 as u8), 60);
        let off = |t: &(u8, u8)| (t.0 as i32 - mine.0).pow(2) + (t.1 as i32 - mine.1).pow(2);
        let marches = free(g, theirs, 4).into_iter().filter(|&t| routes(g, walker, t));
        let far = marches.max_by_key(off).expect("a march");
        (attacker, foe, walker, far)
    });
    assert_eq!(staged[0], staged[1]);
    let (attacker, foe, walker, far) = std::mem::take(&mut staged[0]);
    let (ta, tb) = connect();
    let seats = vec![Seat::new(ga, ta, 0), Seat::new(gb, tb, 1)];
    Some(Table { seats, assets, attacker, foe, walker, far })
}

impl Table {
    pub(crate) fn until(&mut self, what: &str, done: impl Fn(&[Seat]) -> bool) {
        for _ in 0..6_000 {
            if done(&self.seats) {
                return;
            }
            self.seats.iter_mut().for_each(|s| {
                s.frame(&self.assets);
            });
        }
        panic!("never: {what}; {:?}", self.seats.iter().map(|s| (s.tick(), s.screens.ids())).collect::<Vec<_>>());
    }

    pub(crate) fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.seats.iter_mut().for_each(|s| {
                s.frame(&self.assets);
            });
        }
    }

    /// Realm 1 attacks; both seats see the question.
    pub(crate) fn attack(&mut self) {
        self.until("the players' turn", |s| s.iter().all(|s| s.tick() > 5));
        let (unit, dest) = (self.attacker, self.foe);
        self.seats[0].game.issue(cmd::MoveUnit { unit, dest, merge: 0 });
        self.until("the question", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattlePrompt)));
    }

    fn march(&mut self) {
        let (unit, dest) = (self.walker, self.far);
        self.seats[1].game.issue(cmd::MoveUnit { unit, dest, merge: 0 });
    }

    pub(crate) fn agree(&mut self) {
        let t = l2_net::Tick(self.seats.iter().map(Seat::tick).min().unwrap() - 2);
        let hash = |s: &Seat| s.live.session.hash_at(t).expect("a kept hash");
        assert_eq!(hash(&self.seats[0]), hash(&self.seats[1]), "the worlds differ at {t:?}");
    }
}

/// Ablations: the `multiplayer` arm in `turn::engine::control::advance` (the march never ends);
/// the `let … else` in `DismissReport` (a late OK starts a turn); `BattleResultScreen::close`'s `reports` arm (the report stays up).
#[test]
fn a_battle_report_one_player_leaves_open_holds_nobody() {
    let Some(mut t) = table(2) else { l2_testkit::skip!("no install") };
    t.attack();
    t.seats[0].game.issue(cmd::AnswerBattle { answer: l2_game::command::Answer::Decline });
    t.until("both reports", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattleResult)));
    t.seats[1].close(&t.assets);
    assert_eq!(t.seats[1].screens.top_id(), Some(ScreenId::Campaign));
    t.march();
    let (walker, far) = (t.walker, t.far);
    t.until("the march under the other's report", |s| s.iter().all(|s| s.at(walker) == far));
    assert_eq!(t.seats[0].screens.top_id(), Some(ScreenId::BattleResult), "its own to close");
    assert!(turn::report_shown(&t.seats[0].game).is_some(), "with something to read");
    t.agree();
    t.seats[0].close(&t.assets);
    t.seats[1].game.issue(cmd::DismissReport {});
    t.frames(20);
    assert!(t.seats.iter().all(|s| s.screens.top_id() == Some(ScreenId::Campaign)));
    assert!(t.seats.iter().all(|s| !turn::turn_in_flight(&s.game)), "a late OK starts no turn");
}

/// Ablation: the `BattleResult` arm in `Machine::wind_turn` (the report closes the screen under it).
#[test]
fn a_report_waits_for_the_screen_its_reader_has_open() {
    let Some(mut t) = table(2) else { l2_testkit::skip!("no install") };
    t.attack();
    t.seats[0].game.issue(cmd::AnswerBattle { answer: l2_game::command::Answer::Decline });
    t.until("both reports", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattleResult)));
    let again = turn::report_shown(&t.seats[1].game).cloned().expect("a report");
    t.seats[1].close(&t.assets);
    t.seats[1].screens.push(ScreenId::Diplomacy);
    t.seats[1].game.net.reports.push(again);
    t.frames(20);
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign, ScreenId::Diplomacy]);
    t.seats[1].close(&t.assets);
    t.frames(5);
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign, ScreenId::BattleResult]);
}

/// `Battle_ReportTimedOut` (`0x004BBF15`). Ablation: `bystander &&` in `BattleResultScreen::update`,
/// or the whole arm (the bystander's stays).
#[test]
fn a_bystanders_report_closes_itself_and_a_fighters_does_not() {
    let Some(mut t) = table(3) else { l2_testkit::skip!("no install") };
    t.attack();
    t.seats[0].game.issue(cmd::AnswerBattle { answer: l2_game::command::Answer::Decline });
    t.until("both reports", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattleResult)));
    let from = t.seats[1].tick();
    t.until("the bystander's map", |s| s[1].screens.top_id() == Some(ScreenId::Campaign));
    assert!(t.seats[1].tick() - from >= REPORT_FRAMES - 5, "after {} ticks", t.seats[1].tick() - from);
    let late = from + REPORT_FRAMES + 50;
    t.until("a second later", |s| s.iter().all(|s| s.tick() > late));
    assert_eq!(t.seats[0].screens.top_id(), Some(ScreenId::BattleResult));
}

/// `Battle_PromptTimedOut` (`0x004BBEA7`), then `Battle_Decline`. Ablation: the `waited` arm of
/// `BattlePromptScreen::update`.
#[test]
fn a_battle_question_left_alone_is_declined_after_twenty_seconds() {
    let Some(mut t) = table(2) else { l2_testkit::skip!("no install") };
    t.attack();
    let from = t.seats[0].tick();
    t.until("both reports", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattleResult)));
    let waited = t.seats[0].tick() - from;
    assert!((ANSWER_FRAMES - 5..ANSWER_FRAMES + 60).contains(&waited), "{waited} ticks");
    t.agree();
}

/// A letter on one seat only: the march goes on for both, tick for tick, and the map is drawn at every step of it.
/// Ablation: the `walkers` arm in `MapScreen::wind` (steps go undrawn).
#[test]
fn a_letter_open_on_one_seat_leaves_the_march_going_and_drawn_on_both() {
    let Some(mut t) = table(2) else { l2_testkit::skip!("no install") };
    t.until("the first ticks", |s| s.iter().all(|s| s.tick() > 5));
    let me = t.seats[0].game.player;
    let letter = Record { group: 1, category: category::NOTICE, ..Record::default() };
    t.seats[0].game.messages.enqueue(letter, me);
    t.until("the letter", |s| s[0].screens.top_id() == Some(ScreenId::Message));
    t.march();
    let walker = t.walker;
    let sub = |s: &Seat| s.game.kingdom.campaign.units.get(walker).map(|u| (u.x, u.y, u.sub_tile));
    let mut steps = [0u32; 2];
    while steps.iter().any(|&n| n < 20) {
        for (i, s) in t.seats.iter_mut().enumerate() {
            let was = sub(s);
            let drawn = s.frame(&t.assets);
            if sub(s) != was {
                steps[i] += 1;
                assert!(drawn, "seat {i} did not draw step {}", steps[i]);
            }
        }
        assert!(t.seats[0].tick() < 400, "the march stopped: {steps:?}");
    }
    t.agree();
    assert_eq!(t.seats[0].screens.top_id(), Some(ScreenId::Message), "the letter is still up");
}
