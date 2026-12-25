//! Turns a [`SeaState`] into the numbers the shader needs, and adds the small ripples that only
//! exist in pictures.

use bevy::{prelude::*, render::render_resource::ShaderType};
use eng_core::{DVec3, GRAVITY};
use eng_ocean::{SeaState, Wave};
use std::f64::consts::{PI, TAU};

/// The shader's array size.
pub const MAX_WAVES: usize = 64;
const RIPPLES: usize = 40;

#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct WaveTerm {
    pub direction: Vec2,
    pub k: f32,
    pub phase: f32,
    pub amplitude: f32,
    /// Largest sideways displacement.
    pub sideways: f32,
    pub spare: Vec2,
}

/// Every wave that is drawn. The first [`Swell::real`] of them move the surface and match the
/// simulation. The rest only tilt the light, so nothing in the simulation is missing.
pub struct Swell {
    waves: Vec<Wave>,
    pub real: usize,
    /// Slope variance of everything too small to draw one by one.
    pub roughness: f32,
    /// How readily crests break, from 0 to 1.
    pub whitecaps: f32,
}

impl Swell {
    pub fn new(sea: &SeaState) -> Self {
        let mut waves = sea.waves.clone();
        let most = MAX_WAVES - RIPPLES;
        if waves.len() > most {
            error!("the sea has {} waves, but only the first {most} can be drawn", waves.len());
            waves.truncate(most);
        }
        let real = waves.len();
        // The wind that would raise waves of this height, from the Pierson-Moskowitz spectrum.
        let height = 4.0 * (waves.iter().map(|w| w.amplitude * w.amplitude / 2.0).sum::<f64>()).sqrt();
        let wind = (height * GRAVITY / 0.21).sqrt().max(1.5);
        // Slope variance of a wind-blown sea (Cox and Munk), shared between ripples and roughness.
        let slopes = 0.003 + 0.00512 * wind;
        waves.extend(ripples(&waves, slopes * 0.55));
        Self { waves, real, roughness: (slopes * 0.25) as f32, whitecaps: ((wind - 4.0) / 10.0).clamp(0.0, 1.0) as f32 }
    }

    /// The waves as seen from `origin`. Phases are worked out here in `f64`, so the shader only ever
    /// handles small numbers and the sea doesn't change when the origin moves.
    pub fn terms(&self, origin: DVec3, t: f64) -> [WaveTerm; MAX_WAVES] {
        let mut terms = [WaveTerm::default(); MAX_WAVES];
        for (term, w) in terms.iter_mut().zip(&self.waves) {
            let [dx, dz] = w.direction();
            let k = w.wavenumber();
            let phase = w.phase + k * (dx * origin.x + dz * origin.z) - w.angular_frequency() * t;
            *term = WaveTerm {
                direction: Vec2::new(dx as f32, dz as f32),
                k: k as f32,
                phase: phase.rem_euclid(TAU) as f32,
                amplitude: w.amplitude as f32,
                sideways: (w.amplitude * w.steepness) as f32,
                spare: Vec2::ZERO,
            };
        }
        terms
    }

    pub fn count(&self) -> usize {
        self.waves.len()
    }
}

/// Small waves around the direction of the big ones. Their lengths and directions share no common
/// multiple, so the pattern never visibly repeats.
fn ripples(sea: &[Wave], slope_variance: f64) -> Vec<Wave> {
    let (mut x, mut z) = (0.0, 0.0);
    for w in sea {
        let [dx, dz] = w.direction();
        (x, z) = (x + dx * w.amplitude, z + dz * w.amplitude);
    }
    let wind_deg = f64::atan2(x, -z).to_degrees();
    let longest = sea.iter().map(|w| w.wavelength / 2.5).fold(14.0, f64::min);
    let shortest = 0.25_f64;
    // Always the same made-up sequence, so pictures can be compared.
    let mut seed = 0x9e37_79b9_u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f64 / u32::MAX as f64
    };
    (0..RIPPLES)
        .map(|i| {
            let step = (i as f64 + random()) / RIPPLES as f64;
            let wavelength = longest * (shortest / longest).powf(step);
            // Three random numbers together gather around the middle. Short ripples spread wider.
            let spread = (random() + random() + random()) / 1.5 - 1.0;
            let slope = (2.0 * slope_variance / RIPPLES as f64).sqrt();
            Wave {
                amplitude: slope * wavelength / TAU,
                wavelength,
                heading_deg: wind_deg + spread * (75.0 + 45.0 * step),
                steepness: 0.0,
                phase: random() * 2.0 * PI,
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
        let angle = |origin: DVec3, i: usize| {
            let w = swell.terms(origin, 4321.0)[i];
            let p = (place - origin).as_vec3();
            w.k * w.direction.dot(Vec2::new(p.x, p.z)) + w.phase
        };
        for i in 0..swell.real {
            assert!((angle(from, i).sin() - angle(to, i).sin()).abs() < 1e-3, "wave {i}");
        }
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
