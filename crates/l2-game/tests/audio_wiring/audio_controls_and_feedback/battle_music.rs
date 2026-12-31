//! C381, #557: `Music_StartBattle` (`0x00477B2F`) on a load and with music off.

use super::*;
use l2_game::audio::track::BattleCycle;
use l2_game::save;

/// The game as `app_frame.rs` runs it: a frame's `listen`, then the toggles copied back for the save.
struct Table {
    audio: Audio,
    director: audio::Director,
    game: Game,
}

impl Table {
    fn new(platform: &l2_mods::Platform) -> Table {
        Table { audio: Audio::headless(&platform.vfs), director: audio::Director::welcomed(), game: world() }
    }

    fn frame(&mut self) -> Option<String> {
        let mut machine = Machine::new(APP_ROOT);
        machine.push(ScreenId::Campaign);
        if self.game.battle.is_some() {
            machine.push(ScreenId::Battlefield);
        }
        self.director.listen(&mut self.audio, &machine, &self.game);
        (self.game.battle_music, self.game.battle_music_loaded) = (self.audio.battle_music(), false);
        self.audio.music_name()
    }

    fn fight(&mut self, level: Option<u8>, skirmish: bool) -> Option<String> {
        self.game.battle = None;
        self.frame();
        self.game.battle = fighting(level, skirmish).battle;
        self.frame()
    }

    fn load(&mut self, bytes: &[u8]) -> Option<String> {
        let (worlds, prefs) = (self.game.next_world(), self.game.prefs);
        self.game = save::decode(bytes, self.game.kingdom.tables).expect("our own bytes");
        save::resume(&mut self.game);
        (self.game.worlds, self.game.prefs) = (worlds, prefs);
        self.frame()
    }

    fn heard(&mut self) -> Vec<f32> {
        let mut buf = vec![0.0; 4096];
        self.audio.mix(&mut buf);
        buf
    }
}

fn install() -> Option<l2_mods::Platform> {
    let dir = l2_testkit::install_dir()?;
    Some(l2_mods::Platform::builder().base(&dir).build().expect("the install mounts"))
}

/// `Save_Read` (`0x004ADFE6`) reads the toggle back and `Game_StartTurnClock` (`0x004976A1`) steps it twice.
/// Ablation: one `next` in `BattleCycle::resume`; `self.battle = saved` in `Audio::load_battle_music`;
/// `load_battle_music` in `Director::meet_the_world`; `battle_music_loaded = true` in `save::resume`.
#[test]
fn a_loaded_battle_plays_the_track_it_was_saved_with() {
    let Some(platform) = install() else { l2_testkit::skip!("no game install, so no battle music") };
    for (level, skirmish, tracks) in [
        (None, false, ["battle2.wav", "battle1.wav"]),
        (Some(1), false, ["battle4.wav", "battle3.wav"]),
        (None, true, ["battle5.wav", "battle4.wav"]),
    ] {
        let mut played = Table::new(&platform);
        for track in tracks {
            assert_eq!(played.fight(level, skirmish).as_deref(), Some(track));
            let bytes = save::encode(&played.game);
            assert_eq!(Table::new(&platform).load(&bytes).as_deref(), Some(track), "after start-up");
            let mut elsewhere = Table::new(&platform);
            elsewhere.fight(level, skirmish);
            elsewhere.fight(level, skirmish);
            assert_eq!(elsewhere.load(&bytes).as_deref(), Some(track), "over a battle of the same kind");
        }
    }
}

/// `Music_Play` (`0x004263AD`) stops the channel first, so the loaded battle's track starts over.
/// Ablation: `self.stop_music()` in `Audio::follow`'s loaded arm.
#[test]
fn a_load_over_the_same_battle_starts_its_track_again() {
    let Some(platform) = install() else { l2_testkit::skip!("no game install, so no battle music") };
    let mut t = Table::new(&platform);
    t.fight(None, false);
    let bytes = save::encode(&t.game);
    let opening: Vec<_> = (0..20).map(|_| t.heard()).collect();
    assert_ne!(opening[0], opening[19]);
    t.load(&bytes);
    let again: Vec<_> = (0..20).map(|_| t.heard()).collect();
    assert_eq!(opening, again);
}

/// A save with no battle gives its toggles to the next battle, which steps once.
/// Ablation: `in_battle` passed as `true` in `Director::meet_the_world`.
#[test]
fn a_loaded_map_hands_its_toggle_to_the_next_battle() {
    let Some(platform) = install() else { l2_testkit::skip!("no game install, so no battle music") };
    let mut saved = world();
    saved.battle_music = BattleCycle { field: 1, siege: 0 };
    let mut t = Table::new(&platform);
    t.load(&save::encode(&saved));
    assert_eq!(t.fight(None, false).as_deref(), Some("battle1.wav"));
}

/// `Music_StartBattle` steps the toggle without reading `g_optMusic`; `Opt_ToggleMusic` (`0x004349A4`) steps it again.
/// Ablation: the `next` before the early return in `Audio::follow`, or its `&& !loaded`.
#[test]
fn a_battle_begun_with_music_off_takes_its_turn() {
    let Some(platform) = install() else { l2_testkit::skip!("no game install, so no battle music") };
    let mut t = Table::new(&platform);
    t.game.prefs.music = false;
    assert_eq!(t.fight(None, false), None);
    let bytes = save::encode(&t.game);
    t.game.battle = None;
    t.frame();
    t.game.prefs.music = true;
    assert_eq!(t.fight(None, false).as_deref(), Some("battle1.wav"), "the second battle");

    let mut t = Table::new(&platform);
    t.game.prefs.music = false;
    t.load(&bytes);
    t.game.prefs.music = true;
    assert_eq!(t.frame().as_deref(), Some("battle1.wav"), "loaded with music off, then switched on");
}

/// `Game_StartTurnClock` (`0x004976A1`, `00490000.c:3141`): `Sound_StopOneShot` on every load.
/// Ablation: `stop_one_shot` in `Audio::load_battle_music`.
#[test]
fn a_load_cuts_off_whoever_is_speaking() {
    let Some(platform) = install() else { l2_testkit::skip!("no game install, so no speech") };
    for save in [world(), fighting(None, false)] {
        let mut t = Table::new(&platform);
        t.fight(None, false);
        assert!(t.audio.play_file("s080_01.wav", true));
        assert!(t.audio.one_shot_busy());
        t.load(&save::encode(&save));
        assert!(!t.audio.one_shot_busy(), "battle in the save: {}", save.battle.is_some());
    }
}
