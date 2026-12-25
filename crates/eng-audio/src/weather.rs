//! Wind and rain as endless sound, made while it plays.

use crate::synth::{LowPass, random};
use crate::{Weather, bank::Bank};

/// What the weather should sound like.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    wind: f64,
    wind_hz: f64,
    rain: f64,
    rain_hz: f64,
}

impl Default for Mood {
    fn default() -> Self {
        Self { wind: 0.0, wind_hz: 40.0, rain: 0.0, rain_hz: RAIN_HZ }
    }
}

/// Follows changes within about this many seconds.
const FOLLOW: f64 = 0.1;
const RAIN_HZ: f64 = 9000.0;
/// Rain doesn't get louder than this, mm per hour. Cloudbursts reach it for minutes.
const HEAVIEST_RAIN: f64 = 300.0;
/// Average level of the noise after its filters, to undo.
const WIND_SIZE: f64 = 0.0965;
const RAIN_SIZE: f64 = 0.478;

impl Mood {
    /// `covered` is the share of the sky that is hidden.
    pub fn of(weather: &Weather, covered: f64, bank: &Bank) -> Self {
        let level = |db: f64| 10f64.powf(db / 20.0);
        let indoors = level(-bank.walls.quieter_db * covered);
        // Sound from wind blowing past things grows with the 6th power of its speed: N. Curle (1955), "The influence
        // of solid boundaries upon aerodynamic sound". Its pitch grows with the speed itself: V. Strouhal (1878).
        let wind = if weather.wind.is_finite() { weather.wind.max(0.0) } else { 0.0 };
        // Each drop adds its own energy, so power grows with their number.
        let rain = if weather.rain_mm_h.is_finite() { weather.rain_mm_h.clamp(0.0, HEAVIEST_RAIN) } else { 0.0 };
        Self {
            wind: level(bank.weather.wind_db) * (wind / 10.0).powi(3).min(30.0) * indoors,
            wind_hz: (45.0 * wind).clamp(40.0, 2500.0),
            rain: level(bank.weather.rain_db) * (rain / 10.0).sqrt() * indoors,
            rain_hz: RAIN_HZ * (bank.walls.cutoff_hz.min(RAIN_HZ) / RAIN_HZ).powf(covered),
        }
    }
}

#[derive(Default)]
pub struct Endless {
    pub goal: Mood,
    now: Mood,
    count: u64,
    ears: [Ear; 2],
}

#[derive(Default)]
struct Ear {
    wind: LowPass,
    rumble: LowPass,
    rain: LowPass,
    body: LowPass,
}

impl Endless {
    pub fn add(&mut self, out: &mut [[f64; 2]], dt: f64) {
        const SILENT: f64 = 1e-6;
        if [self.goal.wind, self.goal.rain, self.now.wind, self.now.rain].iter().all(|level| *level < SILENT) {
            self.now = self.goal;
            return;
        }
        let follow = 1.0 - (-dt / FOLLOW).exp();
        // Tones change slowly enough to work them out once for each call.
        let shares =
            [self.now.wind_hz, self.now.wind_hz / 8.0, self.now.rain_hz, 400.0].map(|hz| LowPass::share(hz, dt));
        // Narrower noise is weaker by the square root of its width.
        let even = (400.0 / self.now.wind_hz).sqrt();
        let Mood { wind, wind_hz, rain, rain_hz } = self.goal;
        for frame in out {
            self.now.wind += (wind - self.now.wind) * follow;
            self.now.wind_hz += (wind_hz - self.now.wind_hz) * follow;
            self.now.rain += (rain - self.now.rain) * follow;
            self.now.rain_hz += (rain_hz - self.now.rain_hz) * follow;
            let n = self.count;
            self.count += 1;
            // Both ears share half of the noise, so it seems to be all around instead of inside the head.
            let shared = [random(11, n), random(12, n)];
            for (i, (out, ear)) in frame.iter_mut().zip(&mut self.ears).enumerate() {
                let own = [random(13 + i as u64, n), random(15 + i as u64, n)];
                let rush = ear.wind.follow(shared[0] + own[0], shares[0]);
                let rush = rush - ear.rumble.follow(rush, shares[1]);
                let hiss = ear.rain.follow(shared[1] + own[1], shares[2]);
                let hiss = hiss - ear.body.follow(hiss, shares[3]);
                *out += self.now.wind * rush * even / WIND_SIZE + self.now.rain * hiss / RAIN_SIZE;
            }
        }
    }
}
