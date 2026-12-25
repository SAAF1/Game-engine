//! Gate 7 with one hull: a 400 m/s ball against a moving 5 cm plank.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

const RANGE: f64 = 100.0;

/// The plank faces +Z and rocks as if fixed to a rolling ship, while the ship sails sideways.
fn plank_pose(t: f64) -> Pose {
    let ship = rolling(t);
    let sailing = DVec3::new(4.0 * t, 0.0, -RANGE);
    Pose { position: ship.point_to_world(DVec3::Y * 4.0) + sailing, rotation: ship.rotation }
}

/// Where the ball first touches the plank's front face: its centre one radius in front of it.
fn meeting_point(start: DVec3, velocity: DVec3, fired: f64) -> DVec3 {
    let gap = |flight: f64| {
        let ball = start + velocity * flight - DVec3::Y * 0.5 * GRAVITY * flight * flight;
        (plank_pose(fired + flight).point_to_local(ball), ball)
    };
    let (mut before, mut after) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = 0.5 * (before + after);
        if gap(middle).0.z > 0.025 + 0.08 { before = middle } else { after = middle }
    }
    gap(before).1
}

#[test]
fn a_hundred_shots_hit_a_moving_plank() {
    let mut worst: f64 = 0.0;
    for shot in 0..100 {
        let mut world = World::new();
        let fired = f64::from(shot) * 0.137;
        let shape = cuboid(3.0, 3.0, 0.025);
        let desc = body(BodyKind::Kinematic, Layer::Hull, shape, plank_pose(fired), 1000.0);
        let plank = world.add_body(&desc).unwrap();
        // Spread the starts over a step's travel, so the plank is met at every phase of a step.
        let start = DVec3::new(0.0, 1.0, f64::from(shot) * 0.0667);
        let lead = plank_pose(fired + RANGE / 400.0).position - start;
        let velocity = (lead + DVec3::Y * 0.3).normalize() * 400.0;
        let ball = world.add_body(&ball(start, velocity)).unwrap();
        let expected = meeting_point(start, velocity, fired);
        let hit = (1..40).find_map(|tick| {
            world.move_kinematic(plank, plank_pose(fired + f64::from(tick) * DT)).unwrap();
            world.step().unwrap();
            world.contacts().iter().find(|c| (c.a, c.b) == (plank, ball) && c.started).copied()
        });
        let hit = hit.unwrap_or_else(|| panic!("shot {shot} missed"));
        // The ball loses all its speed towards the plank, which doesn't give way.
        let plank_motion = world.body(plank).unwrap();
        let closing = velocity - plank_motion.motion.at(hit.point, plank_motion.center_of_mass);
        let blow = 14.5 * -closing.dot(hit.normal);
        assert!((hit.impulse - blow).abs() < 0.01 * blow, "shot {shot}: {} N s, not {blow}", hit.impulse);
        // The contact is on the surface, one radius from the ball's centre.
        let error = (hit.point - (expected - hit.normal * 0.08)).length();
        worst = worst.max(error);
        assert!(error <= 0.10, "shot {shot} hit {error} m from the expected point");
    }
    println!("cannon: 100/100, worst error {:.1} mm", worst * 1e3);
}
