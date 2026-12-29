//! From where nobody can see out, so that what is only outdoors isn't drawn: the sea.
//!
//! Rays go out from everywhere an eye there can be, in all directions, and through the model's own triangles as they are
//! drawn. So a hatch, a gun port, a door or a gap between planks is what it is, and nobody has to say where they are.
//! What moves by itself, as a hatch's cover may, never counts as closed. It is worked out beside the pictures, only where
//! the eye is, and lasts, because it is in the ship's own space. Until then the eye sees out.

use super::*;
use crate::models::Slice;

/// Metres. An eye's place on board is a cube this wide.
const WIDE: f32 = 0.25;
/// Metres. It may be this far beside it, so that things are there before they come into sight.
const LEAD: f32 = 0.1;
/// Metres. What is nearer than this hides nothing: the camera would cut through it.
const CLOSE: f32 = 0.25;
/// The farthest that a camera may cut, or a corner of its picture were farther away than [`CLOSE`].
const CUTS: f32 = 0.11;
/// How many rays go out in each direction.
const LOOKS: usize = 48;
/// So many first say whether it is worth it.
const FIRST: usize = 512;
/// How far beside the picture an opening still counts, as the sine of an angle. A quick turn takes that long in one picture.
const BESIDE: f32 = 0.2;
/// At more places than this, what is known is forgotten.
const MOST: usize = 4096;

/// What an eye at one place sees of the open.
pub(super) enum Outlook {
    /// So much that nobody asks where.
    Open,
    /// In which directions it sees out, more rather than less.
    Through(Box<[bool; DIRECTIONS]>),
}

pub(super) fn place(eye: Vec3) -> IVec3 {
    (eye / WIDE).floor().as_ivec3()
}

impl Outlook {
    pub(super) fn new(walls: &Walls, place: IVec3) -> Self {
        let gets_out = |i: usize, direction: usize| {
            let [x, y, z, a, b] = spread(i);
            let from = place.as_vec3() * WIDE - LEAD + Vec3::new(x, y, z) * (WIDE + 2.0 * LEAD);
            let way = way(direction, a, b);
            walls.stopped(from + way * CLOSE, way, f32::INFINITY, Stops::Coming).is_infinite()
        };
        // A step that shares no divisor with how many directions there are.
        if (0..FIRST).filter(|i| gets_out(*i, i * 601 % DIRECTIONS)).count() > FIRST / 4 {
            return Self::Open;
        }
        let mut out = [false; DIRECTIONS];
        for i in 0..DIRECTIONS * LOOKS {
            let direction = i % DIRECTIONS;
            out[direction] = out[direction] || gets_out(i, direction);
        }
        // Between the rays.
        let wider = |i: usize| {
            let (side, x, y) = (i / (SQUARES * SQUARES), i / SQUARES % SQUARES, i % SQUARES);
            let near = [-0.5, 0.5, 1.5];
            near.iter().any(|a| near.iter().any(|b| out[direction(way((side * SQUARES + x) * SQUARES + y, *a, *b))]))
        };
        Self::Through((0..DIRECTIONS).map(wider).collect::<Vec<_>>().try_into().unwrap())
    }

    /// Whether the open can be in the picture. `turned` is how the ship lies.
    fn shows(&self, turned: Quat, eye: &GlobalTransform, lens: &PerspectiveProjection) -> bool {
        let Self::Through(out) = self else { return true };
        let view = Slice::new(eye, lens, 0.0, 2.0);
        let seen = |i: usize| view.reached(eye.translation() + turned * way(i, 0.5, 0.5), BESIDE, Vec3::ZERO);
        lens.near > CUTS || out.iter().enumerate().any(|(i, out)| *out && seen(i))
    }
}

impl Hulls {
    /// Whether planks keep all that isn't aboard out of the picture. `ships` are the places of those that are drawn. When
    /// in doubt they don't. With `wait` it is worked out at once, for pictures that are kept.
    pub(crate) fn shut_in<'a>(
        &mut self,
        ships: impl Iterator<Item = (&'a Hides, Vec3, Quat)>,
        eye: &GlobalTransform,
        lens: &PerspectiveProjection,
        wait: bool,
    ) -> bool {
        let mut shut = false;
        for (hides, at, turned) in ships {
            let Some(hull) = self.each.get_mut(&hides.0) else { continue };
            if wait && let Some(walls) = hull.building.take() {
                hull.walls = Some(Arc::new(block_on(walls)));
            }
            let Some(walls) = &hull.walls else { continue };
            let own = turned.inverse() * (eye.translation() - at);
            if !walls.holds(own) {
                continue;
            }
            let place = place(own);
            if hull.outlooks.len() > MOST {
                hull.outlooks.clear();
            }
            if wait && !hull.outlooks.contains_key(&place) {
                hull.outlooks.insert(place, Outlook::new(walls, place));
            }
            match hull.outlooks.get(&place) {
                Some(outlook) => shut |= !outlook.shows(turned, eye, lens),
                None => hull.looked_from = Some(place),
            }
        }
        shut
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::room, *};

    const AT: Vec3 = Vec3::new(40.0, 2.0, -7.0);

    fn turned() -> Quat {
        Quat::from_euler(EulerRot::YXZ, 0.7, 0.05, -0.2)
    }

    fn lens() -> PerspectiveProjection {
        PerspectiveProjection { fov: 65_f32.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() }
    }

    fn hulls(walls: Walls) -> Hulls {
        let each = [(AssetId::default(), Hull::new(Some(Arc::new(walls))))].into_iter().collect();
        Hulls { each, workers: None }
    }

    /// `eye` and `to` in the ship's space. The ship lies somewhere else, and leans.
    fn asks(hulls: &mut Hulls, eye: Vec3, to: Vec3, wait: bool) -> bool {
        let place = Transform::from_translation(eye).looking_at(to, Vec3::Y);
        let world = Transform::from_translation(AT).with_rotation(turned()) * place;
        let hides = Hides(AssetId::default());
        hulls.shut_in([(&hides, AT, turned())].into_iter(), &world.into(), &lens(), wait)
    }

    fn shut_in(walls: Walls, eye: Vec3, to: Vec3) -> bool {
        asks(&mut hulls(walls), eye, to, true)
    }

    const EYE: Vec3 = Vec3::new(-1.0, 1.2, -3.0);
    const HATCH: Vec3 = Vec3::new(0.0, 2.2, 0.0);
    const PORT: Vec3 = Vec3::new(4.0, 1.0, -3.0);

    #[test]
    fn nobody_sees_out_of_a_closed_room() {
        for to in [HATCH, PORT, Vec3::ZERO, Vec3::new(-4.0, 1.0, -8.0), Vec3::new(-1.0, 0.0, -3.1)] {
            assert!(shut_in(room(0.0, 0.0), EYE, to), "to {to}");
        }
    }

    #[test]
    fn whoever_looks_at_an_opening_sees_out() {
        for (walls, opening) in [((1.0, 0.0), HATCH), ((0.0, 0.25), PORT), ((0.1, 0.0), HATCH), ((0.0, 0.05), PORT)] {
            let walls = || room(walls.0, walls.1);
            assert!(!shut_in(walls(), EYE, opening), "{opening}");
            // At the edge of the picture, and right beside it.
            for turn in [-0.8, 0.8, -0.95, 0.95] {
                let to = EYE + Quat::from_axis_angle(Vec3::Y, turn) * (opening - EYE);
                assert!(!shut_in(walls(), EYE, to), "{opening}, turned by {turn}");
            }
            // With it behind him.
            assert!(shut_in(walls(), EYE, EYE * 2.0 - opening), "{opening} behind him");
        }
    }

    #[test]
    fn outside_and_in_an_opening_everyone_sees_out() {
        let far = Vec3::new(0.0, 1.0, -7.0);
        for eye in [Vec3::new(0.5, 3.0, 0.5), Vec3::new(9.0, 1.0, 0.0), HATCH + Vec3::Y * 0.05, PORT, HATCH] {
            for to in [far, eye + Vec3::new(1.0, 0.1, 0.3)] {
                assert!(!shut_in(room(1.0, 0.25), eye, to), "from {eye} to {to}");
            }
        }
        // So near to a plank that the camera could cut through it.
        assert!(!shut_in(room(0.0, 0.0), Vec3::new(3.9, 1.0, 0.0), Vec3::new(9.0, 1.0, 0.0)));
    }

    /// Of a plank seen from the side that isn't drawn, nothing is in the picture.
    #[test]
    fn planks_count_only_from_the_side_that_is_drawn() {
        let one_sided = |inwards: bool| {
            let turn = |t: &Triangle| {
                let corners = [t.corner, t.corner + t.sides[0], t.corner + t.sides[1]].map(Vec3::from);
                let front = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                let out = front.dot(corners[0] - Vec3::Y) > 0.0;
                (if out == inwards { [corners[0], corners[2], corners[1]] } else { corners }, false)
            };
            Walls::new(room(0.0, 0.0).triangles.iter().map(turn).collect())
        };
        assert!(shut_in(one_sided(true), EYE, PORT));
        assert!(!shut_in(one_sided(false), EYE, PORT));
    }

    /// The sea stays until it is known, and is back in the same picture in which he turns to an opening.
    #[test]
    fn nothing_is_left_out_before_it_is_known() {
        let mut world = World::new();
        world.insert_resource(hulls(room(1.0, 0.0)));
        let schedule = &mut Schedule::default();
        schedule.add_systems(look_out);
        let (away, eye) = (EYE + Vec3::new(-1.0, -0.2, -2.0), EYE);
        assert!(!asks(&mut world.resource_mut::<Hulls>(), eye, away, false), "nobody knows yet");
        for _ in 0..4000 {
            schedule.run(&mut world);
            let mut hulls = world.resource_mut::<Hulls>();
            if asks(&mut hulls, eye, away, false) {
                assert!(!asks(&mut hulls, eye, HATCH, false), "he turns to the hatch");
                assert!(!asks(&mut hulls, eye + Vec3::X, away, false), "he went to where nobody knows it");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never known");
    }

    /// A wall that loses a plank is another model. What was known of the first one doesn't count for it.
    #[test]
    fn a_wall_that_opens_shows_the_sea() {
        let mut hulls = hulls(room(0.0, 0.0));
        assert!(asks(&mut hulls, EYE, PORT, true));
        hulls.each.insert(AssetId::default(), Hull::new(Some(Arc::new(room(0.0, 0.25)))));
        assert!(!asks(&mut hulls, EYE, PORT, true));
    }

    /// Every ray from any eye near a place that gets out must be in a direction that counts as open.
    #[test]
    fn no_way_out_is_missed() {
        let walls = room(0.2, 0.05);
        let place = place(EYE);
        let Outlook::Through(out) = Outlook::new(&walls, place) else { panic!("open") };
        let mut found = 0;
        for i in 0..400_000 {
            let [x, y, z, a, b] = spread(i + 7_000_000);
            let from = (place.as_vec3() + Vec3::new(x, y, z)) * WIDE;
            let way = way(i % DIRECTIONS, a, b);
            if walls.stopped(from, way, f32::INFINITY, Stops::Coming).is_infinite() {
                found += 1;
                assert!(out[direction(way)], "from {from} to {way}");
            }
        }
        assert!(found > 100, "only {found}");
        assert!(out.iter().filter(|out| **out).count() < DIRECTIONS / 8, "too much counts as open");
    }
}
