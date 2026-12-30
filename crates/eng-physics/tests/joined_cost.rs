//! The budgets for joints of `docs/specs/JOINTS.md`. In a file of their own, so that no other test of this crate runs beside them.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::time::Instant;

fn bodies(world: &World) -> Vec<BodyId> {
    (0..=30_000).map(BodyId).filter(|id| world.body(*id).is_ok()).collect()
}

fn millis(job: impl FnOnce()) -> f64 {
    let start = Instant::now();
    job();
    start.elapsed().as_secs_f64() * 1000.0
}

/// The shortest of a few. Other programs can only make it longer, so if it took too long it is tried more often, with
/// pauses.
fn best(times: usize, most: f64, mut job: impl FnMut() -> f64) -> f64 {
    let mut best = f64::MAX;
    for time in 0..times * 5 {
        if time >= times {
            if best < most {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        best = best.min(job());
    }
    best
}

/// A long wall with 300 doors that don't touch each other. Beside each lies a crate.
fn many_doors(kind: BodyKind) -> (World, BodyId, Vec<BodyDesc>, Vec<BodyId>) {
    let mut world = World::new();
    world.add_body(&body(BodyKind::Static, Layer::World, cuboid(400.0, 0.5, 50.0), at(0.0, -0.5, 0.0), 0.0)).unwrap();
    let wall = body(kind, Layer::World, cuboid(310.0, 1.0, 0.1), at(0.0, 1.1, 0.0), 1000.0);
    let wall = world.add_body(&wall).unwrap();
    let x = |i: i32| f64::from(i) * 2.0 - 300.0;
    let doors = (0..300).map(|i| loose(cuboid(0.4, 0.8, 0.05), at(x(i), 0.81, 0.14), 30.0)).collect();
    let crates = (0..300).map(|i| world.add_body(&loose(cuboid(0.2, 0.2, 0.2), at(x(i) + 1.0, 0.2, 0.5), 10.0)));
    let crates = crates.collect::<Result<_, _>>().unwrap();
    (world, wall, doors, crates)
}

fn hang(world: &mut World, wall: BodyId, doors: &[BodyDesc]) -> Vec<(BodyId, JointId)> {
    let hang = |desc: &BodyDesc| {
        let door = world.add_body(desc).unwrap();
        let hinge = desc.pose.position - v(0.4, 0.0, 0.0);
        (door, world.add_joint(&joint_at(world, [wall, door], hinge, DVec3::Y, DOOR)).unwrap())
    };
    doors.iter().map(hang).collect()
}

/// The budgets of `docs/specs/JOINTS.md`.
#[test]
fn many_joints_stay_cheap() {
    let mut costs = Vec::new();
    for kind in [BodyKind::Static, BodyKind::Kinematic] {
        let (mut world, wall, descs, crates) = many_doors(kind);
        let bare = world.save().unwrap();
        let hung = best(5, 30.0, || {
            let mut world = World::load(&bare, &|_| None).unwrap().world;
            millis(|| {
                hang(&mut world, wall, &descs);
                world.step().unwrap();
            })
        });
        costs.push((format!("300 doors on a {kind:?} body, and the first step"), hung, 30.0));
        let doors = hang(&mut world, wall, &descs);
        run(&mut world, 300);
        let text = world.save().unwrap();
        let loaded = best(5, 50.0, || millis(|| drop(World::load(&text, &|_| None).unwrap())));
        costs.push((format!("loading them, on a {kind:?} body"), loaded, 50.0));
        let sleeping = |world: &World| {
            doors.iter().map(|(id, _)| *id).chain(crates.iter().copied()).filter(|id| asleep(world, *id)).count()
        };
        if kind == BodyKind::Static {
            assert_eq!(sleeping(&world), 600);
        }
        let mut gone = Vec::new();
        let most = if kind == BodyKind::Static { 2.0 } else { 12.0 };
        let off = best(5, most, || {
            let (_, joint) = doors[gone.len() * 10 + 5];
            gone.push(joint);
            millis(|| {
                world.remove_joint(joint).unwrap();
                world.step().unwrap();
            })
        });
        costs.push((format!("one taken off a {kind:?} body"), off, most));
        if kind == BodyKind::Static {
            assert_eq!(sleeping(&world), 600 - gone.len(), "one door that goes woke others");
        }
    }

    // Pairs that swing or roll, each with a strength.
    let pairs = |world: &mut World, count: i32, y: f64, kind: Option<JointKind>| {
        for i in 0..count {
            let (x, z) = (f64::from(i % 40) * 3.0, f64::from(i / 40) * 3.0);
            let [a, b] =
                [0.0, 0.9].map(|to| world.add_body(&loose(cuboid(0.4, 0.4, 0.4), at(x + to, y, z), 20.0)).unwrap());
            let Some(kind) = kind else { continue };
            let mut desc = joint_at(world, [a, b], v(x + 0.45, y, z), DVec3::Y, kind);
            desc.strength = Some(Strength { pull: 1e6, bend: Some(1e6) });
            world.add_joint(&desc).unwrap();
        }
    };
    // The whole step. What sleeps costs nothing, joined or not.
    for (count, kind, what) in [(1000, Some(DOOR), "1,000 sleeping joints"), (5000, None, "10,000 sleeping crates")] {
        let mut world = World::new();
        let ground = body(BodyKind::Static, Layer::World, cuboid(400.0, 0.5, 400.0), at(0.0, -0.5, 0.0), 0.0);
        world.add_body(&ground).unwrap();
        pairs(&mut world, count, 0.4, kind);
        run(&mut world, 200);
        assert!(bodies(&world).iter().skip(1).all(|id| asleep(&world, *id)));
        let step = best(20, 0.2, || millis(|| world.step().unwrap()));
        costs.push((format!("a step with {what}"), step, 0.2));
        // While a stone falls far away, each could wake in the middle of the step.
        world.add_body(&loose(cuboid(0.4, 0.4, 0.4), at(-300.0, 1000.0, 0.0), 20.0)).unwrap();
        let step = best(20, 0.5, || millis(|| world.step().unwrap()));
        costs.push((format!("a step with {what} and one thing awake"), step, 0.5));
    }
    let turns = JointKind::Hinge { limits: None, grip: 1.0, drive: Drive::Speed(2.0), effort: 50.0 };
    let mut world = World::new();
    pairs(&mut world, 100, 1000.0, Some(turns));
    let working = best(50, 2.0, || millis(|| world.step().unwrap()));
    costs.push(("a step with 100 working joints".into(), working, 2.0));

    costs.iter().for_each(|(what, took, most)| println!("{what}: {took:.4} ms of {most}"));
    for (what, took, most) in costs {
        assert!(took < most, "{what}: {took:.2} ms, {most} allowed");
    }
}
