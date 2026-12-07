//! Original synthesised sound effects: card-on-felt foley plus soft bell chimes.
//! Every effect is rendered once at start-up into a WAV in memory.

use std::collections::HashMap;

pub const RATE: u32 = 44_100;
const RATE_F: f32 = RATE as f32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Flip,
    Pick,
    Place,
    Slide,
    Deal,
    Shuffle,
    Foundation(u8),
    Pair(u8),
    Streak(u8),
    Select,
    Invalid,
    Undo,
    Hint,
    Button,
    Peak,
    Achievement,
    Win,
    Lose,
}

impl Sfx {
    /// Clamp variant numbers to the ones rendered.
    pub fn norm(self) -> Sfx {
        match self {
            Sfx::Foundation(n) => Sfx::Foundation(n.min(14)),
            Sfx::Pair(n) => Sfx::Pair(n.min(26)),
            Sfx::Streak(n) => Sfx::Streak(n.clamp(1, 19)),
            s => s,
        }
    }
    pub fn all() -> Vec<Sfx> {
        let mut v = vec![
            Sfx::Flip,
            Sfx::Pick,
            Sfx::Place,
            Sfx::Slide,
            Sfx::Deal,
            Sfx::Shuffle,
            Sfx::Select,
            Sfx::Invalid,
            Sfx::Undo,
            Sfx::Hint,
            Sfx::Button,
            Sfx::Peak,
            Sfx::Achievement,
            Sfx::Win,
            Sfx::Lose,
        ];
        v.extend((0..=14).map(Sfx::Foundation));
        v.extend((0..=26).map(Sfx::Pair));
        v.extend((1..=19).map(Sfx::Streak));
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
}
impl Default for Noise {
    fn default() -> Self {
        Noise { dur: 0.05, filt: Filt::Band, freq: 3000.0, q: 0.9, gain: 0.5, attack: 0.002, sweep: 0.0 }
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
}
impl Default for Tone {
    fn default() -> Self {
        Tone { freq: 440.0, dur: 0.3, wave: Wave::Sine, gain: 0.2, attack: 0.004, wet: true, detune: 0.0 }
    }
}

struct Synth {
    dry: Vec<f32>,
    wet: Vec<f32>,
    rng: Rng,
}

/// Exponential attack/decay envelope like Web Audio's exponentialRampToValueAtTime.
fn env(t: f32, attack: f32, dur: f32, gain: f32) -> f32 {
    let lo = 0.0001f32;
    if t < 0.0 || t > dur {
        0.0
    } else if t < attack {
        lo * (gain / lo).powf(t / attack)
    } else {
        gain * (lo / gain).powf((t - attack) / (dur - attack).max(1e-4))
    }
}

impl Synth {
    fn new(seed: u32) -> Synth {
        Synth { dry: vec![], wet: vec![], rng: Rng(seed | 1) }
    }
    fn ensure(&mut self, n: usize) {
        if self.dry.len() < n {
            self.dry.resize(n, 0.0);
            self.wet.resize(n, 0.0);
        }
    }
    fn noise(&mut self, t: f32, p: Noise) {
        let start = (t * RATE_F) as usize;
        let n = ((p.dur + 0.02) * RATE_F) as usize;
        self.ensure(start + n);
        // RBJ biquad, coefficients refreshed as the frequency sweeps.
        let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
        let rate = self.rng.range(0.9, 1.1);
        let mut held = 0.0f32;
        let mut acc = 0.0f32;
        for i in 0..n {
            let tt = i as f32 / RATE_F;
            // playback-rate variation: resample white noise by holding values
            acc += rate;
            if acc >= 1.0 {
                acc -= 1.0;
                held = self.rng.f() * 2.0 - 1.0;
            }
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
            };
            let (a0, a1, a2) = (1.0 + alpha, -2.0 * cw, 1.0 - alpha);
            let y = (b0 * held + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
            x2 = x1;
            x1 = held;
            y2 = y1;
            y1 = y;
            self.dry[start + i] += y * env(tt, p.attack, p.dur, p.gain);
        }
    }
    fn tone(&mut self, t: f32, p: Tone) {
        let start = (t * RATE_F) as usize;
        let n = ((p.dur + 0.05) * RATE_F) as usize;
        self.ensure(start + n);
        let f = p.freq * 2f32.powf(p.detune / 1200.0);
        let mut ph = 0.0f32;
        for i in 0..n {
            let tt = i as f32 / RATE_F;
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
    fn bell(&mut self, t: f32, freq: f32, gain: f32, dur: f32) {
        self.tone(t, Tone { freq, dur, gain, ..Default::default() });
        self.tone(t, Tone { freq: freq * 2.01, dur: dur * 0.6, gain: gain * 0.45, ..Default::default() });
        self.tone(t, Tone { freq: freq * 3.03, dur: dur * 0.35, gain: gain * 0.2, ..Default::default() });
        self.tone(t, Tone { freq: freq * 4.2, dur: dur * 0.18, gain: gain * 0.1, wave: Wave::Tri, ..Default::default() });
    }

    /// Mixes the dry signal with a small airy room on the wet send, then a gentle limiter.
    fn finish(mut self) -> Vec<f32> {
        let has_wet = self.wet.iter().any(|v| *v != 0.0);
        let tail = if has_wet { (1.2 * RATE_F) as usize } else { (0.02 * RATE_F) as usize };
        let n = self.dry.len() + tail;
        self.ensure(n);
        let mut out = self.dry.clone();
        if has_wet {
            let combs = [(1557usize, 0.84f32), (1617, 0.83), (1491, 0.85), (1422, 0.86)];
            let mut rev = vec![0f32; n];
            for (d, g) in combs {
                let mut buf = vec![0f32; d];
                let mut lp = 0f32;
                for i in 0..n {
                    let k = i % d;
                    let o = buf[k];
                    lp = o * 0.7 + lp * 0.3;
                    buf[k] = self.wet[i] + lp * g;
                    rev[i] += o * 0.25;
                }
            }
            for d in [225usize, 556] {
                let mut buf = vec![0f32; d];
                for (i, v) in rev.iter_mut().enumerate() {
                    let k = i % d;
                    let b = buf[k];
                    buf[k] = *v + b * 0.5;
                    *v = b - *v;
                }
            }
            for i in 0..n {
                out[i] += rev[i] * 0.28 * 1.6;
            }
        }
        // soft knee so loud chords never clip
        for v in out.iter_mut() {
            *v = (*v * 1.4).tanh() / 1.4f32.tanh();
        }
        // trim silence at the end
        while out.len() > 1 && out.last().is_some_and(|v| v.abs() < 1e-4) {
            out.pop();
        }
        out
    }
}

const PENTA: [i32; 5] = [0, 2, 4, 7, 9];
fn note(step: i32, base: f32) -> f32 {
    let oct = step.div_euclid(5);
    base * 2f32.powf((oct * 12 + PENTA[step.rem_euclid(5) as usize]) as f32 / 12.0)
}

fn place(s: &mut Synth, t: f32) {
    s.noise(t, Noise { filt: Filt::Low, freq: 1400.0, q: 0.6, dur: 0.07, gain: 0.5, ..Default::default() });
    s.noise(t, Noise { freq: 3200.0, q: 1.0, dur: 0.025, gain: 0.15, ..Default::default() });
    s.tone(t, Tone { freq: 150.0, dur: 0.06, gain: 0.08, wet: false, ..Default::default() });
}

pub fn render(fx: Sfx) -> Vec<f32> {
    let mut s = Synth::new(0x9e37_79b9 ^ (format!("{fx:?}").len() as u32 * 7919));
    let t = 0.0;
    match fx {
        Sfx::Flip => {
            let f = s.rng.range(2600.0, 3400.0);
            s.noise(t, Noise { freq: f, q: 0.8, dur: 0.06, gain: 0.35, ..Default::default() });
            s.noise(t + 0.012, Noise { freq: 5200.0, q: 1.2, dur: 0.03, gain: 0.12, ..Default::default() });
        }
        Sfx::Pick => s.noise(t, Noise { freq: 4200.0, q: 1.5, dur: 0.035, gain: 0.16, ..Default::default() }),
        Sfx::Place => place(&mut s, t),
        Sfx::Slide => s.noise(t, Noise { freq: 1800.0, q: 0.7, dur: 0.14, gain: 0.22, attack: 0.03, sweep: 2.2, ..Default::default() }),
        Sfx::Deal => {
            for i in 0..28 {
                let dt = s.rng.range(0.0, 0.006);
                let f = s.rng.range(2400.0, 3600.0);
                s.noise(t + i as f32 * 0.034 + dt, Noise { freq: f, q: 0.9, dur: 0.045, gain: 0.22, ..Default::default() });
            }
        }
        Sfx::Shuffle => {
            for i in 0..36 {
                let p = i as f32 / 36.0;
                let dt = s.rng.range(0.0, 0.01);
                s.noise(t + p * 0.7 + dt, Noise { freq: 2000.0 + p * 2500.0, q: 1.1, dur: 0.03, gain: 0.08 + 0.18 * (p * std::f32::consts::PI).sin(), ..Default::default() });
            }
            s.noise(t + 0.72, Noise { filt: Filt::Low, freq: 900.0, dur: 0.12, gain: 0.4, ..Default::default() });
        }
        Sfx::Foundation(n) => {
            place(&mut s, t);
            s.bell(t + 0.02, note((n as i32).min(14), 659.25), 0.07, 0.8);
        }
        Sfx::Pair(n) => {
            s.noise(t, Noise { freq: 3000.0, dur: 0.05, gain: 0.25, ..Default::default() });
            s.bell(t + 0.01, note(n as i32, 587.33), 0.08, 0.7);
            s.bell(t + 0.08, note(n as i32 + 2, 587.33), 0.07, 0.8);
        }
        Sfx::Streak(n) => {
            s.noise(t, Noise { freq: 3200.0, dur: 0.05, gain: 0.25, ..Default::default() });
            s.bell(t + 0.01, note((n as i32 - 1).min(18), 440.0), 0.085, 0.9);
        }
        Sfx::Select => {
            s.tone(t, Tone { freq: 1046.5, dur: 0.12, gain: 0.06, wave: Wave::Tri, ..Default::default() });
            s.noise(t, Noise { freq: 4500.0, dur: 0.02, gain: 0.08, ..Default::default() });
        }
        Sfx::Invalid => {
            s.tone(t, Tone { freq: 233.0, dur: 0.12, gain: 0.09, wave: Wave::Tri, wet: false, ..Default::default() });
            s.tone(t + 0.09, Tone { freq: 196.0, dur: 0.16, gain: 0.08, wave: Wave::Tri, wet: false, ..Default::default() });
        }
        Sfx::Undo => s.noise(t, Noise { freq: 900.0, q: 0.8, dur: 0.16, gain: 0.25, attack: 0.04, sweep: 3.5, ..Default::default() }),
        Sfx::Hint => {
            s.bell(t, 1318.5, 0.05, 0.6);
            s.bell(t + 0.1, 1760.0, 0.04, 0.6);
        }
        Sfx::Button => {
            s.tone(t, Tone { freq: 1600.0, dur: 0.035, gain: 0.04, wet: false, ..Default::default() });
            s.noise(t, Noise { freq: 6000.0, dur: 0.015, gain: 0.05, ..Default::default() });
        }
        Sfx::Peak => {
            for (i, st) in [0, 2, 4, 5].iter().enumerate() {
                s.bell(t + i as f32 * 0.07, note(st + 5, 523.25), 0.07, 1.0);
            }
        }
        Sfx::Achievement => {
            for (i, f) in [783.99, 1046.5, 1318.5, 1567.98].iter().enumerate() {
                s.bell(t + i as f32 * 0.09, *f, 0.08, 1.3);
            }
            s.noise(t + 0.3, Noise { freq: 8000.0, q: 0.5, dur: 0.6, gain: 0.05, attack: 0.15, ..Default::default() });
        }
        Sfx::Win => {
            for (i, f) in [523.25, 659.25, 783.99, 1046.5, 1318.5, 1567.98, 2093.0].iter().enumerate() {
                s.bell(t + i as f32 * 0.085, *f, 0.09, 1.6);
            }
            for f in [261.63, 329.63, 392.0, 523.25] {
                s.tone(t + 0.55, Tone { freq: f, dur: 2.2, gain: 0.05, wave: Wave::Tri, attack: 0.25, ..Default::default() });
                s.tone(t + 0.55, Tone { freq: f, dur: 2.2, gain: 0.03, attack: 0.3, detune: 7.0, ..Default::default() });
            }
            s.noise(t + 0.5, Noise { freq: 9000.0, q: 0.4, dur: 1.4, gain: 0.04, attack: 0.4, ..Default::default() });
        }
        Sfx::Lose => {
            for (i, f) in [392.0, 349.23, 311.13].iter().enumerate() {
                s.tone(t + i as f32 * 0.16, Tone { freq: *f, dur: 0.5, gain: 0.07, wave: Wave::Tri, ..Default::default() });
            }
        }
    }
    s.finish()
}

/// 16-bit mono RIFF/WAVE bytes.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for v in samples {
        b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
    }
    b
}

/// Renders every effect (on a worker thread; it takes a moment in debug builds).
pub fn render_all() -> HashMap<Sfx, Vec<u8>> {
    Sfx::all().into_iter().map(|f| (f, wav(&render(f)))).collect()
}
