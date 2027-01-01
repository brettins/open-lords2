//! A battle between two seats of a network world, for the tests that settle one.

use l2_game::command as cmd;
use l2_game::net::NetGame;
use l2_game::{turn, Game};
use l2_kingdom::unit::{Unit, UnitKind};
use l2_net::{PlayerSlot, Simulation, Tick};

pub fn host() -> PlayerSlot {
    PlayerSlot::new(0)
}

fn army(g: &mut Game, realm: u8, at: (u8, u8), men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, realm, at.0, at.1);
    (u.men, u.troops[0]) = (men, men);
    u.county = g.kingdom.campaign.map.county_at(at.0, at.1);
    u.home_county = u.county;
    u.moving = false;
    u.owner_is_human = g.kingdom.realms[realm as usize].is_human;
    g.kingdom.campaign.units.spawn(u).expect("a free slot")
}

/// `mover`'s army walks onto `stander`'s, and the world runs until the battle is asked.
fn asked(game: Game, mover: u8, stander: u8) -> NetGame {
    let mut game = game;
    game.kingdom.options.fight_humans_only_byte = 1;
    let k = &game.kingdom;
    let county = k.county_ids().find(|&c| k.counties[c].owner == mover).expect("a county");
    let (x, y) = (game.anchor_x[county], game.anchor_y[county]);
    let beside = [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1)];
    let beside = beside.into_iter().find(|&(x, y)| k.campaign.map.county_at(x, y) != 0).expect("land beside the town");
    let a = army(&mut game, mover, (x, y), 300);
    army(&mut game, stander, beside, 300);
    let slot = game.seats.iter().find(|&&(_, r)| r == mover).expect("a player moves").0;
    let mut sim = NetGame::new(game);
    sim.game.apply(slot, &cmd::MoveUnit { unit: a, dest: beside, merge: 0 }.into());
    for t in 0..2_000 {
        if turn::pending_question(&sim.game).is_some() {
            return sim;
        }
        sim.step(Tick(t), &[]);
    }
    panic!("no battle was asked");
}

pub fn fighting(game: Game, mover: u8, stander: u8) -> NetGame {
    let mut sim = asked(game, mover, stander);
    let q = turn::pending_question(&sim.game).unwrap();
    let seat = sim.game.seats.iter().find(|&&(_, r)| q.choice_for(&sim.game, r) == 1).expect("a chooser").0;
    sim.game.apply(seat, &cmd::TakeTheField {}.into());
    assert!(sim.game.battle.is_some(), "the field was refused");
    sim
}
