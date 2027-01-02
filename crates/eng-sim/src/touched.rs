//! What touches a hull, for the water she carries along.
//!
//! Physics works out what touches a body within its step, against her own mass alone. The water around her has to be moved
//! too, and it can weigh many times as much as she does. So whatever of her change of speed nothing else explains came from
//! what stands on her, pulls or hits her, and [`eng_ocean::hull_water`] weighs it together with all else a step later.
//!
//! What lies on her presses in every step. A step late is too late for that: she would be pushed down and lifted again each
//! time, and be left with the last push when it goes. So [`lasting`] says what to expect in this one. Whatever comes otherwise is put right a step later, so nothing is counted twice or lost.

use eng_core::*;
use eng_ocean::Afloat;
use serde::{Deserialize, Serialize};

/// Changes of speed below these, m/s and 1/s, are rounding. Nothing touched her, and she moves as she did before there was
/// any of this.
const ROUNDING: (f64, f64) = (1e-5, 1e-6);
const STILL: Motion = Motion { linear: DVec3::ZERO, angular: DVec3::ZERO };

/// Changes of speed in one step, against her own mass.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Touched {
    /// How she would move now if nothing had touched her in the step before.
    free: Motion,
    /// What touched her in the step before that.
    last: Motion,
    /// What was expected to touch her in the step before.
    expected: Motion,
}

impl Touched {
    /// What the water has to weigh in the step that begins now: what it didn't know of, and what it can expect. `body` then
    /// moves as she did before the first of these, because she can't have all of that speed with the water to move as well.
    pub fn weighs(before: Option<Touched>, body: &mut Afloat) -> (Touched, Option<[ForceAt; 3]>) {
        let Some(Touched { free, last, expected }) = before else {
            return (Touched { free: body.motion, last: STILL, expected: STILL }, None);
        };
        let mut now = add(body.motion, free, -1.0);
        if now.linear.length() < ROUNDING.0 && now.angular.length() < ROUNDING.1 {
            now = STILL;
        }
        let next = Motion { linear: lasting(last.linear, now.linear), angular: lasting(last.angular, now.angular) };
        let unknown = add(now, expected, -1.0);
        body.motion = add(body.motion, unknown, -1.0);
        (Touched { free, last: now, expected: next }, forces(body, &add(unknown, next, 1.0)))
    }

    /// `forces` are all that push her in the step that begins now, but for gravity and what touches her.
    pub fn leaves(&mut self, body: &Afloat, forces: &[ForceAt]) {
        let turn = |push: &ForceAt| (push.point - body.center_of_mass).cross(push.force);
        let force: DVec3 = forces.iter().map(|push| push.force).sum();
        let turning: DVec3 = forces.iter().map(turn).sum();
        let change = Motion {
            linear: (force / body.mass - DVec3::Y * GRAVITY) * DT,
            angular: body.inverse_inertia * turning * DT,
        };
        self.free = add(body.motion, change, 1.0);
    }
}

fn add(a: Motion, b: Motion, times: f64) -> Motion {
    Motion { linear: a.linear + b.linear * times, angular: a.angular + b.angular * times }
}

/// The push after these two. It fades as much again as it just did, like the knocks of something that lands, and one that
/// doesn't fade stays. One that grows or has just begun may be a knock, so no more is expected than came twice.
fn lasting(before: DVec3, now: DVec3) -> DVec3 {
    let left = if before == DVec3::ZERO { 0.0 } else { before.dot(now) / before.length_squared() };
    before * left.clamp(0.0, 1.0).powi(2)
}

/// What changes her speed like this in one step: a force at her centre of mass, and two that only turn her.
fn forces(body: &Afloat, change: &Motion) -> Option<[ForceAt; 3]> {
    if *change == STILL || body.inverse_inertia.determinant() <= 0.0 {
        return None;
    }
    let (force, turning) = (change.linear * body.mass / DT, body.inverse_inertia.inverse() * change.angular / DT);
    let aside = turning.try_normalize().map_or(DVec3::X, |axis| axis.any_orthonormal_vector());
    let half = turning.cross(aside) / 2.0;
    let center = body.center_of_mass;
    Some([
        ForceAt { force, point: center },
        ForceAt { force: half, point: center + aside },
        ForceAt { force: -half, point: center - aside },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: ForceAt = ForceAt { force: DVec3::new(0.0, 4000.0, 10.0), point: DVec3::new(1.0, 0.0, 0.0) };
    const TOUCH: ForceAt = ForceAt { force: DVec3::new(50.0, -700.0, 0.0), point: DVec3::new(-1.0, 1.0, 1.0) };

    /// Force and turning that the water is told of in each step, if `touches` happen in the steps before.
    fn told(touches: &[f64]) -> Vec<(DVec3, DVec3)> {
        let mut body = Afloat {
            mass: 300.0,
            inverse_inertia: DMat3::from_diagonal(DVec3::new(0.01, 0.002, 0.005)),
            pose: Pose::IDENTITY,
            center_of_mass: DVec3::new(0.3, 1.0, -2.0),
            motion: Motion { linear: DVec3::new(1.0, 0.0, -3.0), angular: DVec3::new(0.1, 0.0, 0.2) },
        };
        let mut before = None;
        let mut told = vec![];
        for times in touches {
            let (mut touched, _) = Touched::weighs(before, &mut body.clone());
            touched.leaves(&body, &[KNOWN]);
            let mut all = touched;
            all.leaves(&body, &[KNOWN, ForceAt { force: TOUCH.force * *times, ..TOUCH }]);
            (body.motion, before) = (all.free, Some(touched));
            let (_, pushes) = Touched::weighs(before, &mut body.clone());
            told.push(pushes.iter().flatten().fold((DVec3::ZERO, DVec3::ZERO), |(force, turn), push| {
                (force + push.force, turn + (push.point - body.center_of_mass).cross(push.force))
            }));
        }
        told
    }

    /// As many times `TOUCH`, in each step.
    fn is(touches: &[f64], wanted: &[f64]) {
        let arm = TOUCH.point - DVec3::new(0.3, 1.0, -2.0);
        for (found, times) in told(touches).into_iter().zip(wanted) {
            let (force, turn) = (TOUCH.force * *times, arm.cross(TOUCH.force) * *times);
            assert!(
                found.0.distance(force) < 1e-6 && found.1.distance(turn) < 1e-6,
                "{found:?}, not {force} and {turn}"
            );
        }
    }

    #[test]
    fn what_touches_her_is_told_once_in_all() {
        is(&[0.0, 0.0], &[0.0, 0.0]);
        // A knock, a step late.
        is(&[1.0, 0.0, 0.0], &[1.0, 0.0, 0.0]);
        // A load: twice when it is known to last, and once less when it has gone.
        is(&[1.0, 1.0, 1.0, 0.0, 0.0], &[1.0, 2.0, 1.0, -1.0, 0.0]);
        // One that lands hard and then lies there.
        is(&[5.0, 1.0, 1.0], &[5.0, 1.2, 1.8]);
        // One that grows.
        is(&[1.0, 3.0, 3.0], &[1.0, 4.0, 5.0]);
        // To and fro isn't expected.
        is(&[1.0, -1.0, 1.0], &[1.0, -1.0, 1.0]);
    }
}
