#![allow(unused_imports)]
use super::*;
use super::voice_tests::*;
use super::format_tests::*;
use std::path::{Path, PathBuf};
use l2_game::audio::{names, track, wav};

#[test]
fn every_track_the_ladder_can_choose_is_in_the_install() {
    let dir = l2_testkit::install!();
    for share in [0, 7, 8, 14, 15, 28, 29, 42, 43, 100] {
        let m = track::campaign(4, share);
        assert!(find(&dir, m.file()).is_some(), "{share}% -> {} is missing", m.file());
    }
    let mut cycle = track::BattleCycle::default();
    for kind in [track::BattleKind::Field, track::BattleKind::Siege, track::BattleKind::Skirmish] {
        for _ in 0..4 {
            let m = cycle.next(kind);
            assert!(find(&dir, m.file()).is_some(), "{:?} -> {} is missing", kind, m.file());
        }
    }
}

#[test]
fn england_turn_one_would_play_scroll1() {
    let save = l2_testkit::england!();
    let game = l2_game::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT)
        .expect("the fixture loads");
    let realm = &game.kingdom.realms[game.player as usize];
    assert_eq!(realm.county_count, 1, "the England start is one county");
    assert_eq!(game.kingdom.county_count, 14);

    // `docs/decisions.md` C116.
    let machine = l2_game::screen::Machine::new(l2_game::screen::ScreenId::Campaign);
    let scene = l2_game::audio::scene(&machine, &game);
    assert_eq!(
        scene,
        l2_game::audio::Scene::Campaign { county_count: 1, share_of_map_pct: 0, cue: 0 },
        "+0x60 as the save holds it: Music_StartCampaign 0x00499ACA reads the field, #57"
    );
    assert_eq!(track::campaign(1, 0), track::Music::Scroll(1));

    let front = l2_game::screen::Machine::new(l2_game::screen::ScreenId::Setup(
        l2_game::screens::setup::SetupPage::Title,
    ));
    assert_eq!(l2_game::audio::scene(&front, &game), l2_game::audio::Scene::FrontEnd);
}

#[test]
fn a_real_track_comes_out_of_the_mixer_audible() {
    let dir = l2_testkit::install!();
    let path = find(&dir, "scroll1.wav").expect("scroll1.wav");
    let sound = wav::decode(&std::fs::read(&path).unwrap()).expect("decodes");
    let seconds = sound.frames() as f64 / sound.rate as f64;
    assert!((100.0..300.0).contains(&seconds), "scroll1 is {seconds:.0}s");

    let mut m = l2_game::audio::mixer::Mixer::new(48_000);
    m.set_music("scroll1.wav".into(), std::sync::Arc::new(sound));
    assert_eq!(m.music_name(), Some("scroll1.wav"));

    let mut buf = vec![0f32; 48_000 / 10 * 2];
    m.fill(&mut buf);
    assert!(buf.iter().all(|s| s.is_finite() && (-1.0..=1.0).contains(s)), "out of range");
    let peak = buf.iter().fold(0f32, |a, b| a.max(b.abs()));
    assert!(peak > 0.001, "the first tenth of a second is silent (peak {peak})");

    for _ in 0..600 {
        m.fill(&mut buf);
    }
    let peak = buf.iter().fold(0f32, |a, b| a.max(b.abs()));
    assert!(peak > 0.001, "went silent partway through (peak {peak})");
}


/// #57: `Music_StartCampaign` (`0x00499ACA`) runs only from its callers, so a share that moves
/// on the map keeps the bed until a cue or an arrival. Ablation: delete the `was == cue`
/// early return in `Audio::follow` and the first assertion after the recount goes red.
#[test]
fn the_campaign_bed_moves_only_when_a_caller_asks() {
    use l2_game::audio::{Audio, Scene};
    let Some(dir) = l2_testkit::install_dir() else {
        l2_testkit::skip!("no game install, so nothing to open");
    };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let mut audio = Audio::headless(&platform.vfs);
    let at = |count, share, cue| Scene::Campaign { county_count: count, share_of_map_pct: share, cue };
    audio.follow(Scene::FrontEnd);
    audio.follow(at(2, 7, 0));
    assert_eq!(audio.music_name().as_deref(), Some("scroll1.wav"), "Game_NewGame");
    audio.follow(at(2, 15, 0));
    assert_eq!(audio.music_name().as_deref(), Some("scroll1.wav"), "a recount calls nothing");
    audio.follow(at(3, 15, 1));
    assert_eq!(audio.music_name().as_deref(), Some("scroll3.wav"), "County_ChangeOwner#1");
    audio.follow(Scene::Film { over_battle: false });
    audio.follow(at(3, 29, 1));
    assert_eq!(audio.music_name().as_deref(), Some("scroll4.wav"), "CastleBuild_Confirm after its film");
}

/// B293's presentation switch: off, the scene carries the stored `+0x60`; on, the share with
/// the county just taken. Ablation: make the `true` arm in `audio::scene` read the stored field.
#[test]
fn the_b293_switch_lets_the_music_count_the_new_county() {
    let save = l2_testkit::england!();
    let mut game = l2_game::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT)
        .expect("the fixture loads");
    let me = game.player as usize;
    game.kingdom.realms[me].county_count = 3;
    game.kingdom.realms[me].share_of_map_pct = 14;
    let machine = l2_game::screen::Machine::new(l2_game::screen::ScreenId::Campaign);
    let share = |g: &l2_game::Game| match l2_game::audio::scene(&machine, g) {
        l2_game::audio::Scene::Campaign { share_of_map_pct, .. } => share_of_map_pct,
        other => panic!("{other:?}"),
    };
    assert_eq!(share(&game), 14, "the original: two counties of fourteen, as stored");
    game.presentation_quirks.music_hears_new_county = true;
    assert_eq!(share(&game), 21, "fixed: PctOf(3, 14)");
}
