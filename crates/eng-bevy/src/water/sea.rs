//! Turns a [`SeaState`] into the numbers the shader needs, and adds the small ripples that only
//! exist in pictures.

use super::ripples::{Ripples, exceeded_by};
use bevy::math::DVec2;
use bevy::{prelude::*, render::render_resource::ShaderType};
use eng_core::{DVec3, GRAVITY};
use eng_ocean::{Chop, SeaState, Wave, WindSea, breaking::whitecap_coverage};
use std::{f64::consts::TAU, ops::Range, sync::Arc};

/// The shader's array size: the waves of a wind with two swells.
pub const MAX_WAVES: usize = 128;
const RIPPLES: usize = 54;
const DISTANT: usize = 10;
/// Seas fold at 1. The steeper, the more rays just below the horizon run out of steps and get flat water: hardly
/// any up to 0.6, up to one in eleven of those at 0.8, depending on the sea.
const STEEPEST_TRACED: f64 = 0.8;
/// The shader's `foam` tears holes into breaking water. This much of it stays white, measured from above.
const FOAM_LEFT: f64 = 0.75;
/// How many waves written by hand can be drawn.
pub const MAX_REAL: usize = MAX_WAVES - RIPPLES - DISTANT;

#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct WaveTerm {
    pub direction: Vec2,
    pub k: f32,
    pub phase: f32,
    pub amplitude: f32,
    /// Largest sideways displacement.
    pub sideways: f32,
    /// Phases of the wave's groups, see [`GROUPS`].
    pub groups: Vec2,
}

/// Made-up waves come and go in groups, like real ones, instead of as endless stripes. Two slow waves
/// scale each of them. These are their (x, z) as shares of the wave's own direction and its right-hand
/// side, times the wave's own `k`. The same numbers are in the shader.
const GROUPS: [[f64; 2]; 2] = [[0.11, 0.17], [0.13, -0.19]];

/// Every wave that is drawn, in three parts. The first [`Swell::real`] of them move the surface and match
/// the simulation. The others only tilt the light. Up to [`Swell::distant`] they replace the shading of
/// the real ones far away, where so few waves would line up in rows. The rest are ripples.
pub struct Swell {
    waves: Vec<Wave>,
    pub real: usize,
    pub distant: usize,
    /// How sharply the real waves can curve, and how high they can rise, if all of their crests meet.
    pub bend: f32,
    pub height: f32,
    /// Whether a spyglass can follow rays to the exact waves. Otherwise it shows the mesh.
    pub traceable: bool,
    /// Slope variance of everything too small to draw one by one.
    pub roughness: f32,
    /// How readily crests break, from 0 to 1. For a wind's sea: how many standard deviations above the
    /// average the mix of crest and streak has to be, so that foam covers what was measured at sea.
    pub whitecaps: f32,
    /// For a wind's sea: how steep the waves together are at a sharp crest. 0 for a sea written by hand,
    /// where the shader works out what all crests together would be.
    pub steepest: f32,
    /// The wind that raises the ripples, metres per second.
    pub wind: f32,
    /// Only for a wind's sea. Other seas have ripples among their waves.
    pub ripples: Option<Arc<Ripples>>,
    /// The wind's waves between the real ones and the ripples. Theirs is a real shape too.
    pub chop: Option<Arc<Chop>>,
    /// Height of the highest third of the real waves, from trough to crest.
    pub significant: f32,
    /// Stands for all the real waves together where they run ashore: their mean rhythm and direction.
    pub main: Wave,
}

impl Swell {
    pub fn new(sea: &SeaState) -> Self {
        if let Some(wind) = &sea.wind {
            return Self::from_wind(wind);
        }
        let mut waves = sea.waves.clone();
        if waves.len() > MAX_REAL {
            error!("the sea has {} waves, but only the first {MAX_REAL} can be drawn", waves.len());
            waves.truncate(MAX_REAL);
        }
        let real = waves.len();
        let main = together(&waves);
        let bend = waves.iter().map(|w| w.amplitude * w.wavenumber().powi(2)).sum::<f64>() as f32;
        // Close to folding, rays would need thousands of steps, and many would never arrive.
        let bunched = waves.iter().map(|w| w.amplitude * w.steepness * w.wavenumber()).sum::<f64>();
        let traceable = bunched <= STEEPEST_TRACED;
        if !traceable {
            warn!(
                "the sum of k * amplitude * steepness is {bunched:.2}. Above {STEEPEST_TRACED} a spyglass shows this \
                 sea less exactly, because following its waves takes too long"
            );
        }
        let highest = waves.iter().map(|w| w.amplitude).sum::<f64>() as f32;
        // The wind that would raise waves of this height, from the Pierson-Moskowitz spectrum.
        let height = 4.0 * (waves.iter().map(|w| w.amplitude * w.amplitude / 2.0).sum::<f64>()).sqrt();
        let wind = (height * GRAVITY / 0.21).sqrt().max(1.5);
        // Slope variance of a wind-blown sea (Cox and Munk), shared between ripples and roughness.
        let slopes = 0.003 + 0.00512 * wind;
        let mut random = Random(0x9e37_79b9);
        let wind_deg = wind_direction(&waves);
        // As steep as the real waves they stand in for.
        let steep = waves.iter().map(|w| (w.wavenumber() * w.amplitude).powi(2) / 2.0).sum::<f64>();
        waves.extend(made_up(&mut random, DISTANT, 120.0..16.0, wind_deg, 70.0..100.0, steep));
        let distant = waves.len();
        let longest = sea.waves.iter().map(|w| w.wavelength / 2.5).fold(14.0, f64::min).max(0.5);
        waves.extend(made_up(&mut random, RIPPLES, longest..0.04, wind_deg, 100.0..180.0, slopes * 1.2));
        Self {
            waves,
            real,
            distant,
            bend,
            height: highest,
            traceable,
            roughness: (slopes * 0.05) as f32,
            significant: height as f32,
            main,
            whitecaps: ((wind - 4.0) / 10.0).clamp(0.0, 1.0) as f32,
            steepest: 0.0,
            wind: wind as f32,
            ripples: None,
            chop: None,
        }
    }

    /// Has so many waves that nothing has to stand in for them far away.
    fn from_wind(wind: &WindSea) -> Self {
        let waves = wind.waves();
        let real = waves.len();
        // All crests of a hundred waves never meet, so these are what the waves reach together: a sum of many
        // independent waves follows the bell curve.
        let deviation = |size: fn(&Wave) -> f64| waves.iter().map(|w| size(w).powi(2) / 2.0).sum::<f64>().sqrt();
        let bend = 3.5 * deviation(|w| w.amplitude * w.wavenumber().powi(2));
        let height = 3.5 * deviation(|w| w.amplitude);
        let steep = deviation(|w| w.amplitude * w.wavenumber());

        // None were seen at sea below about 3.5 m/s, but the formula never ends. An old swell under a calm has no
        // reason to break, however high its crests are for it.
        let unbroken = 1.2 * (3.5 - wind.wind_speed_10m).max(0.0);
        let chop = Chop::new(wind);
        let ripples = Ripples::new(wind, steep * steep + chop.variances()[1]);
        Self {
            significant: 4.0 * deviation(|w| w.amplitude) as f32,
            main: together(&waves),
            waves,
            real,
            distant: real,
            bend: bend as f32,
            height: height as f32,
            // Too many waves to follow each ray through all of them.
            traceable: false,
            roughness: ripples.roughness,
            whitecaps: (exceeded_by(whitecap_coverage(wind.wind_speed_10m) / FOAM_LEFT) + unbroken) as f32,
            steepest: (3.5 * steep) as f32,
            wind: wind.wind_speed_10m as f32,
            ripples: Some(Arc::new(ripples)),
            chop: Some(Arc::new(chop)),
        }
    }

    /// The waves as seen from `origin`. Phases are worked out here in `f64`, so the shader only ever
    /// handles small numbers and the sea doesn't change when the origin moves.
    pub fn terms(&self, origin: DVec3, t: f64) -> [WaveTerm; MAX_WAVES] {
        let mut terms = [WaveTerm::default(); MAX_WAVES];
        for (term, w) in terms.iter_mut().zip(&self.waves) {
            let [dx, dz] = w.direction();
            let k = w.wavenumber();
            let omega = w.angular_frequency();
            let phase = phase(w, origin, t);
            // Groups of waves travel at half the speed of the waves in them.
            let groups = DVec2::from(GROUPS.map(|[along, across]| {
                let (x, z) = (along * dx - across * dz, along * dz + across * dx);
                (3.0 * w.phase + k * (x * origin.x + z * origin.z) - along * omega / 2.0 * t).rem_euclid(TAU)
            }));
            *term = WaveTerm {
                direction: Vec2::new(dx as f32, dz as f32),
                k: k as f32,
                phase: phase.rem_euclid(TAU) as f32,
                amplitude: w.amplitude as f32,
                sideways: (w.amplitude * w.steepness) as f32,
                groups: groups.as_vec2(),
            };
        }
        terms
    }

    /// Phases of the real waves alone, as in [`Swell::terms`].
    pub fn real_phases(&self, origin: DVec3, t: f64) -> [Vec4; MAX_WAVES / 4] {
        let mut phases = [Vec4::ZERO; MAX_WAVES / 4];
        for (i, w) in self.waves[..self.real].iter().enumerate() {
            phases[i / 4][i % 4] = phase(w, origin, t).rem_euclid(TAU) as f32;
        }
        phases
    }

    pub fn count(&self) -> usize {
        self.waves.len()
    }
}

fn phase(w: &Wave, origin: DVec3, t: f64) -> f64 {
    let [dx, dz] = w.direction();
    w.phase + w.wavenumber() * (dx * origin.x + dz * origin.z) - w.angular_frequency() * t
}

/// One wave with the mean frequency and direction of all of them, counted by their energy.
fn together(waves: &[Wave]) -> Wave {
    let energy = waves.iter().map(|w| w.amplitude * w.amplitude).sum::<f64>();
    let mean =
        |of: fn(&Wave) -> f64| waves.iter().map(|w| w.amplitude * w.amplitude * of(w)).sum::<f64>() / energy.max(1e-12);
    let omega = mean(|w| w.angular_frequency());
    let wavelength = if omega > 0.0 { TAU * GRAVITY / (omega * omega) } else { 12.0 };
    let heading_deg = f64::atan2(mean(|w| w.direction()[0]), -mean(|w| w.direction()[1])).to_degrees();
    Wave { amplitude: energy.sqrt(), wavelength, heading_deg, steepness: 0.0, phase: 0.0 }
}

fn wind_direction(sea: &[Wave]) -> f64 {
    let (mut x, mut z) = (0.0, 0.0);
    for w in sea {
        let [dx, dz] = w.direction();
        (x, z) = (x + dx * w.amplitude, z + dz * w.amplitude);
    }
    f64::atan2(x, -z).to_degrees()
}

/// Always the same made-up sequence, so pictures can be compared.
struct Random(u32);

impl Random {
    /// From 0 to 1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / u32::MAX as f64
    }
}

/// Waves of every length in `lengths`, longest first, spread around the wind by up to `spread` degrees.
/// Lengths and directions share no common multiple, so the pattern never visibly repeats.
fn made_up(
    random: &mut Random,
    count: usize,
    lengths: Range<f64>,
    wind_deg: f64,
    spread: Range<f64>,
    slope_variance: f64,
) -> Vec<Wave> {
    (0..count)
        .map(|i| {
            let step = (i as f64 + random.next()) / count as f64;
            let wavelength = lengths.start * (lengths.end / lengths.start).powf(step);
            // Three random numbers together gather around the middle.
            let turn = (random.next() + random.next() + random.next()) / 1.5 - 1.0;
            let slope = (2.0 * slope_variance / count as f64).sqrt();
            Wave {
                amplitude: slope * wavelength / TAU,
                wavelength,
                heading_deg: wind_deg + turn * (spread.start + (spread.end - spread.start) * step),
                steepness: 0.0,
                phase: random.next() * TAU,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_the_origin_does_not_move_the_waves() {
        let sea = ron_sea();
        let swell = Swell::new(&sea);
        let (from, to) = (DVec3::new(1e5, 3.0, -1e5), DVec3::new(1e5 + 640.0, -2.0, -1e5 - 310.0));
        let place = DVec3::new(1e5 + 200.0, 0.0, -1e5 - 100.0);
        // The wave itself, then its two groups, worked out the way the shader does.
        let angles = |origin: DVec3, i: usize| {
            let w = swell.terms(origin, 4321.0)[i];
            let p = (place - origin).as_vec3().xz();
            let d = w.direction;
            let group = |[along, across]: [f64; 2]| d * along as f32 + d.perp() * across as f32;
            let slow = GROUPS.map(|g| w.k * group(g).dot(p));
            [w.k * d.dot(p) + w.phase, slow[0] + w.groups.x, slow[1] + w.groups.y].map(f32::sin)
        };
        for i in 0..swell.count() {
            // Rounding matters more for the shortest ripples, which are only drawn close by.
            let allowed = 1e-3_f32.max(swell.waves[i].wavenumber() as f32 * 3e-4);
            for (a, b) in angles(from, i).into_iter().zip(angles(to, i)) {
                assert!((a - b).abs() < allowed, "wave {i}: {a} and {b}");
            }
        }
    }

    #[test]
    fn only_seas_far_from_folding_are_traced() {
        assert!(Swell::new(&ron_sea()).traceable && Swell::new(&SeaState::default()).traceable);
        let mut steep = ron_sea();
        for wave in &mut steep.waves {
            // Three waves of 0.3 each.
            (wave.steepness, wave.amplitude) = (1.0, 0.3 / wave.wavenumber());
        }
        assert!(steep.validate().is_ok() && !Swell::new(&steep).traceable);
    }

    #[test]
    fn a_calm_sea_has_only_faint_ripples() {
        let swell = Swell::new(&SeaState::default());
        assert_eq!((swell.real, swell.whitecaps), (0, 0.0));
        assert!(swell.terms(DVec3::ZERO, 0.0).iter().all(|w| w.amplitude < 0.06));
    }

    fn ron_sea() -> SeaState {
        SeaState::from_ron(include_str!("../../../../scenarios/m1.sea.ron")).unwrap()
    }
}
