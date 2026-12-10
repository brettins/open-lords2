//! `App_IdleFrame` (`00400000.c:8173-8181`): `DAT_005C9274` set runs `FUN_00497A34`, whose
//! front-end arm is `Music_Play("setup.wav", 0, 1)` (`00490000.c:3284`). [V]

use super::*;
use l2_game::audio::{self, Scene};
use l2_game::press;
use l2_game::screens::battlefield::CONFIRM_YES;
use l2_game::screens::confirm::Ask;

fn in_a_game(top: ScreenId) -> Machine {
    let mut m = Machine::new(ScreenId::Setup(SetupPage::Shield));
    m.push(ScreenId::Campaign);
    m.push(top);
    m
}

fn at_the_title(m: &Machine, game: &Game, route: &str) {
    assert_eq!(audio::scene(m, game), Scene::FrontEnd, "{route}: setup.wav, not the map's track");
    assert_eq!(m.ids(), vec![APP_ROOT], "{route}: the game's screens are gone");
}

/// `FUN_00433DEB` (`0x00433DEB`, `00430000.c:1221`): yes writes `DAT_005C9274 = 1`. [V]
/// Ablation: `Ask::NewGame => Transition::Replace(..)` in `screens/confirm.rs`.
#[test]
fn start_a_new_game_ends_the_map_track() {
    let (mut game, assets) = (world(), Assets::placeholder());
    let mut m = in_a_game(ScreenId::Confirm(Ask::NewGame));
    send(&mut m, &mut game, &assets, Event::Click { x: CONFIRM_YES.x + 4, y: CONFIRM_YES.y + 4 });
    for _ in 0..press::DELAYED_FRAMES {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.update(&mut ctx);
    }
    at_the_title(&m, &game, "File > New game");
}

/// `Screen_FrameInput` (`0x0042FF10`, `00420000.c:7521-7523`): `DAT_0055302c == 2` writes
/// `DAT_005C9274 = 1` on the frame. [V]
/// Ablation: the `GameType::Custom` arm of `ConquestScreen::update`.
#[test]
fn a_custom_game_over_ends_the_map_track() {
    let (mut game, assets) = (world(), Assets::placeholder());
    game.game_type = l2_game::victory::GameType::Custom;
    let mut m = in_a_game(ScreenId::Conquest);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    m.update(&mut ctx);
    at_the_title(&m, &game, "a custom game's end");
}

/// `Screen_FrameInput` (`0x0042FF10`, `00420000.c:7529-7532`): past the eighth map a release
/// writes `DAT_005C9274 = 1`. [V]
/// Ablation: the `is_complete` arm of `ConquestScreen::next_game`.
#[test]
fn a_finished_campaign_ends_the_map_track() {
    let (mut game, assets) = (world(), Assets::placeholder());
    game.campaign.map = l2_game::victory::CAMPAIGN_LENGTH;
    let mut m = in_a_game(ScreenId::Conquest);
    send(&mut m, &mut game, &assets, Event::Release { x: 320, y: 240 });
    at_the_title(&m, &game, "the finished campaign");
}

/// `Music_Play` (`0x004263AD`) from `FUN_00497A34` (`00490000.c:3284`): the map's
/// `scroll1.wav` gives way to `setup.wav`. [V]
/// Ablation: `Ask::NewGame => Transition::Replace(..)` leaves `scroll1.wav` requested.
#[test]
fn the_director_asks_for_setup_wav_after_a_new_game() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let mut sound = audio::Audio::headless(&platform.vfs);
    let mut director = audio::Director::welcomed();
    let (mut game, assets) = (world(), Assets::placeholder());
    let mut m = in_a_game(ScreenId::Confirm(Ask::NewGame));
    director.listen(&mut sound, &m, &game);
    assert_eq!(sound.music_name().as_deref(), Some("scroll1.wav"));

    send(&mut m, &mut game, &assets, Event::Click { x: CONFIRM_YES.x + 4, y: CONFIRM_YES.y + 4 });
    for _ in 0..press::DELAYED_FRAMES {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.update(&mut ctx);
    }
    director.listen(&mut sound, &m, &game);
    assert_eq!(sound.music_name().as_deref(), Some("setup.wav"));
}
