//! How hard joints hold, added up over all rounds of a step. See `docs/specs/JOINTS.md`.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;

const STRONG: Option<Strength> = Some(Strength { pull: 1e9, bend: None });

fn held(world: &World, id: JointId) -> Held {
    world.joint(id).unwrap().held
}

fn close(what: &str, is: f64, should: f64, part: f64) {
    println!("{what}: {is:.1}, expected {should:.1}");
    assert!((is - should).abs() <= should * part, "{what}: {is}, expected {should}");
}

fn wall(world: &mut World) -> BodyId {
    world.add_body(&body(BodyKind::Static, Layer::World, cuboid(0.5, 0.5, 0.5), at(0.0, 0.0, 0.0), 0.0)).unwrap()
}

/// Jolt itself only says how hard it held in the last of the four rounds: 4,905 N, the weight alone.
#[test]
fn a_rope_that_stops_a_fall_feels_all_of_it() {
    let mut world = World::new();
    let hook = wall(&mut world);
    let weight = world.add_body(&loose(cuboid(0.3, 0.3, 0.3), at(0.0, -2.0, 0.0), 500.0)).unwrap();
    let rope = JointKind::Rope { longest: 3.0, gives: 0.0 };
    let mut desc = joint_at(&world, [hook, weight], v(0.0, 0.0, 0.0), DVec3::X, rope);
    desc.ends[1].place.position = DVec3::ZERO;
    desc.strength = STRONG;
    let id = world.add_joint(&desc).unwrap();
    let mut most = 0.0;
    for _ in 0..60 {
        world.step().unwrap();
        let pull = held(&world, id).pull;
        if pull > most {
            most = pull;
            // A save made in this very step still knows it.
            let other = World::load(&world.save().unwrap(), &|_| None).unwrap().world;
            assert_eq!(held(&other, id), held(&world, id));
        }
    }
    close("500 kg that fell 1 m", most, 137_800.0, 0.05);
    run(&mut world, 600);
    close("at rest", held(&world, id).pull, 4905.0, 0.01);
    // It sleeps by now, and what holds a sleeper still holds it.
    assert!(asleep(&world, weight));
    assert_eq!(held(&world, id).bend, 0.0);
}

#[test]
fn a_beam_that_sticks_out_bends_what_holds_it() {
    let weight = 100.0 * 9.81;
    let bent = |kind| {
        let mut world = World::new();
        let wall = wall(&mut world);
        let beam = world.add_body(&loose(cuboid(1.0, 0.05, 0.05), at(1.5, 0.0, 0.0), 100.0)).unwrap();
        let mut desc = joint_at(&world, [wall, beam], v(0.5, 0.0, 0.0), DVec3::Z, kind);
        desc.strength = STRONG;
        let id = world.add_joint(&desc).unwrap();
        run(&mut world, 120);
        held(&world, id)
    };
    // A hinge that has turned as far as it can holds like a fixed joint.
    let hinge = JointKind::Hinge { limits: Some((-0.01, 0.01)), grip: 0.0, drive: Drive::Off, effort: 0.0 };
    for (what, kind) in [("fixed", JointKind::Fixed), ("hinge at its limit", hinge)] {
        let Held { pull, bend, on_second } = bent(kind);
        close(&format!("{what}, pull"), pull, weight, 0.02);
        close(&format!("{what}, bend"), bend, weight, 0.02);
        // It keeps the beam up.
        close(&format!("{what}, upwards"), on_second.y, weight, 0.02);
    }
}

/// Things of all kinds that fall in a heap, on joints with a strength or without.
fn heap(strength: Option<Strength>) -> (World, Vec<BodyId>, Vec<JointId>) {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let kinds = [
        DOOR,
        JointKind::Hinge { limits: Some((-0.5, 0.5)), grip: 5.0, drive: Drive::Speed(2.0), effort: 40.0 },
        JointKind::Ball,
        JointKind::Fixed,
        JointKind::Rope { longest: 1.5, gives: 0.0 },
    ];
    let (mut bodies, mut joints) = (Vec::new(), Vec::new());
    for i in 0..40 {
        let (x, y) = (f64::from(i % 5) * 1.7, 1.0 + f64::from(i / 5) * 1.3);
        let pair = [0.0, 0.85].map(|to| {
            let desc = loose(cuboid(0.4, 0.3, 0.4), at(x + to, y, f64::from(i % 3) * 0.3), 20.0 + f64::from(i));
            world.add_body(&desc).unwrap()
        });
        let mut desc = joint_at(&world, pair, v(x + 0.42, y, 0.0), DVec3::Y, kinds[i as usize % kinds.len()]);
        desc.strength = strength;
        bodies.extend(pair);
        joints.push(world.add_joint(&desc).unwrap());
    }
    (world, bodies, joints)
}

/// Meanwhile other threads make and drop worlds, which waits for such a step and must neither hang nor disturb it.
#[test]
fn adding_up_moves_nothing_and_worlds_come_and_go_beside_it() {
    let (over, made) = (AtomicBool::new(false), AtomicU32::new(0));
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                while !over.load(Ordering::Relaxed) {
                    let (mut world, ..) = heap(STRONG);
                    world.step().unwrap();
                    drop(world);
                    made.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        let ends = [STRONG, None].map(|strength| {
            scope.spawn(move || {
                let (mut world, bodies, joints) = heap(strength);
                let mut all = Vec::new();
                for _ in 0..900 {
                    world.step().unwrap();
                    all.extend(bodies.iter().map(|id| {
                        let state = world.body(*id).unwrap();
                        (state.pose, state.motion)
                    }));
                }
                let sleepers = bodies.iter().filter(|id| asleep(&world, **id)).count();
                // A rope may hang slack.
                let holds = |id: &JointId| {
                    let now = world.joint(*id).unwrap();
                    now.held.pull > 0.0 || matches!(now.desc.kind, JointKind::Rope { .. })
                };
                assert!(joints.iter().all(|id| holds(id) || strength.is_none()));
                assert!(strength.is_some() || joints.iter().all(|id| held(&world, *id) == Held::default()));
                println!("{sleepers} of {} sleep", bodies.len());
                all
            })
        });
        let [with, without] = ends.map(|end| end.join());
        over.store(true, Ordering::Relaxed);
        assert!(with.unwrap() == without.unwrap(), "adding up changed how things move");
    });
    println!("{} worlds came and went meanwhile", made.load(Ordering::Relaxed));
    assert!(made.load(Ordering::Relaxed) > 10);
}

/// Fails instead of going on for ever.
fn step_until(world: &mut World, there: impl Fn(&World) -> bool) {
    for _ in 0..1200 {
        if there(world) {
            return;
        }
        world.step().unwrap();
    }
    panic!("it didn't get there in 20 seconds");
}

fn momentum(world: &World, id: BodyId, mass: f64) -> DVec3 {
    world.body(id).unwrap().motion.linear * mass
}

const WEIGHT: DVec3 = DVec3::new(0.0, -9.81, 0.0);

/// Whatever speed a body on a joint gains came from gravity and from the joint.
#[test]
fn what_a_joint_says_it_pushed_is_what_the_body_got() {
    let free = JointKind::Hinge { limits: None, grip: 0.0, drive: Drive::Off, effort: 0.0 };
    let rope = JointKind::Rope { longest: 0.7, gives: 0.0 };
    let kinds = [JointKind::Ball, free, JointKind::Fixed, rope];
    for (kind, swapped) in kinds.into_iter().flat_map(|kind| [(kind, false), (kind, true)]) {
        let mut world = World::new();
        let wall = wall(&mut world);
        let mut desc = loose(cuboid(0.5, 0.1, 0.2), at(1.2, 0.0, 0.0), 40.0);
        desc.motion.linear = v(0.0, -3.0, 0.0);
        let arm = world.add_body(&desc).unwrap();
        let pair = if swapped { [arm, wall] } else { [wall, arm] };
        let mut desc = joint_at(&world, pair, v(0.6, 0.0, 0.0), DVec3::Z, kind);
        desc.strength = STRONG;
        if kind == rope {
            // From the middle of the wall to the near end of the arm.
            desc.ends[usize::from(swapped)].place.position = DVec3::ZERO;
            desc.ends[usize::from(!swapped)].place.position = v(-0.5, 0.0, 0.0);
            // Or it swings against the wall, which pushes too.
            desc.touch = false;
        }
        let id = world.add_joint(&desc).unwrap();
        let near = |world: &World| world.body(arm).unwrap().pose.point_to_world(v(-0.5, 0.0, 0.0));
        let mut most = 0.0_f64;
        for _ in 0..120 {
            let (before, was) = (momentum(&world, arm, 40.0), near(&world));
            world.step().unwrap();
            let gained = (momentum(&world, arm, 40.0) - before) / DT;
            let held = held(&world, id);
            let (push, part) = if kind == rope {
                // It only says how hard it pulls. In a step it turns a little, so this takes where it is halfway.
                let near = was + near(&world);
                assert_eq!(held.on_second, DVec3::ZERO);
                (-near.normalize() * held.pull, 0.02)
            } else {
                (held.on_second * if swapped { -1.0 } else { 1.0 }, 1e-4)
            };
            most = most.max(push.length());
            let off = (gained - push - WEIGHT * 40.0).length();
            assert!(
                off < 1.0 + push.length() * part,
                "{kind:?}, swapped {swapped}: {gained} N, but {push} N and gravity"
            );
        }
        assert!(most > 500.0, "it hardly swung");
    }
}

/// A ball wakes a block, and with it what hangs from it, in the middle of a step. Gravity then pulls for part of the step
/// only, and the joint must count the same rounds.
#[test]
fn one_woken_in_the_middle_of_a_step_is_counted_from_there() {
    let mut rounds = Vec::new();
    for i in 0..8 {
        let mut world = World::new();
        wall(&mut world);
        let block = world.add_body(&loose(cuboid(0.5, 0.2, 0.5), at(0.2, 0.7, 0.0), 100.0)).unwrap();
        let load = world.add_body(&loose(cuboid(0.1, 0.1, 0.1), at(0.65, 0.2, 0.0), 5.0)).unwrap();
        let mut desc = joint_at(&world, [block, load], v(0.65, 0.4, 0.0), DVec3::X, JointKind::Ball);
        desc.strength = STRONG;
        let id = world.add_joint(&desc).unwrap();
        step_until(&mut world, |world| asleep(world, block) && asleep(world, load));
        // Each flies a little shorter before it hits.
        let ball = ball(v(-3.0 + f64::from(i) * 0.1, 0.75, 0.0), v(48.0, 0.0, 0.0));
        world.add_body(&ball).unwrap();
        step_until(&mut world, |world| !asleep(world, load));
        let gained = momentum(&world, load, 5.0) / DT;
        let push = held(&world, id).on_second;
        assert!(push.length() > 0.0);
        let round = (gained - push).y / WEIGHT.y / 5.0 * 4.0;
        println!("gravity pulled for {round:.4} of 4 rounds, the joint pushed {push:.1} N");
        assert!((round - round.round()).abs() < 0.02 && (gained - push).x.abs() < 1.0, "{gained} N, but {push} N");
        rounds.push(round.round() as i32);
    }
    rounds.sort_unstable();
    rounds.dedup();
    assert!(rounds.len() > 1 && rounds[0] < 4, "always in the same round: {rounds:?}");
}
