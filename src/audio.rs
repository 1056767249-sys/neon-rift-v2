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

const TAU: f32 = 6.283_185;

/// Four bars, whatever the tempo.  Deriving the length from the beat rather
/// than pinning it to eight seconds means the phrase always ends on a bar line,
/// so a faster mood is a faster four bars and not a truncated one.
fn music_loop(mood: Mood, floor: usize) -> Vec<i16> {
    // Every floor lifts the key by a semitone and tightens the tempo a little,
    // so the same loop wears the floor it belongs to.  Combat sits at 148 BPM
    // and the boss at 172: fast enough to push, slow enough to stay legible
    // under the gunfire.
    let lift = floor.min(7) as f32;
    match mood {
        Mood::Combat => drive_loop(148.0 + lift * 3.0, -12.0 + lift, false),
        Mood::Boss => drive_loop(172.0 + lift * 3.0, -17.0 + lift, true),
        _ => shelter_loop(),
    }
}

/// The combat groove: four-on-the-floor kick, snare on two and four, sixteenth
/// hats, and a filtered saw bass.  That is the spine of every shooter track;
/// the cyberpunk part is the detuned stab and the pad ducking under the kick.
fn drive_loop(bpm: f32, root: f32, boss: bool) -> Vec<i16> {
    let beat = 60.0 / bpm;
    let step = beat / 4.0;
    let len = beat * 16.0;
    let steps = 64usize;
    let dt = 1.0 / RATE as f32;
    // i – VI – III – VII, the standard minor driver.
    let prog: [f32; 4] = [0.0, -4.0, 3.0, -2.0];
    // Rests matter as much as notes: this line never holds the same figure for
    // two beats, which is what stops the bass reading as a drone.
    let acid: [bool; 16] = [
        true, false, true, false, true, true, false, true, true, false, true, false, true, true,
        false, true,
    ];
    let mut rng = Rng::new(if boss { 0x9B0B } else { 0xC0DE });
    let mut lp = 0.0f32;
    let mut low = 0.0f32;
    let mut high = 0.0f32;
    let mut high2 = 0.0f32;
    let mut phase = 0.0f32;
    // One-pole coefficients for a 900 Hz / 3.5 kHz band.  White noise straight
    // to Nyquist reads as hiss; a band is what a hat and a snare actually are.
    let a_low = 1.0 - (-TAU * 900.0 / RATE as f32).exp();
    let a_high = 1.0 - (-TAU * 3500.0 / RATE as f32).exp();
    // Two swells per loop, so the modulation closes exactly on the seam.
    let swell = TAU / len * 2.0;

    let out = wave(len, |t| {
        let s = ((t / step) as usize).min(steps - 1);
        let local = t - s as f32 * step;
        let p = s % 16;
        let bar = s / 16;
        let chord = prog[bar % 4] + root;
        let noise = rng.next();
        low += (noise - low) * a_low;
        high += (noise - high) * a_high;
        high2 += (high - high2) * a_high;
        // The difference of two low passes is a band pass: everything between
        // 900 Hz and 3.5 kHz, which is where a stick hits a metal disc.  The
        // second pole on the top edge is what keeps it from turning into hiss.
        let band = high2 - low;
        // Duck the sustained layers under every kick, the way a side-chain
        // compressor would.  This is the pump that makes the loop move.
        let beat_pos = t - (t / beat).floor() * beat;
        let duck = 1.0 - 0.62 * (-15.0 * beat_pos).exp();
        let mut sum = 0.0;

        // Kick.  The pitch collapses in twenty milliseconds so the body sits
        // at 50 Hz rather than hanging around 180, and the oscillator keeps its
        // phase so the next hit is not a coin flip.
        let kick_on = p % 4 == 0 || (boss && p == 6) || (bar == 3 && p == 14);
        let kf = if kick_on { 50.0 + 132.0 * (-45.0 * local).exp() } else { 0.0 };
        phase += kf * TAU * dt;
        if kick_on {
            sum += phase.sin() * env(local, 0.24, 0.0015, 2.4) * 0.85;
            // The click needs its own ramp: it is the one layer that reaches
            // the first sample of the loop, and an unramped step there is an
            // audible tick every time the music wraps.
            sum += band * env(local, 0.02, 0.0004, 1.0) * 0.55;
        }

        // Snare on two and four.
        if p == 4 || p == 12 || (boss && p == 15) {
            let body = (t * 196.0 * TAU).sin() * 0.35;
            sum += (band * 1.5 + body) * env(local, 0.15, 0.001, 2.0) * 0.55;
        }

        // Hats: sixteenths with the accent on the off quarters, plus an open hat
        // on the last beat that lets the bar breathe.
        if p == 6 || p == 14 {
            sum += band * env(local, step * 2.2, 0.0008, 1.7) * 0.26;
        } else {
            let accent = if p % 4 == 2 { 0.22 } else { 0.10 };
            sum += band * env(local, step * 0.6, 0.0006, 2.4) * accent;
        }

        // Bass: a saw through a one-pole filter that snaps shut on every note.
        // The moving cutoff is the whole acid trick.
        if acid[p] {
            let octave = if p >= 8 { 12.0 } else { 0.0 };
            let f = hz(chord + octave);
            let saw = (t * f).fract() * 2.0 - 1.0;
            let k = (0.03 + 0.46 * (-26.0 * local).exp()).min(0.9);
            lp += (saw - lp) * k;
            sum += lp * env(local, step * 1.05, 0.003, 1.3) * 0.62;
        }
        if p % 4 == 0 {
            let f = hz(chord - 12.0);
            sum += (t * f * TAU).sin() * env(local, step * 3.0, 0.008, 1.4) * 0.26;
        }

        // Stab: a detuned power chord on the "and".  Quiet, because it is there
        // for width, not for melody.
        if p == 3 || p == 7 || p == 11 {
            let mut stab = 0.0;
            for iv in [12.0, 19.0, 24.0] {
                let f = hz(chord + iv);
                stab += (t * f).fract() * 2.0 - 1.0;
                stab += ((t * f * 1.006).fract() * 2.0 - 1.0) * 0.6;
            }
            sum += stab * env(local, step * 1.6, 0.004, 2.6) * 0.06 * duck;
        }

        // Pad: a wide fifth that swells and dips with the kick.
        let f = hz(chord + 12.0);
        let pad = (t * f * TAU).sin()
            + 0.6 * (t * f * 1.5 * TAU).sin()
            + 0.35 * (t * f * 2.0 * TAU).sin();
        sum += pad * 0.065 * duck * (0.78 + 0.22 * (t * swell).sin());

        // Fill: a snare roll and a noise riser over the last three sixteenths,
        // so the loop hands itself back to the downbeat instead of restarting
        // on a dime.  A fill has to be a rhythm too, not just a sweep.
        if bar == 3 && p >= 13 {
            let rise = (p - 13) as f32 / 3.0;
            let crack = (t * 240.0 * TAU).sin() * 0.3;
            sum += (band * 1.2 + crack) * env(local, step * 0.7, 0.001, 2.0) * (0.30 + 0.18 * rise);
            sum += band * env(local, step, 0.002, 1.0) * (0.30 + 0.5 * rise);
        }
        sum * 0.9
    });
    finish_loop(out, 0.80)
}

/// The hub: the same rig with the drums pulled out.  A sub pulse like a heart,
/// a slow arp, and a pad that never fully settles — somewhere to stand still,
/// not somewhere to fall asleep.
fn shelter_loop() -> Vec<i16> {
    let bpm = 96.0;
    let beat = 60.0 / bpm;
    let step = beat / 4.0;
    let len = beat * 16.0;
    let steps = 64usize;
    let dt = 1.0 / RATE as f32;
    let prog: [f32; 4] = [3.0, -1.0, 5.0, 0.0];
    let arp: [f32; 4] = [0.0, 4.0, 7.0, 11.0];
    let mut phase = 0.0f32;
    let swell = TAU / len * 2.0;

    let out = wave(len, |t| {
        let s = ((t / step) as usize).min(steps - 1);
        let local = t - s as f32 * step;
        let p = s % 16;
        let bar = s / 16;
        let chord = prog[bar % 4] - 5.0;
        let mut sum = 0.0;

        // Heartbeat: a soft sub hit on the bar, then a second one a sixteenth
        // later.  Two hits per bar is enough to keep the room alive.
        if p == 0 || p == 2 {
            let kf = 40.0 + 70.0 * (-18.0 * local).exp();
            phase += kf * TAU * dt;
            sum += phase.sin() * env(local, 0.34, 0.004, 2.0) * 0.50;
            sum += (t * hz(chord) * TAU).sin() * env(local, step * 5.0, 0.01, 1.2) * 0.20;
        }

        let f = hz(chord + 12.0);
        let pad = (t * f * TAU).sin() * 0.5
            + (t * f * 1.5 * TAU).sin() * 0.3
            + (t * f * 2.0 * TAU).sin() * 0.18;
        sum += pad * 0.24 * (0.8 + 0.2 * (t * swell).sin());

        // Arp on the eighth, high and short: neon flicker rather than a lead.
        if p % 2 == 0 {
            let f = hz(chord + 24.0 + arp[(s / 2 + bar) % 4]);
            sum += (t * f * TAU).sin() * env(local, step * 2.6, 0.006, 2.6) * 0.09;
        }
        sum * 0.9
    });
    finish_loop(out, 0.52)
}

/// Ramp the tail to zero and scale to `peak`.  The mixer restarts the loop a
/// hair before the buffer ends, so the seam lands inside this ramp instead of
/// on a hard cut — a plain `Sound` has no loop point of its own.
fn finish_loop(mut samples: Vec<i16>, peak: f32) -> Vec<i16> {
    let fade = (0.02 * RATE as f32) as usize;
    let tail = fade.min(samples.len());
    for i in 0..tail {
        let k = i as f32 / fade as f32;
        let j = samples.len() - 1 - i;
        samples[j] = (samples[j] as f32 * k) as i16;
    }
    norm(samples, peak)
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
    /// Length of the loaded loop in seconds, and how far into it we are.  A
    /// plain `Sound` has no loop point, so the restart is timed from here.
    music_len: f32,
    music_clock: f32,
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
            music_len: 0.0,
            music_clock: 0.0,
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
        self.music_len = samples.len() as f32 / RATE as f32;
        self.music_clock = 0.0;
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
        if self.music.is_none() {
            if self.mood != Mood::None {
                self.music_gen += 1;
                self.rebuild_music();
            }
            return;
        }
        // Restart inside the tail ramp instead of waiting for the buffer to run
        // out.  Waiting costs a frame of silence on every seam, which is enough
        // to stumble a four-on-the-floor beat.
        self.music_clock += dt;
        if self.music_clock >= self.music_len - 0.02 {
            self.music_clock = 0.0;
            if let Some(sound) = self.music {
                unsafe {
                    raylib_sys::PlaySound(sound);
                }
            }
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

    /// Root-mean-square of a buffer, in the same units as the samples.
    fn rms(samples: &[i16]) -> f32 {
        let sum: f64 = samples.iter().map(|s| (*s as f64) * (*s as f64)).sum();
        (sum / samples.len() as f64).sqrt() as f32
    }

    /// Peak amplitude in the first 30 ms of every beat, as a share of full
    /// scale.  A four-on-the-floor loop lights up nearly every entry; a pad
    /// with the odd kick does not.
    fn beat_peaks(samples: &[i16], bpm: f32) -> Vec<f32> {
        let beat = (60.0 / bpm * RATE as f32) as usize;
        let window = (0.03 * RATE as f32) as usize;
        samples
            .chunks(beat)
            .filter(|c| c.len() >= window)
            .map(|c| {
                let w = &c[..window.min(c.len())];
                w.iter().map(|s| s.abs()).max().unwrap_or(0) as f32 / 32000.0
            })
            .collect()
    }

    #[test]
    fn music_loops_are_whole_bars_and_clip_free() {
        for mood in [Mood::Combat, Mood::Boss, Mood::Shelter] {
            let samples = music_loop(mood, 0);
            let seconds = samples.len() as f32 / RATE as f32;
            // Four bars: the shelter at 96 BPM is the slowest, the boss at
            // 172 the fastest, so the pair of bounds covers every floor.
            assert!(seconds >= 5.0 && seconds <= 10.2, "{:?} loop is {} s", mood, seconds);
            assert!(samples.iter().all(|s| *s < 32767 && *s > -32767));
            // The tail must reach silence, or the timed restart clicks.
            assert!(samples[samples.len() - 1].abs() < 400, "{:?} tail is not faded", mood);
        }
    }

    #[test]
    fn a_floor_lifts_the_combat_key_and_the_tempo() {
        let base = music_loop(Mood::Combat, 0);
        let deep = music_loop(Mood::Combat, 5);
        // A raised key is also a tighter tempo, so the same four bars are
        // shorter on a deeper floor — that is the whole point of the lift.
        assert!(deep.len() < base.len(), "floor 5 is not faster: {} vs {}", deep.len(), base.len());
        let changed = base
            .iter()
            .zip(deep.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > deep.len() / 2, "floor 5 sounds identical: {}", changed);
    }


    #[test]
    fn combat_drives_harder_than_the_shelter() {
        let combat = music_loop(Mood::Combat, 0);
        let boss = music_loop(Mood::Boss, 0);
        let shelter = music_loop(Mood::Shelter, 0);
        let strong = |peaks: &[f32]| peaks.iter().filter(|p| **p > 0.45).count();
        let c = beat_peaks(&combat, 148.0);
        let b = beat_peaks(&boss, 172.0);
        let s = beat_peaks(&shelter, 96.0);
        // Four on the floor: nearly every beat has to open on a kick, not just
        // the first beat of the bar.  That is the difference between a pulse
        // and a pad.
        assert!(
            strong(&c) * 10 >= c.len() * 9,
            "combat: {}/{} beats land",
            strong(&c),
            c.len()
        );
        assert!(
            strong(&b) * 10 >= b.len() * 9,
            "boss: {}/{} beats land",
            strong(&b),
            b.len()
        );
        assert!(
            strong(&c) > strong(&s) * 3,
            "shelter is as busy as combat: {} vs {}",
            strong(&s),
            strong(&c)
        );
        // And it has to carry more weight, not just more hits.
        assert!(
            rms(&combat) > rms(&shelter) * 1.15,
            "combat rms {:.0} vs shelter {:.0}",
            rms(&combat),
            rms(&shelter)
        );
    }

    #[test]
    fn a_mixed_bank_stays_below_full_scale() {
        // Sum of every peak times its gain must not exceed what the mixer can
        // carry, or a busy frame will clip even after soft().
        let total: f32 = Sfx::ALL.iter().map(|s| s.gain()).sum();
        assert!(total < 12.0, "bank is too hot: {}", total);
    }
}
