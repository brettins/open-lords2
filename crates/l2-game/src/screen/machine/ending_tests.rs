//! #496: the world of a network game goes on under a loser's film.

use crate::game::Assets;
use crate::message::Record;
use crate::movie::Film;
use crate::screen::{Ctx, Machine, ScreenId};
use crate::Game;

/// Two other lords meet in the field. Ablation: `|| ending` in `Machine::wind_turn`.
#[test]
fn another_battles_prompt_does_not_cut_the_losers_film_or_letter() {
    let mut game = Game::new(5);
    game.player = 2;
    (game.multiplayer, game.net.lockstep) = (true, true);
    crate::turn::suspend_on(
        &mut game,
        crate::turn::Question {
            attacker: 0,
            defender: 1,
            county: 1,
            is_siege: false,
            attacker_owner: 1,
            defender_owner: 3,
            attacker_men: 10,
            defender_men: 10,
            attacker_roster: Default::default(),
            defender_roster: Default::default(),
            choice_owner: 1,
            castle_level: None,
        },
    );
    let assets = Assets::placeholder();
    let film = |game_over| {
        ScreenId::Movie(Film::Ending { file: "jail.smk", record: Record::default(), game_over })
    };
    let player = game.player;
    let defeat = Record {
        to: 0,
        from: player,
        group: 224,
        category: crate::message::category::ENDING,
        ..Record::default()
    };
    for (game_over, on_top) in [(true, film(true)), (false, ScreenId::BattlePrompt)] {
        let mut m = Machine::new(ScreenId::Campaign);
        m.push(film(game_over));
        m.update(&mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(m.top_id(), Some(on_top), "game_over {game_over}");
    }
    // The letter, animations off. Ablation: the `is_open` clause of `ending`.
    game.prefs.animations = false;
    game.messages.enqueue(defeat, player);
    assert!(game.messages.pull());
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Message);
    game.campaign.outcome = l2_kingdom::victory::Outcome::Lost;
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.top_id(), Some(ScreenId::Message), "the prompt closed the letter unread");
}
