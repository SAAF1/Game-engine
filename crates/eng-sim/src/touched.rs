//! What touched a hull in the step before, for the water she carries along.
//!
//! Physics works out what touches a body within its step, against her own mass alone. The water around her has to be moved
//! too, and it can weigh many times as much as she does. So whatever of her change of speed nothing else explains came from
//! what stands on her, pulls or hits her, and [`eng_ocean::hull_water`] weighs it together with all else a step later.

use eng_core::*;

/// Changes of speed below these, m/s and 1/s, are rounding. Nothing touched her, and she moves as she did before there was
/// any of this.
const ROUNDING: (f64, f64) = (1e-5, 1e-6);

/// How a hull moves after the step that begins now if nothing touches her. `forces` are all that push her, but for gravity.
pub(crate) fn free(body: &eng_ocean::Afloat, forces: &[ForceAt]) -> Motion {
    let turn = |push: &ForceAt| (push.point - body.center_of_mass).cross(push.force);
    let force: DVec3 = forces.iter().map(|push| push.force).sum();
    let turning: DVec3 = forces.iter().map(turn).sum();
    Motion {
        linear: body.motion.linear + (force / body.mass - DVec3::Y * GRAVITY) * DT,
        angular: body.motion.angular + body.inverse_inertia * turning * DT,
    }
}

/// What made her move like this and not like `free`: a force at her centre of mass, and two that only turn her.
pub(crate) fn touched(body: &eng_ocean::Afloat, free: &Motion) -> Option<[ForceAt; 3]> {
    let (linear, angular) = (body.motion.linear - free.linear, body.motion.angular - free.angular);
    if linear.length() < ROUNDING.0 && angular.length() < ROUNDING.1 {
        return None;
    }
    let inertia = body.inverse_inertia;
    if !(inertia.determinant() > 0.0) {
        return None;
    }
    let (force, turning) = (linear * body.mass / DT, inertia.inverse() * angular / DT);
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

    #[test]
    fn what_touched_her_is_found_again() {
        let body = eng_ocean::Afloat {
            mass: 300.0,
            inverse_inertia: DMat3::from_diagonal(DVec3::new(0.01, 0.002, 0.005)),
            pose: Pose::IDENTITY,
            center_of_mass: DVec3::new(0.3, 1.0, -2.0),
            motion: Motion { linear: DVec3::new(1.0, 0.0, -3.0), angular: DVec3::new(0.1, 0.0, 0.2) },
        };
        let known = [ForceAt { force: DVec3::new(0.0, 4000.0, 10.0), point: DVec3::new(1.0, 0.0, 0.0) }];
        let touch = [ForceAt { force: DVec3::new(50.0, -700.0, 0.0), point: DVec3::new(-1.0, 1.0, 1.0) }];
        let alone = free(&body, &known);
        assert!(touched(&eng_ocean::Afloat { motion: alone, ..body }, &alone).is_none());
        let motion = free(&body, &[known[0], touch[0]]);
        let found = touched(&eng_ocean::Afloat { motion, ..body }, &alone).unwrap();
        let sum = |pushes: &[ForceAt]| {
            pushes.iter().fold((DVec3::ZERO, DVec3::ZERO), |(force, turn), push| {
                (force + push.force, turn + (push.point - body.center_of_mass).cross(push.force))
            })
        };
        let (is, wanted) = (sum(&found), sum(&touch));
        assert!(is.0.distance(wanted.0) < 1e-6 && is.1.distance(wanted.1) < 1e-6, "{is:?}, not {wanted:?}");
    }
}
