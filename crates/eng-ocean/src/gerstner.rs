use crate::many::Many;
use crate::{OceanError, SeaState, WaterBelow, WaterSample, WaterSurface, Wave};
use eng_core::*;

impl Wave {
    /// Direction of travel as world (x, z).
    pub fn direction(&self) -> [f64; 2] {
        let (sin, cos) = self.heading_deg.to_radians().sin_cos();
        [sin, -cos]
    }

    /// Radians per metre.
    pub fn wavenumber(&self) -> f64 {
        std::f64::consts::TAU / self.wavelength
    }

    /// Radians per second, for deep water.
    pub fn angular_frequency(&self) -> f64 {
        (GRAVITY * self.wavenumber()).sqrt()
    }
}

impl SeaState {
    /// Reads and checks the text of a `*.sea.ron` file.
    pub fn from_ron(text: &str) -> Result<Self, OceanError> {
        let sea: Self = ron::from_str(text).map_err(|e| OceanError::Invalid(e.to_string()))?;
        sea.validate()?;
        Ok(sea)
    }

    /// Rejects impossible waves, and seas steep enough to fold over themselves.
    pub fn validate(&self) -> Result<(), OceanError> {
        let invalid = |message: String| Err(OceanError::Invalid(message));
        if let Some(wind) = &self.wind {
            if !self.waves.is_empty() {
                return invalid("give either `waves` or `wind`, not both".into());
            }
            return wind.validate();
        }
        for (i, wave) in self.waves.iter().enumerate() {
            let Wave { amplitude, wavelength, heading_deg, steepness, phase } = *wave;
            if ![amplitude, wavelength, heading_deg, steepness, phase].iter().all(|v| v.is_finite()) {
                return invalid(format!("wave {i}: every value must be a finite number"));
            }
            // Far outside any real sea, but near enough that no slope or speed overflows.
            if !(0.001..=1e9).contains(&wavelength) {
                return invalid(format!("wave {i}: wavelength must be from 0.001 to 1e9 m, not {wavelength}"));
            }
            if amplitude < 0.0 || steepness < 0.0 {
                return invalid(format!("wave {i}: amplitude and steepness can't be negative"));
            }
            if amplitude > 1000.0 {
                return invalid(format!("wave {i}: amplitude must be at most 1000 m, not {amplitude}"));
            }
        }
        let fold = self.fold();
        // Written this way round so that NaN is rejected too.
        if fold < 1.0 {
            Ok(())
        } else {
            invalid(format!("these waves would fold: sum of k * amplitude * steepness is {fold:.3}, must be below 1"))
        }
    }

    /// Every wave that moves ships and the drawn surface, whether written by hand or made by the wind.
    pub fn felt_waves(&self) -> Vec<Wave> {
        self.wind.as_ref().map_or_else(|| self.waves.clone(), |wind| wind.waves())
    }

    fn fold(&self) -> f64 {
        self.waves.iter().map(|w| w.wavenumber() * w.amplitude * w.steepness).sum()
    }
}

/// The sea every simulation and picture shares.
#[derive(Clone, Debug)]
pub struct GerstnerOcean {
    sea: SeaState,
    /// Waves written by hand.
    terms: Vec<Term>,
    /// Waves made by the wind. One of the two is empty.
    many: Many,
    /// No particle is ever displaced sideways by more than this.
    reach: f64,
}

/// One wave with its constants worked out.
#[derive(Clone, Copy, Debug)]
struct Term {
    dx: f64,
    dz: f64,
    k: f64,
    omega: f64,
    amplitude: f64,
    /// Largest sideways displacement.
    sideways: f64,
    phase: f64,
}

/// The water particle that rests at some undisturbed point.
#[derive(Clone, Copy, Default)]
pub(crate) struct Particle {
    /// Sideways displacement.
    pub x: f64,
    pub z: f64,
    pub height: f64,
    /// How the height changes with the undisturbed point.
    pub height_dx: f64,
    pub height_dz: f64,
    /// How the displaced position changes with the undisturbed point: `I - squeeze`, symmetric.
    pub squeeze_xx: f64,
    pub squeeze_xz: f64,
    pub squeeze_zz: f64,
    pub velocity: DVec3,
}

impl Particle {
    /// Solves `(I - squeeze) * r = (x, z)`. The sea can't fold, so this always has an answer.
    fn unsqueeze(&self, x: f64, z: f64) -> (f64, f64) {
        let (a, b, d) = (1.0 - self.squeeze_xx, -self.squeeze_xz, 1.0 - self.squeeze_zz);
        let det = a * d - b * b;
        ((d * x - b * z) / det, (a * z - b * x) / det)
    }
}

impl GerstnerOcean {
    pub fn new(sea: SeaState) -> Result<Self, OceanError> {
        sea.validate()?;
        let terms: Vec<_> = sea
            .waves
            .iter()
            .map(|w| {
                let [dx, dz] = w.direction();
                Term {
                    dx,
                    dz,
                    k: w.wavenumber(),
                    omega: w.angular_frequency(),
                    amplitude: w.amplitude,
                    sideways: w.steepness * w.amplitude,
                    phase: w.phase,
                }
            })
            .collect();
        let windy = sea.wind.as_ref().map(|wind| wind.waves()).unwrap_or_default();
        let reach = sea.waves.iter().chain(&windy).map(|w| w.steepness * w.amplitude).sum();
        Ok(Self { sea, terms, many: Many::new(&windy), reach })
    }

    pub fn sea(&self) -> &SeaState {
        &self.sea
    }

    fn particle(&self, x: f64, z: f64, t: f64) -> Particle {
        if self.sea.wind.is_some() {
            return self.many.particle(x, z, t);
        }
        let mut p = Particle::default();
        for w in &self.terms {
            let (sin, cos) = (w.k * (w.dx * x + w.dz * z) - w.omega * t + w.phase).sin_cos();
            p.x += w.sideways * w.dx * cos;
            p.z += w.sideways * w.dz * cos;
            p.height += w.amplitude * sin;

            let slope = w.amplitude * w.k * cos;
            p.height_dx += slope * w.dx;
            p.height_dz += slope * w.dz;

            let squeeze = w.sideways * w.k * sin;
            p.squeeze_xx += squeeze * w.dx * w.dx;
            p.squeeze_xz += squeeze * w.dx * w.dz;
            p.squeeze_zz += squeeze * w.dz * w.dz;

            let along = w.sideways * w.omega * sin;
            p.velocity += DVec3::new(along * w.dx, -w.amplitude * w.omega * cos, along * w.dz);
        }
        p
    }

    /// Each system has its own `hypot`, which would give a wind's sea other bits there. Seas written by hand
    /// keep it, so that old simulations repeat exactly.
    fn length(&self, x: f64, z: f64) -> f64 {
        if self.sea.wind.is_some() { (x * x + z * z).sqrt() } else { x.hypot(z) }
    }

    /// The particle that is displaced to exactly (x, z), and where it rests.
    fn particle_above(&self, x: f64, z: f64, t: f64) -> (Particle, f64, f64) {
        // A slope covers the last tenth of a millimetre of a wind's sea, to within a nanometre of height.
        // That saves adding up a hundred waves once more.
        const CLOSE_ENOUGH_FOR_A_SLOPE: f64 = 1e-4;
        const CLOSE_ENOUGH: f64 = 1e-9;
        const MAX_STEPS: usize = 64;

        // How far the particle resting at (px, pz) lands from where we want it.
        let miss = |px: f64, pz: f64, p: &Particle| (x - px - p.x, z - pz - p.z);
        let (mut px, mut pz) = (x, z);
        let mut now = self.particle(px, pz, t);
        for _ in 0..MAX_STEPS {
            let (mx, mz) = miss(px, pz, &now);
            let distance = self.length(mx, mz);
            if distance <= CLOSE_ENOUGH {
                break;
            }
            if self.sea.wind.is_some() && distance <= CLOSE_ENOUGH_FOR_A_SLOPE {
                let (nx, nz) = now.unsqueeze(mx, mz);
                now.height += now.height_dx * nx + now.height_dz * nz;
                (px, pz) = (px + nx, pz + nz);
                break;
            }
            // Newton's method is fast but overshoots near sharp crests, so shorten its step until it
            // helps. The answer is never further away than `reach` on either side.
            let (nx, nz) = now.unsqueeze(mx, mz);
            let longest = (2.0 * self.reach / self.length(nx, nz)).min(1.0);
            let shorter = (0..24).map(|halvings| longest * 0.5f64.powi(halvings)).find_map(|step| {
                let (qx, qz) = (px + step * nx, pz + step * nz);
                let next = self.particle(qx, qz, t);
                let (ex, ez) = miss(qx, qz, &next);
                (self.length(ex, ez) <= (1.0 - 0.25 * step) * distance).then_some((qx, qz, next))
            });
            // Nothing helps once rounding is all that is left.
            let Some(better) = shorter else { break };
            (px, pz, now) = better;
        }
        (now, px, pz)
    }
}

impl WaterSurface for GerstnerOcean {
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample {
        let (p, ..) = self.particle_above(x, z, t);
        let (slope_x, slope_z) = p.unsqueeze(p.height_dx, p.height_dz);
        WaterSample { height: p.height, normal: DVec3::new(-slope_x, 1.0, -slope_z).normalize(), velocity: p.velocity }
    }

    /// Everything about a wave fades with `exp(-wavenumber * depth)`. Depth counts from the wavy surface.
    fn below(&self, x: f64, z: f64, t: f64, from: f64, to: f64) -> WaterBelow {
        let (_, rest_x, rest_z) = self.particle_above(x, z, t);
        let (p, rising) = if self.sea.wind.is_some() {
            self.many.below(rest_x, rest_z, t, from, to)
        } else {
            let (mut p, mut rising) = (Particle::default(), 0.0);
            for w in &self.terms {
                let left = left_below(w.k, from, to);
                let (sin, cos) = (w.k * (w.dx * rest_x + w.dz * rest_z) - w.omega * t + w.phase).sin_cos();
                let slope = left * w.amplitude * w.k;
                p.height_dx += slope * cos * w.dx;
                p.height_dz += slope * cos * w.dz;
                rising += slope * sin;
                let squeeze = left * w.sideways * w.k * sin;
                p.squeeze_xx += squeeze * w.dx * w.dx;
                p.squeeze_xz += squeeze * w.dx * w.dz;
                p.squeeze_zz += squeeze * w.dz * w.dz;
                let along = left * w.sideways * w.omega * sin;
                p.velocity += DVec3::new(along * w.dx, -left * w.amplitude * w.omega * cos, along * w.dz);
            }
            (p, rising)
        };
        let (slope_x, slope_z) = p.unsqueeze(p.height_dx, p.height_dz);
        WaterBelow { velocity: p.velocity, wave_pressure: DVec3::new(slope_x, rising, slope_z) }
    }
}

/// Mean of `exp(-k * depth)` between two depths.
fn left_below(k: f64, from: f64, to: f64) -> f64 {
    let (top, stretch) = ((-k * from).exp(), k * (to - from));
    if stretch < 1e-5 { top } else { (top - (-k * to).exp()) / stretch }
}
