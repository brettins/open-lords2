#[cfg(test)]
use super::*;
#[cfg(test)]
use l2_kingdom::ai;
#[cfg(test)]
use l2_kingdom::units_tick::Encounter;
#[cfg(test)]
use crate::game::Game;

#[cfg(test)]
mod tests {
    use super::*;
    use l2_kingdom::AI_STEP_DONE;

    #[test]
    fn a_realm_has_ended_its_turn_only_inside_one() {
        let mut game = Game::new(1);
        game.player = 1;
        for id in 1..=3 {
            game.kingdom.realms[id].in_play = true;
            game.kingdom.realms[id].strength = 3;
        }
        game.kingdom.realms[1].is_human = true;

        game.kingdom.realms[1].ai_step = AI_STEP_DONE;
        game.kingdom.realms[2].ai_step = AI_STEP_DONE + 1;
        game.kingdom.realms[3].ai_step = AI_STEP_DONE + 1;
        // Screen_DrawMenuBar 0x00419C78: `strength != 0 && aiStep < 999`, in the person's
        // own turn too — the shield goes the moment the AI finishes. Ablate: `!turn_in_flight`.
        assert!(!turn_in_flight(&game));
        assert!(realm_turn_ended(&game, 3), "an AI parked on 999 has, while the person plays");
        game.kingdom.realms[1].ai_step = 1;
        game.kingdom.realms[2].ai_step = 4;
        assert!(!realm_turn_ended(&game, 1), "the person parks on 1 until Turn_End");
        assert!(!realm_turn_ended(&game, 2), "an AI still stepping has not finished");
        // Ablate: the `strength == 0 ||` in realm_turn_ended.
        game.kingdom.realms[2].strength = 0;
        assert!(realm_turn_ended(&game, 2), "no banner at strength 0, whatever aiStep says");
    }

    // Turn_BeginPlayersTurn 00490000.c:5288-5292. Ablate: `.skip(1).take(5)` or `strength`.
    #[test]
    fn begin_turn_reads_strength_over_realms_one_to_five() {
        let mut game = Game::new(1);
        let r = &mut game.kingdom.realms;
        r[0].ai_step = 7;
        r[1].in_play = true;
        r[2].strength = 3;
        ai::begin_turn(r);
        assert_eq!(r[0].ai_step, 7, "realm 0 untouched");
        assert_eq!(r[1].ai_step, AI_STEP_DONE, "in play at strength 0 is 999");
        assert_eq!(r[2].ai_step, 0, "strength 3 starts its program");
    }

    // AI_RunTurnStep 00490000.c:4919-4920. Ablate: the cursor loop's `strength != 0`.
    #[test]
    fn the_ai_cursor_skips_a_realm_at_strength_zero() {
        let mut game = Game::new(1);
        game.kingdom.realms[1].in_play = true;
        game.kingdom.realms[2].strength = 3;
        game.kingdom.realms[2].is_human = true;
        game.kingdom.set_county_count(1);
        game.kingdom.counties[1].owner = 2;
        game.kingdom.turn.ai_cursor = 1;
        let mut granted = false;
        drive_ai(&mut game, &mut granted, &mut Vec::new(), &mut Vec::new());
        assert_eq!(game.kingdom.turn.ai_cursor, 3, "past realm 2");
        assert_eq!(game.kingdom.realms[1].ai_step, 0, "realm 1 skipped");
        assert_eq!(game.kingdom.realms[2].ai_step, 1, "realm 2 took step 0");
    }

    // Turn_BeginPlayersTurn's one caller is Turn_AdvancePhase 0x0049CE51's 7 -> 1 wrap.
    // Ablate: put `ai::begin_turn` back at the top of open_players_turn.
    #[test]
    fn opening_phase_four_does_not_reset_the_ai_program() {
        let mut game = Game::new(1);
        game.kingdom.realms[2].strength = 3;
        game.kingdom.realms[2].ai_step = 5;
        game.kingdom.turn.players_turn_open = false;
        open_players_turn(&mut game);
        assert_eq!(game.kingdom.realms[2].ai_step, 5);
    }

    // AI_RunTurnStep 00490000.c:4921-4925: the human's aiStep 0 -> 1 is his round-robin call's;
    // trace endturn-year f556 records realm 1 step 0. Ablate: add `step_zero` to open_players_turn.
    #[test]
    fn opening_phase_four_leaves_the_persons_step_zero_to_his_call() {
        let mut game = Game::new(1);
        game.kingdom.realms[1].strength = 3;
        game.kingdom.realms[1].is_human = true;
        game.kingdom.turn.players_turn_open = false;
        open_players_turn(&mut game);
        assert_eq!(game.kingdom.realms[1].ai_step, 0, "not stepped yet");
        assert_eq!(game.kingdom.realms[1].strength, 3, "nor recounted");
        game.kingdom.turn.ai_cursor = 1;
        drive_ai(&mut game, &mut false, &mut Vec::new(), &mut Vec::new());
        assert_eq!(game.kingdom.realms[1].ai_step, 1, "his call ran step 0");
        assert_eq!(game.kingdom.realms[1].strength, 0, "and recounted an empty map");
    }

    // AI_RunTurnStep 00490000.c:4920 reads strength before the recount, 4927 does not read it again.
    // Ablate: `!realm.in_play ||` back in ai::run_step, or `realm.turn_done()` back in ai::pending_step.
    #[test]
    fn a_lord_answers_his_letters_on_the_call_that_eliminates_him() {
        let mut game = Game::new(1);
        for id in 1..=2 {
            game.kingdom.realms[id].in_play = true;
            game.kingdom.realms[id].strength = 3;
        }
        game.kingdom.realms[1].is_human = true;
        game.kingdom.post_letter(1, 2, l2_kingdom::diplomacy::Kind::Compliment, 0, 0);
        game.kingdom.turn.ai_cursor = 2;
        let mut letters = Vec::new();
        drive_ai(&mut game, &mut false, &mut letters, &mut Vec::new());
        assert_eq!((game.kingdom.realms[2].strength, game.kingdom.realms[2].ai_step), (0, 2));
        assert_eq!(letters.len(), 1, "the reply to the compliment");
        assert!(!game.kingdom.realms[2].pair(1).has_mail);
    }

    fn asked(men: i32) -> Game {
        let mut game = Game::new(5);
        game.kingdom.set_county_count(3);
        game.player = 1;
        let mut army = |owner: u8, x: u8| {
            let mut u = l2_kingdom::unit::Unit::new(l2_kingdom::UnitKind::Army, owner, x, 5);
            u.men = 50;
            u.troops[0] = 50;
            game.kingdom.campaign.units.spawn(u).unwrap()
        };
        let (attacker, defender) = (army(1, 5), army(2, 6));
        let q = Question {
            attacker,
            defender,
            county: 1,
            is_siege: false,
            attacker_owner: 1,
            defender_owner: 2,
            attacker_men: men,
            defender_men: 80,
            attacker_roster: [0; l2_kingdom::unit::TROOP_TYPES],
            defender_roster: [0; l2_kingdom::unit::TROOP_TYPES],
            choice_owner: 1,
            castle_level: None,
        };
        suspend_on(&mut game, q);
        game
    }

    use crate::net::digest;

    /// Ablation: `debug(c, q)` in `encode_progress` back to four fields.
    #[test]
    fn the_digest_sees_the_whole_turn_in_flight() {
        assert_ne!(digest(&asked(100)), digest(&asked(101)), "the question's men");
        let (mut a, b) = (asked(100), asked(100));
        let e = Encounter { mover: 3, occupant: 4, county: 1 };
        a.turn.as_mut().unwrap().pending_battles.push(e);
        assert_ne!(digest(&a), digest(&b), "a battle waiting its turn");
    }

    /// Ablation: `out.bool(self.mercenary)` in `Figure::encode`, or the band in
    /// `Unit::encode` (`+0x195..+0x197`).
    #[test]
    fn the_digest_sees_the_mercenary_band_and_its_figures() {
        let (mut a, b) = (asked(100), asked(100));
        let q = a.turn.as_ref().and_then(|t| t.question.clone()).map(|q| q.attacker);
        let band = l2_kingdom::Mercenaries { band: 3, troop: l2_kingdom::TroopType::Knight, men: 20 };
        a.kingdom.campaign.units.get_mut(q.unwrap()).unwrap().mercenaries = Some(band);
        assert_ne!(digest(&a), digest(&b), "the band riding with the army");
        let seats = vec![(l2_net::PlayerSlot::new(0), 1)];
        a.seats = seats;
        a.apply(l2_net::PlayerSlot::new(0), &crate::command::TakeTheField {}.into());
        let sim = &mut a.battle.as_mut().expect("the field taken").runner.sim;
        let hired = sim.figures.iter().position(|f| f.mercenary);
        let i = hired.expect("Muster.mercenaries raised a flagged figure");
        let before = digest(&a);
        a.battle.as_mut().unwrap().runner.sim.figures[i].mercenary = false;
        assert_ne!(before, digest(&a), "Figure::mercenary");
    }

    /// Ablation: the bystander guard in `take_the_field`.
    #[test]
    fn a_bystander_seat_cannot_take_the_field() {
        let mut game = asked(100);
        let seats = [(l2_net::PlayerSlot::new(0), 1), (l2_net::PlayerSlot::new(1), 3)];
        game.seats = seats.to_vec();
        game.kingdom.realms[1].is_human = true;
        let order = crate::command::TakeTheField {}.into();
        game.apply(l2_net::PlayerSlot::new(1), &order);
        assert!(game.battle.is_none(), "realm 3 is neither side of 1 against 2");
        game.apply(l2_net::PlayerSlot::new(0), &order);
        assert_eq!(game.battle.as_ref().map(|b| b.owner), Some(1), "realm 1 fights as itself");
    }
}


