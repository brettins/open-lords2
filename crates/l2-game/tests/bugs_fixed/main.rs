//! C444: the original's plain bugs with their presentation switch on, one test a bug. The original's own
//! behaviour, the switch off, is pinned beside each screen's other tests.

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::message::{category, Record};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::Game;

mod letters;
mod screens;

/// Two counties, 1 the player's and 2 a rival's; `fields` fixed.
fn world(fields: &[&str]) -> (Game, Assets, Machine) {
    let mut g = Game::new(7);
    g.player = 1;
    g.kingdom.set_county_count(2);
    l2_testkit::chain_neighbours!(g.kingdom);
    for id in 1..=2usize {
        g.kingdom.counties[id].owner = id as u8;
        g.kingdom.counties[id].population = 400;
        g.kingdom.counties[id].happiness = 100;
        g.kingdom.realms[id].in_play = true;
        g.kingdom.realms[id].is_human = id == 1;
    }
    g.selected = 1;
    for f in fields {
        g.presentation_quirks.set_fixed(f, true);
    }
    (g, Assets::placeholder(), Machine::new(ScreenId::Campaign))
}

fn send(m: &mut Machine, g: &mut Game, a: &Assets, e: Event) {
    m.handle(e, &mut Ctx { game: g, assets: a });
}

fn tick(m: &mut Machine, g: &mut Game, a: &Assets, n: usize) {
    for _ in 0..n {
        m.update(&mut Ctx { game: g, assets: a });
    }
}

fn post(g: &mut Game, group: u16, category: u8) {
    let player = g.player;
    assert!(g.messages.enqueue(Record { to: 0, group, category, ..Default::default() }, player));
}
