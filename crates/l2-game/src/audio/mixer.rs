
use std::sync::Arc;

use super::wav::Sound;

struct Voice {
    /// **The buffer handle** — `DAT_00522AEC`, the pointer
    /// `Sound_OneShotBusy` (`0x00427C9B`) asks `GetStatus` of. A name is not a
    /// handle here: a slot can sound the same file, so a name can answer *busy* for a one-shot
    /// that has gone. Minted per voice, never reused.
    id: u64,
    name: String,
    sound: Arc<Sound>,
    pos: u64,
    step: u64,
    looping: bool,
    gain: i32,
    /// `Sound_StopSlot`'s `Stop`: the buffer keeps its play position and is not `PLAYING`. [V]
    paused: bool,
}

impl Voice {
    pub(super) fn new(name: String, sound: Arc<Sound>, out_rate: u32, looping: bool, gain: i32) -> Voice {
        let mut voice = Voice { id: 0, name, sound, pos: 0, step: 0, looping, gain, paused: false };
        voice.retune(out_rate);
        voice
    }

    fn retune(&mut self, out_rate: u32) {
        self.step = ((self.sound.rate as u64) << 32) / (out_rate.max(1) as u64);
    }

    /// `Play` (vtable `+0x30`): on from the kept position, or from 0 once a non-looping buffer has run out. [I]
    fn play(&mut self) {
        self.paused = false;
        if (self.pos >> 32) as usize >= self.sound.frames() {
            self.pos = 0;
        }
    }

    fn next(&mut self) -> Option<(i32, i32)> {
        let frames = self.sound.frames();
        if frames == 0 {
            return None;
        }
        let i = (self.pos >> 32) as usize;
        if i >= frames {
            if !self.looping {
                return None;
            }
            self.pos %= (frames as u64) << 32;
            return self.next();
        }

        let (l0, r0) = self.sound.frame(i);
        let (l1, r1) = if i + 1 < frames {
            self.sound.frame(i + 1)
        } else if self.looping {
            self.sound.frame(0)
        } else {
            (0, 0)
        };
        let f = ((self.pos >> 16) & 0xffff) as i32;
        let lerp = |a: i16, b: i16| (a as i32) + ((((b as i64) - (a as i64)) * f as i64 >> 16) as i32);

        self.pos = self.pos.wrapping_add(self.step);
        Some((
            lerp(l0, l1) * self.gain >> 8,
            lerp(r0, r1) * self.gain >> 8,
        ))
    }
}

const MAX_EFFECTS: usize = 8;

pub struct Mixer {
    out_rate: u32,
    music: Option<Voice>,
    music_name: Option<String>,
    effects: Vec<Voice>,
    /// **The one-shot buffer** — `DAT_00522AEC`, the buffer `Sound_PlayFile`
    /// (`0x00427990`) builds every file into. **Its own, as in the original**:
    ///
    /// the slot bank above is `Sound_PlaySlot`/`Sound_RestartSlot`
    /// (`0x00426120`, `0x00426216`) and never touches it, so a click firing the
    /// same file neither stops it nor makes `Sound_OneShotBusy` (`0x00427C9B`)
    /// answer idle, and the eight-slot cap cannot evict it.
    one_shot: Option<Voice>,
    next_id: u64,
    /// `Smk_Open` asks `SmackOpen` for track 0 (flag `0x2000`, `[I]` from RAD's
    /// published SDK constants) whenever DirectSound is up, and plays it
    /// through `smackw32`'s own buffer — not through `Music_Play` and not
    /// through the effect slots, so **none of the three sound switches touches
    /// it**. Its own voice here for the same reason, mixed at unity.
    film: Option<Voice>,
    pub music_on: bool,
}

impl Mixer {
    pub fn new(out_rate: u32) -> Mixer {
        Mixer {
            out_rate: out_rate.max(1),
            music: None,
            music_name: None,
            effects: Vec::new(),
            one_shot: None,
            next_id: 1,
            film: None,
            music_on: true,
        }
    }

    pub fn set_film(&mut self, name: String, sound: Arc<Sound>) {
        self.film = Some(Voice::new(name, sound, self.out_rate, false, 256));
    }

    pub fn stop_film(&mut self) {
        self.film = None;
    }

    pub fn film_name(&self) -> Option<&str> {
        self.film.as_ref().map(|v| v.name.as_str())
    }

    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    /// #182: a rebuilt stream may run at another rate; `pos` counts source frames, so
    /// every voice keeps its place.
    pub fn set_out_rate(&mut self, rate: u32) {
        self.out_rate = rate.max(1);
        let rate = self.out_rate;
        let single = [&mut self.music, &mut self.film, &mut self.one_shot];
        for v in single.into_iter().flatten().chain(self.effects.iter_mut()) {
            v.retune(rate);
        }
    }

    /// #182, ours: the mix run on unheard while there is no output, so the one-shot ends
    /// when it would have. [I] what `Sound_OneShotBusy` (`0x00427C9B`) answers for a lost
    /// DirectSound buffer is not read; `00420000.c:2710` is busy only on status 1.
    pub fn skip(&mut self, gap: std::time::Duration) {
        let mut frames = gap.as_micros() as u64 * self.out_rate as u64 / 1_000_000;
        let mut scratch = [0f32; 2048];
        while frames > 0 {
            let n = frames.min(1024) as usize;
            self.fill(&mut scratch[..n * 2]);
            frames -= n as u64;
        }
    }

    pub fn music_name(&self) -> Option<&str> {
        self.music_name.as_deref()
    }

    pub fn set_music(&mut self, name: String, sound: Arc<Sound>) {
        self.start_music(name, sound, true);
    }

    /// Start a track that plays **once** and then stops — `Music_Play`
    /// (`0x004263AD`)'s third argument 0, which only `Screen_DrawConquest`
    /// (`0x0041E1DD`) passes: `setup2.wav` over the interstitial once the
    /// campaign is past its eighth map.
    pub fn set_music_once(&mut self, name: String, sound: Arc<Sound>) {
        self.start_music(name, sound, false);
    }

    fn start_music(&mut self, name: String, sound: Arc<Sound>, looping: bool) {
        self.music = Some(Voice::new(name.clone(), sound, self.out_rate, looping, 192));
        self.music_name = Some(name);
    }

    pub fn stop_music(&mut self) {
        self.music = None;
        self.music_name = None;
    }

    /// `Sound_StopSlot` (`0x00426360`): `IDirectSoundBuffer::Stop` on one slot's buffer, which keeps its
    /// play position, so `Sound_PlaySlot` (`0x00426120`) resumes it mid-file. [V] #417
    pub fn stop_effect(&mut self, name: &str) {
        for v in self.effects.iter_mut().filter(|v| v.name == name) {
            v.paused = true;
        }
    }

    /// `Sound_LoadBank` (`0x00425E4B`, `00420000.c:1861`): `Sound_FreeSlot` (`0x004262EB`), `Stop` and
    /// `Release`, on every slot before it loads, so no position outlives a bank load. [V]
    pub fn free_slots(&mut self) {
        self.effects.clear();
    }

    /// [D] ours: the original has one buffer per slot and no cap; a paused buffer is not sounding, so the cap takes it first.
    fn evict_for_new_voice(&mut self) {
        if self.effects.len() >= MAX_EFFECTS {
            let at = self.effects.iter().position(|v| v.paused).unwrap_or(0);
            self.effects.remove(at);
        }
    }

    pub fn is_playing(&self, name: &str) -> bool {
        self.effects.iter().any(|v| v.name == name && !v.paused)
    }

    /// Whether that file is sounding **anywhere** — a slot or the one-shot
    /// buffer. The observability question; [`Mixer::is_playing`] is the
    /// `GetStatus` `Sound_PlaySlot` (`0x00426120`) asks of one slot, and
    /// [`Mixer::is_playing_handle`] the one `Sound_OneShotBusy` (`0x00427C9B`)
    /// asks of `DAT_00522AEC`.
    pub fn is_sounding(&self, name: &str) -> bool {
        self.is_playing(name) || self.one_shot.as_ref().is_some_and(|v| v.name == name)
    }

    /// `Sound_RestartSlot` (`0x00426216`): `Stop` (vtable `+0x48`) then `Play` (`+0x30`) [V] #445. `Stop`
    /// keeps the play position (DirectSound's documented contract), so a slot still sounding plays on. [I] not heard in the original.
    pub fn play_effect(&mut self, name: String, sound: Arc<Sound>) {
        let voice = if let Some(at) = self.effects.iter().position(|v| v.name == name) {
            let mut v = self.effects.remove(at);
            v.play();
            v
        } else {
            self.evict_for_new_voice();
            Voice::new(name, sound, self.out_rate, false, 256)
        };
        self.effects.push(voice);
    }

    /// **Load and play the one-shot buffer** — `Sound_PlayFile` (`0x00427990`),
    /// which owns `DAT_00522AEC` and replaces whatever it held. [`Mixer`]'s
    /// `one_shot` field says why it is not a slot.
    ///
    /// Answers the handle `Sound_OneShotBusy` (`0x00427C9B`) asks `GetStatus`
    /// of.
    pub fn play_one_shot(&mut self, name: String, sound: Arc<Sound>) -> u64 {
        let mut voice = Voice::new(name, sound, self.out_rate, false, 256);
        voice.id = self.next_id;
        self.next_id += 1;
        self.one_shot = Some(voice);
        self.next_id - 1
    }

    /// **`Sound_OneShotBusy` (`0x00427C9B`)**, asked of the handle:
    ///
    /// `GetStatus(DAT_00522AEC) == 1`.
    pub fn is_playing_handle(&self, handle: u64) -> bool {
        self.one_shot.as_ref().is_some_and(|v| v.id == handle)
    }

    /// The `Stop`/`Release` half of `Sound_StopOneShot` (`0x00427D19`), of that
    /// buffer and not of a slot that shares its file.
    pub fn stop_handle(&mut self, handle: u64) {
        if self.is_playing_handle(handle) {
            self.one_shot = None;
        }
    }

    /// Fire a one-shot **only if that sound is not already playing** —
    /// `Sound_PlaySlot` (`0x00426120`), which reads `GetStatus` and returns 0
    /// when the buffer is `DSBSTATUS_PLAYING`.
    ///
    /// **This is the whole of the original's effect-mixing policy**, and it is
    /// why the game does not stack. `Unit_MoveInFacing` (`0x00466D84`) asks for
    /// `Army.wav` on *every step of every moving unit*; drop-if-busy is what
    /// turns a burst of identical requests into one continuous march, and what
    /// stops twelve units marching at once from being twelve times as loud.
    pub fn play_effect_if_idle(&mut self, name: String, sound: Arc<Sound>) -> bool {
        if let Some(v) = self.effects.iter_mut().find(|v| v.name == name) {
            let stopped = v.paused;
            if stopped {
                v.play();
            }
            return stopped;
        }
        self.evict_for_new_voice();
        self.effects.push(Voice::new(name, sound, self.out_rate, false, 256));
        true
    }

    pub fn fill(&mut self, out: &mut [f32]) {
        for f in out.iter_mut() {
            *f = 0.0;
        }
        for frame in out.chunks_mut(2) {
            let mut l = 0i32;
            let mut r = 0i32;
            if self.music_on {
                if let Some(v) = self.music.as_mut() {
                    if let Some((a, b)) = v.next() {
                        l += a;
                        r += b;
                    }
                }
            }
            if let Some(v) = self.film.as_mut() {
                match v.next() {
                    Some((a, b)) => {
                        l += a;
                        r += b;
                    }
                    None => self.film = None,
                }
            }
            // `Opt_ToggleSoundEffects` (`0x00434A29`, `00430000.c:1903`) stops nothing, and
            // `Sound_PlayFile` and the slot verbs read the flags at start only (`00420000.c:2615`). [V] #445
            if let Some(v) = self.one_shot.as_mut() {
                match v.next() {
                    Some((a, b)) => {
                        l += a;
                        r += b;
                    }
                    None => self.one_shot = None,
                }
            }
            self.effects.retain_mut(|v| v.paused || match v.next() {
                Some((a, b)) => {
                    l += a;
                    r += b;
                    true
                }
                None => false,
            });
            frame[0] = (l.clamp(-32768, 32767) as f32) / 32768.0;
            if let Some(second) = frame.get_mut(1) {
                *second = (r.clamp(-32768, 32767) as f32) / 32768.0;
            }
        }
    }
}

#[cfg(test)]
#[path = "mixer_tests.rs"]
mod tests;
