//! Ground from a height map: standing, walking, steep places, crates and fast balls.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

/// Gentle hills with slopes of up to 35 degrees, in cells of 1 m.
fn hills(x: f64, z: f64) -> f64 {
    1.2 * (x / 3.0).sin() * (z / 4.0).cos() + 0.4 * (x / 1.7 + z / 2.3).sin()
}

fn hilly() -> HeightGround {
    HeightGround::from_fn(101, 1.0, hills)
}

/// Rises towards +X.
fn slope(degrees: f64) -> HeightGround {
    HeightGround::from_fn(101, 1.0, |x, _| x * degrees.to_radians().tan())
}

fn world_with(ground: &HeightGround) -> World {
    let mut world = World::new();
    world
        .add_body(&body(BodyKind::Static, Layer::World, Shape::Ground(ground.clone()), at(0.0, 0.0, 0.0), 0.0))
        .unwrap();
    world
}

fn person(world: &mut World, ground: &HeightGround, x: f64, z: f64) -> CharacterId {
    let position = DVec3::new(x, ground.height(x, z).unwrap() + 0.1, z);
    world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap()
}

fn steps(world: &mut World, count: u32) {
    for _ in 0..count {
        world.step().unwrap();
    }
}

/// Gap between a ball of this radius resting at `center` and the ground, from the 9 cells around it.
fn gap(ground: &HeightGround, center: DVec3, radius: f64) -> f64 {
    let mut nearest = f64::MAX;
    const N: i32 = 30;
    for i in -N..=N {
        for j in -N..=N {
            let (x, z) = (center.x + f64::from(i) * radius / 15.0, center.z + f64::from(j) * radius / 15.0);
            if let Some(y) = ground.height(x, z) {
                nearest = nearest.min(DVec3::new(x, y, z).distance(center));
            }
        }
    }
    nearest - radius
}

#[test]
fn rays_find_the_height_we_say() {
    let ground = hilly();
    let world = world_with(&ground);
    let mut worst = 0.0f64;
    for i in 0..4000 {
        let i = f64::from(i);
        let (x, z) = ((i * 7.317) % 100.0 - 50.0, (i * 3.911) % 100.0 - 50.0);
        let hit = world.cast_ray(DVec3::new(x, 20.0, z), DVec3::new(x, -20.0, z), &[]).unwrap();
        worst = worst.max((hit.point.y - ground.height(x, z).unwrap()).abs());
    }
    println!("rays and height() differ by at most {:.3} mm", worst * 1e3);
    assert!(worst < 2e-4);
    assert!(world.cast_ray(DVec3::new(50.5, 20.0, 0.0), DVec3::new(50.5, -20.0, 0.0), &[]).is_none());
}

#[test]
fn standing_still_means_still() {
    for (name, ground) in [
        ("flat", slope(0.0)),
        ("10 deg", slope(10.0)),
        ("30 deg", slope(30.0)),
        ("45 deg", slope(45.0)),
        ("hills", hilly()),
    ] {
        for (x, z) in [(0.0, 0.0), (0.5, 0.5), (3.3, -7.9), (5.0, 2.4)] {
            let mut world = world_with(&ground);
            let id = person(&mut world, &ground, x, z);
            steps(&mut world, 60);
            let start = world.character(id).unwrap();
            steps(&mut world, 600);
            let end = world.character(id).unwrap();
            let drift = start.position.distance(end.position) * 1e3;
            println!("{name} at {x}, {z}: {drift:.4} mm in 10 s, grounded {}", end.grounded);
            assert!(end.grounded && drift < 0.05, "{name}: {drift} mm");
        }
    }
}

#[test]
fn walking_neither_catches_nor_hops() {
    for (name, ground) in [("flat", slope(0.0)), ("hills", hilly())] {
        // Along the cells, along their diagonals both ways, and at odd angles.
        for heading in [0.0f64, 45.0, 90.0, 135.0, 17.0, 71.0, 160.0, 200.0, 317.0] {
            for speed in [1.5, 5.0] {
                let mut world = world_with(&ground);
                let id = person(&mut world, &ground, 0.13, 0.21);
                steps(&mut world, 30);
                let (sin, cos) = heading.to_radians().sin_cos();
                let walk = DVec3::new(sin, 0.0, cos) * speed;
                world.set_character_input(id, CharacterInput { walk, jump: false }).unwrap();
                let first = world.character(id).unwrap().position;
                let count = (40.0 / speed / DT) as u32;
                let (mut airborne, mut uneven, mut worst_gap, mut worst_pace) = (0, 0, 0.0f64, 0.0f64);
                let mut last = first;
                for _ in 0..count {
                    world.step().unwrap();
                    let now = world.character(id).unwrap();
                    airborne += u32::from(!now.grounded);
                    worst_gap = worst_gap.max(gap(&ground, now.position + DVec3::Y * 0.3, 0.3).abs());
                    let went = (now.position - last) * DVec3::new(1.0, 0.0, 1.0) / DT;
                    let pace = (went - walk).length() / speed;
                    uneven += u32::from(pace > 0.1);
                    worst_pace = worst_pace.max(pace);
                    last = now.position;
                }
                let covered = (last - first).dot(walk) / (speed * speed * f64::from(count) * DT);
                println!(
                    "{name}, {heading} deg, {speed} m/s: {airborne} steps in the air, feet off by {:.0} mm, {:.1} % of the \
                     way, {uneven} of {count} steps uneven, the worst by {:.0} %",
                    worst_gap * 1e3,
                    covered * 100.0,
                    worst_pace * 100.0
                );
                // Where two triangles meet, a single step can be shorter. A triangle mesh does the same.
                assert!(airborne == 0 && worst_gap < 0.03, "{name}, {heading} deg, {speed} m/s");
                assert!(covered > 0.99 && uneven * 50 < count, "{name}, {heading} deg, {speed} m/s");
            }
        }
    }
}

#[test]
fn steep_ground_can_be_too_steep() {
    for (degrees, climbs) in [(30.0, true), (45.0, true), (60.0, false), (75.0, false)] {
        let ground = slope(degrees);
        let mut world = world_with(&ground);
        let id = person(&mut world, &ground, 0.0, 0.0);
        steps(&mut world, 10);
        let start = world.character(id).unwrap().position;
        world.set_character_input(id, CharacterInput { walk: DVec3::X * 2.0, jump: false }).unwrap();
        steps(&mut world, 180);
        let end = world.character(id).unwrap().position;
        let above = end.y - ground.height(end.x, end.z).unwrap();
        println!("{degrees} deg: went {:.2} m uphill in 3 s, feet {above:.2} m above the ground", end.x - start.x);
        assert!(if climbs { end.x - start.x > 5.0 } else { end.x - start.x < 0.3 });
        assert!(above > -0.02, "sank");
    }
}

#[test]
fn crates_come_to_rest_on_the_ground() {
    for (name, ground) in [("flat", slope(0.0)), ("15 deg", slope(15.0)), ("hills", hilly())] {
        let mut world = world_with(&ground);
        let crates: Vec<_> = (0..25)
            .map(|i| {
                let (x, z) = (f64::from(i % 5) * 3.1 - 6.0, f64::from(i / 5) * 3.3 - 6.0);
                let pose = at(x, ground.height(x, z).unwrap() + 2.0, z);
                world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0)).unwrap()
            })
            .collect();
        // On the hills some slide and tumble into a hollow first.
        steps(&mut world, 1800);
        let states: Vec<_> = crates.iter().map(|id| world.body(*id).unwrap()).collect();
        let fastest = states.iter().map(|s| s.motion.linear.length()).fold(0.0, f64::max);
        let lowest = states
            .iter()
            .map(|s| s.pose.position.y - ground.height(s.pose.position.x, s.pose.position.z).unwrap())
            .fold(f64::MAX, f64::min);
        println!("{name}: fastest {:.3} mm/s after 30 s, lowest middle {lowest:.3} m up", fastest * 1e3);
        assert!(fastest < 0.01 && lowest > 0.35, "{name}");
    }
}

/// Points where something could slip through: a crossing, both kinds of edge, inside a triangle, and the border.
const WEAK: [(f64, f64); 9] = [
    (0.0, 0.0),
    (0.5, 0.0),
    (0.5, 0.5),
    (0.3, 0.7),
    (49.99, 0.0),
    (49.99, 49.99),
    (-49.99, -49.99),
    (49.99, -49.99),
    (-49.95, 20.5),
];

#[test]
fn fast_balls_never_go_through() {
    let mut shots = 0;
    for (name, ground) in [("flat", slope(0.0)), ("hills", hilly()), ("60 deg", slope(60.0))] {
        for speed in [50.0, 150.0, 499.0] {
            for aim in [DVec3::NEG_Y, DVec3::new(-0.7, -0.7, -0.1), DVec3::new(0.1, -0.3, 0.9)] {
                for (x, z) in WEAK {
                    let target = DVec3::new(x, ground.height(x, z).unwrap(), z);
                    let mut world = world_with(&ground);
                    let aim = aim.normalize();
                    let start = target - aim * 9.3 + DVec3::Y * 0.02;
                    // From beyond the border a ball can come in under the ground, and up a slope start under it.
                    if ground.height(start.x, start.z).is_none_or(|y| start.y < y + 0.1) {
                        continue;
                    }
                    shots += 1;
                    let id = world.add_body(&ball(start, aim * speed)).unwrap();
                    for _ in 0..30 {
                        world.step().unwrap();
                        let p = world.body(id).unwrap().pose.position;
                        if let Some(y) = ground.height(p.x, p.z) {
                            assert!(p.y > y - 0.01, "{name}, {speed} m/s, {aim}, at {x}, {z}: {:.3} m under", y - p.y);
                        }
                    }
                }
            }
        }
    }
    println!("{shots} shots");
    assert!(shots > 150);
}

#[test]
fn falling_crates_and_people_never_go_through() {
    // How fast a crate can land without the sweep that balls get.
    let ground = hilly();
    let mut limit = 0.0;
    'faster: for speed in [10.0, 20.0, 30.0, 40.0, 50.0, 70.0, 100.0] {
        for swept in [true, false] {
            for (x, z) in WEAK {
                for early in [0.0, 0.1, 0.25] {
                    let mut world = world_with(&ground);
                    let up = 3.0 + early;
                    let pose = at(x, ground.height(x, z).unwrap() + up, z);
                    let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0);
                    desc.motion.linear.y = -speed;
                    desc.continuous = swept;
                    let id = world.add_body(&desc).unwrap();
                    let mut under = 0.0f64;
                    for _ in 0..40 {
                        world.step().unwrap();
                        let p = world.body(id).unwrap().pose.position;
                        under = under.max(ground.height(p.x, p.z).map_or(0.0, |y| y - p.y));
                    }
                    if under > 0.0 {
                        println!("crate at {speed} m/s, swept {swept}, at {x}, {z}: {under:.2} m under");
                        assert!(!swept, "a swept crate went through");
                        break 'faster;
                    }
                }
            }
        }
        limit = speed;
    }
    println!("crates that aren't swept hold up to {limit} m/s");
    assert!(limit >= 20.0);

    for (x, z) in WEAK {
        let mut world = world_with(&ground);
        let position = DVec3::new(x, ground.height(x, z).unwrap() + 60.0, z);
        let id = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
        let mut dipped = 0;
        for _ in 0..300 {
            world.step().unwrap();
            // Next to the border the slope can take them over it.
            let p = world.character(id).unwrap().position;
            let above = ground.height(p.x, p.z).map_or(0.0, |y| p.y - y);
            // At this speed, 34 m/s, they dip in for one step. A triangle mesh does the same.
            dipped += u32::from(above < -0.02);
            assert!(above > -0.06 && dipped <= 1, "fell 60 m at {x}, {z}: {above:.3} m above the ground");
        }
        let inside = x.abs().max(z.abs()) < 49.0;
        assert!(!inside || world.character(id).unwrap().grounded, "{x}, {z}");
    }
}

#[test]
fn bad_grounds_are_refused_with_a_reason() {
    let good = slope(0.0);
    let refused = |change: fn(&mut HeightGround), reason: &str| {
        let mut ground = slope(0.0);
        change(&mut ground);
        let mut world = World::new();
        let desc = body(BodyKind::Static, Layer::World, Shape::Ground(ground), Pose::IDENTITY, 0.0);
        let error = world.add_body(&desc).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
    };
    refused(|g| g.heights[205] = f32::NAN, "x 3, z 2");
    refused(|g| g.heights[205] = f32::MAX, "x 3, z 2");
    refused(|g| g.heights[205] = f32::INFINITY, "x 3, z 2");
    refused(|g| g.heights.truncate(10_200), "needs 10201");
    refused(|g| g.heights.clear(), "needs 10201");
    refused(|g| g.side = 3, "at least 4");
    refused(|g| g.side = u32::MAX, "3.9 km");
    refused(|g| g.spacing = 0.0, "3.9 km");
    refused(|g| g.spacing = -1.0, "3.9 km");
    refused(|g| g.spacing = f32::NAN, "3.9 km");
    refused(|g| g.spacing = 41.0, "3.9 km");
    // The largest and steepest we promise to take.
    let largest = HeightGround::from_fn(131, 30.0, |x, z| if x == z { 1950.0 } else { -1950.0 });
    world_with(&largest);
    let mut desc = body(BodyKind::Dynamic, Layer::World, Shape::Ground(good), Pose::IDENTITY, 10.0);
    assert!(World::new().add_body(&desc).unwrap_err().to_string().contains("static"));
    desc.kind = BodyKind::Static;
    assert!(World::new().add_body(&desc).is_ok());
}
