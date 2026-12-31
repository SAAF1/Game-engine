//! The fixed test objects of Milestone 1, from `docs/specs/M1-INTERFACES.md`.
#![allow(dead_code)]

use eng_core::*;
use eng_physics::*;
use std::f64::consts::TAU;

pub fn at(x: f64, y: f64, z: f64) -> Pose {
    Pose { position: DVec3::new(x, y, z), rotation: DQuat::IDENTITY }
}

pub fn body(kind: BodyKind, layer: Layer, shape: Shape, pose: Pose, mass: f64) -> BodyDesc {
    BodyDesc {
        kind,
        layer,
        shape,
        pose,
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    }
}

pub fn cuboid(x: f32, y: f32, z: f32) -> Shape {
    Shape::Box { half: Vec3::new(x, y, z) }
}

pub fn floor() -> BodyDesc {
    body(BodyKind::Static, Layer::World, cuboid(50.0, 0.5, 50.0), at(0.0, -0.5, 0.0), 0.0)
}

/// 56 m long, 14 m wide, 9 m deep, hollow, with 1.2 m sides. The origin is the middle of the deck.
pub fn test_hull(kind: BodyKind) -> BodyDesc {
    let wall = 0.1; // half thickness
    let part =
        |x: f32, y: f32, z: f32, half: [f32; 3]| (at(x.into(), y.into(), z.into()), cuboid(half[0], half[1], half[2]));
    let (middle, half_height) = (-3.9, 5.1); // the walls run from the keel to the top of the sides
    let parts = vec![
        part(0.0, -wall, 0.0, [7.0, wall, 28.0]),
        part(0.0, -9.0 + wall, 0.0, [7.0, wall, 28.0]),
        part(7.0 - wall, middle, 0.0, [wall, half_height, 28.0]),
        part(-7.0 + wall, middle, 0.0, [wall, half_height, 28.0]),
        part(0.0, middle, 28.0 - wall, [7.0, half_height, wall]),
        part(0.0, middle, -28.0 + wall, [7.0, half_height, wall]),
    ];
    let mut hull = body(kind, Layer::Hull, Shape::Compound { parts }, Pose::IDENTITY, 3_500_000.0);
    hull.center_of_mass = Some(DVec3::new(0.0, -5.0, 0.0));
    hull
}

/// The rolling deck: 15 degrees of roll and 6 of pitch. The spec leaves the periods open; 10 s and
/// 7 s suit a ship of this size. It turns about the centre of mass, as a floating hull does.
pub fn rolling(t: f64) -> Pose {
    rocking(t, 15.0)
}

/// Rolls by up to `roll` degrees, with 6 of pitch.
pub fn rocking(t: f64, roll: f64) -> Pose {
    let swing = |degrees: f64, period: f64| degrees.to_radians() * (TAU * t / period).sin();
    let rotation = DQuat::from_rotation_x(swing(6.0, 7.0)) * DQuat::from_rotation_z(swing(roll, 10.0));
    let center = DVec3::new(0.0, -5.0, 0.0);
    Pose { position: center - rotation * center, rotation }
}

/// Ten 20 kg crates of 0.8 m, in two columns of five.
pub fn add_crates(world: &mut World) -> Vec<BodyId> {
    let crates = (0..10).map(|i| {
        let pose = at(if i < 5 { -2.0 } else { 2.0 }, 0.4 + 0.8 * f64::from(i % 5), 0.0);
        body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0)
    });
    crates.map(|desc| world.add_body(&desc).unwrap()).collect()
}

pub fn ball(position: DVec3, velocity: DVec3) -> BodyDesc {
    let pose = Pose { position, rotation: DQuat::IDENTITY };
    let mut ball = body(BodyKind::Dynamic, Layer::Projectile, Shape::Sphere { radius: 0.08 }, pose, 14.5);
    ball.motion.linear = velocity;
    ball.continuous = true;
    ball
}

pub fn ticks(seconds: f64) -> u32 {
    (seconds / DT).round() as u32
}

/// Jolt rounds the edges of boxes by this much, metres. Against a sharp crate the numbers would be up
/// to 37 mm higher at a corner that only touches.
const ROUNDING: f64 = 0.05;

/// How deep a 0.8 m crate is inside a person whose head points `up`, metres. Negative for a gap.
pub fn overlap(world: &World, person: CharacterId, up: DVec3, id: BodyId) -> f64 {
    let feet = world.character(person).unwrap().position;
    let pose = world.body(id).unwrap().pose;
    // The middle line of the capsule, in steps of a centimetre.
    let line = (0..=120).map(|i| feet + up * (0.3 + 0.01 * f64::from(i)));
    let distance = line.map(|p| {
        let p = pose.point_to_local(p);
        (p - p.clamp(DVec3::splat(-0.4 + ROUNDING), DVec3::splat(0.4 - ROUNDING))).length() - ROUNDING
    });
    0.3 - distance.fold(f64::MAX, f64::min)
}

/// Runs `job` for each case on its own thread. Fails if any of them does.
pub fn side_by_side<T: Send, const N: usize>(cases: [T; N], job: impl Fn(T) + Sync) {
    std::thread::scope(|scope| {
        for case in cases {
            scope.spawn(|| job(case));
        }
    });
}

/// A small random number generator, so every case can be run again from its number.
pub struct Dice(u64);

impl Dice {
    pub fn new(case: u64) -> Self {
        Self(case.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5851_f42d_4c95_7f2d)
    }

    pub fn between(&mut self, least: f64, most: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        least + (most - least) * ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn chance(&mut self, share: f64) -> bool {
        self.between(0.0, 1.0) < share
    }
}

/// A body made of boxes, given by two opposite corners each.
pub fn boxes(kind: BodyKind, layer: Layer, corners: &[(DVec3, DVec3)]) -> BodyDesc {
    let part = |(a, b): &(DVec3, DVec3)| {
        let half = ((*b - *a) / 2.0).abs();
        (Pose { position: (*a + *b) / 2.0, rotation: DQuat::IDENTITY }, Shape::Box { half: half.as_vec3() })
    };
    body(kind, layer, Shape::Compound { parts: corners.iter().map(part).collect() }, Pose::IDENTITY, 3_500_000.0)
}

/// How deep an upright person is in any of these boxes, metres, all in the space of the boxes.
/// Negative for a gap.
pub fn depth(corners: &[(DVec3, DVec3)], feet: DVec3, height: f64, radius: f64) -> f64 {
    let gap = |(a, b): &(DVec3, DVec3)| {
        let (low, high) = (a.min(*b), a.max(*b));
        let rounding = ROUNDING.min((high - low).min_element() / 2.0);
        let (low, high) = (low + rounding, high - rounding);
        let line = (0..=60).map(|i| feet + DVec3::Y * (radius + (height - 2.0 * radius) * f64::from(i) / 60.0));
        line.map(|p| p.distance(p.clamp(low, high)) - rounding).fold(f64::MAX, f64::min)
    };
    radius - corners.iter().map(gap).fold(f64::MAX, f64::min)
}

/// How far the head of an upright person is through the underside of any box right above them, metres.
/// Negative for a gap.
pub fn into_ceiling(corners: &[(DVec3, DVec3)], feet: DVec3, height: f64) -> f64 {
    let above = |(a, b): &&(DVec3, DVec3)| {
        let (low, high) = (a.min(*b), a.max(*b));
        let over = (low.x..high.x).contains(&feet.x) && (low.z..high.z).contains(&feet.z);
        over && low.y > feet.y + 0.3
    };
    let ceiling = corners.iter().filter(above).map(|(a, b)| a.y.min(b.y)).fold(f64::MAX, f64::min);
    feet.y + height - ceiling
}

/// Runs cases 0 to `count` on four threads and returns what they give, in order.
pub fn many<T: Send>(count: u64, job: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let job = &job;
    let mut done: Vec<(u64, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|w| scope.spawn(move || (w..count).step_by(4).map(|case| (case, job(case))).collect::<Vec<_>>()))
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    done.sort_by_key(|(case, _)| *case);
    done.into_iter().map(|(_, result)| result).collect()
}

/// A hinge that nothing holds or turns.
pub const DOOR: JointKind = JointKind::Hinge { limits: None, grip: 0.0, drive: Drive::Off, effort: 0.0 };

pub fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

pub fn loose(shape: Shape, pose: Pose, mass: f64) -> BodyDesc {
    body(BodyKind::Dynamic, Layer::Prop, shape, pose, mass)
}

pub fn run(world: &mut World, steps: u32) {
    (0..steps).for_each(|_| world.step().unwrap());
}

/// Joins two bodies as they stand, at a place in the world. Hinges stand upright.
pub fn joint_at(world: &World, [a, b]: [BodyId; 2], at: DVec3, axis: DVec3, kind: JointKind) -> JointDesc {
    let [first, second] = [a, b].map(|id| world.body(id).unwrap().pose);
    let ends = JointEnd::both((a, first), (b, second), first.point_to_local(at), first.rotation.inverse() * axis);
    JointDesc { ends, kind, strength: None, touch: matches!(kind, JointKind::Rope { .. }) }
}

pub fn asleep(world: &World, id: BodyId) -> bool {
    world.body(id).unwrap().asleep
}
