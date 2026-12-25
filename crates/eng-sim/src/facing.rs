//! Where people look, and their steps. Only for pictures: it never changes how anyone moves.

use crate::*;

/// Slower than this is standing, m/s.
const STANDING: f64 = 0.15;
/// 5 degrees a step, so half a turn takes 0.6 s. Written out, because sine differs between systems.
const TURN: (f64, f64) = (0.08715574274765817, 0.9961946980917455);

/// Someone walking looks where they walk. Someone standing keeps looking at the same spot of what they stand on, so a
/// turning ship takes them along. Someone who hasn't walked yet looks ahead (-Z) as seen from there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Facing {
    /// Level and of length 1.
    way: DVec3,
    /// Where they are still turning to.
    wanted: Option<DVec3>,
    /// What they stand on, and `way` in its own space.
    on: Option<(BodyId, DVec3)>,
    /// What their feet were on, and where in its own space.
    feet: Option<(BodyId, DVec3)>,
    pub stride: Stride,
}

impl Facing {
    pub fn new(ground: Option<(BodyId, DQuat)>) -> Self {
        let way = ground.and_then(|(_, turned)| level(turned * DVec3::NEG_Z)).unwrap_or(DVec3::NEG_Z);
        Self { way, wanted: None, on: ground.map(|(id, _)| (id, DVec3::NEG_Z)), feet: None, stride: Stride::default() }
    }

    /// Call this after every step. `ground` is what they stand on, `None` in the air.
    pub fn step(&mut self, walk: DVec3, feet: DVec3, ground: Option<(BodyId, Pose)>) {
        self.walk(walk, feet, ground);
        let ground = ground.map(|(id, pose)| (id, pose.rotation));
        if let Some(way) = level(walk).filter(|_| walk.with_y(0.0).length() > STANDING) {
            self.wanted = Some(way);
        }
        if let Some(wanted) = self.wanted {
            self.way = turn(self.way, wanted);
            self.on = None;
            // Someone told to take half a step still turns all the way.
            if self.way == wanted {
                self.wanted = None;
            }
        }
        let Some((id, turned)) = ground else { return };
        match self.on {
            Some((on, local)) if on == id => self.way = level(turned * local).unwrap_or(self.way),
            _ => self.on = Some((id, turned.inverse() * self.way)),
        }
    }

    fn walk(&mut self, walk: DVec3, feet: DVec3, ground: Option<(BodyId, Pose)>) {
        // A hop over a sill doesn't end a walk.
        let Some((id, pose)) = ground else { return };
        if let Some((_, before)) = self.feet.filter(|(on, _)| *on == id) {
            let moved = (feet - pose.point_to_world(before)).with_y(0.0).length();
            let wants = walk.with_y(0.0).length() > STANDING;
            self.stride.walking = wants && moved > STANDING * DT;
            if self.stride.walking {
                self.stride.distance += moved;
            }
        }
        self.feet = Some((id, pose.point_to_local(feet)));
    }

    pub fn rotation(&self) -> DQuat {
        // Half the angle between -Z and `way`, without its sine.
        let (sin, cos) = (-self.way.x, -self.way.z);
        let w = ((1.0 + cos) / 2.0).max(0.0).sqrt();
        if w < 1e-6 {
            DQuat::from_xyzw(0.0, 1.0, 0.0, 0.0)
        } else {
            DQuat::from_xyzw(0.0, sin / (2.0 * w), 0.0, w).normalize()
        }
    }
}

fn level(way: DVec3) -> Option<DVec3> {
    way.with_y(0.0).try_normalize()
}

/// One step of turning round, the shorter way.
fn turn(from: DVec3, to: DVec3) -> DVec3 {
    let (sin, cos) = TURN;
    if from.dot(to) >= cos {
        return to;
    }
    let sin = if from.cross(to).y < 0.0 { -sin } else { sin };
    DVec3::new(from.x * cos + from.z * sin, 0.0, from.z * cos - from.x * sin).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship turned left by `degrees` that also rolls.
    fn deck(degrees: f64) -> Option<(BodyId, DQuat)> {
        Some((BodyId(1), DQuat::from_rotation_y(degrees.to_radians()) * DQuat::from_rotation_z(0.2)))
    }

    /// A step of someone whose feet don't matter.
    fn go(facing: &mut Facing, walk: DVec3, ground: Option<(BodyId, DQuat)>) {
        let ground = ground.map(|(id, rotation)| (id, Pose { rotation, ..Pose::IDENTITY }));
        facing.step(walk, DVec3::ZERO, ground);
    }

    fn looks(facing: &Facing) -> DVec3 {
        facing.rotation() * DVec3::NEG_Z
    }

    #[test]
    fn a_walker_looks_where_he_walks_however_far_the_ship_has_turned() {
        let mut facing = Facing::new(deck(0.0));
        for step in 0..600 {
            go(&mut facing, DVec3::new(1.4, 0.0, 0.0), deck(f64::from(step) * 0.05));
        }
        assert!(looks(&facing).distance(DVec3::X) < 1e-9, "{}", looks(&facing));
        // He stops at 30 degrees, and she turns another 40.
        (0..=400).for_each(|step| go(&mut facing, DVec3::ZERO, deck(30.0 + f64::from(step) * 0.1)));
        let turned = DQuat::from_rotation_y(40f64.to_radians()) * DVec3::X;
        assert!(looks(&facing).distance(turned) < 0.03, "{} {turned}", looks(&facing));
    }

    #[test]
    fn someone_who_never_walked_looks_ahead_and_stays_so() {
        let mut facing = Facing::new(deck(120.0));
        (0..36_000).for_each(|step| go(&mut facing, DVec3::ZERO, deck(120.0 + 20.0 * f64::from(step % 400) / 400.0)));
        go(&mut facing, DVec3::ZERO, deck(90.0));
        assert!(looks(&facing).distance(DVec3::NEG_X) < 1e-9, "{}", looks(&facing));
    }

    #[test]
    fn half_a_step_turns_all_the_way_round() {
        let mut facing = Facing::new(None);
        go(&mut facing, DVec3::Z, None);
        assert!(looks(&facing).distance(DVec3::Z) > 1.9);
        (0..36).for_each(|_| go(&mut facing, DVec3::ZERO, None));
        assert!(looks(&facing).distance(DVec3::Z) < 1e-9);
    }

    #[test]
    fn steps_are_counted_on_the_deck_not_over_the_sea() {
        let mut facing = Facing::new(deck(0.0));
        let mut run = |ticks: std::ops::Range<u32>, walk: f64, real: f64, from: f64| {
            for tick in ticks.clone() {
                // She sails 5 m/s to starboard and turns, he walks along her deck.
                let time = f64::from(tick) * DT;
                let rotation = DQuat::from_rotation_y(time * 0.1);
                let ship = Pose { position: DVec3::X * 5.0 * time, rotation };
                let feet = DVec3::new(3.0, 2.0, from - real * f64::from(tick - ticks.start) * DT);
                facing.step(ship.rotation * DVec3::NEG_Z * walk, ship.point_to_world(feet), Some((BodyId(1), ship)));
            }
            facing.stride
        };
        let walked = run(0..601, 1.2, 1.2, 0.0);
        assert!(walked.walking && (walked.distance - 12.0).abs() < 1e-6, "{walked:?}");
        // He pushes against a wall, then stands, while she sails on.
        for wanted in [1.2, 0.0] {
            let still = run(601..700, wanted, 0.0, -12.0);
            assert!(!still.walking && (still.distance - 12.0).abs() < 1e-6, "{still:?}");
        }
    }
}
