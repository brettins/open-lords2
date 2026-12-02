use super::*;

/// Frames on which Turn_Tick 0x0049A010 moved the turn.
fn turn_ticks(mut game: l2_game::Game, speed: i32, frames: u32) -> u32 {
    game.prefs.tip_screens = false;
    game.prefs.game_speed = speed;
    let mut machine = Machine::new(ScreenId::Campaign);
    machine.pace_by_speed = true;
    let assets = Assets::placeholder();
    {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        machine.handle(l2_game::screens::map::END_TURN_BUTTON.click(), &mut ctx);
    }
    let mut moved = 0;
    for _ in 0..frames {
        let t = &game.kingdom.turn;
        let before = (t.phase as u8, t.step, t.ai_cursor);
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        machine.update(&mut ctx);
        let t = &game.kingdom.turn;
        moved += u32::from((t.phase as u8, t.step, t.ai_cursor) != before);
    }
    moved
}

/// FUN_004BB978 `004b0000.c:7638`: Turn_Tick runs every `((100 - g_optGameSpeed) / 10) * 10 + 2`
/// ms, never at 0. #58: the option was stored and nothing read it. Ablate: `Pace::frame` in
/// `Machine::update_screens`.
#[test]
fn game_speed_paces_the_turn() {
    let game = england!();
    let run = |speed| turn_ticks(game.clone(), speed, 40);
    let (fast, slow, stopped) = (run(90), run(50), run(0));
    assert!(fast >= 30, "speed 90 is a tick a frame: {fast}");
    assert!(slow <= fast * 16 / 52 + 2, "speed 50 is 52 ms: {slow} of {fast}");
    assert!(slow > 0, "and still ticks");
    assert_eq!(stopped, 0, "speed 0: local_10 = 0");
}

/// FUN_004BB978 at speed 100 is 2 ms, so our 16 ms frame runs eight of the original's ticks.
/// Ablation: the extra-step loop in `Machine::update_screens`.
#[test]
fn speed_one_hundred_runs_a_turn_in_an_eighth_of_the_frames() {
    let game = england!();
    let frames = |paced: bool| {
        let mut game = game.clone();
        game.prefs.tip_screens = false;
        game.prefs.game_speed = 100;
        let mut machine = Machine::new(ScreenId::Campaign);
        second_turn(&mut game, &mut machine);
        machine.pace_by_speed = paced;
        watch_a_turn(&mut game, &mut machine)[0].len()
    };
    let (one, eight) = (frames(false), frames(true));
    assert!(eight * 4 < one, "{eight} frames paced against {one} at a tick a frame");
}
