//! Where people look. Only for pictures: it never changes how anyone moves.

use crate::*;

/// Slower than this is standing, m/s.
const STANDING: f64 = 0.15;
/// 5 degrees a step, so half a turn takes 0.6 s. Written out, because sine differs between systems.
const TURN: (f64, f64) = (0.08715574274765817, 0.9961946980917455);

/// Someone walking looks where they walk. Someone standing keeps looking at the same spot of what they stand on, so a
/// turning ship takes them along. Someone who hasn't walked yet looks ahead (-Z) as seen from there.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Facing {
    /// Level and of length 1.
    way: DVec3,
    /// Where they are still turning to.
    wanted: Option<DVec3>,
    /// What they stand on, and `way` in its own space.
    on: Option<(BodyId, DVec3)>,
}

impl Facing {
    pub fn new(ground: Option<(BodyId, DQuat)>) -> Self {
        let way = ground.and_then(|(_, turned)| level(turned * DVec3::NEG_Z)).unwrap_or(DVec3::NEG_Z);
        Self { way, wanted: None, on: ground.map(|(id, _)| (id, DVec3::NEG_Z)) }
    }

    /// Call this after every step. `ground` is what they stand on, `None` in the air.
    pub fn step(&mut self, walk: DVec3, ground: Option<(BodyId, DQuat)>) {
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

    /// Whether it can have come from here, and not from a damaged file.
    pub fn is_fine(&self) -> bool {
        let level = [Some(self.way), self.wanted].into_iter().flatten().all(|way| way.y.abs() < 1e-6);
        let ways = [Some(self.way), self.wanted, self.on.map(|(_, way)| way)];
        level && ways.into_iter().flatten().all(|way| (way.length() - 1.0).abs() < 1e-6)
    }

    /// What they stand on, or stood on last.
    pub fn on(&self) -> Option<BodyId> {
        self.on.map(|(id, _)| id)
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

    fn looks(facing: &Facing) -> DVec3 {
        facing.rotation() * DVec3::NEG_Z
    }

    #[test]
    fn a_walker_looks_where_he_walks_however_far_the_ship_has_turned() {
        let mut facing = Facing::new(deck(0.0));
        for step in 0..600 {
            facing.step(DVec3::new(1.4, 0.0, 0.0), deck(f64::from(step) * 0.05));
        }
        assert!(looks(&facing).distance(DVec3::X) < 1e-9, "{}", looks(&facing));
        // He stops at 30 degrees, and she turns another 40.
        (0..=400).for_each(|step| facing.step(DVec3::ZERO, deck(30.0 + f64::from(step) * 0.1)));
        let turned = DQuat::from_rotation_y(40f64.to_radians()) * DVec3::X;
        assert!(looks(&facing).distance(turned) < 0.03, "{} {turned}", looks(&facing));
    }

    #[test]
    fn someone_who_never_walked_looks_ahead_and_stays_so() {
        let mut facing = Facing::new(deck(120.0));
        (0..36_000).for_each(|step| facing.step(DVec3::ZERO, deck(120.0 + 20.0 * f64::from(step % 400) / 400.0)));
        facing.step(DVec3::ZERO, deck(90.0));
        assert!(looks(&facing).distance(DVec3::NEG_X) < 1e-9, "{}", looks(&facing));
    }

    #[test]
    fn half_a_step_turns_all_the_way_round() {
        let mut facing = Facing::new(None);
        facing.step(DVec3::Z, None);
        assert!(looks(&facing).distance(DVec3::Z) > 1.9);
        (0..36).for_each(|_| facing.step(DVec3::ZERO, None));
        assert!(looks(&facing).distance(DVec3::Z) < 1e-9);
    }
}
