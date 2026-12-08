//! Original synthesised sound effects: card-on-felt foley (paper snaps, felt
//! thuds, riffles) plus celesta-like chimes in a soft hall. Every effect is
//! rendered once at start-up into a WAV in memory.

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
    rng: Rng,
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
        Synth { dry: vec![], wet: vec![], rng: Rng(seed | 1) }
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

    /// The edge of a card meeting the table: a crisp click and a papery burst.
    fn snap(&mut self, t: f32, bright: f32, gain: f32) {
        let b = bright * self.rng.range(0.9, 1.12);
        self.noise(t, Noise { filt: Filt::High, freq: 3800.0 * b, q: 0.7, dur: 0.007, gain: gain * 0.7, attack: 0.0004, ..Default::default() });
        self.noise(t + 0.0008, Noise { freq: 2100.0 * b, q: 0.65, dur: 0.05, gain, attack: 0.0008, ..Default::default() });
        self.noise(t + 0.0008, Noise { freq: 5200.0 * b, q: 1.1, dur: 0.022, gain: gain * 0.3, attack: 0.0006, ..Default::default() });
    }

    /// A card landing on felt: a muffled body with a little low weight.
    fn thud(&mut self, t: f32, gain: f32) {
        self.noise(t, Noise { filt: Filt::Low, freq: 700.0, q: 0.7, dur: 0.075, gain, attack: 0.0015, ..Default::default() });
        self.tone(t, Tone { freq: 135.0, dur: 0.07, gain: gain * 0.22, attack: 0.002, wet: false, glide: 0.7, ..Default::default() });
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

fn place(s: &mut Synth, t: f32) {
    s.snap(t, 0.9, 0.26);
    s.thud(t + 0.001, 0.42);
}

pub fn render(fx: Sfx) -> Vec<f32> {
    let mut s = Synth::new(0x9e37_79b9 ^ (format!("{fx:?}").len() as u32 * 7919));
    let t = 0.0;
    match fx {
        Sfx::Flip => {
            // lifted by the corner, turned, laid down
            s.noise(t, Noise { freq: 1600.0, q: 0.6, dur: 0.05, gain: 0.08, attack: 0.02, sweep: 2.0, ..Default::default() });
            s.snap(t + 0.04, 1.15, 0.3);
            s.thud(t + 0.041, 0.2);
        }
        Sfx::Pick => {
            s.snap(t, 1.3, 0.11);
            s.noise(t + 0.004, Noise { freq: 2600.0, q: 0.6, dur: 0.05, gain: 0.06, attack: 0.012, sweep: 1.6, ..Default::default() });
        }
        Sfx::Place => place(&mut s, t),
        Sfx::Slide => {
            // felt friction that brightens as the card speeds up, then it settles
            s.noise(t, Noise { freq: 1100.0, q: 0.55, dur: 0.15, gain: 0.2, attack: 0.05, sweep: 2.4, ..Default::default() });
            s.noise(t, Noise { filt: Filt::High, freq: 5000.0, q: 0.7, dur: 0.12, gain: 0.04, attack: 0.05, ..Default::default() });
            s.snap(t + 0.13, 0.85, 0.12);
            s.thud(t + 0.131, 0.2);
        }
        Sfx::Deal => {
            for i in 0..28 {
                let dt = s.rng.range(0.0, 0.006);
                let b = s.rng.range(0.85, 1.2);
                let at = t + i as f32 * 0.034 + dt;
                s.snap(at, b, 0.15);
                s.thud(at + 0.001, 0.12);
            }
        }
        Sfx::Shuffle => {
            // a riffle: the two halves fall together, quickening as they go
            for i in 0..52 {
                let p = i as f32 / 52.0;
                let at = t + 0.62 * p.powf(0.85) + s.rng.range(0.0, 0.004);
                let g = 0.05 + 0.1 * (p * std::f32::consts::PI).sin();
                let b = s.rng.range(0.9, 1.3) + p * 0.3;
                s.snap(at, b, g);
            }
            s.noise(t, Noise { freq: 2400.0, q: 0.5, dur: 0.62, gain: 0.05, attack: 0.25, ..Default::default() });
            // the bridge, then the deck is squared up
            s.noise(t + 0.64, Noise { freq: 1500.0, q: 0.55, dur: 0.16, gain: 0.16, attack: 0.03, sweep: 0.5, ..Default::default() });
            s.thud(t + 0.8, 0.38);
            s.thud(t + 0.9, 0.24);
        }
        Sfx::Foundation(n) => {
            place(&mut s, t);
            s.bell(t + 0.02, note((n as i32).min(14), 659.25), 0.07, 0.9);
        }
        Sfx::Pair(n) => {
            s.snap(t, 1.1, 0.2);
            s.bell(t + 0.01, note(n as i32, 587.33), 0.075, 0.8);
            s.bell(t + 0.08, note(n as i32 + 2, 587.33), 0.065, 0.9);
        }
        Sfx::Streak(n) => {
            s.snap(t, 1.1, 0.2);
            s.thud(t + 0.001, 0.12);
            s.bell(t + 0.01, note((n as i32 - 1).min(18), 440.0), 0.11, 1.1);
        }
        Sfx::Select => {
            s.bell(t, 1318.5, 0.035, 0.25);
            s.noise(t, Noise { filt: Filt::High, freq: 5000.0, dur: 0.008, gain: 0.05, attack: 0.0005, ..Default::default() });
        }
        Sfx::Invalid => {
            // a soft, muted double knock
            for (i, f) in [233.0f32, 196.0].iter().enumerate() {
                let at = t + i as f32 * 0.09;
                s.tone(at, Tone { freq: *f, dur: 0.13, gain: 0.085, wave: Wave::Tri, wet: false, attack: 0.003, glide: 0.92, ..Default::default() });
                s.noise(at, Noise { filt: Filt::Low, freq: 500.0, dur: 0.05, gain: 0.12, attack: 0.001, ..Default::default() });
            }
        }
        Sfx::Undo => {
            // a reversed swish that settles with a light tap
            s.noise(t, Noise { freq: 700.0, q: 0.6, dur: 0.16, gain: 0.2, attack: 0.11, sweep: 3.5, ..Default::default() });
            s.snap(t + 0.14, 1.0, 0.09);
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
        Sfx::Lose => {
            for (i, f) in [392.0, 349.23, 311.13].iter().enumerate() {
                s.bell(t + i as f32 * 0.17, *f, 0.06, 0.9);
            }
            pad(&mut s, t + 0.35, &[155.56, 196.0, 233.08], 1.3, 0.025);
        }
    }
    s.finish()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every effect renders quickly, is not silent, never clips and ends quietly.
    #[test]
    fn effects_are_clean() {
        let t0 = std::time::Instant::now();
        for fx in Sfx::all() {
            let v = render(fx);
            assert!(!v.is_empty(), "{fx:?} is empty");
            let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.01, "{fx:?} is silent ({peak})");
            assert!(peak <= 1.0, "{fx:?} clips ({peak})");
            assert!(v.last().unwrap().abs() < 1e-3, "{fx:?} ends with a click");
            assert!(v.len() < RATE as usize * 6, "{fx:?} is too long");
        }
        assert!(t0.elapsed().as_secs_f32() < 20.0, "rendering took {:?}", t0.elapsed());
    }

    /// Writes every effect as a WAV into $SFX_OUT for listening.
    #[test]
    #[ignore]
    fn export_sfx() {
        let dir = std::env::var("SFX_OUT").expect("SFX_OUT");
        for fx in Sfx::all() {
            std::fs::write(format!("{dir}/{fx:?}.wav"), wav(&render(fx))).unwrap();
        }
    }
}
