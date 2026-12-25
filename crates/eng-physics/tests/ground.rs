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
fn ground_need_not_be_square_or_in_the_middle() {
    for (columns, rows) in [(60, 25), (25, 60), (31, 4)] {
        let ground = HeightGround::rectangle(columns, rows, 1.5, hills);
        let place = at(-198.0, 3.0, 40.0);
        let rock = (at(-190.0, 40.0, 40.0), cuboid(1.0, 1.0, 1.0));
        let shape = Shape::Compound { parts: vec![(place, Shape::Ground(ground.clone())), rock] };
        let mut world = World::new();
        world.add_body(&body(BodyKind::Static, Layer::World, shape, Pose::IDENTITY, 0.0)).unwrap();
        let [half_x, half_z] = ground.half();
        let mut worst = 0.0f64;
        for i in 0..4000 {
            let i = f64::from(i);
            // Also a little past the border on every side.
            let (x, z) =
                ((i * 7.317) % (2.0 * half_x + 4.0) - half_x - 2.0, (i * 3.911) % (2.0 * half_z + 4.0) - half_z - 2.0);
            let from = place.position + DVec3::new(x, 20.0, z);
            let hit = world.cast_ray(from, from - DVec3::Y * 40.0, &[]);
            match ground.height(x, z) {
                Some(height) => worst = worst.max((hit.unwrap().point.y - place.position.y - height).abs()),
                None => assert!(hit.is_none(), "{columns} x {rows}: something at {x}, {z}, past the border"),
            }
        }
        println!("{columns} x {rows}: rays and height() differ by at most {:.3} mm", worst * 1e3);
        assert!(worst < 2e-4);
    }
}

#[test]
fn long_strips_work_up_to_the_full_width() {
    // Everything that `check` lets through must also be good enough for physics.
    for (long, wide, spacing) in
        [(1050, 42, 2.0), (2500, 500, 1.0), (1000, 500, 3.0), (3901, 4, 1.0), (3901, 5, 1.0), (391, 390, 10.0)]
    {
        for (columns, rows) in [(long, wide), (wide, long)] {
            let ground = HeightGround::rectangle(columns, rows, spacing, hills);
            ground.check().unwrap();
            let world = world_with(&ground);
            let [half_x, half_z] = ground.half();
            let hit = |x: f64, z: f64| world.cast_ray(DVec3::new(x, 20.0, z), DVec3::new(x, -20.0, z), &[]);
            // Close to all four corners, in the middle, and just outside.
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0), (0.51, -0.37)] {
                let (x, z) = (x * (half_x - 0.01), z * (half_z - 0.01));
                let off = hit(x, z).unwrap().point.y - ground.height(x, z).unwrap();
                assert!(off.abs() < 1e-3, "{columns} x {rows} at {spacing} m: {off} m off at {x}, {z}");
            }
            for (x, z) in [(half_x + 0.05, 0.0), (-half_x - 0.05, 0.0), (0.0, half_z + 0.05), (0.0, -half_z - 0.05)] {
                assert!(hit(x, z).is_none(), "{columns} x {rows}: something past the border at {x}, {z}");
            }
        }
    }
}

#[test]
fn too_much_beside_a_ground_is_refused_with_a_way_out() {
    let try_out = |ground: HeightGround, rocks: usize, away: f64| {
        let place = |i: usize| at(away + (i % 60) as f64 * 3.0, 5.0, (i / 60) as f64 * 3.0);
        let mut parts: Vec<_> = (0..rocks).map(|i| (place(i), cuboid(0.5, 0.5, 0.5))).collect();
        parts.push((Pose::IDENTITY, Shape::Ground(ground)));
        World::new().add_body(&body(BodyKind::Static, Layer::World, Shape::Compound { parts }, Pose::IDENTITY, 0.0))
    };
    let flat = |side: u32, spacing: f32| HeightGround::from_fn(side, spacing, |_, _| 0.0);
    // Within the README's limits.
    for (side, rocks) in [(500, 3000), (2000, 500), (4000, 100)] {
        try_out(flat(side, 0.4), rocks, 0.0).unwrap();
    }
    for (ground, rocks, away) in [(flat(2000, 0.4), 3000, 0.0), (flat(281, 10.0), 1, 700.0)] {
        let error = try_out(ground, rocks, away).unwrap_err().to_string();
        assert!(error.contains("a body of their own"), "{error}");
    }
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
        // All round, so that no lucky direction can hide a bad step over an edge, and along the cells' diagonals.
        for heading in (0..360).step_by(10).map(f64::from).chain([45.0, 135.0, 17.0]) {
            for speed in [1.5, 5.0] {
                let mut world = world_with(&ground);
                let id = person(&mut world, &ground, 0.13, 0.21);
                steps(&mut world, 30);
                let (sin, cos) = heading.to_radians().sin_cos();
                let walk = DVec3::new(sin, 0.0, cos) * speed;
                world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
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
                // Where two triangles meet, a single step can be shorter.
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
        world.set_character_input(id, CharacterInput { walk: DVec3::X * 2.0, ..Default::default() }).unwrap();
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

/// Drops people from 5 to 200 m, 0.41 m apart so that they land at every moment within a step, and returns how deep
/// the feet ever got into the ground. `height` is that of the ground below a place at a time.
fn deepest_landing(
    world: &mut World,
    walk: DVec3,
    mut before: impl FnMut(&mut World),
    height: impl Fn(&World, DVec3) -> Option<f64>,
) -> f64 {
    let people: Vec<_> = (0..475)
        .map(|i| {
            let (x, z) = WEAK[i % 4];
            let place = DVec3::new(x + (i / 4 % 5) as f64 * 1.3, 0.0, z - (i / 20 % 5) as f64 * 1.7);
            let position = place + DVec3::Y * (height(world, place).unwrap() + 5.0 + 0.41 * i as f64);
            let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position };
            let id = world.add_character(&desc).unwrap();
            world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
            (id, place)
        })
        .collect();
    let (mut deepest, mut landed) = (0.0f64, std::collections::HashSet::new());
    for _ in 0..500 {
        before(world);
        world.step().unwrap();
        for (id, _) in &people {
            let person = world.character(*id).unwrap();
            if let Some(ground) = height(world, person.position) {
                deepest = deepest.max(ground - person.position.y);
            }
            if person.grounded {
                landed.insert(*id);
            }
        }
    }
    assert_eq!(landed.len(), people.len(), "not everybody landed");
    let standing = people.iter().filter(|(id, _)| world.character(*id).unwrap().grounded).count();
    assert_eq!(standing, people.len(), "not everybody stands at the end");
    deepest
}

#[test]
fn landings_stop_at_the_surface() {
    let ground = hilly();
    let mesh = {
        let side = ground.columns;
        let at = |i: u32| Vec3::new((i % side) as f32 - 50.0, ground.heights[i as usize], (i / side) as f32 - 50.0);
        let cells = (0..side * (side - 1)).filter(|i| i % side < side - 1);
        let triangles = cells.flat_map(|i| [[i, i + side, i + side + 1], [i, i + side + 1, i + 1]]).collect();
        Shape::Mesh { vertices: (0..side * side).map(at).collect(), triangles }
    };
    let below = |_: &World, p: DVec3| ground.height(p.x, p.z);
    for walk in [DVec3::ZERO, DVec3::new(3.0, 0.0, 2.0)] {
        for (name, shape) in [("height map", Shape::Ground(ground.clone())), ("mesh", mesh.clone())] {
            let mut world = World::new();
            world.add_body(&body(BodyKind::Static, Layer::World, shape, Pose::IDENTITY, 0.0)).unwrap();
            let deepest = deepest_landing(&mut world, walk, |_| {}, below);
            println!("{name}, walking {walk}: at most {:.1} mm into the ground", deepest * 1e3);
            assert!(deepest < 0.005, "{name}: {deepest}");
        }
        // A deck that rolls 15 degrees and heaves by 2 m, up to 1.6 m/s.
        let mut world = World::new();
        let deck = world
            .add_body(&body(BodyKind::Kinematic, Layer::Hull, cuboid(60.0, 0.5, 60.0), at(0.0, 0.0, 0.0), 1e6))
            .unwrap();
        let mut step = 0.0;
        let sway = |world: &mut World| {
            step += DT;
            let rotation = DQuat::from_rotation_z(15f64.to_radians() * (step * 0.9).sin());
            world.move_kinematic(deck, Pose { position: DVec3::Y * 2.0 * (step * 0.8).sin(), rotation }).unwrap();
        };
        let top = |world: &World, p: DVec3| {
            let pose = world.body(deck).unwrap().pose;
            let (normal, origin) = (pose.rotation * DVec3::Y, pose.point_to_world(DVec3::Y * 0.5));
            Some(origin.y - ((p - origin) * DVec3::new(1.0, 0.0, 1.0)).dot(normal) / normal.y)
        };
        let deepest = deepest_landing(&mut world, walk, sway, top);
        println!("moving deck, walking {walk}: at most {:.1} mm into the deck", deepest * 1e3);
        assert!(deepest < 0.005, "deck: {deepest}");
    }
}

#[test]
fn nobody_hangs_on_an_edge() {
    for height in [0.2, 0.3, 1.0, 3.0] {
        for aside in 0..60 {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            let block = cuboid(1.0, height / 2.0, 1.0);
            world
                .add_body(&body(BodyKind::Static, Layer::World, block, at(0.0, f64::from(height) / 2.0, 0.0), 0.0))
                .unwrap();
            // From standing over the block to falling just past it.
            let position = DVec3::new(0.75 + 0.01 * f64::from(aside), f64::from(height) + 4.0, 0.0);
            let id = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
            steps(&mut world, 240);
            let end = world.character(id).unwrap();
            // They may well stand on the very edge, a little lower than the top.
            let height = f64::from(height);
            assert!(end.grounded && end.position.y < height + 0.01, "hangs beside a {height} m block: {end:?}");
        }
    }
}

#[test]
fn walking_off_an_edge_never_snaps_back_up() {
    for (name, moving) in [("still", false), ("moving", true)] {
        let (mut worst, mut hanging) = (0.0f64, 0);
        for tilt in [0.0f64, 10.0, 20.0, 30.0, 40.0] {
            // A slab in the air, high enough for a fall of a metre to the floor.
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            let pose = |t: f64| {
                let sway = if moving { 8.0 * (t * 1.5).sin() } else { 0.0 };
                let heave = if moving { 0.3 * (t * 2.0).sin() } else { 0.0 };
                Pose {
                    position: DVec3::Y * (1.2 + heave),
                    rotation: DQuat::from_rotation_z((tilt + sway).to_radians()),
                }
            };
            let kind = if moving { BodyKind::Kinematic } else { BodyKind::Static };
            let layer = if moving { Layer::Hull } else { Layer::World };
            let slab = world.add_body(&body(kind, layer, cuboid(1.2, 0.1, 1.2), pose(0.0), 1000.0)).unwrap();
            let people: Vec<_> = (0..108)
                .map(|i| {
                    let position = pose(0.0).point_to_world(DVec3::Y * 0.1) + DVec3::Y * 0.1;
                    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position };
                    let (sin, cos) = (f64::from(i % 36) * 10f64).to_radians().sin_cos();
                    let walk = DVec3::new(sin, 0.0, cos) * [0.6, 1.5, 3.0][i as usize / 36];
                    (world.add_character(&desc).unwrap(), walk)
                })
                .collect();
            let mut last: Vec<_> = people.iter().map(|(id, _)| world.character(*id).unwrap()).collect();
            for step in 0..360 {
                if step == 20 {
                    for (id, walk) in &people {
                        world.set_character_input(*id, CharacterInput { walk: *walk, ..Default::default() }).unwrap();
                    }
                }
                if moving {
                    world.move_kinematic(slab, pose(f64::from(step + 1) * DT)).unwrap();
                }
                world.step().unwrap();
                for ((id, walk), last) in people.iter().zip(&mut last) {
                    let now = world.character(*id).unwrap();
                    let mut own = last.velocity.y.max(now.velocity.y).max(0.0) * DT;
                    if moving {
                        // The slab lifts by up to 0.6 m/s and its rim by 0.25 more as it rolls. Until the step before,
                        // they may have walked up it.
                        let climb = if last.grounded { walk.length() * (tilt + 8.0).to_radians().tan() } else { 0.0 };
                        own = own.max((0.85 + climb) * DT);
                    }
                    let rise = now.position.y - last.position.y - own;
                    if !now.grounded {
                        worst = worst.max(rise);
                    }
                    *last = now;
                }
            }
            hanging += last.iter().filter(|person| !person.grounded).count();
        }
        println!(
            "{name} slab: at most {:.1} mm up in the air, {hanging} of 540 without footing at the end",
            worst * 1e3
        );
        // The rim of a steep slab that rises can scoop up someone who has just landed on it, and tip them off again.
        let most = if moving { 0.04 } else { 0.02 };
        assert!(worst < most, "{name}: snapped up by {worst} m");
    }
}

/// Four maps of 40 m that meet at the origin, with a gap between them.
fn quarters(gap: f64) -> World {
    let mut world = World::new();
    let middle = 20.0 + gap / 2.0;
    for (x, z) in [(-middle, -middle), (middle, -middle), (-middle, middle), (middle, middle)] {
        let quarter = HeightGround::from_fn(41, 1.0, |u, v| hills(x + u, z + v));
        let desc = body(BodyKind::Static, Layer::World, Shape::Ground(quarter), at(x, 0.0, z), 0.0);
        world.add_body(&desc).unwrap();
    }
    world
}

#[test]
fn maps_side_by_side_have_no_holes() {
    for gap in [0.0, 0.005, 0.02] {
        let mut lowest = f64::MAX;
        // Along the seams, across them and over the corner where all four meet.
        for (from, way) in [
            (DVec3::new(-6.0, 0.0, 0.0), DVec3::X),
            (DVec3::new(0.0, 0.0, 6.0), DVec3::NEG_Z),
            (DVec3::new(-5.0, 0.0, -5.0), DVec3::new(1.0, 0.0, 1.0)),
            (DVec3::new(-4.0, 0.0, 5.0), DVec3::new(0.7, 0.0, -0.9)),
        ] {
            let mut world = quarters(gap);
            let position = from + DVec3::Y * (hills(from.x, from.z) + 0.3);
            let id = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
            steps(&mut world, 60);
            let walk = way.normalize() * 2.0;
            world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
            for _ in 0..360 {
                world.step().unwrap();
                let person = world.character(id).unwrap();
                lowest = lowest.min(person.position.y - hills(person.position.x, person.position.z));
                assert!(person.grounded, "in the air at {}", person.position);
            }
            let gone = (world.character(id).unwrap().position - from).dot(way.normalize());
            assert!(gone > 11.5, "stuck after {gone} m");
        }
        let mut through = 0;
        for i in 0..120 {
            // Dropped and shot at the seams, a few millimetres to either side.
            let along = f64::from(i % 20) * 0.37 - 3.5;
            let beside = f64::from(i % 5 - 2) * 0.004;
            let (x, z) = if i % 2 == 0 { (along, beside) } else { (beside, along) };
            let mut world = quarters(gap);
            let start = DVec3::new(x, hills(x, z) + 3.0, z);
            let id = world.add_body(&ball(start, DVec3::NEG_Y * [0.0, 50.0, 400.0][i as usize % 3])).unwrap();
            steps(&mut world, 60);
            let p = world.body(id).unwrap().pose.position;
            through += u32::from(p.y < hills(p.x, p.z) - 0.2);
        }
        println!(
            "gap {:.0} mm: feet at most {:.0} mm under, {through} of 120 balls through",
            gap * 1e3,
            -lowest.min(0.0) * 1e3
        );
        assert!(through == 0 && lowest > -0.15);
    }
}

#[test]
fn what_starts_under_the_ground() {
    for (name, ground) in [("flat", slope(0.0)), ("hills", hilly())] {
        for depth in [0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.5, 2.5] {
            let mut ends = Vec::new();
            for (x, z) in [(0.0, 0.0), (3.3, -7.9), (5.0, 2.4), (-4.4, 6.1)] {
                let mut world = world_with(&ground);
                let position = DVec3::new(x, ground.height(x, z).unwrap() - depth, z);
                let id =
                    world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
                steps(&mut world, 180);
                let person = world.character(id).unwrap();
                let height = person.position.y - ground.height(person.position.x, person.position.z).unwrap_or(0.0);
                ends.push(match height {
                    h if h > -0.05 => "up",
                    h if h < -5.0 => "falls",
                    _ if person.grounded => "hangs, grounded",
                    _ => "hangs",
                });
            }
            println!("{name}, {depth} m under: {ends:?}");
            assert!(depth > 0.4 || ends.iter().all(|end| *end == "up"));
        }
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
    refused(|g| g.columns = 3, "at least 4");
    refused(|g| g.rows = 3, "at least 4");
    refused(|g| g.columns = u32::MAX, "3.9 km");
    refused(|g| g.spacing = 0.0, "at least 0.01");
    refused(|g| g.spacing = -1.0, "at least 0.01");
    refused(|g| g.spacing = f32::NAN, "at least 0.01");
    refused(|g| g.spacing = 1e-30, "at least 0.01");
    refused(|g| g.spacing = f32::INFINITY, "3.9 km");
    refused(|g| g.spacing = 41.0, "3.9 km");
    // The largest and steepest we promise to take.
    let largest = HeightGround::from_fn(131, 30.0, |x, z| if x == z { 1950.0 } else { -1950.0 });
    world_with(&largest);
    let mut desc = body(BodyKind::Dynamic, Layer::World, Shape::Ground(good), Pose::IDENTITY, 10.0);
    assert!(World::new().add_body(&desc).unwrap_err().to_string().contains("static"));
    desc.kind = BodyKind::Static;
    assert!(World::new().add_body(&desc).is_ok());
}

/// Crouched people fall under a ceiling that leaves them little room, and land on the surface as well.
#[test]
fn crouched_landings_stop_at_the_surface() {
    for (height, room) in [(0.7, 1.0), (1.0, 1.5), (1.4, 2.0), (1.8, 2.4)] {
        for (degrees, walk) in [(0.0f64, 0.0), (0.0, 1.4), (20.0, 0.0), (20.0, 1.4), (40.0, 0.0)] {
            let rotation = DQuat::from_rotation_z(degrees.to_radians());
            let mut world = World::new();
            let slab = |y: f64| Pose { position: rotation * DVec3::Y * y, rotation };
            for pose in [slab(-0.5), slab(0.5 + room / degrees.to_radians().cos())] {
                world.add_body(&body(BodyKind::Static, Layer::World, cuboid(30.0, 0.5, 30.0), pose, 0.0)).unwrap();
            }
            // Start small, as high as there is room for.
            let position = DVec3::Y * (room - height - 0.05).max(0.05);
            let id = world.add_character(&CharacterDesc { height, radius: 0.3, mass: 80.0, position }).unwrap();
            let input = CharacterInput { walk: DVec3::Z * walk, ..Default::default() };
            world.set_character_input(id, input).unwrap();
            for step in 0..120 {
                world.step().unwrap();
                let state = world.character(id).unwrap();
                // The round end of the capsule touches the slope beside its lowest point.
                let gap = (rotation.inverse() * (state.position + DVec3::Y * 0.3)).y - 0.3;
                assert!(gap > -0.012, "{height} m high, {degrees} degrees, walking {walk}, step {step}: {gap}");
                assert!(step < 60 || state.grounded, "{height} m high, {degrees} degrees: {state:?}");
            }
        }
    }
}
