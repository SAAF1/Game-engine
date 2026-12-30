//! What shines on a scene, in numbers the processor can use.

use crate::cinema::{Cinema, Daylight, Sky};
use bevy::{prelude::*, render::render_resource::TextureFormat};
use eng_ocean::SeaState;
use std::f32::consts::PI;

/// Dots along each side of a face, few enough to be smooth.
const SIDE: usize = 16;

/// The sky in directions, without its sun.
#[derive(Clone)]
pub(super) struct OpenSky {
    /// cd/m2, face after face as in a cubemap.
    dots: Vec<Vec3>,
    /// From the world's directions to those of the picture.
    turned: Quat,
    /// The way to the sun, and lux divided by pi.
    pub sun: Option<(Vec3, Vec3)>,
    /// How much the slopes of the sea vary, squared. `None` on land.
    pub ruffled: Option<f32>,
}

impl OpenSky {
    /// `None` while it loads, and for a picture of another kind than `tools/sky-cooker` writes.
    pub fn new(
        cinema: &Cinema,
        now: &Daylight,
        sky: &Sky,
        images: &Assets<Image>,
        sea: Option<&SeaState>,
    ) -> Option<Self> {
        let mut dots = vec![Vec3::ZERO; 6 * SIDE * SIDE];
        for (picture, much) in sky.readable(now) {
            add(&mut dots, images.get(&picture)?, much * now.nits)?;
        }
        let sun = now.sun.map(|sun| (now.from(), sun / PI));
        let above = cinema.choice.overhead_lux;
        let sun = sun.or((above > 0.0).then_some((Vec3::Y, Vec3::splat(above / PI))));
        // Measured from the air by Cox and Munk, 1954.
        let ruffled = sea.map(|sea| 0.003 + 0.00512 * sea.wind.as_ref().map_or(5.0, |wind| wind.wind_speed_10m as f32));
        Some(Self { dots, turned: now.rotation.inverse(), sun, ruffled })
    }

    /// The same from every side.
    #[cfg(test)]
    pub fn plain(light: Vec3) -> Self {
        Self { dots: vec![light; 6 * SIDE * SIDE], turned: Quat::IDENTITY, sun: None, ruffled: None }
    }

    pub fn toward(&self, way: Vec3) -> Vec3 {
        let glitter = match (self.sun, self.ruffled) {
            (Some((sun, light)), Some(ruffled)) if way.y < 0.0 && sun.y > 0.0 => light * glitter(-way, sun, ruffled),
            _ => Vec3::ZERO,
        };
        // Pictures of this kind are mirrored.
        let way = self.turned * way * Vec3::new(1.0, 1.0, -1.0);
        let size = way.abs();
        let (face, across, down, most) = if size.x >= size.y && size.x >= size.z {
            if way.x > 0.0 { (0, -way.z, -way.y, size.x) } else { (1, way.z, -way.y, size.x) }
        } else if size.y >= size.z {
            if way.y > 0.0 { (2, way.x, way.z, size.y) } else { (3, way.x, -way.z, size.y) }
        } else if way.z > 0.0 {
            (4, way.x, -way.y, size.z)
        } else {
            (5, -way.x, -way.y, size.z)
        };
        let place = |part: f32| (((part / most + 1.0) * 0.5 * SIDE as f32) as usize).min(SIDE - 1);
        self.dots[(face * SIDE + place(down)) * SIDE + place(across)] + glitter
    }

    /// Of all directions.
    pub fn mean(&self) -> Vec3 {
        self.dots.iter().sum::<Vec3>() / self.dots.len() as f32
    }
}

/// Adds `much` times a picture.
fn add(dots: &mut [Vec3], image: &Image, much: f32) -> Option<()> {
    let (data, side) = (image.data.as_ref()?, image.width() as usize);
    if image.texture_descriptor.format != TextureFormat::Rgb9e5Ufloat || !side.is_multiple_of(SIDE) {
        return None;
    }
    let step = side / SIDE;
    // The largest pictures of all six faces come first.
    let dot = |face: usize, x: usize, y: usize| {
        let at = ((face * side + y) * side + x) * 4;
        Some(unpack(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?)))
    };
    for (i, into) in dots.iter_mut().enumerate() {
        let (face, y, x) = (i / SIDE / SIDE, i / SIDE % SIDE, i % SIDE);
        let mut sum = Vec3::ZERO;
        for n in 0..step * step {
            sum += dot(face, x * step + n % step, y * step + n / step)?;
        }
        *into += sum * much / (step * step) as f32;
    }
    Some(())
}

/// The share of the sun's light, in lux divided by pi, that a sea of many small slopes mirrors toward `up`.
fn glitter(up: Vec3, sun: Vec3, ruffled: f32) -> f32 {
    let slope = (up + sun).normalize();
    let steep = 1.0 / (slope.y * slope.y) - 1.0;
    let share = (-steep / ruffled).exp() / (ruffled * slope.y.powi(4));
    let mirrors = 0.02 + 0.98 * (1.0 - slope.dot(sun).clamp(0.0, 1.0)).powi(5);
    // Waves hide each other when seen or lit from the side.
    let hidden = |way: Vec3| {
        let a = way.y / (ruffled * (1.0 - way.y * way.y)).sqrt().max(1e-6);
        if a > 1.6 { 0.0 } else { (1.0 - 1.259 * a + 0.396 * a * a) / (3.535 * a + 2.181 * a * a) }
    };
    share * mirrors / (4.0 * up.y.max(1e-4) * (1.0 + hidden(up.with_y(up.y.max(1e-4))) + hidden(sun)))
}

/// Three numbers that share one exponent.
fn unpack(dot: u32) -> Vec3 {
    let part = |shift: u32| (dot >> shift & 511) as f32;
    Vec3::new(part(0), part(9), part(18)) * 2f32.powi((dot >> 27) as i32 - 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A calm sea mirrors a fiftieth of a high sun, and more than a third of one that is about to set.
    #[test]
    fn a_low_sun_glitters_more() {
        let mirrored = |height: f32| {
            let sun = Vec3::new(height.to_radians().cos(), height.to_radians().sin(), 0.0);
            let steps = 400;
            let mut sum = 0.0;
            for i in 0..steps * steps {
                let (y, turn) =
                    (((i / steps) as f32 + 0.5) / steps as f32, (i % steps) as f32 / steps as f32 * 2.0 * PI);
                let flat = (1.0 - y * y).sqrt();
                sum += glitter(Vec3::new(flat * turn.cos(), y, flat * turn.sin()), sun, 0.03) * y;
            }
            // Light that goes up from the water, over the light that comes down on it.
            sum * 2.0 * PI / (steps * steps) as f32 / PI / sun.y
        };
        let (high, low) = (mirrored(70.0), mirrored(7.0));
        println!("{high} of a high sun, {low} of a low one");
        assert!((0.015..0.03).contains(&high) && (0.25..0.6).contains(&low));
    }

    #[test]
    fn each_way_has_its_own_face() {
        let dots = (0..6 * SIDE * SIDE).map(|i| Vec3::splat((i / SIDE / SIDE) as f32)).collect();
        let sky = OpenSky { dots, turned: Quat::IDENTITY, sun: None, ruffled: None };
        // Forward and back change places, see `toward`.
        for (face, way) in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::NEG_Z, Vec3::Z].into_iter().enumerate() {
            assert_eq!(sky.toward(way).x, face as f32);
        }
        assert_eq!(unpack(24 << 27 | 3 << 18 | 2 << 9 | 1), Vec3::new(1.0, 2.0, 3.0));
    }
}
