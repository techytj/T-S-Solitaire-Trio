//! Original synthesised sound effects: card-on-felt foley (paper snaps, felt
//! thuds, riffles) plus celesta-like chimes in a soft hall. Every effect is
//! rendered once at start-up into a WAV in memory.

use std::collections::HashMap;

pub const RATE: u32 = 44_100;
const RATE_F: f32 = RATE as f32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    /// a few takes of each, so no two cards sound quite alike
    Flip(u8),
    Pick,
    Place(u8),
    Slide,
    Deal,
    Shuffle,
    Foundation(u8),
    /// two cards swept off together
    Sweep,
    Pair(u8),
    Streak(u8),
    /// any of those three when the cards come thick and fast
    Flurry(u8),
    Select,
    Invalid,
    Undo,
    /// going back many moves at once
    Rewind,
    Hint,
    Button,
    Peak,
    Achievement,
    Win,
    /// all three dailies or a whole event done
    Grand,
    Lose,
}

pub const TAKES: u8 = 4;

impl Sfx {
    /// Clamp variant numbers to the ones rendered.
    pub fn norm(self) -> Sfx {
        match self {
            Sfx::Foundation(n) => Sfx::Foundation(roll_step(n)),
            Sfx::Pair(n) => Sfx::Pair(roll_step(n)),
            Sfx::Streak(n) => Sfx::Streak(roll_step(n)),
            Sfx::Flurry(n) => Sfx::Flurry(n % FLURRY.len() as u8),
            Sfx::Flip(n) => Sfx::Flip(n % TAKES),
            Sfx::Place(n) => Sfx::Place(n % TAKES),
            s => s,
        }
    }
    pub fn all() -> Vec<Sfx> {
        let mut v = vec![
            Sfx::Pick,
            Sfx::Slide,
            Sfx::Deal,
            Sfx::Shuffle,
            Sfx::Select,
            Sfx::Invalid,
            Sfx::Undo,
            Sfx::Rewind,
            Sfx::Hint,
            Sfx::Button,
            Sfx::Sweep,
            Sfx::Peak,
            Sfx::Achievement,
            Sfx::Win,
            Sfx::Grand,
            Sfx::Lose,
        ];
        v.extend((0..TAKES).flat_map(|n| [Sfx::Flip(n), Sfx::Place(n)]));
        v.extend((1..=ROLL.len() as u8).map(Sfx::Foundation));
        v.extend((1..=ROLL.len() as u8).map(Sfx::Pair));
        v.extend((1..=ROLL.len() as u8).map(Sfx::Streak));
        v.extend((0..FLURRY.len() as u8).map(Sfx::Flurry));
        v
    }
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.f() * (b - a)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Filt {
    Band,
    Low,
    High,
}
#[derive(Clone, Copy, PartialEq)]
enum Wave {
    Sine,
    Tri,
}

struct Noise {
    dur: f32,
    filt: Filt,
    freq: f32,
    q: f32,
    gain: f32,
    attack: f32,
    sweep: f32,
    wet: bool,
}
impl Default for Noise {
    fn default() -> Self {
        Noise { dur: 0.05, filt: Filt::Band, freq: 3000.0, q: 0.9, gain: 0.5, attack: 0.002, sweep: 0.0, wet: false }
    }
}
struct Tone {
    freq: f32,
    dur: f32,
    wave: Wave,
    gain: f32,
    attack: f32,
    wet: bool,
    detune: f32,
    /// pitch glide over the note, as a ratio of the start (1.0 = none)
    glide: f32,
}
impl Default for Tone {
    fn default() -> Self {
        Tone { freq: 440.0, dur: 0.3, wave: Wave::Sine, gain: 0.2, attack: 0.004, wet: true, detune: 0.0, glide: 1.0 }
    }
}

struct Synth {
    dry: Vec<f32>,
    wet: Vec<f32>,
    /// recorded cards: the middle and the sides, mixed in untouched at the end
    real: Vec<(f32, f32)>,
    rng: Rng,
}

/// Real cards on a real table, recorded by Kenney (kenney.nl, CC0; see
/// assets/cards/trim.py). Raw 16-bit stereo. The web build plays ready-made files
/// instead, so it leaves these out.
#[derive(Clone, Copy)]
enum Card {
    Slide(u8),
    Place(u8),
    Shove(u8),
    TakeOut(u8),
    Fan,
}
macro_rules! clip {
    ($n:literal) => {{
        #[cfg(not(target_arch = "wasm32"))]
        let b: &'static [u8] = include_bytes!(concat!("../assets/cards/", $n, ".pcm"));
        #[cfg(target_arch = "wasm32")]
        let b: &'static [u8] = &[];
        b
    }};
}
impl Card {
    fn pcm(self) -> &'static [u8] {
        match self {
            Card::Slide(n) => [clip!("card-slide-1"), clip!("card-slide-2"), clip!("card-slide-3"), clip!("card-slide-4"), clip!("card-slide-5"), clip!("card-slide-6"), clip!("card-slide-7"), clip!("card-slide-8")][n as usize % 8],
            Card::Place(n) => [clip!("card-place-1"), clip!("card-place-2"), clip!("card-place-3"), clip!("card-place-4")][n as usize % 4],
            Card::Shove(n) => [clip!("card-shove-1"), clip!("card-shove-2"), clip!("card-shove-3"), clip!("card-shove-4")][n as usize % 4],
            Card::TakeOut(n) => [clip!("cards-pack-take-out-1"), clip!("cards-pack-take-out-2")][n as usize % 2],
            Card::Fan => clip!("card-fan-1"),
        }
    }
}

/// A concert harp and a vibraphone, from the Versilian Community Sample Library
/// (CC0; see assets/notes/trim.py). Raw 16-bit mono, one file per few notes.
type Notes = &'static [(i32, &'static [u8])];
#[cfg(not(target_arch = "wasm32"))]
const HARP: Notes = &[(55, include_bytes!("../assets/notes/harp-55.pcm")), (59, include_bytes!("../assets/notes/harp-59.pcm")), (62, include_bytes!("../assets/notes/harp-62.pcm")), (65, include_bytes!("../assets/notes/harp-65.pcm")), (69, include_bytes!("../assets/notes/harp-69.pcm")), (72, include_bytes!("../assets/notes/harp-72.pcm")), (76, include_bytes!("../assets/notes/harp-76.pcm")), (79, include_bytes!("../assets/notes/harp-79.pcm")), (83, include_bytes!("../assets/notes/harp-83.pcm")), (86, include_bytes!("../assets/notes/harp-86.pcm"))];
#[cfg(not(target_arch = "wasm32"))]
const VIBES: Notes = &[(57, include_bytes!("../assets/notes/vibes-57.pcm")), (60, include_bytes!("../assets/notes/vibes-60.pcm")), (64, include_bytes!("../assets/notes/vibes-64.pcm")), (67, include_bytes!("../assets/notes/vibes-67.pcm")), (71, include_bytes!("../assets/notes/vibes-71.pcm")), (74, include_bytes!("../assets/notes/vibes-74.pcm")), (77, include_bytes!("../assets/notes/vibes-77.pcm")), (81, include_bytes!("../assets/notes/vibes-81.pcm"))];
#[cfg(target_arch = "wasm32")]
const HARP: Notes = &[];
#[cfg(target_arch = "wasm32")]
const VIBES: Notes = &[];

/// Being on a roll, one entry a card: (vibraphone notes, harp notes), as MIDI numbers.
/// It gets fuller, not higher: a tune that wanders around the middle of the harp while
/// the chords under it change, with a rolled chord every fifth card. D, B minor, G,
/// then D again and home by way of A. Neighbours share most of their notes, so they
/// ring on into each other however fast the cards go.
const ROLL: [(&[i32], &[i32]); 20] = [
    (&[69], &[]),
    (&[66], &[74]),
    (&[69], &[62, 73]),
    (&[66], &[69, 76]),
    (&[59, 66], &[62, 66, 69, 74, 78]),
    (&[66], &[71, 74]),
    (&[62], &[69, 73]),
    (&[66], &[71, 78]),
    (&[69], &[74, 76]),
    (&[55, 62], &[59, 67, 71, 74, 78, 81]),
    (&[67], &[71, 76]),
    (&[62], &[74, 78]),
    (&[69], &[73, 76]),
    (&[64], &[71, 76, 81]),
    (&[57, 62], &[62, 69, 74, 76, 78, 81]),
    (&[67], &[71, 74, 79]),
    (&[64], &[71, 78]),
    (&[69], &[73, 76, 81]),
    (&[67], &[74, 76, 79]),
    (&[62, 69], &[57, 62, 66, 69, 74, 78, 81, 86]),
];
/// The notes of a fast run, one a card: a harp rippling up and down through D,
/// B minor, G and A.
const FLURRY: [i32; 32] = [
    62, 66, 69, 74, 78, 74, 69, 66, //
    62, 66, 71, 74, 78, 74, 71, 66, //
    62, 67, 71, 74, 79, 74, 71, 67, //
    64, 69, 73, 76, 81, 76, 73, 69,
];
/// The entry for the n-th card in a row; a longer run goes round from the second half.
fn roll_step(n: u8) -> u8 {
    if n <= 20 { n.max(1) } else { 11 + (n - 11) % 10 }
}

/// `ring` scales how long the notes last: they're damped soon after they're played, as
/// with a hand laid on the strings, so nothing hangs in the air between cards.
fn roll(s: &mut Synth, n: u8, at: f32, level: f32, ring: f32) {
    // (sits just above the sound of the cards)
    let level = level * 0.46;
    let (vibes, harp) = ROLL[n as usize - 1];
    let big = harp.len() > 4;
    let ring = ring * if big { 0.95 } else { 0.78 };
    for (i, &m) in vibes.iter().enumerate() {
        s.pluck(at + i as f32 * 0.010, VIBES, m, level * if big { 0.17 } else { 0.21 }, -0.18, ring);
    }
    // the harp rolls upwards, a touch unevenly, as a hand would
    let gap = if big { 0.034 } else { 0.012 };
    for (i, &m) in harp.iter().enumerate() {
        let last = i + 1 == harp.len();
        let g = if last { 0.30 } else if big { 0.17 } else { 0.20 } * s.rng.range(0.92, 1.06);
        let at = at + 0.004 + i as f32 * gap + s.rng.range(0.0, 0.003);
        s.pluck(at, HARP, m, level * g, -0.30 + 0.75 * i as f32 / harp.len().max(2) as f32, ring);
    }
}

/// Exponential attack/decay envelope like Web Audio's exponentialRampToValueAtTime.
fn env(t: f32, attack: f32, dur: f32, gain: f32) -> f32 {
    let lo = 0.0001f32;
    if t < 0.0 || t > dur || gain <= 0.0 {
        0.0
    } else if t < attack {
        lo * (gain / lo).powf(t / attack)
    } else {
        gain * (lo / gain).powf((t - attack) / (dur - attack).max(1e-4))
    }
}

impl Synth {
    fn new(seed: u32) -> Synth {
        Synth { dry: vec![], wet: vec![], real: vec![], rng: Rng(seed | 1) }
    }

    /// Lays a recording in at `t`, played at `speed` (a touch either way keeps
    /// repeats from sounding like copies).
    fn card(&mut self, t: f32, c: Card, gain: f32, speed: f32) {
        let b = c.pcm();
        let at = |i: usize, side: usize| b.get(i * 4 + side * 2..i * 4 + side * 2 + 2).map_or(0.0, |v| i16::from_le_bytes([v[0], v[1]]) as f32 / 32768.0);
        let from = (t.max(0.0) * RATE_F) as usize;
        let n = (b.len() as f32 / 4.0 / speed) as usize;
        self.ensure(from + n);
        self.real.resize(self.real.len().max(from + n), (0.0, 0.0));
        for i in 0..n {
            let p = i as f32 * speed;
            let (k, f) = (p as usize, p.fract());
            let v = |s| (at(k, s) * (1.0 - f) + at(k + 1, s) * f) * gain;
            let (l, r) = (v(0), v(1));
            let o = &mut self.real[from + i];
            o.0 += (l + r) / 2.0;
            o.1 += (l - r) / 2.0;
        }
    }
    /// A recorded note, tuned from the nearest one there is; `pan` is -1 (left) to 1.
    /// It has faded away `ring` seconds after it's played.
    #[allow(clippy::too_many_arguments)]
    fn pluck(&mut self, t: f32, notes: Notes, midi: i32, gain: f32, pan: f32, ring: f32) {
        let Some(&(m, b)) = notes.iter().min_by_key(|(m, _)| (m - midi).abs()) else { return };
        let speed = 2f32.powf((midi - m) as f32 / 12.0);
        let at = |i: usize| b.get(i * 2..i * 2 + 2).map_or(0.0, |v| i16::from_le_bytes([v[0], v[1]]) as f32 / 32768.0);
        let from = (t.max(0.0) * RATE_F) as usize;
        let n = (((b.len() / 2) as f32 / speed) as usize).min((ring * RATE_F) as usize);
        self.ensure(from + n);
        self.real.resize(self.real.len().max(from + n), (0.0, 0.0));
        let mut soft = 0.0;
        for i in 0..n {
            let p = i as f32 * speed;
            let (k, f) = (p as usize, p.fract());
            // a smooth curve through four samples keeps the top end clean
            let (a, b, c, d) = (at(k.saturating_sub(1)), at(k), at(k + 1), at(k + 2));
            let v = (b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))) * gain;
            // the finger's click is softened away, as the card makes that sound here, and
            // the brightest edge taken off; then a smooth fall to nothing
            let v = v * (i as f32 / (0.016 * RATE_F)).min(1.0).powf(1.5);
            soft += (v - soft) * 0.36;
            let v = soft;
            let x = ((i as f32 / RATE_F - 0.05) / (ring - 0.05)).clamp(0.0, 1.0);
            let v = v * (1.0 - x).powi(2) * (-2.2 * x).exp();
            self.real[from + i].0 += v;
            self.real[from + i].1 += v * pan;
            self.wet[from + i] += v * 0.16; // the hall only: the note itself is in `real`
        }
    }
    fn ensure(&mut self, n: usize) {
        if self.dry.len() < n {
            self.dry.resize(n, 0.0);
            self.wet.resize(n, 0.0);
        }
    }
    fn noise(&mut self, t: f32, p: Noise) {
        let start = (t.max(0.0) * RATE_F) as usize;
        let n = ((p.dur + 0.02) * RATE_F) as usize;
        self.ensure(start + n);
        // two cascaded RBJ biquads (steeper, smoother than one), refreshed as the frequency sweeps
        let mut st = [[0f32; 4]; 2];
        for i in 0..n {
            let tt = i as f32 / RATE_F;
            let x = self.rng.f() * 2.0 - 1.0;
            let freq = if p.sweep > 0.0 {
                let end = (p.freq * p.sweep).max(60.0);
                p.freq * (end / p.freq).powf((tt / p.dur).min(1.0))
            } else {
                p.freq
            }
            .min(RATE_F * 0.45);
            let w0 = 2.0 * std::f32::consts::PI * freq / RATE_F;
            let alpha = w0.sin() / (2.0 * p.q.max(0.05));
            let cw = w0.cos();
            let (b0, b1, b2) = match p.filt {
                Filt::Band => (alpha, 0.0, -alpha),
                Filt::Low => ((1.0 - cw) / 2.0, 1.0 - cw, (1.0 - cw) / 2.0),
                Filt::High => ((1.0 + cw) / 2.0, -(1.0 + cw), (1.0 + cw) / 2.0),
            };
            let (a0, a1, a2) = (1.0 + alpha, -2.0 * cw, 1.0 - alpha);
            let mut v = x;
            // the band-pass is a single stage (a second would make it ring); the others are cascaded
            let stages = if p.filt == Filt::Band { 1 } else { 2 };
            for s in st.iter_mut().take(stages) {
                let y = (b0 * v + b1 * s[0] + b2 * s[1] - a1 * s[2] - a2 * s[3]) / a0;
                s[1] = s[0];
                s[0] = v;
                s[3] = s[2];
                s[2] = y;
                v = y;
            }
            let o = v * env(tt, p.attack, p.dur, p.gain);
            self.dry[start + i] += o;
            if p.wet {
                self.wet[start + i] += o;
            }
        }
    }
    fn tone(&mut self, t: f32, p: Tone) {
        let start = (t.max(0.0) * RATE_F) as usize;
        let n = ((p.dur + 0.05) * RATE_F) as usize;
        self.ensure(start + n);
        let f0 = p.freq * 2f32.powf(p.detune / 1200.0);
        let mut ph = self.rng.f();
        for i in 0..n {
            let tt = i as f32 / RATE_F;
            let f = if p.glide != 1.0 { f0 * p.glide.powf((tt / p.dur).min(1.0)) } else { f0 };
            ph = (ph + f / RATE_F).fract();
            let s = match p.wave {
                Wave::Sine => (ph * std::f32::consts::TAU).sin(),
                Wave::Tri => 1.0 - 4.0 * (ph - 0.5).abs(),
            };
            let v = s * env(tt, p.attack, p.dur, p.gain);
            self.dry[start + i] += v;
            if p.wet {
                self.wet[start + i] += v;
            }
        }
    }

    /// A celesta-like chime: inharmonic partials where the higher ones fade
    /// sooner, a twin a few cents sharp for shimmer, and a soft mallet tap.
    fn bell(&mut self, t: f32, freq: f32, gain: f32, dur: f32) {
        const PARTIALS: [(f32, f32, f32); 6] = [(1.0, 1.0, 1.0), (2.0, 0.38, 0.62), (3.01, 0.17, 0.42), (4.16, 0.09, 0.27), (5.43, 0.05, 0.18), (6.79, 0.025, 0.12)];
        for (r, g, d) in PARTIALS {
            let f = freq * r;
            if f < RATE_F * 0.42 {
                self.tone(t, Tone { freq: f, dur: dur * d, gain: gain * g, attack: 0.0015, ..Default::default() });
            }
        }
        self.tone(t, Tone { freq, dur: dur * 0.85, gain: gain * 0.32, attack: 0.004, detune: 3.5, ..Default::default() });
        self.noise(t, Noise { freq: (freq * 3.0).min(9000.0), q: 1.6, dur: 0.012, gain: gain * 0.45, attack: 0.0005, wet: true, ..Default::default() });
    }

    /// A soft hall (Freeverb-style: eight damped combs then four all-passes,
    /// after a short pre-delay), a DC filter, gentle limiting and clean ends.
    fn finish(mut self) -> Vec<f32> {
        let has_wet = self.wet.iter().any(|v| *v != 0.0);
        let tail = if has_wet { (1.6 * RATE_F) as usize } else { (0.03 * RATE_F) as usize };
        let n = self.dry.len() + tail;
        self.ensure(n);
        let mut out = self.dry.clone();
        if has_wet {
            let pre = (0.014 * RATE_F) as usize;
            let input: Vec<f32> = (0..n).map(|i| if i >= pre { self.wet[i - pre] } else { 0.0 }).collect();
            let mut rev = vec![0f32; n];
            for d in [1116usize, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
                let mut buf = vec![0f32; d];
                let mut lp = 0f32;
                for i in 0..n {
                    let k = i % d;
                    let o = buf[k];
                    lp = o * 0.72 + lp * 0.28;
                    buf[k] = input[i] * 0.015 + lp * 0.86;
                    rev[i] += o;
                }
            }
            // classic Schroeder all-passes on ring buffers
            for d in [556usize, 441, 341, 225] {
                let mut buf = vec![0f32; d];
                for (i, v) in rev.iter_mut().enumerate() {
                    let k = i % d;
                    let b = buf[k];
                    let x = *v;
                    buf[k] = x + b * 0.5;
                    *v = b - x * 0.5;
                }
            }
            // a gentle high cut so the tail stays warm
            let mut lp = 0f32;
            for i in 0..n {
                lp += (rev[i] - lp) * 0.45;
                out[i] += lp * 1.9;
            }
        }
        // remove any DC offset
        let (mut x1, mut y1) = (0f32, 0f32);
        for v in out.iter_mut() {
            let y = *v - x1 + 0.995 * y1;
            x1 = *v;
            y1 = y;
            *v = y;
        }
        // soft knee so loud chords never clip
        for v in out.iter_mut() {
            *v = (*v * 1.3).tanh() / 1.3f32.tanh();
        }
        // trim silence at the end, then fade the last few milliseconds
        while out.len() > 1 && out.last().is_some_and(|v| v.abs() < 1e-4) {
            out.pop();
        }
        let fade = ((0.004 * RATE_F) as usize).min(out.len());
        let len = out.len();
        for i in 0..fade {
            out[len - 1 - i] *= i as f32 / fade as f32;
        }
        out
    }
}

const PENTA: [i32; 5] = [0, 2, 4, 7, 9];
fn note(step: i32, base: f32) -> f32 {
    let oct = step.div_euclid(5);
    base * 2f32.powf((oct * 12 + PENTA[step.rem_euclid(5) as usize]) as f32 / 12.0)
}

/// An effect as (middle, sides).
pub fn render(fx: Sfx) -> (Vec<f32>, Vec<f32>) {
    let mut s = Synth::new(0x9e37_79b9 ^ (format!("{fx:?}").len() as u32 * 7919));
    let t = 0.0;
    match fx {
        Sfx::Flip(take) => {
            s.card(t, Card::Slide([0, 4, 5, 2][take as usize % 4]), 0.42, [1.0, 1.03, 0.97, 1.0][take as usize % 4]);
        }
        Sfx::Pick => {
            s.card(t, Card::Slide(1), 0.16, 1.08);
        }
        Sfx::Place(take) => {
            s.card(t, Card::Place(take), 0.55, 1.0);
        }
        Sfx::Slide => {
            // the whole waste swept up and turned over
            s.card(t, Card::TakeOut(0), 0.40, 1.0);
            s.card(t + 0.30, Card::Place(2), 0.42, 0.95);
        }
        Sfx::Deal => {
            // card after card off the top of the deck, no two alike
            for i in 0..28u8 {
                let at = t + i as f32 * 0.034 + s.rng.range(0.0, 0.009);
                let (g, k) = (s.rng.range(0.15, 0.25), s.rng.range(0.94, 1.08));
                s.card(at, Card::Slide(i.wrapping_mul(5) + i / 8), g, k);
            }
            s.card(t + 0.97, Card::Place(0), 0.34, 1.0);
        }
        Sfx::Shuffle => {
            // riffled together, then squared up on the table
            s.card(t, Card::Fan, 0.42, 1.05);
            s.card(t + 0.66, Card::Shove(1), 0.30, 1.0);
            s.card(t + 0.82, Card::Place(1), 0.40, 1.0);
        }
        Sfx::Sweep => {
            s.card(t, Card::Slide(2), 0.40, 1.0);
            s.card(t + 0.06, Card::Slide(5), 0.34, 0.97);
        }
        // The card and the notes are one sound: the card landing is the attack, and the
        // notes grow out of it, so they start just after it touches the table.
        Sfx::Foundation(n) => {
            s.card(t, Card::Place(n), 0.55, 1.0);
            roll(&mut s, n, 0.026, 0.62, 0.75);
        }
        Sfx::Pair(n) => {
            s.card(t, Card::Slide(n), 0.40, 1.0);
            s.card(t + 0.06, Card::Slide(n + 3), 0.34, 0.97);
            roll(&mut s, n, 0.074, 0.85, 1.0);
        }
        Sfx::Streak(n) => {
            s.card(t, Card::Place(n), 0.50, 1.02);
            roll(&mut s, n, 0.026, 0.92, 1.0);
        }
        Sfx::Flurry(n) => {
            // a light tap and a single note, gone before the next card or two; the beat
            // is marked by a slightly firmer first note of each four
            let k = s.rng.range(0.97, 1.05);
            s.card(t, Card::Place(n), 0.29, k);
            let g = if n % 4 == 0 { 0.150 } else { 0.125 };
            let pan = (n % 8) as f32 / 7.0 * 0.6 - 0.3;
            s.pluck(0.022, HARP, FLURRY[n as usize], g, pan, 0.36);
        }
        Sfx::Select => {
            s.card(t, Card::Slide(1), 0.20, 1.0);
        }
        Sfx::Invalid => {
            // a soft, muted double knock
            for (i, f) in [233.0f32, 196.0].iter().enumerate() {
                let at = t + i as f32 * 0.09;
                s.tone(at, Tone { freq: *f, dur: 0.13, gain: 0.085, wave: Wave::Tri, wet: false, attack: 0.003, glide: 0.92, ..Default::default() });
                s.noise(at, Noise { filt: Filt::Low, freq: 500.0, dur: 0.05, gain: 0.12, attack: 0.001, ..Default::default() });
            }
        }
        Sfx::Rewind => {
            // cards gathered back in, quicker and quicker, and the pack set down
            let (mut at, mut gap) = (0.0, 0.080);
            for i in 0..13u8 {
                s.card(t + at, Card::Slide(i.wrapping_mul(3)), 0.16 + i as f32 * 0.008, 1.0 + i as f32 * 0.008);
                at += gap;
                gap *= 0.91;
            }
            s.card(t + at, Card::Shove(2), 0.30, 1.0);
            s.card(t + at + 0.10, Card::Place(3), 0.50, 0.95);
        }
        Sfx::Undo => {
            // slid back to where it was
            s.card(t, Card::Shove(1), 0.32, 1.05);
        }
        Sfx::Hint => {
            s.bell(t, 1318.5, 0.045, 0.7);
            s.bell(t + 0.1, 1760.0, 0.04, 0.8);
            s.noise(t + 0.05, Noise { freq: 9000.0, q: 0.5, dur: 0.3, gain: 0.02, attack: 0.1, wet: true, ..Default::default() });
        }
        Sfx::Button => {
            // a soft, polished tick
            s.tone(t, Tone { freq: 1900.0, dur: 0.028, gain: 0.035, wet: false, attack: 0.001, glide: 0.8, ..Default::default() });
            s.noise(t, Noise { filt: Filt::High, freq: 6000.0, dur: 0.006, gain: 0.05, attack: 0.0004, ..Default::default() });
        }
        Sfx::Peak => {
            for (i, st) in [0, 2, 4, 5].iter().enumerate() {
                s.bell(t + i as f32 * 0.07, note(st + 5, 523.25), 0.065, 1.1);
            }
        }
        Sfx::Achievement => {
            for (i, f) in [783.99, 1046.5, 1318.5, 1567.98].iter().enumerate() {
                s.bell(t + i as f32 * 0.09, *f, 0.075, 1.4);
            }
            pad(&mut s, t + 0.3, &[392.0, 523.25, 659.25], 1.4, 0.022);
            s.noise(t + 0.3, Noise { freq: 8000.0, q: 0.5, dur: 0.7, gain: 0.035, attack: 0.2, wet: true, ..Default::default() });
        }
        Sfx::Win => {
            for (i, f) in [523.25, 659.25, 783.99, 1046.5, 1318.5, 1567.98, 2093.0].iter().enumerate() {
                s.bell(t + i as f32 * 0.085, *f, 0.085, 1.7);
            }
            // a warm major chord swells under the arpeggio
            pad(&mut s, t + 0.5, &[261.63, 329.63, 392.0, 523.25], 2.4, 0.03);
            s.tone(t + 0.5, Tone { freq: 130.81, dur: 2.2, gain: 0.05, attack: 0.3, ..Default::default() });
            // and a scatter of high sparkles
            for _ in 0..12 {
                let at = t + s.rng.range(0.7, 2.0);
                let st = (s.rng.range(10.0, 17.0)) as i32;
                s.bell(at, note(st, 523.25), 0.018, 0.6);
            }
            s.noise(t + 0.5, Noise { freq: 9000.0, q: 0.4, dur: 1.5, gain: 0.03, attack: 0.45, wet: true, ..Default::default() });
        }
        Sfx::Grand => {
            // a harp run up to the prize landing (0.6 s), a note for each of the three
            // ticks (0.95, 1.2, 1.45), then the full chord (see grand.rs)
            for (i, m) in [48, 52, 55, 60, 64, 67, 72, 76, 79, 84].into_iter().enumerate() {
                s.pluck(t + 0.06 + i as f32 * 0.052, HARP, m, 0.10 + 0.008 * i as f32, -0.45 + 0.09 * i as f32, 1.2);
            }
            let mut chord = |at: f32, vibes: &[i32], harp: &[i32], g: f32, ring: f32| {
                for (i, &m) in vibes.iter().enumerate() {
                    s.pluck(at + i as f32 * 0.008, VIBES, m, g * 0.15, -0.2, ring);
                }
                for (i, &m) in harp.iter().enumerate() {
                    s.pluck(at + i as f32 * 0.024, HARP, m, g * 0.17, -0.35 + 0.8 * i as f32 / harp.len() as f32, ring);
                }
            };
            chord(t + 0.6, &[60, 64, 67], &[36, 48, 55, 72], 1.0, 1.4);
            chord(t + 0.95, &[65, 69], &[53, 77], 0.85, 0.9);
            chord(t + 1.2, &[67, 71], &[55, 79], 0.9, 0.9);
            chord(t + 1.45, &[69, 74], &[57, 81], 0.95, 0.9);
            chord(t + 1.75, &[60, 64, 67, 72], &[36, 48, 55, 60, 64, 67, 72, 76, 79, 84], 1.0, 3.0);
            pad(&mut s, t + 0.6, &[261.63, 329.63, 392.0], 1.3, 0.018);
            pad(&mut s, t + 1.6, &[261.63, 329.63, 392.0, 523.25], 3.0, 0.026);
            s.noise(t + 0.5, Noise { freq: 9000.0, q: 0.4, dur: 0.9, gain: 0.03, attack: 0.12, wet: true, ..Default::default() });
            for _ in 0..16 {
                let at = t + s.rng.range(1.9, 3.6);
                let st = s.rng.range(10.0, 17.0) as i32;
                s.bell(at, note(st, 523.25), 0.014, 0.6);
            }
        }
        Sfx::Lose => {
            for (i, f) in [392.0, 349.23, 311.13].iter().enumerate() {
                s.bell(t + i as f32 * 0.17, *f, 0.06, 0.9);
            }
            pad(&mut s, t + 0.35, &[155.56, 196.0, 233.08], 1.3, 0.025);
        }
    }
    let real = std::mem::take(&mut s.real);
    let mut mid = s.finish();
    let mut side = sides(&mid);
    // (a recording may outlast the notes)
    let n = mid.len().max(real.len());
    mid.resize(n, 0.0);
    side.resize(n, 0.0);
    for (i, (m, d)) in real.into_iter().enumerate() {
        mid[i] += m;
        side[i] += d;
    }
    (mid, side)
}

/// A soft string-like chord: each note built from a few harmonics, with
/// detuned twins for width and a slow swell.
fn pad(s: &mut Synth, t: f32, notes: &[f32], dur: f32, gain: f32) {
    for f in notes {
        for (h, g) in [(1.0f32, 1.0f32), (2.0, 0.42), (3.0, 0.18), (4.0, 0.08)] {
            for det in [-6.0f32, 6.0] {
                s.tone(t, Tone { freq: f * h, dur, gain: gain * g * 0.5, attack: dur * 0.3, detune: det, ..Default::default() });
            }
        }
    }
}

/// Room for the synthesised notes: the sound smeared through short all-pass
/// filters, to be added to one ear and taken from the other. It opens up on
/// headphones and tablets, and folds back to exactly the original in mono.
fn sides(samples: &[f32]) -> Vec<f32> {
    let mut side = samples.to_vec();
    for d in [113usize, 337, 787] {
        let mut buf = vec![0f32; d];
        for (i, v) in side.iter_mut().enumerate() {
            let b = buf[i % d];
            let x = *v;
            buf[i % d] = x + b * 0.6;
            *v = b - x * 0.6;
        }
    }
    // lows stay in the middle
    let mut low = 0f32;
    let end = samples.len();
    let fade = ((0.004 * RATE_F) as usize).max(1);
    for (i, v) in side.iter_mut().enumerate() {
        low += (*v - low) * 0.06;
        *v = (*v - low) * 0.34 * ((end - 1 - i) as f32 / fade as f32).min(1.0);
    }
    side
}

/// 16-bit stereo RIFF/WAVE bytes.
pub fn wav((samples, side): &(Vec<f32>, Vec<f32>)) -> Vec<u8> {
    let data_len = (samples.len() * 4) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for (m, s) in samples.iter().zip(side) {
        for v in [m + s, m - s] {
            b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
        }
    }
    b
}

/// Renders every effect (on a worker thread; it takes a moment in debug builds).
/// The file name (no extension) of an effect in the web build's sfx/ folder.
pub fn file_stem(fx: Sfx) -> String {
    format!("{fx:?}").replace('(', "-").replace(')', "")
}

/// Effects short enough that the web build ships them as WAV, so they play with no
/// MP3 start-up delay (the rest are MP3 to keep the download small).
pub fn web_wav(fx: Sfx) -> bool {
    matches!(fx, Sfx::Flip(_) | Sfx::Pick | Sfx::Place(_) | Sfx::Slide | Sfx::Invalid | Sfx::Undo | Sfx::Select | Sfx::Button | Sfx::Sweep)
}

pub fn render_all() -> HashMap<Sfx, Vec<u8>> {
    Sfx::all().into_iter().map(|f| (f, wav(&render(f)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every effect renders quickly, is not silent, never clips and ends quietly.
    #[test]
    fn effects_are_clean() {
        let t0 = std::time::Instant::now();
        for fx in Sfx::all() {
            let (v, side) = render(fx);
            assert_eq!(v.len(), side.len());
            assert!(v.iter().zip(&side).all(|(m, s)| m.abs() + s.abs() <= 1.0), "{fx:?} clips in one ear");
            assert!(!v.is_empty(), "{fx:?} is empty");
            let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.01, "{fx:?} is silent ({peak})");
            assert!(peak <= 1.0, "{fx:?} clips ({peak})");
            assert!(v.last().unwrap().abs() < 1e-3, "{fx:?} ends with a click");
            assert!(v.len() < RATE as usize * 6, "{fx:?} is too long");
        }
        assert!(t0.elapsed().as_secs_f32() < 20.0, "rendering took {:?}", t0.elapsed());
    }

    /// Card sounds start at once (no lag after a tap) and last long enough to be heard.
    #[test]
    fn card_sounds_are_prompt() {
        for fx in [Sfx::Flip(0), Sfx::Flip(1), Sfx::Flip(2), Sfx::Flip(3), Sfx::Pick, Sfx::Place(0), Sfx::Place(1), Sfx::Place(2), Sfx::Place(3), Sfx::Undo, Sfx::Select, Sfx::Sweep, Sfx::Foundation(5), Sfx::Pair(3), Sfx::Streak(4), Sfx::Streak(20), Sfx::Flurry(3), Sfx::Slide, Sfx::Deal, Sfx::Shuffle, Sfx::Rewind] {
            let (v, _) = render(fx);
            let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
            let ms = |i: usize| i as f32 / RATE_F * 1000.0;
            let on = ms(v.iter().position(|x| x.abs() > peak * 0.2).unwrap());
            let rms = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            println!("{:14} peak {peak:.2} rms {rms:.3} heard at {on:4.0} ms, lasts {:5.0} ms", format!("{fx:?}"), ms(v.len()));
            assert!(ms(v.len()) > 60.0, "{fx:?} is cut short");
            assert!(on < 30.0 || matches!(fx, Sfx::Slide | Sfx::Shuffle | Sfx::Deal | Sfx::Rewind), "{fx:?} lags by {on} ms");
        }
    }

    /// Writes every effect as a WAV into $SFX_OUT for listening.
    #[test]
    #[ignore]
    fn export_sfx() {
        let dir = std::env::var("SFX_OUT").expect("SFX_OUT");
        for fx in Sfx::all() {
            std::fs::write(format!("{dir}/{}.wav", file_stem(fx)), wav(&render(fx))).unwrap();
        }
    }
}

