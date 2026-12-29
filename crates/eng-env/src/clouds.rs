//! Where clouds keep the sun off the ground. A picture asks for that at every dot, so this is plain enough to be worked out
//! on a graphics card: `crates/eng-bevy/src/cinema/shadows.wesl` has the same few lines.

use eng_core::{DVec2, DVec3};

/// Metres across the largest clouds.
const CELL: f64 = 640.0;
/// Cells after which the pattern starts again, a power of 2.
const CELLS: i32 = 64;
/// Metres after which the pattern starts again, both ways. Farther than anyone sees it on the ground.
pub const REPEAT: f64 = CELL * CELLS as f64;
/// How much each layer counts. Each is finer than the one before by the root of 5, and turned.
const LAYERS: [f64; 3] = [0.55, 0.3, 0.15];
/// How much the thickness changes from the edge of a shadow to where it is darkest, to both sides.
const EDGE: f64 = 0.05;
/// The share of the sunlight that gets through the middle of a cloud.
const THROUGH: f64 = 0.2;
/// So much of [`thickness`] is exceeded in none of the area, a tenth of it, and so on to all of it.
const THICKER: [f64; 11] = [0.949, 0.695, 0.635, 0.588, 0.546, 0.506, 0.466, 0.423, 0.374, 0.310, 0.040];

/// A layer of clouds that drifts by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// The share of the sky they cover, from 0 to 1.
    pub cover: f64,
    /// Metres above y = 0.
    pub height: f64,
    /// How far they have drifted, world (x, z), metres.
    pub drift: DVec2,
}

impl Clouds {
    /// The share of the light coming from `towards` that gets to `place`.
    pub fn light(&self, place: DVec3, towards: DVec3) -> f64 {
        let Some(thinnest) = self.thinnest() else { return 1.0 };
        let shift = self.shift(towards, DVec3::ZERO);
        let slope = slope(towards);
        let thick = thickness(DVec2::new(place.x, place.z) - slope * place.y + shift);
        let part = ((thick - thinnest + EDGE) / (2.0 * EDGE)).clamp(0.0, 1.0);
        1.0 - (1.0 - THROUGH) * part * part * (3.0 - 2.0 * part)
    }

    /// What to add to a place at y = 0, counted from `origin`, to find the cloud before the light that comes from
    /// `towards`, each way from 0 up to [`REPEAT`].
    pub fn shift(&self, towards: DVec3, origin: DVec3) -> DVec2 {
        let shift = slope(towards) * (self.height - origin.y) + DVec2::new(origin.x, origin.z) - self.drift;
        DVec2::new(shift.x.rem_euclid(REPEAT), shift.y.rem_euclid(REPEAT))
    }

    /// Air counts as cloud from this [`thickness`] on. `None` without any clouds.
    pub fn thinnest(&self) -> Option<f64> {
        thinnest(self.cover)
    }
}

/// So much [`thickness`] or more is found in this share of the area.
pub(crate) fn thinnest(cover: f64) -> Option<f64> {
    let at = cover.clamp(0.0, 1.0) * 10.0;
    let i = (at as usize).min(9);
    (cover > 0.0).then(|| THICKER[i] + (THICKER[i + 1] - THICKER[i]) * (at - i as f64))
}

/// Metres sideways for each metre up toward the light. A light at the horizon would come from endlessly far.
fn slope(towards: DVec3) -> DVec2 {
    DVec2::new(towards.x, towards.z) / towards.y.max(0.02)
}

/// From 0 to 1, for a place in the layer.
pub(crate) fn thickness(place: DVec2) -> f64 {
    let mut at = place / CELL;
    let mut sum = 0.0;
    for (layer, share) in LAYERS.into_iter().enumerate() {
        sum += share * smooth(at, layer as u32);
        at = DVec2::new(2.0 * at.x + at.y, 2.0 * at.y - at.x);
    }
    sum
}

fn smooth(at: DVec2, layer: u32) -> f64 {
    let low = at.floor();
    let part = at - low;
    let part = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    let cell = low.as_ivec2();
    let corner = |x: i32, z: i32| random(cell.x + x, cell.y + z, layer);
    let (near, far) =
        (corner(0, 0) + (corner(1, 0) - corner(0, 0)) * part.x, corner(0, 1) + (corner(1, 1) - corner(0, 1)) * part.x);
    near + (far - near) * part.y
}

fn random(x: i32, z: i32, layer: u32) -> f64 {
    let around = |i: i32| (i & (CELLS - 1)) as u32;
    let mut h =
        around(x).wrapping_mul(0x8da6_b343) ^ around(z).wrapping_mul(0xd816_3841) ^ layer.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    f64::from(h >> 8) / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: DVec3 = DVec3::Y;

    fn everywhere() -> impl Iterator<Item = DVec2> {
        (0..400 * 400).map(|i| DVec2::new((i % 400) as f64, (i / 400) as f64) * (REPEAT / 400.0))
    }

    #[test]
    fn they_cover_as_much_as_they_should() {
        let mut thick: Vec<f64> = everywhere().map(thickness).collect();
        thick.sort_by(|a, b| b.total_cmp(a));
        let tenths: Vec<f64> = (0..11).map(|i| thick[(i * thick.len() / 10).min(thick.len() - 1)]).collect();
        for (is, said) in tenths.iter().zip(THICKER) {
            assert!((is - said).abs() < 0.01, "{tenths:.3?}");
        }
        for cover in [0.0, 0.25, 0.5, 0.9] {
            let clouds = Clouds { cover, height: 900.0, drift: DVec2::ZERO };
            let dark = everywhere().filter(|at| clouds.light(DVec3::new(at.x, 0.0, at.y), UP) < 0.6).count();
            let share = dark as f64 / everywhere().count() as f64;
            assert!((share - cover).abs() < 0.02, "{share} instead of {cover}");
        }
    }

    #[test]
    fn shadows_drift_with_them_and_reach_up() {
        let towards = DVec3::new(0.6, 0.5, -0.3).normalize();
        let now = Clouds { cover: 0.4, height: 900.0, drift: DVec2::new(1e6, -3e5) };
        let later = Clouds { drift: now.drift + DVec2::new(300.0, 150.0), ..now };
        for at in everywhere().step_by(97) {
            let place = DVec3::new(at.x, 3.0, at.y);
            let light = now.light(place, towards);
            assert!((later.light(place + DVec3::new(300.0, 0.0, 150.0), towards) - light).abs() < 1e-6);
            assert!((now.light(place + towards * 40.0, towards) - light).abs() < 1e-6);
            let on = DVec3::new(REPEAT, 0.0, -REPEAT);
            assert!((now.light(place + on, towards) - light).abs() < 1e-6);
        }
    }
}
