//! Keeps points out of poles, also fast ones that would pass through between two steps.

use eng_core::DVec3;

/// Points stay this far off a pole, metres. Without it, rounding could put one inside.
const GAP: f64 = 0.0001;

/// A round pole with round ends. No point of a cloth may be inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f64,
}

impl Pole {
    /// The nearest place on the line in the middle.
    fn middle(&self, place: DVec3) -> DVec3 {
        let along = self.to - self.from;
        let share = (place - self.from).dot(along) / along.length_squared().max(f64::MIN_POSITIVE);
        self.from + along * share.clamp(0.0, 1.0)
    }

    /// Metres from the surface. Less than 0 is inside.
    fn distance(&self, place: DVec3) -> f64 {
        place.distance(self.middle(place)) - self.radius
    }

    /// Where a point ends that wants to go from `start` to `end`.
    pub(crate) fn keep_out(&self, start: DVec3, end: DVec3) -> DVec3 {
        let reach = self.radius + GAP;
        if self.distance(start) - GAP > start.distance(end) {
            return end;
        }
        let side = (start - self.middle(start)).normalize_or(self.any_side());
        let middle = self.middle(end);
        let out = end - middle;
        if out.dot(side) > 0.0 {
            // Still on its side, so it may slide round.
            return if out.length() < reach { middle + out.normalize() * reach } else { end };
        }
        // Beyond the middle: through the pole, or past it. Only what passes beside it may go on.
        if self.passes(start, end) { end } else { end + side * (reach - out.dot(side)) }
    }

    /// Whether the way from `start` to `end` stays outside.
    fn passes(&self, start: DVec3, end: DVec3) -> bool {
        let way = start.distance(end);
        let mut gone = 0.0;
        // As far as the surface is away, there is nothing to hit. So many short steps mean that it nearly touches.
        for _ in 0..32 {
            if gone >= way {
                return self.distance(end) >= GAP;
            }
            let free = self.distance(start.lerp(end, gone / way));
            if free < GAP {
                return false;
            }
            gone += free;
        }
        false
    }

    /// For a point right on the middle line.
    fn any_side(&self) -> DVec3 {
        (self.to - self.from).normalize_or(DVec3::Y).any_orthonormal_vector()
    }
}

/// Which free points may meet which poles in this step, as (point, pole).
pub(crate) fn near(poles: &[Pole], start: &[DVec3], places: &[DVec3], light: &[f64]) -> Vec<(usize, usize)> {
    let mut near = Vec::new();
    for (number, pole) in poles.iter().enumerate() {
        for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
            // The threads move it too, about as far again. `keep_all_out` sees to the few that go further.
            if pole.distance(start[i]) < 2.0 * start[i].distance(places[i]) + 0.05 {
                near.push((i, number));
            }
        }
    }
    near
}

/// The last word of a step: no free point ends inside a pole.
pub(crate) fn keep_all_out(poles: &[Pole], start: &[DVec3], places: &mut [DVec3], light: &[f64]) {
    for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
        // Out of one pole can be into the next, where they cross.
        for _ in 0..8 {
            let before = places[i];
            places[i] = poles.iter().fold(before, |place, pole| pole.keep_out(start[i], place));
            if places[i] == before {
                break;
            }
        }
        if poles.iter().any(|pole| pole.distance(places[i]) < 0.0) {
            places[i] = start[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLE: Pole = Pole { from: DVec3::ZERO, to: DVec3::new(0.0, 2.0, 0.0), radius: 0.1 };

    #[test]
    fn a_fast_point_is_stopped_on_its_side() {
        // Each goes 3 m in one step, through a pole 20 cm thick, more and more beside its middle.
        for beside in [0.0, 0.03, 0.06, 0.09] {
            let end = POLE.keep_out(DVec3::new(-1.0, 1.0, beside), DVec3::new(2.0, 1.2, beside));
            assert!(end.x < 0.0 && POLE.distance(end) >= 0.0, "{beside} m beside the middle it ends at {end}");
        }
    }

    #[test]
    fn a_point_that_passes_beside_goes_on() {
        for (start, end) in [
            (DVec3::new(-1.0, 1.0, 0.11), DVec3::new(2.0, 1.0, 0.11)),
            (DVec3::new(-1.0, 2.2, 0.0), DVec3::new(2.0, 2.2, 0.0)),
            (DVec3::new(-1.0, 1.0, 0.0), DVec3::new(-0.2, 1.0, 0.0)),
        ] {
            assert_eq!(POLE.keep_out(start, end), end);
        }
    }

    #[test]
    fn a_pole_that_moved_over_a_point_pushes_it_out() {
        for start in [DVec3::new(0.05, 1.0, 0.0), DVec3::new(0.0, 1.0, 0.0), DVec3::new(0.0, 2.0, 0.0)] {
            let mut places = [start];
            keep_all_out(&[POLE], &[start], &mut places, &[1.0]);
            assert!(POLE.distance(places[0]) >= 0.0, "from {start} to {}", places[0]);
        }
    }
}
