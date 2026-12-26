//! Makes sounds from recipes, and reads them from files. Every sound ends up with a peak of 1.

use crate::bank::{Recipe, Samples, Slips};
use crate::{AudioError, RATE, mixer::Sample};
use std::f64::consts::TAU;
use std::path::Path;

/// Mixes bits, so that neighbouring numbers give unrelated results.
pub fn mix(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// The `n`th number from -1 to 1 that belongs to `seed`.
pub fn random(seed: u64, n: u64) -> f64 {
    let bits = mix(seed.wrapping_add(n.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
    (bits >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// Lets low tones through: two first-order filters in a row, 12 dB per octave.
#[derive(Clone, Copy, Debug, Default)]
pub struct LowPass([f64; 2]);

impl LowPass {
    /// How far the filter follows its input in one sample of `dt` seconds.
    pub fn share(hz: f64, dt: f64) -> f64 {
        1.0 - (-TAU * hz * dt).exp()
    }

    pub fn next(&mut self, input: f64, hz: f64) -> f64 {
        self.follow(input, Self::share(hz, 1.0 / f64::from(RATE)))
    }

    pub fn follow(&mut self, input: f64, share: f64) -> f64 {
        self.0[0] += (input - self.0[0]) * share;
        self.0[1] += (self.0[0] - self.0[1]) * share;
        self.0[1]
    }
}

/// One mono sample per variant, at [`RATE`]. The variants of a recipe differ by a few percent in tone and fading.
pub fn samples(name: &str, samples: &Samples) -> Result<Vec<Sample>, AudioError> {
    match samples {
        Samples::Files(files) => files.iter().map(|file| read(file)).collect(),
        Samples::Made { recipe, variants } => {
            let seed = name.bytes().fold(0, |h, b| mix(h ^ u64::from(b)));
            Ok((0..*variants).map(|v| make(recipe, seed.wrapping_add(v.into()))).collect())
        }
    }
}

fn make(recipe: &Recipe, seed: u64) -> Sample {
    let length = (recipe.seconds * f64::from(RATE)) as usize;
    let mut sound = vec![0.0; length];
    let fading = |fade: f64| -(1000f64.ln()) / fade; // 60 dB
    for (i, mode) in recipe.modes.iter().enumerate() {
        let vary = |n: u64, by: f64| 1.0 + by * random(seed, i as u64 * 3 + n);
        let (hz, fade, level) = (mode.hz * vary(0, 0.03), mode.fade * vary(1, 0.2), mode.level * vary(2, 0.3));
        for (n, out) in sound.iter_mut().enumerate() {
            let t = n as f64 / f64::from(RATE);
            *out += level * (TAU * hz * t).sin() * (fading(fade) * t).exp();
        }
    }
    for (i, noise) in recipe.noise.iter().enumerate() {
        let (mut high, mut low) = (LowPass::default(), LowPass::default());
        let seed = mix(seed ^ (i as u64 + 1));
        let raw: Vec<f64> = (0..length)
            .map(|n| {
                let band = high.next(random(seed, n as u64), noise.high_hz);
                band - low.next(band, noise.low_hz)
            })
            .collect();
        // The same loudness however narrow the band.
        let size = (raw.iter().map(|v| v * v).sum::<f64>() / length as f64).sqrt().max(1e-12);
        for (n, (out, raw)) in sound.iter_mut().zip(raw).enumerate() {
            let t = n as f64 / f64::from(RATE);
            *out += noise.level * raw / size * (fading(noise.fade) * t).exp();
        }
    }
    if let Some(slips) = recipe.slips {
        sound = strike_again(&sound, slips, recipe.seconds, seed);
    }
    fade_out(&mut sound, length / 10);
    normalised(RATE, sound)
}

/// One strike becomes a row of them.
fn strike_again(strike: &[f64], slips: Slips, seconds: f64, seed: u64) -> Vec<f64> {
    let mut sound = vec![0.0; strike.len()];
    // What is 60 dB softer than the loudest isn't worth adding up again.
    let peak = strike.iter().fold(0.0f64, |p, v| p.max(v.abs()));
    let length = strike.iter().rposition(|v| v.abs() > peak / 1000.0).map_or(0, |last| last + 1);
    let (from, to) = slips.per_second;
    let (mut at, mut n) = (0.0, 0);
    while at < seconds {
        let share = at / seconds;
        let [time, level] = [0, 1].map(|i| slips.uneven * random(mix(seed ^ 0x51f), 2 * n + i));
        // Swells quickly and dies away slowly.
        let swell = (std::f64::consts::PI * share.sqrt()).sin();
        let first = (at * f64::from(RATE)) as usize;
        for (out, value) in sound[first..].iter_mut().zip(&strike[..length]) {
            *out += value * swell * (1.0 + level);
        }
        at += (1.0 + 0.9 * time) / (from + (to - from) * share);
        n += 1;
    }
    sound
}

/// Ends in silence instead of a click.
fn fade_out(sound: &mut [f64], tail: usize) {
    let tail = tail.clamp(1, sound.len().max(1));
    for (n, out) in sound.iter_mut().rev().take(tail).enumerate() {
        *out *= n as f64 / tail as f64;
    }
}

/// Brings a recording with more than [`RATE`] values per second down to that. Its tones above what [`RATE`] can hold
/// are taken out first, or they would come back as wrong, lower ones. Windowed sinc.
fn slow_down(rate: u32, sound: &[f64]) -> Vec<f64> {
    const LOBES: f64 = 24.0;
    let ratio = f64::from(rate) / f64::from(RATE);
    // A little below half of RATE, because the filter needs room to fall.
    let cutoff = 0.92 / ratio;
    let reach = LOBES / cutoff;
    let length = (sound.len() as f64 / ratio) as usize;
    let value = |n: usize| {
        let middle = n as f64 * ratio;
        let first = (middle - reach).ceil().max(0.0) as usize;
        let last = ((middle + reach) as usize).min(sound.len() - 1);
        let part = |i: usize| {
            let x = i as f64 - middle;
            let angle = std::f64::consts::PI * x * cutoff;
            let sinc = if angle.abs() < 1e-9 { 1.0 } else { angle.sin() / angle };
            let window = 0.5 + 0.5 * (std::f64::consts::PI * x / reach).cos();
            sound[i] * sinc * window * cutoff
        };
        (first..=last).map(part).sum()
    };
    (0..length.max(1)).map(value).collect()
}

fn normalised(rate: u32, sound: Vec<f64>) -> Sample {
    let peak = sound.iter().fold(0.0f64, |p, v| p.max(v.abs())).max(1e-12);
    Sample::new(rate, sound.into_iter().map(|v| (v / peak) as f32).collect())
}

fn read(path: &Path) -> Result<Sample, AudioError> {
    let problem = |message: String| AudioError::Invalid(format!("{}: {message}", path.display()));
    let mut file = hound::WavReader::open(path).map_err(|e| problem(e.to_string()))?;
    let spec = file.spec();
    let values: Result<Vec<f64>, _> = match spec.sample_format {
        hound::SampleFormat::Float => file.samples::<f32>().map(|v| v.map(f64::from)).collect(),
        hound::SampleFormat::Int => file.samples::<i32>().map(|v| v.map(f64::from)).collect(),
    };
    let values = values.map_err(|e| problem(e.to_string()))?;
    if values.is_empty() || spec.sample_rate == 0 || !values.iter().all(|v| v.is_finite()) {
        return Err(problem("holds no usable sound".into()));
    }
    let channels = usize::from(spec.channels.max(1));
    let mut sound: Vec<f64> = values.chunks(channels).map(|c| c.iter().sum()).collect();
    let mut rate = spec.sample_rate;
    if rate > RATE {
        (rate, sound) = (RATE, slow_down(rate, &sound));
    }
    fade_out(&mut sound, (f64::from(rate) * 0.002) as usize);
    Ok(normalised(rate, sound))
}
