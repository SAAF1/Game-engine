//! A sea made from a wind: published spectra, cut into waves that never repeat.
//!
//! Everything here only uses `+ - * /`, square roots and `libm`, never the system's own math functions,
//! which round differently on each system. So a seed gives the same waves everywhere.

use crate::{OceanError, SwellTrain, Wave, WindSea};
use eng_core::GRAVITY;
use std::f64::consts::{PI, TAU};

/// Waves at least this long, in metres, move ships and the drawn surface. Shorter ones only tilt the light.
pub const SHORTEST_FELT: f64 = 10.0;
const WIND_WAVES: usize = 96;
const SWELL_WAVES: usize = 16;
/// Peak enhancement: how sharply energy gathers around the main wave length. Hasselmann et al. (1973) for
/// wind, Goda (1983) measured 8 to 9 for swell that had crossed an ocean.
const WIND_GAMMA: f64 = 3.3;
const SWELL_GAMMA: f64 = 8.0;
/// Spread of swell in the terms of [`spread`]. As wide as Goda's `s_max` = 75, about 9 degrees, which like
/// [`SWELL_GAMMA`] is for swell that has come a long way.
const SWELL_BETA: f64 = 5.6;
/// Swell's narrow peak holds more energy than the wind's. This much of it holds as much, where [`longest`] counts.
const SAME_HEIGHT: f64 = 0.596_056_304_566;
/// JONSWAP waves stop growing where they reach the fully developed sea of Pierson and Moskowitz (1964):
/// 22 * X^(-1/3) = 0.855, with X = g * fetch / speed².
const LONGEST_FETCH: f64 = 17_036.0;
/// Largest variance of the squeeze that keeps folding 7 standard deviations away.
pub(crate) const SAFE_SQUEEZE: f64 = 1.0 / 49.0;

impl WindSea {
    pub(crate) fn validate(&self) -> Result<(), OceanError> {
        let invalid = |message: String| Err(OceanError::Invalid(message));
        let Self { wind_speed_10m: speed, heading_deg, fetch, sharpness, rows, seed: _, ref swell } = *self;
        let trains = swell.iter().flat_map(|s| [s.height, s.period, s.heading_deg]);
        if ![speed, heading_deg, fetch, sharpness, rows].into_iter().chain(trains).all(f64::is_finite) {
            return invalid("wind: every value must be a finite number".into());
        }
        if !(1.0..=40.0).contains(&speed) {
            return invalid(format!(
                "wind: wind_speed_10m must be from 1 to 40 m/s, not {speed}. For a calm, leave `wind` out"
            ));
        }
        let longest = LONGEST_FETCH * speed * speed / GRAVITY;
        if !(1000.0..=longest).contains(&fetch) {
            return invalid(format!(
                "wind: at {speed} m/s fetch must be from 1000 to {longest:.0} m, where waves stop growing, not {fetch}"
            ));
        }
        if swell.iter().map(|s| s.heading_deg).chain([heading_deg]).any(|h| !(-360.0..=360.0).contains(&h)) {
            return invalid("wind: every heading_deg must be from -360 to 360".into());
        }
        if !(0.0..=1.0).contains(&sharpness) {
            return invalid(format!("wind: sharpness must be from 0 to 1, not {sharpness}"));
        }
        if !(0.0..=1.0).contains(&rows) {
            return invalid(format!("wind: rows must be from 0 to 1, not {rows}"));
        }
        if swell.len() > 2 {
            return invalid(format!("wind: at most 2 swells, not {}", swell.len()));
        }
        for (i, SwellTrain { height, period, .. }) in swell.iter().enumerate() {
            if !(4.0..=25.0).contains(period) {
                return invalid(format!("swell {i}: period must be from 4 to 25 s, not {period}"));
            }
            let length = GRAVITY * period * period / TAU;
            if !(0.0..=length / 25.0).contains(height) {
                return invalid(format!("swell {i}: height must be from 0 to {:.1} m, not {height}", length / 25.0));
            }
        }
        // How much the surface is squeezed together at a point is a sum of many independent waves, so it
        // follows the bell curve. It folds at 1. Beyond 7 standard deviations is less than once in 10^11. The
        // chop takes only what these waves leave of that.
        let waves = self.waves();
        let squeeze = waves.iter().map(|w| (w.wavenumber() * w.amplitude * w.steepness).powi(2) / 2.0).sum::<f64>();
        // Not as a division, because a light wind has no waves this long and squeezes nothing.
        if squeeze > SAFE_SQUEEZE {
            let sigmas = 1.0 / squeeze.sqrt();
            return invalid(format!(
                "wind: these waves would fold: only {sigmas:.1} standard deviations away, must be 7. Lower `sharpness`"
            ));
        }
        Ok(())
    }

    /// Angular frequency with the most energy, rad/s (Hasselmann et al. 1973, JONSWAP).
    pub fn peak(&self) -> f64 {
        22.0 * libm::cbrt(GRAVITY * GRAVITY / (self.wind_speed_10m * self.fetch))
    }

    /// Energy at an angular frequency, m² per rad/s (Hasselmann et al. 1973, JONSWAP).
    pub fn energy(&self, omega: f64) -> f64 {
        let alpha = 0.076 * libm::pow(self.wind_speed_10m * self.wind_speed_10m / (self.fetch * GRAVITY), 0.22);
        let peak = self.peak();
        let measured = jonswap_shape(omega, peak, WIND_GAMMA);
        let rows = self.rows * longest(omega / peak);
        let shape = match rows > 0.0 {
            true => measured + rows * (SAME_HEIGHT * jonswap_shape(omega, peak, SWELL_GAMMA) - measured),
            false => measured,
        };
        alpha * GRAVITY * GRAVITY * shape
    }

    /// The waves that physics and pictures share, longest first within each part: wind sea, then swells.
    pub fn waves(&self) -> Vec<Wave> {
        let shortest = (GRAVITY * TAU / SHORTEST_FELT).sqrt();
        let mut waves = self.wind_waves(0.7 * self.peak()..shortest, WIND_WAVES, self.sharpness);
        for (i, train) in self.swell.iter().enumerate() {
            let peak = TAU / train.period;
            let mut random = Random::new(self.seed, 2 + i as u64);
            let cells = cells(|w| jonswap_shape(w, peak, SWELL_GAMMA), 0.8 * peak..1.5 * peak, SWELL_WAVES);
            let total: f64 = cells.iter().map(|c| c.variance).sum();
            // Significant height is four standard deviations of the surface.
            let scale = train.height * train.height / 16.0 / total;
            waves.extend(
                cells
                    .iter()
                    .enumerate()
                    .map(|(n, cell)| cell.wave(n, scale, SWELL_BETA, train.heading_deg, self.sharpness, &mut random)),
            );
        }
        waves
    }

    /// Energy of the wind's waves by wave vector (x, z) in radians per metre, m⁴. Pictures use it for the
    /// waves too short to move a ship. Those are left out of [`WindSea::waves`], so each wave exists once.
    pub fn density(&self, [kx, kz]: [f64; 2]) -> f64 {
        let k = libm::hypot(kx, kz);
        let omega = (GRAVITY * k).sqrt();
        let heading = self.heading_deg.to_radians();
        let (wx, wz) = (libm::sin(heading), -libm::cos(heading));
        let beta = self.spread(omega / self.peak());
        let sech = 1.0 / libm::cosh(beta * libm::atan2(wx * kz - wz * kx, wx * kx + wz * kz));
        let directions = beta / 2.0 * sech * sech / libm::tanh(beta * PI);
        // From energy per rad/s to energy per area of wave vectors.
        self.energy(omega) * directions * 0.5 * (GRAVITY / k).sqrt() / k
    }

    /// [`spread`], and closer the more the waves stand in rows.
    fn spread(&self, ratio: f64) -> f64 {
        let measured = spread(ratio);
        measured + self.rows * longest(ratio) * (SWELL_BETA - measured)
    }

    fn wind_waves(&self, omegas: std::ops::Range<f64>, count: usize, steepness: f64) -> Vec<Wave> {
        if omegas.start >= omegas.end {
            return Vec::new();
        }
        let mut random = Random::new(self.seed, 0);
        let peak = self.peak();
        (cells(|w| self.energy(w), omegas, count).iter().enumerate())
            .map(|(n, cell)| {
                let omega = cell.at(0.5);
                cell.wave(n, 1.0, self.spread(omega / peak), self.heading_deg, steepness, &mut random)
            })
            .collect()
    }
}

/// Which waves [`WindSea::rows`] gathers, by their frequency relative to the peak: all from 0.7 times the main
/// length up, none under 0.31 times.
fn longest(ratio: f64) -> f64 {
    let part = ((1.8 - ratio) / 0.6).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// JONSWAP without its overall strength.
fn jonswap_shape(omega: f64, peak: f64, gamma: f64) -> f64 {
    let width = if omega <= peak { 0.07 } else { 0.09 };
    let off = (omega - peak) / (width * peak);
    let ratio = peak / omega;
    let shape = libm::exp(-1.25 * ratio * ratio * ratio * ratio) / (omega * omega * omega * omega * omega);
    shape * libm::pow(gamma, libm::exp(-0.5 * off * off))
}

/// How closely waves follow the wind, by their frequency relative to the peak. Energy spreads over the
/// angle as `beta / 2 * sech²(beta * angle)` (Donelan, Hamilton and Hui 1985; above 1.6 Banner 1990).
fn spread(ratio: f64) -> f64 {
    if ratio < 0.95 {
        2.61 * libm::pow(ratio.max(0.56), 1.3)
    } else if ratio < 1.6 {
        2.28 * libm::pow(ratio, -1.3)
    } else {
        libm::pow(10.0, -0.4 + 0.8393 * libm::exp(-0.567 * libm::log(ratio * ratio)))
    }
}

/// A slice of the spectrum that becomes one wave.
struct Cell {
    from: f64,
    to: f64,
    variance: f64,
}

/// Cuts a spectrum so that every slice holds the same share of the height and the steepness, taken
/// together. Even slices would spend nearly all waves on ripples or nearly all on the peak.
fn cells(energy: impl Fn(f64) -> f64, omegas: std::ops::Range<f64>, count: usize) -> Vec<Cell> {
    const STEPS: usize = 2048;
    let growth = libm::log(omegas.end / omegas.start) / STEPS as f64;
    let omega = |step: f64| omegas.start * libm::exp(growth * step);
    let (mut height, mut slope) = (vec![0.0; STEPS + 1], vec![0.0; STEPS + 1]);
    for i in 0..STEPS {
        let middle = omega(i as f64 + 0.5);
        let variance = energy(middle) * (omega(i as f64 + 1.0) - omega(i as f64));
        let k = middle * middle / GRAVITY;
        height[i + 1] = height[i] + variance;
        slope[i + 1] = slope[i] + variance * k * k;
    }
    let share = |i: usize| 0.5 * (height[i] / height[STEPS] + slope[i] / slope[STEPS]);
    let mut at = 0;
    let mut cut = |wanted: f64| {
        while at + 1 < STEPS && share(at + 1) < wanted {
            at += 1;
        }
        let part = ((wanted - share(at)) / (share(at + 1) - share(at))).clamp(0.0, 1.0);
        (omega(at as f64 + part), height[at] + part * (height[at + 1] - height[at]))
    };
    let mut last = cut(0.0);
    (1..=count)
        .map(|i| {
            let next = cut(i as f64 / count as f64);
            let cell = Cell { from: last.0, to: next.0, variance: next.1 - last.1 };
            last = next;
            cell
        })
        .collect()
}

impl Cell {
    fn at(&self, share: f64) -> f64 {
        self.from + share * (self.to - self.from)
    }

    /// Wave number `n` of its part. Its length is anywhere in the slice, so lengths share no common multiple.
    fn wave(&self, n: usize, scale: f64, beta: f64, wind_deg: f64, steepness: f64, random: &mut Random) -> Wave {
        const GOLDEN: f64 = 0.618_033_988_749_894_9;
        let omega = self.at(random.next());
        // Steps of the golden ratio send neighbouring lengths in different directions, evenly overall.
        let turn = (n as f64 * GOLDEN + 0.5 + 0.3 * (random.next() - 0.5)) % 1.0;
        let edge = libm::tanh(beta * PI);
        let angle = libm::atanh((2.0 * turn - 1.0) * edge) / beta;
        Wave {
            amplitude: (2.0 * scale * self.variance).sqrt(),
            wavelength: TAU * GRAVITY / (omega * omega),
            heading_deg: wind_deg + angle * (180.0 / PI),
            steepness,
            phase: TAU * random.next(),
        }
    }
}

/// SplitMix64 (Steele, Lea and Flood 2014).
pub(crate) struct Random(u64);

impl Random {
    /// Each stream of a seed is independent, so a change to the swell never changes the wind's waves.
    pub(crate) fn new(seed: u64, stream: u64) -> Self {
        let mut mixed = Self(seed ^ stream.wrapping_mul(0xd1b5_4a32_d192_ed03));
        mixed.bits();
        mixed
    }

    fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 up to, but not including, 1.
    pub(crate) fn next(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Against published numbers, worked out by hand and not with the functions above.
#[cfg(test)]
mod tests {
    use super::*;

    fn wind(wind_speed_10m: f64, fetch: f64) -> WindSea {
        WindSea { wind_speed_10m, heading_deg: 0.0, fetch, seed: 1, sharpness: 0.0, rows: 0.0, swell: Vec::new() }
    }

    fn close(got: f64, wanted: f64) {
        assert!((got / wanted - 1.0).abs() < 0.005, "{got}, not {wanted}");
    }

    /// Hasselmann et al. 1973: the peak falls and the strength of the spectrum with the fetch.
    #[test]
    fn peak_and_strength_follow_the_fetch() {
        // g * fetch / speed² = 10,000 at 10 m/s, then 1000.
        for (fetch, peak, alpha) in [(101_937.0, 1.0018, 0.010018), (10_193.7, 2.1582, 0.016627)] {
            let wind = wind(10.0, fetch);
            close(wind.peak(), peak);
            // Far above the peak only the tail is left: alpha * g² / omega^5.
            let omega = 20.0 * wind.peak();
            close(wind.energy(omega) * omega.powi(5) / 96.2361, alpha);
        }
    }

    /// 3.3 times as much energy at the peak as Pierson and Moskowitz, and 0.07 and 0.09 wide.
    #[test]
    fn the_peak_is_as_sharp_as_published() {
        let plain = |ratio: f64| (-1.25 / ratio.powi(4)).exp() / ratio.powi(5);
        // 3.3^exp(-1/2) = 2.0630 one width away.
        for (ratio, more) in [(1.0, 3.3), (0.93, 2.0630), (1.09, 2.0630)] {
            close(jonswap_shape(ratio, 1.0, WIND_GAMMA) / plain(ratio), more);
        }
        close(jonswap_shape(1.0, 1.0, SWELL_GAMMA) / plain(1.0), 8.0);
    }

    /// Donelan, Hamilton and Hui 1985 give 2.28 at the peak and 1.24 at 0.56 and 1.6. Banner 1990 takes over there.
    #[test]
    fn spread_is_as_wide_as_published() {
        for (ratio, beta) in [(0.3, 1.228), (0.56, 1.228), (0.9499, 2.4415), (1.0, 2.28), (1.5999, 1.2376)] {
            close(spread(ratio), beta);
        }
        // 10^(-0.4 + 0.8393 * exp(-0.567 * ln(ratio²)))
        close(spread(2.0), 0.9593);
        close(spread(4.0), 0.5938);
        // The standard deviation of sech² is pi / (2 * sqrt(3) * beta). Goda's cos^2s has sqrt(2 / (s + 1)).
        close(PI / (2.0 * 3f64.sqrt() * SWELL_BETA), 0.1622);
    }

    /// Pierson and Moskowitz 1964: a fully developed sea peaks at 0.855 * g / speed.
    #[test]
    fn no_sea_grows_beyond_fully_developed() {
        for speed in [5.0, 12.0, 30.0] {
            let longest = LONGEST_FETCH * speed * speed / GRAVITY;
            close(wind(speed, longest).peak() * speed / GRAVITY, 0.855);
            assert!(wind(speed, longest * 0.999).validate().is_ok());
            assert!(wind(speed, longest * 1.001).validate().is_err());
        }
    }
}
