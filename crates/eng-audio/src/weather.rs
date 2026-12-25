//! Wind and rain as endless sound, made while it plays.

use crate::synth::{LowPass, random};
use crate::{Weather, bank::WeatherSounds};
use kira::sound::{Sound, SoundData};
use kira::{Frame, info::Info};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// What the weather should sound like now. The simulation writes it, the sound follows it smoothly.
#[derive(Debug, Default)]
pub struct Controls {
    wind_level: AtomicU32,
    wind_hz: AtomicU32,
    rain_level: AtomicU32,
    rain_hz: AtomicU32,
}

/// Follows the controls within about this many seconds.
const FOLLOW: f64 = 0.1;
/// Average level of noise after its filters, to undo.
const WIND_SIZE: f64 = 0.0965;
const RAIN_SIZE: f64 = 0.478;

impl Controls {
    /// `covered` is the share of the sky that is hidden.
    pub fn set(&self, weather: &Weather, covered: f64, bank: &WeatherSounds, wall_db: f64, wall_hz: f64) {
        let level = |db: f64| 10f64.powf(db / 20.0);
        let put = |to: &AtomicU32, value: f64| to.store((value as f32).to_bits(), Relaxed);
        let indoors = level(-wall_db * covered);
        // Sound from wind blowing past things grows with the 6th power of its speed: N. Curle (1955), "The influence
        // of solid boundaries upon aerodynamic sound". Its pitch grows with the speed itself: V. Strouhal (1878).
        let wind = weather.wind.max(0.0);
        put(&self.wind_level, level(bank.wind_db) * (wind / 10.0).powi(3).min(30.0) * indoors);
        put(&self.wind_hz, (45.0 * wind).clamp(40.0, 2500.0));
        // Each drop adds its own energy, so power grows with their number.
        let rain = weather.rain_mm_h.max(0.0);
        put(&self.rain_level, level(bank.rain_db) * (rain / 10.0).sqrt() * indoors);
        put(&self.rain_hz, 9000.0 * (wall_hz.min(9000.0) / 9000.0).powf(covered));
    }
}

/// Hand this to Kira to start the sound.
pub struct WeatherSound(pub Arc<Controls>);

impl SoundData for WeatherSound {
    type Error = Infallible;
    type Handle = ();
    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Infallible> {
        Ok((
            Box::new(Endless { controls: self.0, now: [0.0, 40.0, 0.0, 9000.0], count: 0, ears: Default::default() }),
            (),
        ))
    }
}

struct Endless {
    controls: Arc<Controls>,
    /// Wind level and tone, rain level and tone, on their way to the controls.
    now: [f64; 4],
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

impl Sound for Endless {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let goal =
            [&self.controls.wind_level, &self.controls.wind_hz, &self.controls.rain_level, &self.controls.rain_hz]
                .map(|c| f64::from(f32::from_bits(c.load(Relaxed))));
        let follow = 1.0 - (-dt / FOLLOW).exp();
        for frame in out {
            for (now, goal) in self.now.iter_mut().zip(goal) {
                *now += (goal - *now) * follow;
            }
            let [wind, wind_hz, rain, rain_hz] = self.now;
            let n = self.count;
            self.count += 1;
            // Both ears share half of the noise, so it seems to be all around instead of inside the head.
            let shared = [random(11, n), random(12, n)];
            let mut ear = |i: usize| {
                let own = [random(13 + i as u64, n), random(15 + i as u64, n)];
                let ear = &mut self.ears[i];
                let rush = ear.wind.next(shared[0] + own[0], wind_hz);
                let rush = rush - ear.rumble.next(rush, wind_hz / 8.0);
                let hiss = ear.rain.next(shared[1] + own[1], rain_hz);
                let hiss = hiss - ear.body.next(hiss, 400.0);
                // Narrower noise is weaker by the square root of its width.
                let even = (400.0 / wind_hz.max(1.0)).sqrt();
                (wind * rush * even / WIND_SIZE + rain * hiss / RAIN_SIZE) as f32
            };
            *frame = Frame::new(ear(0), ear(1));
        }
    }

    fn finished(&self) -> bool {
        false
    }
}
