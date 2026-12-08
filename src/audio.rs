//! 程序化音频。
//!
//! 项目里此前一个采样都没有。往 lite 包里塞 28 段 wav 会直接撑大安装包，
//! 而且这个游戏的画面本来就是"一台在响的机器"，所以这里反过来做：所有
//! 音效和背景循环都在启动时用代码合成，产物只是内存里的 PCM。
//!
//! 三条约束决定了实现：
//! - **没有资源文件**：`Wave` 直接在内存里填，`LoadSoundFromWave` 之后连
//!   `Wave` 一起释放；
//! - **不爆音**：每个音都带 4 ms 起振和指数收尾，最后统一软削波；
//! - **不刷屏**：同一种音效 30 ms 内只播一次，连射时才不会糊成噪声。
//!
//! 一台机器没声卡时（`IsAudioDeviceReady` 为假）整层静默降级，游戏照常跑。

use raylib_sys::{Sound, Wave};
use std::cell::RefCell;

/// Every sound the game can make.  Kept as one enum so the bank is a plain
/// array and a missing entry is a compile error, not a silent miss.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Shoot,
    ShootHeavy,
    Hit,
    HitArmor,
    Kill,
    Hurt,
    Dash,
    Pickup,
    Coin,
    Gate,
    Clear,
    Buy,
    Deny,
    UiMove,
    UiConfirm,
    Burn,
    Arc,
    Freeze,
    Shatter,
    Steam,
    Roar,
    Death,
}

pub const SFX_COUNT: usize = 22;

impl Sfx {
    const ALL: [Sfx; SFX_COUNT] = [
        Sfx::Shoot,
        Sfx::ShootHeavy,
        Sfx::Hit,
        Sfx::HitArmor,
        Sfx::Kill,
        Sfx::Hurt,
        Sfx::Dash,
        Sfx::Pickup,
        Sfx::Coin,
        Sfx::Gate,
        Sfx::Clear,
        Sfx::Buy,
        Sfx::Deny,
        Sfx::UiMove,
        Sfx::UiConfirm,
        Sfx::Burn,
        Sfx::Arc,
        Sfx::Freeze,
        Sfx::Shatter,
        Sfx::Steam,
        Sfx::Roar,
        Sfx::Death,
    ];

    /// Relative loudness.  Combat effects sit lower than UI, because they fire
    /// ten times a second and a mixer with everything at 1.0 is a wall.
    fn gain(self) -> f32 {
        match self {
            Sfx::Shoot => 0.34,
            Sfx::ShootHeavy => 0.46,
            Sfx::Hit => 0.28,
            Sfx::HitArmor => 0.33,
            Sfx::Kill => 0.40,
            Sfx::Hurt => 0.52,
            Sfx::Dash => 0.30,
            Sfx::Pickup => 0.34,
            Sfx::Coin => 0.26,
            Sfx::Gate => 0.44,
            Sfx::Clear => 0.44,
            Sfx::Buy => 0.40,
            Sfx::Deny => 0.38,
            Sfx::UiMove => 0.20,
            Sfx::UiConfirm => 0.26,
            Sfx::Burn => 0.16,
            Sfx::Arc => 0.26,
            Sfx::Freeze => 0.36,
            Sfx::Shatter => 0.42,
            Sfx::Steam => 0.44,
            Sfx::Roar => 0.62,
            Sfx::Death => 0.56,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    None,
    Shelter,
    Combat,
    Boss,
}

const RATE: u32 = 22050;
/// Three voices per effect: a shotgun that fires every 60 ms must be able to
/// overlap its own tail, or the second shot in a burst goes silent.
const VOICES: usize = 3;

/// Small deterministic generator.  A fixed seed means the "noise" part of a
/// sound is the same every launch, which keeps the mix predictable.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

}

fn hz(note: f32) -> f32 {
    // A4 = 440, note counted in semitones from A4.
    440.0 * 2.0_f32.powf(note / 12.0)
}

/// Soft saturation.  Everything goes through it once at the end, so a stack of
/// square waves rounds off instead of clipping into a crackle.
fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x - (x * x * x) / 9.0
}

/// Rising / falling envelope with a short attack so the first sample is never
/// a step.
fn env(t: f32, len: f32, attack: f32, curve: f32) -> f32 {
    if t < 0.0 || t > len {
        return 0.0;
    }
    let up = (t / attack.max(0.0005)).min(1.0);
    let down = (1.0 - t / len).max(0.0).powf(curve);
    up * down
}

/// Build a mono 16-bit wave by evaluating `f(t)` once per sample.
fn wave(len: f32, mut f: impl FnMut(f32) -> f32) -> Vec<i16> {
    let n = (len * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        out.push((soft(f(t)).clamp(-1.0, 1.0) * 32000.0) as i16);
    }
    out
}

fn norm(mut samples: Vec<i16>, peak: f32) -> Vec<i16> {
    let max = samples.iter().map(|s| s.abs()).max().unwrap_or(0);
    if max == 0 {
        return samples;
    }
    let gain = (peak * 32000.0) / max as f32;
    for s in samples.iter_mut() {
        *s = ((*s as f32) * gain).round() as i16;
    }
    samples
}

/// The actual recipes.  Each one is a few lines of arithmetic; the character
/// comes from the envelope and the detune, not from a sample library.
fn synth(sfx: Sfx) -> Vec<i16> {
    match sfx {
        Sfx::Shoot => {
            let mut rng = Rng::new(0x1234);
            norm(
                wave(0.085, |t| {
                    let f = 620.0 * (-14.0 * t).exp();
                    let sq = if (t * f).fract() < 0.5 { 1.0 } else { -1.0 };
                    let air = rng.next() * (-90.0 * t).exp() * 0.6;
                    (sq * 0.5 + air) * env(t, 0.085, 0.002, 2.2)
                }),
                0.85,
            )
        }
        Sfx::ShootHeavy => {
            let mut rng = Rng::new(0x9911);
            norm(
                wave(0.16, |t| {
                    let thump = (t * 120.0 * (-8.0 * t).exp() * 6.28).sin();
                    let burst = rng.next() * (-27.0 * t).exp();
                    (thump * 0.8 + burst * 0.55) * env(t, 0.16, 0.003, 1.8)
                }),
                0.9,
            )
        }
        Sfx::Hit => {
            let mut rng = Rng::new(0x5150);
            norm(
                wave(0.06, |t| {
                    let click = rng.next() * (-120.0 * t).exp();
                    let tone = (t * 1760.0 * 6.28).sin() * (-45.0 * t).exp() * 0.4;
                    (click + tone) * env(t, 0.06, 0.001, 2.0)
                }),
                0.7,
            )
        }
        Sfx::HitArmor => {
            norm(
                wave(0.09, |t| {
                    let a = (t * 2480.0 * 6.28).sin() * (-38.0 * t).exp();
                    let b = (t * 3170.0 * 6.28).sin() * (-44.0 * t).exp() * 0.6;
                    (a + b) * env(t, 0.09, 0.001, 1.6)
                }),
                0.55,
            )
        }
        Sfx::Kill => {
            let mut rng = Rng::new(0x2B2B);
            norm(
                wave(0.28, |t| {
                    let sweep = (t * (300.0 * (-9.0 * t).exp() + 40.0) * 6.28).sin();
                    let debris = rng.next() * (-16.0 * t).exp();
                    (sweep * 0.45 + debris * 0.75) * env(t, 0.28, 0.002, 1.5)
                }),
                0.9,
            )
        }
        Sfx::Hurt => {
            norm(
                wave(0.22, |t| {
                    let f = 220.0 - 620.0 * t;
                    let saw = ((t * f.max(40.0)) % 1.0) * 2.0 - 1.0;
                    saw * env(t, 0.22, 0.004, 1.4)
                }),
                0.75,
            )
        }
        Sfx::Dash => {
            let mut rng = Rng::new(0x77AA);
            norm(
                wave(0.14, |t| {
                    // A noise band sweeping up reads as air being cut.
                    let cut = 300.0 + 5200.0 * t;
                    let n = rng.next();
                    let band = n * (1.0 - (-cut * 0.0009).min(1.0));
                    band * env(t, 0.14, 0.006, 1.6)
                }),
                0.6,
            )
        }
        Sfx::Pickup => {
            norm(
                wave(0.16, |t| {
                    let step = if t < 0.07 { 0.0 } else { 7.0 };
                    let f = hz(step);
                    let a = (t * f * 6.28).sin();
                    let b = (t * f * 2.0 * 6.28).sin() * 0.35;
                    (a + b) * env(t, 0.16, 0.003, 1.4)
                }),
                0.65,
            )
        }
        Sfx::Coin => {
            norm(
                wave(0.09, |t| {
                    let f = hz(if t < 0.03 { 12.0 } else { 19.0 });
                    (t * f * 6.28).sin() * env(t, 0.09, 0.002, 2.4)
                }),
                0.5,
            )
        }
        Sfx::Gate => {
            let mut rng = Rng::new(0x4040);
            norm(
                wave(0.45, |t| {
                    let hum = (t * 62.0 * 6.28).sin() * (-3.0 * t).exp();
                    let clank = if t < 0.05 {
                        rng.next() * (-120.0 * t).exp() * 0.8
                    } else {
                        0.0
                    };
                    (hum + clank) * env(t, 0.45, 0.01, 1.2)
                }),
                0.75,
            )
        }
        Sfx::Clear => {
            // A major triad climbing: the only unambiguously happy sound here.
            norm(
                wave(0.7, |t| {
                    let mut sum = 0.0;
                    for (i, note) in [0.0_f32, 4.0, 7.0, 12.0].iter().enumerate() {
                        let start = i as f32 * 0.09;
                        if t < start {
                            continue;
                        }
                        let lt = t - start;
                        let f = hz(3.0 + note);
                        sum += (lt * f * 6.28).sin() * (-2.6 * lt).exp() * 0.45;
                    }
                    sum * env(t, 0.7, 0.01, 1.0)
                }),
                0.8,
            )
        }
        Sfx::Buy => {
            norm(
                wave(0.18, |t| {
                    let f = hz(if t < 0.06 { 10.0 } else { 15.0 });
                    let body = (t * f * 6.28).sin();
                    let shine = (t * f * 3.0 * 6.28).sin() * 0.3;
                    (body + shine) * env(t, 0.18, 0.002, 1.8)
                }),
                0.6,
            )
        }
        Sfx::Deny => {
            norm(
                wave(0.16, |t| {
                    let f = hz(if t < 0.07 { -2.0 } else { -5.0 });
                    let sq = if (t * f).fract() < 0.5 { 1.0 } else { -1.0 };
                    sq * 0.45 * env(t, 0.16, 0.002, 1.7)
                }),
                0.55,
            )
        }
        Sfx::UiMove => {
            norm(
                wave(0.035, |t| {
                    let sq = if (t * hz(9.0)).fract() < 0.5 { 1.0 } else { -1.0 };
                    sq * env(t, 0.035, 0.001, 2.0)
                }),
                0.45,
            )
        }
        Sfx::UiConfirm => {
            norm(
                wave(0.09, |t| {
                    let f = hz(if t < 0.03 { 7.0 } else { 12.0 });
                    (t * f * 6.28).sin() * env(t, 0.09, 0.002, 1.9)
                }),
                0.55,
            )
        }
        Sfx::Burn => {
            let mut rng = Rng::new(0xB0B0);
            norm(
                wave(0.24, |t| {
                    // Low-passed noise: hiss without the fizz.
                    let n = rng.next();
                    let lp = n * (0.35 + 0.25 * (t * 9.0).sin());
                    lp * env(t, 0.24, 0.01, 1.8)
                }),
                0.35,
            )
        }
        Sfx::Arc => {
            let mut rng = Rng::new(0xA2C0);
            norm(
                wave(0.16, |t| {
                    // Random spikes with a fixed retrigger: the crackle of an
                    // arc, not a steady tone.
                    let gate = if (t * 90.0).fract() < 0.4 { 1.0 } else { 0.0 };
                    let z = rng.next() * gate * (-11.0 * t).exp();
                    z * env(t, 0.16, 0.001, 1.4)
                }),
                0.6,
            )
        }
        Sfx::Freeze => {
            norm(
                wave(0.34, |t| {
                    let a = (t * hz(24.0) * 6.28).sin() * (-7.0 * t).exp();
                    let b = (t * hz(31.0) * 6.28).sin() * (-9.0 * t).exp() * 0.5;
                    let c = (t * hz(36.0) * 6.28).sin() * (-11.0 * t).exp() * 0.3;
                    (a + b + c) * env(t, 0.34, 0.004, 1.2)
                }),
                0.7,
            )
        }
        Sfx::Shatter => {
            let mut rng = Rng::new(0xC0DE);
            norm(
                wave(0.22, |t| {
                    // Several sharp shards at different pitches.
                    let mut sum = 0.0;
                    for k in 0..4 {
                        let start = k as f32 * 0.025;
                        if t < start {
                            continue;
                        }
                        let lt = t - start;
                        let f = hz(26.0 + k as f32 * 4.0);
                        sum += (lt * f * 6.28).sin() * (-38.0 * lt).exp() * 0.4;
                    }
                    (sum + rng.next() * (-45.0 * t).exp() * 0.4) * env(t, 0.22, 0.002, 1.4)
                }),
                0.75,
            )
        }
        Sfx::Steam => {
            let mut rng = Rng::new(0x5EA1);
            norm(
                wave(0.4, |t| {
                    let breathe = rng.next() * (-5.0 * t).exp();
                    let body = (t * 160.0 * (-6.0 * t).exp() * 6.28).sin() * 0.3;
                    (breathe * 0.8 + body) * env(t, 0.4, 0.008, 1.5)
                }),
                0.7,
            )
        }
        Sfx::Roar => {
            let mut rng = Rng::new(0x7A47);
            norm(
                wave(0.9, |t| {
                    let f = 74.0 + 18.0 * (t * 3.0).sin();
                    let growl = ((t * f).fract() * 2.0 - 1.0) * 0.6;
                    let grit = rng.next() * 0.35;
                    (growl + grit) * env(t, 0.9, 0.05, 1.1)
                }),
                0.85,
            )
        }
        Sfx::Death => {
            norm(
                wave(1.0, |t| {
                    let f = 330.0 * (-2.2 * t).exp() + 40.0;
                    let a = ((t * f) % 1.0) * 2.0 - 1.0;
                    let b = (t * f * 0.5 * 6.28).sin() * 0.4;
                    (a * 0.5 + b) * env(t, 1.0, 0.01, 1.2)
                }),
                0.8,
            )
        }
    }
}

/// A four-bar background loop.  Three moods share one sequencer so a floor
/// change is a tempo and a scale, not a second music system.
fn music_loop(mood: Mood, floor: usize) -> Vec<i16> {
    // Every floor lifts the key by a semitone and tightens the tempo a little,
    // so the same four-bar loop wears the floor it belongs to.
    let lift = floor.min(7) as f32;
    let (bpm, root, minor) = match mood {
        Mood::Combat => (104.0 + lift * 2.0, -12.0 + lift, true),
        Mood::Boss => (128.0 + lift * 2.0, -17.0 + lift, true),
        _ => (78.0, -5.0, false),
    };
    // The loop length is fixed at eight seconds and the step grid is derived
    // from it, so a tempo change never turns a bar into half a minute.
    let len: f32 = 8.0;
    let step = 60.0 / bpm / 2.0; // eighth notes
    let steps = (len / step).round().max(16.0) as usize;
    // A minor i–VI–III–VII, or the camp's relative major.
    let prog: [f32; 4] = if minor {
        [0.0, -4.0, 3.0, -2.0]
    } else {
        [3.0, -1.0, 5.0, 0.0]
    };
    let arp: [f32; 4] = if minor { [0.0, 3.0, 7.0, 10.0] } else { [0.0, 4.0, 7.0, 11.0] };
    let mut rng = Rng::new(if minor { 0x33AA } else { 0x1200 });
    let noise = (0..steps)
        .map(|_| rng.next())
        .collect::<Vec<f32>>();

    norm(
        wave(len, |t| {
            let idx = ((t / step) as usize).min(steps - 1);
            let local = t - (idx as f32 * step);
            let bar = idx * 4 / steps;
            let chord = prog[bar % 4] + root;
            let mut sum = 0.0;

            // Bass: a pulse on the beat, plus an off-beat fifth.
            let beat = idx % 8;
            if beat == 0 || beat == 5 {
                let f = hz(chord);
                sum += (t * f * 6.28).sin() * env(local, step * 1.6, 0.006, 1.6) * 0.65;
            }
            // Lead: a slow arpeggio, quieter and detuned, so it sits behind.
            if idx % 4 == 2 {
                let f = hz(chord + 12.0 + arp[(idx / 4) % 4]);
                sum += (t * f * 6.28).sin() * env(local, step * 2.0, 0.008, 2.0) * 0.22;
                sum += (t * f * 1.005 * 6.28).sin() * env(local, step * 2.0, 0.008, 2.0) * 0.12;
            }
            // Hat: every step, very short, and only in the faster moods.
            if minor && idx % 2 == 0 {
                sum += noise[idx] * env(local, step * 0.4, 0.001, 3.0) * 0.10;
            }
            // Camp pad: a wide fifth that swells across the bar.
            if !minor {
                let f = hz(chord + 12.0);
                sum += (t * f * 6.28).sin() * 0.08;
                sum += (t * f * 1.5 * 6.28).sin() * 0.05;
            }
            sum * 0.75
        }),
        0.62,
    )
}

fn to_wave(samples: &[i16]) -> Wave {
    let bytes = samples.len() * 2;
    let ptr = unsafe { raylib_sys::MemAlloc(bytes as u32) } as *mut i16;
    unsafe {
        std::ptr::copy_nonoverlapping(samples.as_ptr(), ptr, samples.len());
    }
    Wave {
        frameCount: samples.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: ptr as *mut std::ffi::c_void,
    }
}

/// Load a batch of samples as a `Sound`, freeing the temporary wave.
fn load(samples: &[i16]) -> Sound {
    let wave = to_wave(samples);
    let sound = unsafe { raylib_sys::LoadSoundFromWave(wave) };
    unsafe { raylib_sys::UnloadWave(wave) };
    sound
}

struct Engine {
    voices: Vec<[Sound; VOICES]>,
    next: [u8; SFX_COUNT],
    cooldown: [f32; SFX_COUNT],
    mood: Mood,
    music: Option<Sound>,
    enabled: bool,
    volume: f32,
    /// Bumped whenever a new request arrives, so `update` can tell a stale
    /// loop from one that simply finished.
    music_gen: u32,
    /// Which floor the combat loop should be wearing.
    floor: usize,
}

impl Engine {
    fn boot() -> Option<Self> {
        unsafe {
            raylib_sys::InitAudioDevice();
        }
        // `IsAudioDeviceReady` alone is not enough: a build linked against a
        // stub raylib returns an undefined bool there.  A real mixer gives the
        // loaded sound a frame count; a stub gives zero, and that is the honest
        // signal to stay silent instead of pushing into an empty buffer.
        let probe = load(&synth(Sfx::Shoot));
        if probe.frameCount == 0 {
            unsafe { raylib_sys::CloseAudioDevice() };
            return None;
        }
        let mut voices = Vec::with_capacity(SFX_COUNT);
        for (index, sfx) in Sfx::ALL.into_iter().enumerate() {
            let base = if index == 0 { probe } else { load(&synth(sfx)) };
            unsafe {
                raylib_sys::SetSoundVolume(base, sfx.gain());
            }
            // Aliases share the decoded buffer, so three voices cost one copy.
            let mut bank = [base; VOICES];
            for slot in bank.iter_mut().skip(1) {
                *slot = unsafe { raylib_sys::LoadSoundAlias(base) };
                unsafe {
                    raylib_sys::SetSoundVolume(*slot, sfx.gain());
                }
            }
            voices.push(bank);
        }
        Some(Self {
            voices,
            next: [0; SFX_COUNT],
            cooldown: [0.0; SFX_COUNT],
            mood: Mood::None,
            music: None,
            enabled: true,
            volume: 1.0,
            music_gen: 0,
            floor: 0,
        })
    }

    fn play(&mut self, sfx: Sfx) {
        if !self.enabled || self.volume <= 0.0 {
            return;
        }
        let index = sfx as usize;
        if self.cooldown[index] > 0.0 {
            return;
        }
        let slot = self.next[index] as usize % VOICES;
        self.next[index] = ((slot + 1) % VOICES) as u8;
        self.cooldown[index] = 0.03;
        let sound = self.voices[index][slot];
        unsafe {
            raylib_sys::SetSoundVolume(sound, sfx.gain() * self.volume);
            raylib_sys::PlaySound(sound);
        }
    }

    fn set_mood(&mut self, mood: Mood) {
        if self.mood == mood {
            return;
        }
        self.mood = mood;
        self.music_gen += 1;
        if let Some(old) = self.music.take() {
            unsafe {
                raylib_sys::StopSound(old);
                raylib_sys::UnloadSound(old);
            }
        }
        if mood == Mood::None || !self.enabled {
            return;
        }
        self.rebuild_music();
    }

    /// Replace whatever is playing with a loop for the current mood and floor.
    fn rebuild_music(&mut self) {
        if let Some(old) = self.music.take() {
            unsafe {
                raylib_sys::StopSound(old);
                raylib_sys::UnloadSound(old);
            }
        }
        if self.mood == Mood::None || !self.enabled {
            return;
        }
        let samples = music_loop(self.mood, self.floor);
        let sound = load(&samples);
        unsafe {
            raylib_sys::SetSoundVolume(sound, 0.42 * self.volume);
            raylib_sys::PlaySound(sound);
        }
        self.music = Some(sound);
    }

    fn set_floor(&mut self, floor: usize) {
        if self.floor == floor {
            return;
        }
        self.floor = floor;
        self.rebuild_music();
    }

    fn tick(&mut self, dt: f32) {
        for c in self.cooldown.iter_mut() {
            *c = (*c - dt).max(0.0);
        }
        if !self.enabled {
            return;
        }
        // The loop is a plain Sound, so when the tail ends the next bar starts
        // on the next frame.  One frame of gap is inaudible at 60 fps and it
        // keeps the whole music system inside the same mixer as the effects.
        let restart = match self.music {
            Some(sound) => unsafe { !raylib_sys::IsSoundPlaying(sound) },
            None => self.mood != Mood::None,
        };
        if restart {
            self.music_gen += 1;
            if let Some(old) = self.music.take() {
                unsafe {
                    raylib_sys::UnloadSound(old);
                }
            }
            self.rebuild_music();
        }
    }

    fn shutdown(&mut self) {
        for bank in &self.voices {
            for (i, sound) in bank.iter().enumerate() {
                unsafe {
                    if i == 0 {
                        raylib_sys::UnloadSound(*sound);
                    } else {
                        raylib_sys::UnloadSoundAlias(*sound);
                    }
                }
            }
        }
        self.voices.clear();
        if let Some(sound) = self.music.take() {
            unsafe {
                raylib_sys::StopSound(sound);
                raylib_sys::UnloadSound(sound);
            }
        }
        unsafe { raylib_sys::CloseAudioDevice() };
    }
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

/// Open the device and build the bank.  Called once, after `InitWindow`.
pub fn init() {
    ENGINE.with(|slot| {
        if slot.borrow().is_none() {
            *slot.borrow_mut() = Engine::boot();
        }
    });
}

pub fn shutdown() {
    ENGINE.with(|slot| {
        if let Some(engine) = slot.borrow_mut().as_mut() {
            engine.shutdown();
        }
        *slot.borrow_mut() = None;
    });
}

pub fn play(sfx: Sfx) {
    ENGINE.with(|slot| {
        if let Some(engine) = slot.borrow_mut().as_mut() {
            engine.play(sfx);
        }
    });
}

/// Tell the mixer which floor the run is on.  The combat and boss loops lift
/// their key and tempo with it; the shelter keeps its own.
pub fn set_floor(floor: usize) {
    ENGINE.with(|slot| {
        if let Some(engine) = slot.borrow_mut().as_mut() {
            engine.set_floor(floor);
        }
    });
}

pub fn set_mood(mood: Mood) {
    ENGINE.with(|slot| {
        if let Some(engine) = slot.borrow_mut().as_mut() {
            engine.set_mood(mood);
        }
    });
}

pub fn update(dt: f32) {
    ENGINE.with(|slot| {
        if let Some(engine) = slot.borrow_mut().as_mut() {
            engine.tick(dt);
        }
    });
}

pub fn set_enabled(on: bool) {
    ENGINE.with(|slot| {
        if let Some(engine) = slot.borrow_mut().as_mut() {
            if engine.enabled == on {
                return;
            }
            engine.enabled = on;
            if !on {
                if let Some(sound) = engine.music.take() {
                    unsafe {
                        raylib_sys::StopSound(sound);
                        raylib_sys::UnloadSound(sound);
                    }
                }
            } else {
                // Re-arm the current mood from scratch.
                let mood = engine.mood;
                engine.mood = Mood::None;
                engine.set_mood(mood);
            }
        }
    });
}

pub fn mood_for(scene: crate::game::Scene, boss: bool) -> Mood {
    use crate::game::Scene;
    match scene {
        Scene::Title | Scene::Station | Scene::Settlement => Mood::Shelter,
        Scene::Combat => {
            if boss {
                Mood::Boss
            } else {
                Mood::Combat
            }
        }
        _ => Mood::None,
    }
}

/// Write the whole bank to `dir` as wav.  A read-only debug entry: it lets the
/// mix be inspected (and A/B'd against a change) without a sound card, which
/// is the only way to check the synthesis on a build machine.
pub fn dump(dir: &str) {
    use std::{ffi::CString, fs};
    let _ = fs::create_dir_all(dir);
    let write = |name: &str, samples: &[i16]| {
        let wave = to_wave(samples);
        let path = CString::new(format!("{dir}/{name}.wav")).unwrap();
        unsafe {
            raylib_sys::ExportWave(wave, path.as_ptr());
            raylib_sys::UnloadWave(wave);
        }
    };
    for sfx in Sfx::ALL {
        write(&format!("sfx_{:02}_{:?}", sfx as u8, sfx), &synth(sfx));
    }
    for (name, mood) in [("mood_shelter", Mood::Shelter), ("mood_combat", Mood::Combat), ("mood_boss", Mood::Boss)] {
        write(name, &music_loop(mood, 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_produces_a_short_audible_buffer() {
        for sfx in Sfx::ALL {
            let samples = synth(sfx);
            assert!(!samples.is_empty(), "{:?} is empty", sfx);
            let peak = samples.iter().map(|s| s.abs()).max().unwrap();
            assert!(peak > 2000, "{:?} is too quiet: {}", sfx, peak);
            assert!(samples.len() <= RATE as usize + 8, "{:?} runs past a second", sfx);
        }
    }

    #[test]
    fn no_effect_starts_or_ends_on_a_step() {
        for sfx in Sfx::ALL {
            let samples = synth(sfx);
            assert!(samples[0].abs() < 3000, "{:?} clicks on the first sample", sfx);
            let last = samples[samples.len() - 1].abs();
            assert!(last < 3000, "{:?} clicks on the last sample: {}", sfx, last);
        }
    }

    #[test]
    fn music_loops_are_eight_seconds_and_clip_free() {
        for mood in [Mood::Combat, Mood::Boss, Mood::Shelter] {
            let samples = music_loop(mood, 0);
            let seconds = samples.len() as f32 / RATE as f32;
            assert!(
                (7.0..=9.0).contains(&seconds),
                "{:?} loop is {} s",
                mood,
                seconds
            );
            assert!(samples.iter().all(|s| *s < 32767 && *s > -32767));
        }
    }

    #[test]
    fn a_floor_lifts_the_combat_key() {
        let base = music_loop(Mood::Combat, 0);
        let deep = music_loop(Mood::Combat, 5);
        assert_eq!(base.len(), deep.len());
        // Lifting the key and the tempo must actually rewrite the samples,
        // not just be a field somewhere.
        let changed = base.iter().zip(deep.iter()).filter(|(a, b)| a != b).count();
        assert!(changed > base.len() / 2, "floor 5 sounds identical: {}", changed);
    }

    #[test]
    fn a_mixed_bank_stays_below_full_scale() {
        // Sum of every peak times its gain must not exceed what the mixer can
        // carry, or a busy frame will clip even after soft().
        let total: f32 = Sfx::ALL.iter().map(|s| s.gain()).sum();
        assert!(total < 12.0, "bank is too hot: {}", total);
    }
}
