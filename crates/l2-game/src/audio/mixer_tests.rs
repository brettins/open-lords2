use super::*;

fn constant(rate: u32, value: i16, frames: usize) -> Arc<Sound> {
    Arc::new(Sound { channels: 1, rate, samples: vec![value; frames] })
}

/// Ablation: `lerp` back in `i32` and this is red: a panic in debug, a wrong sample in release (#308).
#[test]
fn a_full_swing_between_two_samples_interpolates_without_overflow() {
    let sound = Arc::new(Sound { channels: 1, rate: 11025, samples: vec![-32768, 32767] });
    let mut voice = Voice::new("x".into(), sound, 11025, false, 256);
    voice.pos = 0xffff << 16;
    assert_eq!(voice.next(), Some((32766, 32766)));
}

#[test]
fn a_one_shot_ends_and_is_dropped() {
    let mut m = Mixer::new(11025);
    m.play_effect("a".into(), constant(11025, 1000, 3));
    let mut buf = [0f32; 16];
    m.fill(&mut buf);
    assert!(buf[0] > 0.0, "the sound started");
    assert_eq!(buf[15], 0.0, "and it did not run forever");
    m.fill(&mut buf);
    assert!(buf.iter().all(|&s| s == 0.0), "the voice was retired");
}

#[test]
fn a_looping_track_keeps_going_past_its_length() {
    let mut m = Mixer::new(11025);
    m.set_music("x".into(), constant(11025, 4000, 3));
    let mut buf = [0f32; 64];
    m.fill(&mut buf);
    assert!(buf[62] != 0.0, "still playing well past three frames");
}

/// `Music_Play(name, 0, 0)` — `Screen_DrawConquest` (`0x0041E1DD`) above
/// the eighth campaign map, and the only call site that passes it.
///
/// Ablation: `set_music_once` forwarding to `set_music` and this is red.
#[test]
fn a_one_shot_track_stops_at_its_end_instead_of_starting_again() {
    let mut m = Mixer::new(11025);
    m.set_music_once("x".into(), constant(11025, 4000, 3));
    let mut buf = [0f32; 64];
    m.fill(&mut buf);
    assert!(buf[0] != 0.0, "it played");
    assert_eq!(buf[62], 0.0, "and it did not come round again");
}

#[test]
fn upsampling_stretches_a_sound_by_the_rate_ratio() {
    let mut m = Mixer::new(44100);
    m.play_effect("a".into(), constant(11025, 8000, 4));
    let mut buf = [0f32; 2 * 20];
    m.fill(&mut buf);
    assert!(buf[2 * 15] != 0.0, "frame 15 is still inside the sound");
    assert_eq!(buf[2 * 17], 0.0, "frame 17 is past the end");
}

#[test]
fn silencing_music_leaves_effects_alone_and_the_other_way_round() {
    let mut m = Mixer::new(11025);
    m.set_music("x".into(), constant(11025, 4000, 64));
    m.music_on = false;
    let mut buf = [0f32; 8];
    m.fill(&mut buf);
    assert!(buf.iter().all(|&s| s == 0.0));

    m.music_on = true;
    m.fill(&mut buf);
    assert!(buf[0] != 0.0);
}

#[test]
fn the_mix_is_clamped_rather_than_wrapped() {
    let mut m = Mixer::new(11025);
    for i in 0..MAX_EFFECTS {
        m.play_effect(format!("{i}"), constant(11025, i16::MAX, 8));
    }
    let mut buf = [0f32; 4];
    m.fill(&mut buf);
    assert!(buf.iter().all(|&s| (0.0..=1.0).contains(&s)), "{buf:?}");
}

#[test]
fn overlapping_more_than_the_limit_drops_the_oldest_rather_than_growing() {
    let mut m = Mixer::new(11025);
    for i in 0..MAX_EFFECTS + 5 {
        m.play_effect(format!("{i}"), constant(11025, 100, 1000));
    }
    assert_eq!(m.effects.len(), MAX_EFFECTS);
}

/// `DAT_00522AEC` is not one of the slots: neither a slot of the same file
/// nor the cap can take it.
#[test]
fn the_slot_cap_cannot_evict_the_one_shot_buffer() {
    let mut m = Mixer::new(11025);
    let h = m.play_one_shot("bathit2.wav".into(), constant(11025, 3000, 1000));
    m.play_effect("bathit2.wav".into(), constant(11025, 3000, 1000));
    assert!(m.is_playing_handle(h), "a slot of the same file took the buffer");
    for i in 0..MAX_EFFECTS + 5 {
        m.play_effect(format!("{i}"), constant(11025, 100, 1000));
    }
    assert!(m.is_playing_handle(h), "the cap evicted the buffer");
    assert_eq!(m.effects.len(), MAX_EFFECTS, "and the cap still holds over the slots");
}

#[test]
fn a_marching_army_asks_every_step_and_gets_one_voice() {
    let mut m = Mixer::new(11025);
    assert!(m.play_effect_if_idle("army.wav".into(), constant(11025, 3000, 200)));
    for _ in 0..50 {
        assert!(!m.play_effect_if_idle("army.wav".into(), constant(11025, 3000, 200)));
    }
    assert_eq!(m.effects.len(), 1);

    assert!(m.play_effect_if_idle("merchant.wav".into(), constant(11025, 3000, 200)));
    assert_eq!(m.effects.len(), 2);

    let mut buf = [0f32; 2 * 256];
    m.fill(&mut buf);
    assert!(m.play_effect_if_idle("army.wav".into(), constant(11025, 3000, 200)));
}

/// Ablation: `self.pos = 0` made unconditional in `Voice::play`, or a new voice in `play_effect` (#445).
#[test]
fn a_slot_fired_again_while_sounding_plays_on_from_there() {
    let ramp = Arc::new(Sound { channels: 1, rate: 11025, samples: (0..200).map(|i| i * 100).collect() });
    let (mut m, mut once) = (Mixer::new(11025), Mixer::new(11025));
    let (mut buf, mut whole) = ([0f32; 2 * 50], [0f32; 2 * 100]);
    once.play_effect("click3.wav".into(), ramp.clone());
    once.fill(&mut whole);
    m.play_effect("click3.wav".into(), ramp.clone());
    m.fill(&mut buf);
    m.play_effect("click3.wav".into(), ramp);
    assert_eq!(m.effects.len(), 1, "one voice, not two stacked");
    m.fill(&mut buf);
    assert_eq!(buf[..], whole[2 * 50..], "the second fire is not heard as a new start");
}

/// Ablation: the `self.pos = 0` in `Voice::play`. The voice is at its end but not yet retired.
#[test]
fn a_slot_fired_again_at_its_end_starts_over() {
    let mut m = Mixer::new(11025);
    let mut buf = [0f32; 2 * 20];
    m.play_effect("click3.wav".into(), constant(11025, 3000, 20));
    m.fill(&mut buf);
    m.play_effect("click3.wav".into(), constant(11025, 3000, 20));
    m.fill(&mut buf);
    assert!(buf.iter().all(|&s| s != 0.0));
}

/// Ablation: `v.paused = true` in `stop_effect`, or the resume in `play_effect_if_idle` (#417).
#[test]
fn a_stopped_slot_resumes_where_it_was_cut() {
    let mut m = Mixer::new(11025);
    m.play_effect_if_idle("army.wav".into(), constant(11025, 3000, 2000));
    let mut buf = [0f32; 2 * 500];
    m.fill(&mut buf);
    m.stop_effect("army.wav");
    assert!(!m.is_playing("army.wav"), "a stopped buffer is not PLAYING");
    let at = m.effects[0].pos;
    m.fill(&mut buf);
    assert_eq!(m.effects[0].pos, at, "a stopped buffer does not advance");
    assert!(m.play_effect_if_idle("army.wav".into(), constant(11025, 3000, 2000)));
    assert_eq!(m.effects[0].pos, at, "Sound_PlaySlot plays without rewinding");
    assert_eq!(m.effects.len(), 1);
}

/// Ablation: `position(|v| v.paused)` in `evict_for_new_voice`.
#[test]
fn the_cap_takes_a_paused_voice_before_an_audible_one() {
    let mut m = Mixer::new(11025);
    m.play_effect("first".into(), constant(11025, 100, 1000));
    m.play_effect_if_idle("army.wav".into(), constant(11025, 3000, 2000));
    m.stop_effect("army.wav");
    for i in 0..MAX_EFFECTS - 2 {
        m.play_effect(format!("{i}"), constant(11025, 100, 1000));
    }
    m.play_effect("click.wav".into(), constant(11025, 100, 1000));
    assert!(m.is_playing("first"), "the oldest audible voice was evicted");
    assert!(!m.effects.iter().any(|v| v.name == "army.wav"));
}
