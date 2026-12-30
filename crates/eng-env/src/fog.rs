//! Banks of fog that hang over sea or land and drift by. A picture asks for them at half a million places, so this is plain
//! enough to be worked out on a graphics card: `crates/eng-bevy/src/cinema/fog.wesl` has the same few lines.

use crate::clouds::{REPEAT, thickness, thinnest};
use eng_core::{DVec2, DVec3};

/// Metres across the largest banks are half of those of the largest clouds.
const FINER: f64 = 2.0;
/// How much the thickness of the pattern changes from the edge of a bank to its middle.
const EDGE: f64 = 0.16;
/// A bank is flat at its edge and this much higher in its middle.
const SWELLS: f64 = 0.7;
/// Half of the light that fog takes from a beam it sends on nearly straight ahead, so it arrives all the same.
const LOST: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// Metres after which only 2% of the contrast is left, in the middle of a bank.
    pub sight: f64,
    /// Metres above y = 0 up to which the thickest banks reach.
    pub height: f64,
    /// The share of the area with fog, from 0 to 1.
    pub cover: f64,
    /// How far they have drifted, world (x, z), metres.
    pub drift: DVec2,
}

impl Fog {
    /// How thick it is at a place: the light that is left falls by 1/e in one over this many metres. And metres from there
    /// up to the top of the bank.
    pub fn at(&self, place: DVec3) -> (f64, f64) {
        let Some(thinnest) = self.thinnest() else { return (0.0, 0.0) };
        let along = DVec2::new(place.x, place.z) + self.shift(DVec3::ZERO);
        let part = ((thickness(along * FINER) - thinnest) / EDGE).clamp(0.0, 1.0);
        let middle = part * part * (3.0 - 2.0 * part);
        let top = self.height * (1.0 - SWELLS + SWELLS * middle);
        let up = ((place.y / top - 0.4) / 0.6).clamp(0.0, 1.0);
        (self.thickest() * middle * (1.0 - up * up * (3.0 - 2.0 * up)), (top - place.y).max(0.0))
    }

    /// The share of the light coming from `towards` that gets to `place`.
    pub fn light(&self, place: DVec3, towards: DVec3) -> f64 {
        let (thick, above) = self.at(place);
        (-LOST * thick * above / towards.y.max(0.05)).exp()
    }

    /// The pattern counts as fog from this much on. `None` without any.
    pub fn thinnest(&self) -> Option<f64> {
        thinnest(self.cover)
    }

    /// See [`Fog::at`].
    pub fn thickest(&self) -> f64 {
        50f64.ln() / self.sight
    }

    /// What to add to a place counted from `origin` to find its fog, each way from 0 up to [`REPEAT`].
    pub fn shift(&self, origin: DVec3) -> DVec2 {
        let shift = DVec2::new(origin.x, origin.z) - self.drift;
        DVec2::new(shift.x.rem_euclid(REPEAT), shift.y.rem_euclid(REPEAT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOG: Fog = Fog { sight: 200.0, height: 30.0, cover: 0.5, drift: DVec2::ZERO };

    fn places() -> impl Iterator<Item = DVec3> {
        (0..300 * 300).map(|i| DVec3::new((i % 300) as f64 * 37.0, 1.0, (i / 300) as f64 * 37.0))
    }

    #[test]
    fn half_of_the_area_has_fog_and_none_of_it_reaches_above_its_height() {
        let foggy = places().filter(|&at| FOG.at(at).0 > 0.0).count() as f64 / places().count() as f64;
        assert!((foggy - 0.5).abs() < 0.03, "{foggy}");
        assert!(places().all(|at| FOG.at(at + DVec3::Y * 30.0).0 == 0.0));
        assert_eq!(Fog { cover: 0.0, ..FOG }.at(DVec3::ZERO), (0.0, 0.0));
    }

    #[test]
    fn in_the_middle_one_sees_as_far_as_it_says() {
        let thickest = places().map(|at| FOG.at(at).0).fold(0.0, f64::max);
        assert!(((-thickest * FOG.sight).exp() - 0.02).abs() < 1e-3);
    }

    #[test]
    fn it_drifts_and_takes_more_light_from_a_low_sun() {
        let foggy = places().find(|&at| FOG.at(at).0 > 0.9 * FOG.thickest()).unwrap();
        let gone = DVec2::new(5000.0, -700.0);
        let later = Fog { drift: gone, ..FOG };
        let (now, then) = (FOG.at(foggy).0, later.at(foggy + DVec3::new(gone.x, 0.0, gone.y)).0);
        assert!((now - then).abs() < 1e-9);
        let (noon, evening) = (FOG.light(foggy, DVec3::Y), FOG.light(foggy, DVec3::new(1.0, 0.1, 0.0).normalize()));
        assert!(noon > 0.6 && evening < 0.3, "{noon} {evening}");
    }
}
