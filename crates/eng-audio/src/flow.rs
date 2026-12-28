//! Steady sounds with a place, such as water along a wall or wind in a rope. Made while they play, so they never repeat.

use crate::bank::FlowSound;
use crate::mixer::Reach;
use crate::synth::{LowPass, mix, random};
use eng_core::DT;
use std::f64::consts::TAU;

/// The most flows that play at once.
pub const FLOWS: usize = 16;
/// Places for them. Twice as many, so that all can change at once while the old ones fade.
pub const PLACES: usize = 2 * FLOWS;
/// Follows changes within about this many seconds.
const FOLLOW: f64 = 0.05;
/// Below this level nobody hears it.
const SILENT: f64 = 1e-6;

/// What a flow should sound like in the next simulation step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Course {
    /// Never used twice. A new one starts from silence, with noise of its own.
    pub serial: u64,
    pub reach: Reach,
    pub low_hz: f64,
    pub high_hz: f64,
    pub flutter: f64,
    pub flutter_seconds: f64,
}

impl Course {
    /// `speed` in m/s. The level is left to whoever knows where it is.
    pub fn of(sound: &FlowSound, speed: f64) -> Self {
        // At most as high as the highest tones can go, or a storm would squeeze them all into one.
        let pitch = (speed / sound.at_mps).max(1e-3).powf(sound.pitch_power).min(15_000.0 / sound.high_hz);
        let [low_hz, high_hz] = [sound.low_hz, sound.high_hz].map(|hz| (hz * pitch).max(10.0));
        Self { low_hz, high_hz, flutter: sound.flutter, flutter_seconds: sound.flutter_seconds, ..Self::default() }
    }
}

/// Average level of noise from -1 to 1 after both filters.
fn size(low_hz: f64, high_hz: f64, dt: f64) -> f64 {
    // What a filter does to a tone, as a complex number.
    let filter = |cutoff: f64, hz: f64| {
        let share = LowPass::share(cutoff, dt);
        let (sin, cos) = (TAU * hz * dt).sin_cos();
        let (re, im) = (1.0 - (1.0 - share) * cos, (1.0 - share) * sin);
        let (re, im) = (share * re / (re * re + im * im), -share * im / (re * re + im * im));
        (re * re - im * im, 2.0 * re * im)
    };
    const PARTS: i32 = 60;
    let top = 0.5 / dt;
    let bottom = 5.0f64;
    let step = (top / bottom).ln() / f64::from(PARTS);
    let part = |i: i32| {
        let hz = bottom * ((f64::from(i) + 0.5) * step).exp();
        let ((a, b), (c, d)) = (filter(high_hz, hz), filter(low_hz, hz));
        (a * a + b * b) * ((1.0 - c).powi(2) + d * d) * hz * step / top
    };
    // Even noise from -1 to 1 has a power of a third.
    ((0..PARTS).map(part).sum::<f64>() / 3.0).sqrt()
}

/// One flow being played.
#[derive(Default)]
pub struct Stream {
    pub goal: Course,
    serial: u64,
    ears: [f64; 2],
    /// Tones of the filters, Hz: high, low, muffling.
    hz: [f64; 3],
    even: f64,
    high: LowPass,
    low: LowPass,
    muffle: LowPass,
    count: u64,
    /// How far it is between two values of the flutter.
    flutter: f64,
    turn: u64,
}

impl Stream {
    pub fn add(&mut self, out: &mut [[f64; 2]], dt: f64) {
        let goal = self.goal;
        if self.serial != goal.serial {
            *self = Self { goal, serial: goal.serial, ..Self::default() };
        }
        if self.ears.iter().chain(&goal.reach.ears).all(|level| *level < SILENT) {
            self.ears = [0.0; 2];
            return;
        }
        let wanted = [goal.high_hz, goal.low_hz, goal.reach.cutoff_hz];
        if self.count == 0 {
            self.hz = wanted;
            self.even = 1.0 / size(goal.low_hz, goal.high_hz, dt);
        }
        // The filters, and what undoes the level they take away, at the beginning and end of this stretch. They have to
        // move together, or the noise bursts out while its tones change.
        let set = |hz: [f64; 3]| {
            let [high, low, muffle] = hz.map(|hz| LowPass::share(hz, dt));
            [high, low, muffle, 1.0 / size(hz[1], hz[0], dt)]
        };
        let mut now = set(self.hz);
        now[3] = self.even;
        let stretch = 1.0 - (-dt * out.len() as f64 / FOLLOW).exp();
        for (hz, wanted) in self.hz.iter_mut().zip(wanted) {
            *hz *= (wanted / *hz).powf(stretch);
        }
        let mut end = set(self.hz);
        // A filter that turns low still holds the strong noise of before, and forgets it as slowly as its tones are low.
        end[3] = end[3].min(self.even * (0.3 * TAU * self.hz[1] * dt * out.len() as f64).exp());
        self.even = end[3];
        let each: [f64; 4] = std::array::from_fn(|i| (end[i] - now[i]) / out.len() as f64);
        let follow = 1.0 - (-dt / FOLLOW).exp();
        let seed = mix(self.serial);
        for frame in out {
            for (now, each) in now.iter_mut().zip(each) {
                *now += each;
            }
            let [high, low, muffle, even] = now;
            for (now, goal) in self.ears.iter_mut().zip(goal.reach.ears) {
                *now += (goal - *now) * follow;
            }
            self.flutter += dt / goal.flutter_seconds;
            if self.flutter >= 1.0 {
                (self.flutter, self.turn) = (self.flutter.fract(), self.turn + 1);
            }
            let [from, to] = [self.turn, self.turn + 1].map(|n| random(seed ^ 1, n));
            let smooth = self.flutter * self.flutter * (3.0 - 2.0 * self.flutter);
            let swell = (1.0 + goal.flutter * (from + (to - from) * smooth)).max(0.0);
            let band = self.high.follow(random(seed, self.count), high);
            let band = band - self.low.follow(band, low);
            let value = self.muffle.follow(band, muffle) * even * swell;
            self.count += 1;
            for (out, ear) in frame.iter_mut().zip(self.ears) {
                *out += value * ear;
            }
        }
    }
}

/// Steps after which a flow that ended is 60 dB softer, and its place is free. It fades on if nobody takes it.
pub const FADED: u32 = (7.0 * FOLLOW / DT) as u32;
