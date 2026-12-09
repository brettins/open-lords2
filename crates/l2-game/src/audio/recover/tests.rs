use super::*;
use crate::audio::wav::Sound;
use crate::audio::Audio;

const FRAME: Duration = Duration::from_millis(16);

fn kill(fault: &Fault, why: &str) {
    assert!(fault.raise(Backend::Wasapi, false, &why, Instant::now()));
}

struct Rig {
    out: Output,
    first: Fault,
    now: Instant,
    lines: Vec<String>,
    opens: usize,
    faults: Vec<Fault>,
}

impl Rig {
    fn new() -> Rig {
        let first = Fault::default();
        Rig {
            out: Output::live(Box::new(()), first.clone(), Backend::Wasapi),
            first,
            now: Instant::now(),
            lines: Vec::new(),
            opens: 0,
            faults: Vec::new(),
        }
    }

    fn tick(&mut self, device: bool) -> Duration {
        let (opens, faults, lines) = (&mut self.opens, &mut self.faults, &mut self.lines);
        self.out.tick(
            self.now,
            &mut |fault| {
                *opens += 1;
                faults.push(fault.clone());
                if device { Ok(Box::new(()) as Stream) } else { Err("no device".into()) }
            },
            &mut |line| lines.push(line),
        )
    }

    fn run(&mut self, span: Duration, device: bool) {
        let end = self.now + span;
        while self.now < end {
            self.now += FRAME;
            self.tick(device);
        }
    }
}

/// #182, the report: ALSA's POLLERR, a callback a pass. Ablate `if slot.why.is_none()`
/// in `Fault::raise` and the line names the last error; ablate the `log(...)` in
/// `tick`'s lost arm and the count goes red.
#[test]
fn a_storm_of_callbacks_is_one_line_and_one_rebuild() {
    let mut rig = Rig::new();
    let dead = rig.first.raise(Backend::Alsa, false, &"`alsa::poll()` returned POLLERR", rig.now);
    assert!(!dead, "one report is not a dead ALSA stream");
    for _ in 0..5000 {
        rig.first.raise(Backend::Alsa, false, &"later", rig.now);
    }
    rig.tick(true);
    assert_eq!(rig.lines, ["sound: output lost (`alsa::poll()` returned POLLERR); retrying every second"]);
    assert_eq!(rig.opens, 1);
    assert!(rig.out.is_live());
    rig.run(RETRY * 3, true);
    assert_eq!(rig.lines.len(), 2, "{:?}", rig.lines);
    assert_eq!(rig.lines[1], "sound: output restored");
    assert_eq!(rig.opens, 1);
}

/// #182: `alsa/mod.rs:861` and `coreaudio/macos/mod.rs:597` report from a stream that
/// plays on. Ablation: `Backend::Alsa => true` or `Backend::CoreAudio => true` in
/// `Fault::raise` goes red on the opens; `self.noted = true` removed, on the lines.
#[test]
fn a_report_from_a_stream_that_plays_on_rebuilds_nothing() {
    for backend in [Backend::Alsa, Backend::CoreAudio] {
        let mut rig = Rig::new();
        for _ in 0..300 {
            rig.now += FRAME;
            assert!(!rig.first.raise(backend, false, &"get_htstamp", rig.now), "{backend:?}");
            rig.tick(true);
        }
        assert_eq!(rig.opens, 0, "{backend:?}");
        assert!(rig.out.is_live());
        assert_eq!(rig.lines, ["sound: stream error (get_htstamp); still playing"], "{backend:?}");
    }
}

/// #182: `DeviceNotAvailable` is dead everywhere, and any WASAPI report is
/// (`wasapi/stream.rs`, `ControlFlow::Break`). Ablation: `device_gone ||` out of
/// `Fault::raise`, or `Backend::Wasapi => false`.
#[test]
fn a_gone_device_is_dead_at_the_first_report() {
    let now = Instant::now();
    assert!(Fault::default().raise(Backend::CoreAudio, true, &"gone", now));
    assert!(Fault::default().raise(Backend::Alsa, true, &"gone", now));
    assert!(Fault::default().raise(Backend::Wasapi, false, &"0x88890004", now));
}

struct Dropped {
    by: Arc<Mutex<Option<std::thread::ThreadId>>>,
    hangs: bool,
}

impl Drop for Dropped {
    fn drop(&mut self) {
        *self.by.lock().unwrap() = Some(std::thread::current().id());
        while self.hangs {
            std::thread::park();
        }
    }
}

/// #182: `alsa/mod.rs:1018` joins a worker `:870` may never release. Ablation: the
/// `spawn` in `Output::discard` written `drop(stream)` hangs this test on ALSA, in the
/// tick and at exit.
#[test]
fn a_dead_alsa_stream_is_dropped_off_the_frame_thread_and_the_others_on_it() {
    let me = std::thread::current().id();
    for (backend, hangs) in [(Backend::Alsa, true), (Backend::Wasapi, false), (Backend::CoreAudio, false)] {
        for at_exit in [false, true] {
            let (by, fault) = (Arc::new(Mutex::new(None)), Fault::default());
            let mut out = Output::live(Box::new(Dropped { by: Arc::clone(&by), hangs }), fault.clone(), backend);
            if at_exit {
                drop(out);
            } else {
                fault.raise(backend, true, &"gone", Instant::now());
                out.tick(Instant::now(), &mut |_| Err("no device".into()), &mut |_| {});
                assert!(!out.is_live());
            }
            let until = Instant::now() + Duration::from_secs(5);
            while by.lock().unwrap().is_none() && Instant::now() < until {
                std::thread::yield_now();
            }
            let dropper = by.lock().unwrap().expect("the stream was dropped");
            assert_eq!(dropper == me, !backend.reaps(), "{backend:?}, at exit: {at_exit}");
        }
    }
}

/// #182. Ablation: `retry_at: now + RETRY` in the `Err` arm written `retry_at: now`
/// goes red, one attempt a frame.
#[test]
fn a_missing_device_is_asked_for_once_a_second() {
    let mut rig = Rig::new();
    kill(&rig.first, "gone");
    rig.tick(false);
    rig.run(RETRY * 3 + FRAME * 2, false);
    assert_eq!(rig.opens, 4, "at 0, 1, 2 and 3 seconds");
    assert_eq!(rig.lines.len(), 1, "{:?}", rig.lines);
    assert!(!rig.out.is_live());
    rig.run(RETRY * 2, true);
    assert!(rig.out.is_live());
    assert_eq!(rig.lines.len(), 2);
}

/// #182. Ablation: the `State::Proving` arm of the lost match removed, so a stream
/// that dies at once opens a new episode, goes red on both counts.
#[test]
fn a_stream_that_dies_as_it_opens_is_still_one_episode() {
    let mut rig = Rig::new();
    kill(&rig.first, "gone");
    rig.tick(true);
    for _ in 0..(3 * 1000 / 16) {
        kill(rig.faults.last().unwrap(), "gone again");
        rig.now += FRAME;
        rig.tick(true);
    }
    assert_eq!(rig.lines.len(), 1, "{:?}", rig.lines);
    assert!(rig.opens <= 4, "{} opens in three seconds", rig.opens);
}

/// #182. Ablation: `open(&self.fault.clone())` in place of a fresh `Fault` goes red.
#[test]
fn the_old_streams_callback_cannot_fault_the_new_stream() {
    let mut rig = Rig::new();
    kill(&rig.first, "gone");
    rig.tick(true);
    kill(&rig.first, "the old worker, late");
    rig.run(RETRY * 2, true);
    assert!(rig.out.is_live());
    assert_eq!(rig.opens, 1);
    assert_eq!(rig.lines.len(), 2);
}

fn ramp(rate: u32, frames: usize) -> Arc<Sound> {
    Arc::new(Sound { channels: 1, rate, samples: (0..frames).map(|i| ((i % 4000) as i16) * 8).collect() })
}

fn live() -> (Audio, Fault) {
    let (mut audio, fault) = (Audio::silent(), Fault::default());
    audio.output = Output::live(Box::new(()), fault.clone(), Backend::Wasapi);
    (audio, fault)
}

/// #182. Ablation: `m.set_out_rate(rate)` out of `Audio::recover_at` goes red on the
/// sample, as does `set_out_rate` without its `retune` loop; its body written
/// `*self = Mixer::new(rate)`, which is what `start_device` did, goes red on the name.
#[test]
fn a_rebuild_at_another_rate_keeps_every_voice_where_it_was() {
    let (mut audio, fault) = live();
    {
        let mut m = audio.mixer.lock().unwrap();
        m.set_out_rate(11_025);
        m.set_music("scroll1.wav".into(), ramp(11_025, 4000));
        m.fill(&mut [0f32; 2 * 1000]);
    }
    kill(&fault, "gone");
    let mut lines = Vec::new();
    audio.recover_at(Instant::now(), &mut |_| Ok((Box::new(()) as Stream, 22_050)), &mut |l| lines.push(l));
    assert_eq!(lines.len(), 1);
    assert!(audio.is_live());
    assert_eq!(audio.music_name().as_deref(), Some("scroll1.wav"));
    let mut buf = [0f32; 2 * 3];
    audio.mix(&mut buf);
    let at = |i: usize| ((i as i32 * 8 * 192) >> 8) as f32 / 32768.0;
    assert_eq!(buf[0], at(1000), "frame 1000 of the track, not frame 0");
    assert_eq!(buf[4], at(1001), "and one source frame for two output frames");
}

/// #182. Ablation: `m.skip(gap)` out of `Audio::recover_at` and the narrator is
/// busy for as long as the device is gone.
#[test]
fn the_mix_runs_on_unheard_while_the_output_is_down() {
    let (mut audio, fault) = live();
    let handle = {
        let mut m = audio.mixer.lock().unwrap();
        m.set_music("scroll1.wav".into(), ramp(44_100, 30_000));
        m.play_one_shot("s011_01.wav".into(), ramp(44_100, 22_050))
    };
    audio.one_shot = Some(handle);
    kill(&fault, "gone");
    let mut now = Instant::now();
    let mut opens = 0;
    for _ in 0..40 {
        audio.recover_at(now, &mut |_| { opens += 1; Err("no device".into()) }, &mut |_| {});
        now += FRAME;
    }
    assert!(!audio.one_shot_busy(), "half a second of speech, 0.6 s down");
    assert_eq!(audio.music_name().as_deref(), Some("scroll1.wav"));
    assert_eq!(opens, 1);
}

/// #182. Ablation: `tick`'s gap counted in `State::Up` as it is in `Down` goes red: a
/// game with no device from the start runs its speech out unheard.
#[test]
fn a_game_that_never_had_a_device_asks_for_none() {
    let mut audio = Audio::silent();
    let handle = audio.mixer.lock().unwrap().play_one_shot("s011_01.wav".into(), ramp(44_100, 100));
    audio.one_shot = Some(handle);
    let (mut now, mut opens) = (Instant::now(), 0);
    for _ in 0..200 {
        audio.recover_at(now, &mut |_| { opens += 1; Err("no device".into()) }, &mut |_| {});
        now += FRAME;
    }
    assert_eq!(opens, 0);
    assert!(audio.one_shot_busy());
}
