//! Things that hang together: gates, wheels, ropes. They come, go and are saved. See `docs/specs/JOINTS.md`.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::f64::consts::FRAC_PI_2;

fn fixed(shape: Shape, pose: Pose) -> BodyDesc {
    body(BodyKind::Static, Layer::World, shape, pose, 0.0)
}

/// How far the two places of a joint are from each other.
fn gap(world: &World, id: JointId) -> f64 {
    let [a, b] = world.joint(id).unwrap().desc.ends.map(|end| {
        let pose = world.body(end.body).unwrap().pose;
        pose.point_to_world(end.place.position)
    });
    a.distance(b)
}

/// Loads a save of it. It must be exact, and give the same save again.
fn copy(world: &World) -> World {
    let text = world.save().unwrap();
    let Loaded { world: other, exact } = World::load(&text, &|_| None).unwrap();
    assert!(exact && other.save().unwrap() == text);
    other
}

/// Goes on with it and with a copy. Both must stay the same.
fn goes_on_the_same(world: &mut World, steps: u32) {
    let mut other = copy(world);
    run(world, steps);
    run(&mut other, steps);
    assert!(world.save().unwrap() == other.save().unwrap(), "goes on differently");
}

/// The same file with something else in it.
fn mend(text: &str) -> String {
    let (head, body) = text.split_once('\n').unwrap();
    let sum = body.bytes().fold(0xcbf2_9ce4_8422_2325u64, |sum, b| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{} {sum:016x}\n{body}", head.rsplit_once(' ').unwrap().0)
}

/// Ids are given out in order, whatever they are for.
const MOST_IDS: u64 = 3500;

fn bodies(world: &World) -> Vec<BodyId> {
    (0..MOST_IDS).map(BodyId).filter(|id| world.body(*id).is_ok()).collect()
}

fn joints(world: &World) -> Vec<JointId> {
    (0..MOST_IDS).map(JointId).filter(|id| world.joint(*id).is_ok()).collect()
}

fn any<T: Copy>(dice: &mut Dice, of: &[T]) -> T {
    of[(dice.between(0.0, of.len() as f64) as usize).min(of.len() - 1)]
}

/// What was done in a mess, and how often.
#[derive(Default, Debug)]
struct Done {
    joined: [u32; 4],
    gone: u32,
    moved: u32,
    worked: u32,
    changed: u32,
    lost: u32,
    refused: u32,
}

fn some_joint(world: &World, dice: &mut Dice, pair: [BodyId; 2], done: &mut Done) -> JointDesc {
    let [a, b] = pair.map(|id| world.body(id).unwrap().pose.position);
    let which = dice.between(0.0, 4.0) as usize;
    done.joined[which] += 1;
    let drive = any(dice, &[Drive::Off, Drive::Speed(3.0), Drive::Place(0.5)]);
    let kind = match which {
        0 => JointKind::Hinge {
            limits: dice.chance(0.5).then_some((-0.7, 0.9)),
            grip: dice.between(0.0, 30.0),
            drive,
            effort: 100.0,
        },
        1 => JointKind::Ball,
        2 => JointKind::Fixed,
        _ => JointKind::Rope { longest: a.distance(b).max(0.5) * dice.between(1.0, 1.3), gives: 0.03 },
    };
    let axis = v(dice.between(-1.0, 1.0), 1.0, dice.between(-1.0, 1.0));
    let mut desc = joint_at(world, pair, (a + b) / 2.0, axis, kind);
    if let JointKind::Rope { .. } = kind {
        desc.ends[0].place.position = v(0.0, 0.2, 0.0);
        desc.ends[1].place.position = v(0.0, 0.2, 0.0);
    }
    desc.strength = dice.chance(0.5).then_some(Strength { pull: 5000.0, bend: None });
    desc.touch ^= dice.chance(0.2);
    desc
}

/// One step of a mess. What happens depends on nothing but the step and the world, so that a copy does the same.
fn mess(world: &mut World, seed: u32, step: u32, done: &mut Done) {
    let mut dice = Dice::new((u64::from(seed) << 32) + u64::from(step));
    let [quay, deck] = [BodyId(2), BodyId(3)];
    world.move_kinematic(deck, at(4.0, 0.5 + 0.4 * (f64::from(step) * 0.02).sin(), 0.0)).unwrap();
    // Then all may come to rest.
    let busy = step % 300 < 130;
    if busy && dice.chance(0.6) {
        let there = bodies(world);
        let things: Vec<_> = there.iter().copied().filter(|id| id.0 > 3).collect();
        let place = v(dice.between(-5.0, 6.0), dice.between(0.5, 3.0), dice.between(-4.0, 4.0));
        let new = loose(cuboid(0.4, 0.3, 0.4), at(place.x, place.y, place.z), 30.0);
        match dice.between(0.0, 8.0) as u32 {
            0 | 1 if things.len() < 40 => drop(world.add_where_free(&[new], &[])),
            // Something small that belongs inside another.
            2 if things.len() > 2 && things.len() < 40 => {
                let host = any(&mut dice, &things);
                let pose = world.body(host).unwrap().pose;
                let small = loose(Shape::Sphere { radius: 0.2 }, pose, 10.0);
                if let Ok(id) = &world.add_where_free(&[small], &[vec![host]])[0] {
                    let desc = joint_at(world, [host, *id], pose.position, DVec3::X, DOOR);
                    world.add_joint(&desc).unwrap();
                    done.joined[0] += 1;
                }
            }
            3 if things.len() > 30 => {
                let gone = [any(&mut dice, &things[..10]), any(&mut dice, &things[10..])];
                done.gone += world.remove_bodies(&gone).unwrap().len() as u32;
            }
            4 if !things.is_empty() => {
                let id = any(&mut dice, &things);
                let shape = if dice.chance(0.3) {
                    // Too small for some of its joints.
                    Shape::Sphere { radius: 0.02 }
                } else {
                    let half = cuboid(0.2, 0.3, 0.4);
                    Shape::Compound { parts: vec![(at(0.0, 0.0, 0.0), half.clone()), (at(0.3, 0.1, 0.0), half)] }
                };
                let changed = world.change_body(id, &NewShape { shape, mass: 25.0, center_of_mass: None }, &[]);
                done.changed += 1;
                done.lost += changed.unwrap().lost_joints.len() as u32;
            }
            _ => {
                let near = |a: &BodyId, b: &BodyId| {
                    let [a, b] = [*a, *b].map(|id| world.body(id).unwrap().pose.position);
                    a != b && a.distance(b) < 2.5
                };
                let loose = (!things.is_empty()).then(|| any(&mut dice, &things));
                let first = loose.filter(|_| dice.chance(0.8)).unwrap_or(quay);
                let others: Vec<_> = there.iter().copied().filter(|id| id.0 > 1 && near(&first, id)).collect();
                if !others.is_empty() {
                    let pair = [first, any(&mut dice, &others)];
                    let desc = some_joint(world, &mut dice, pair, done);
                    done.refused += u32::from(world.add_joint(&desc).is_err());
                }
            }
        }
        let tied = joints(world);
        if !tied.is_empty() {
            let id = any(&mut dice, &tied);
            match dice.between(0.0, 6.0) as u32 {
                0 if tied.len() > 12 => {
                    world.remove_joint(id).unwrap();
                    done.gone += 1;
                }
                1 => {
                    let from = any(&mut dice, &world.joint(id).unwrap().desc.ends.map(|end| end.body));
                    let to = any(&mut dice, &bodies(world)[1..]);
                    match world.move_joint(id, from, to) {
                        Ok(()) => done.moved += 1,
                        Err(_) => done.refused += 1,
                    }
                }
                2 | 3 => {
                    let drive = any(&mut dice, &[Drive::Off, Drive::Speed(-2.0), Drive::Place(-0.4)]);
                    let work = JointWork { drive: Some(drive), effort: Some(60.0), grip: Some(5.0) };
                    done.worked += u32::from(world.work_joint(id, &work).is_ok());
                }
                _ => {}
            }
        }
    }
    world.step().unwrap();
}

fn place_for_a_mess() -> World {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    world.add_body(&fixed(cuboid(0.3, 1.5, 3.0), at(-2.0, 1.5, 0.0))).unwrap();
    world.add_body(&body(BodyKind::Kinematic, Layer::Hull, cuboid(1.5, 0.2, 2.0), at(4.0, 0.5, 0.0), 1000.0)).unwrap();
    world
}

#[test]
fn a_mess_of_joints_can_be_saved_at_any_step() {
    const STEPS: u32 = 900;
    const AFTER: u32 = 40;
    let mut world = place_for_a_mess();
    let mut done = Done::default();
    let mut saves = Vec::new();
    let (mut sleepers, mut most) = (0, 0);
    for step in 0..STEPS + AFTER {
        saves.push(world.save().unwrap());
        let tied = joints(&world);
        let ends = tied.iter().flat_map(|id| world.joint(*id).unwrap().desc.ends);
        sleepers += u32::from(ends.into_iter().any(|end| end.body.0 > 3 && asleep(&world, end.body)));
        most = most.max(tied.len());
        mess(&mut world, 0, step, &mut done);
    }
    saves.push(world.save().unwrap());
    println!("{done:?}, at most {most} joints, somebody asleep in {sleepers} saves");
    assert!(done.joined.iter().all(|n| *n >= 5) && most >= 20 && sleepers >= 100, "too little happened");
    assert!([done.gone, done.moved, done.worked, done.changed, done.lost].iter().all(|n| *n >= 3), "{done:?}");
    let wrong = many(STEPS.into(), |start| {
        let Loaded { mut world, exact } = World::load(&saves[start as usize], &|_| None).unwrap();
        assert!(exact && world.save().unwrap() == saves[start as usize], "step {start}: loaded differently");
        (start as u32..start as u32 + AFTER).for_each(|step| mess(&mut world, 0, step, &mut Done::default()));
        world.save().unwrap() != saves[start as usize + AFTER as usize]
    });
    let wrong: Vec<_> = (0..STEPS).zip(wrong).filter_map(|(step, wrong)| wrong.then_some(step)).collect();
    assert!(wrong.is_empty(), "saves of these steps go on differently: {wrong:?}");
}

/// Whatever happens, a save that was written can be loaded.
#[test]
fn what_is_saved_can_be_loaded() {
    let rough = many(20, |seed| {
        let mut world = place_for_a_mess();
        let mut rough = 0;
        for step in 0..300 {
            // A world with something in it that isn't a number, or too far away, says so and isn't written.
            let Ok(text) = world.save() else { break };
            let loaded = World::load(&text, &|_| None).unwrap_or_else(|e| panic!("mess {seed}, step {step}: {e}"));
            rough += u32::from(!loaded.exact);
            // In number 148 joints contradict each other until they pull beyond all sense.
            mess(&mut world, 140 + seed as u32, step, &mut Done::default());
        }
        rough
    });
    println!("saves that weren't exact, of 300 each: {rough:?}");
    assert!(rough.iter().filter(|rough| **rough > 0).count() < 3);
}

/// Two drives that work against each other push harder in every step.
#[test]
fn joints_that_pull_beyond_all_sense_are_left_out_of_a_save() {
    let mut world = World::new();
    let post = world.add_body(&fixed(cuboid(0.1, 1.0, 0.1), at(0.0, 5.0, 0.0))).unwrap();
    let gate = world.add_body(&loose(cuboid(5.0, 5.0, 0.5), at(5.2, 5.0, 0.0), 1e6)).unwrap();
    for (y, speed) in [(4.5, 40.0), (5.5, -40.0)] {
        let kind = JointKind::Hinge { limits: None, grip: 0.0, drive: Drive::Speed(speed), effort: 1e29 };
        world.add_joint(&joint_at(&world, [post, gate], v(0.1, y, 0.0), DVec3::Y, kind)).unwrap();
    }
    goes_on_the_same(&mut world, 1);
    let rough = (0..3000).find(|_| {
        world.step().unwrap();
        !World::load(&world.save().unwrap(), &|_| None).unwrap().exact
    });
    println!("not exact after {rough:?} steps");
    assert!(rough.is_some());
}

/// As far out as a joint may sit, it can also be loaded.
#[test]
fn joints_at_the_limit_can_be_loaded() {
    let (made, refused) = many(8, |seed| {
        let mut dice = Dice::new(seed);
        let mut world = World::new();
        let post = world.add_body(&fixed(cuboid(0.1, 1.0, 0.1), at(0.0, 1.0, 0.0))).unwrap();
        let mut count = (0, 0);
        for i in 0..100 {
            let half = [0.1, 0.2, 0.3].map(|x: f32| x * dice.between(0.7, 1.5) as f32);
            let turned =
                DQuat::from_rotation_y(dice.between(0.0, 6.0)) * DQuat::from_rotation_x(dice.between(0.0, 6.0));
            let position = v(f64::from(i) * 2.0, 5.0, 0.0);
            let thing = loose(cuboid(half[0], half[1], half[2]), Pose { position, rotation: turned }, 7.0);
            let thing = world.add_body(&thing).unwrap();
            let mut desc = joint_at(&world, [post, thing], DVec3::ZERO, DVec3::Y, JointKind::Ball);
            let aside = v(dice.between(-1.0, 1.0), dice.between(-1.0, 1.0), dice.between(-1.0, 1.0)).normalize();
            // Closer and closer to where it is just refused.
            let (mut near, mut far) = (0.1, 100.0);
            while far - near > 1e-9 {
                let middle = (near + far) / 2.0;
                desc.ends[1].place.position = aside * middle;
                match world.add_joint(&desc) {
                    Ok(id) => {
                        world.remove_joint(id).unwrap();
                        near = middle;
                        count.0 += 1;
                    }
                    Err(_) => {
                        far = middle;
                        count.1 += 1;
                    }
                }
            }
            desc.ends[1].place.position = aside * near;
            world.add_joint(&desc).unwrap();
        }
        copy(&world);
        count
    })
    .into_iter()
    .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(made > 1000 && refused > 1000);
}

/// A joint too far from its body is lost and said to be. What is refused changes nothing, to the bit.
#[test]
fn a_joint_is_lost_only_with_a_word() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let post = world.add_body(&fixed(cuboid(0.1, 1.5, 0.1), at(0.0, 1.5, 0.0))).unwrap();
    let beam = world.add_body(&loose(cuboid(6.0, 0.1, 0.1), at(6.2, 2.0, 0.0), 200.0)).unwrap();
    let far = world.add_body(&loose(cuboid(0.2, 0.2, 0.2), at(12.0, 1.6, 0.0), 20.0)).unwrap();
    let hinge = joint_at(&world, [post, beam], v(0.1, 2.0, 0.0), DVec3::Z, DOOR);
    let hinge = world.add_joint(&hinge).unwrap();
    let hook = joint_at(&world, [beam, far], v(12.0, 1.9, 0.0), DVec3::Z, JointKind::Ball);
    let hook = world.add_joint(&hook).unwrap();
    run(&mut world, 30);

    let before = world.save().unwrap();
    let bad = [
        NewShape { shape: cuboid(-1.0, 0.1, 0.1), mass: 20.0, center_of_mass: None },
        NewShape { shape: cuboid(1.0, 0.1, 0.1), mass: -20.0, center_of_mass: None },
        NewShape { shape: cuboid(1.0, 0.1, 0.1), mass: 20.0, center_of_mass: Some(DVec3::NAN) },
        NewShape { shape: cuboid(1.0, 0.1, 0.1), mass: 1e-30, center_of_mass: None },
    ];
    bad.iter().for_each(|bad| assert!(world.change_body(beam, bad, &[]).is_err(), "{bad:?}"));
    // Onto something much too small and too far away, to where it already is, and to nobody.
    let pea = loose(Shape::Sphere { radius: 0.05 }, at(-20.0, 3.0, 0.0), 1.0);
    let pea = world.add_body(&pea).unwrap();
    let with_pea = world.save().unwrap();
    for (joint, from, to) in [(hook, far, pea), (hook, far, beam), (hook, far, BodyId(99)), (hook, post, far)] {
        assert!(world.move_joint(joint, from, to).is_err());
    }
    let mut nonsense = joint_at(&world, [post, beam], DVec3::Y, DVec3::Z, DOOR);
    nonsense.kind = JointKind::Hinge { limits: Some((0.1, 1.0)), grip: 0.0, drive: Drive::Off, effort: 0.0 };
    assert!(world.add_joint(&nonsense).is_err());
    assert!(world.work_joint(hook, &JointWork { grip: Some(1.0), ..Default::default() }).is_err());
    assert!(world.work_joint(hinge, &JointWork { grip: Some(-1.0), ..Default::default() }).is_err());
    assert!(world.remove_joint(JointId(hook.0 + 50)).is_err());
    assert!(world.remove_bodies(&[beam, far, beam]).is_err());
    assert!(world.save().unwrap() == with_pea, "what was refused changed something");
    assert_ne!(before, with_pea);

    let stump = Shape::Compound { parts: vec![(at(-5.8, 0.0, 0.0), cuboid(0.1, 0.05, 0.05))] };
    let changed = world.change_body(beam, &NewShape { shape: stump, mass: 5.0, center_of_mass: None }, &[]).unwrap();
    assert_eq!(changed.lost_joints, [hook]);
    assert!(world.joint(hook).is_err() && world.joint(hinge).is_ok());
    goes_on_the_same(&mut world, 60);
    assert!(gap(&world, hinge) < 0.01);
    assert_eq!(world.remove_bodies(&[post, far]).unwrap(), [hinge]);
    goes_on_the_same(&mut world, 60);
}

#[test]
fn people_and_what_hangs() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let beam = world.add_body(&fixed(cuboid(3.0, 0.1, 0.1), at(0.0, 5.0, 0.0))).unwrap();
    let board = world.add_body(&loose(cuboid(1.5, 0.1, 1.0), at(0.0, 1.0, 0.0), 150.0)).unwrap();
    for (x, z) in [(-1.4, -0.9), (1.4, -0.9), (-1.4, 0.9), (1.4, 0.9)] {
        let mut rope = joint_at(&world, [beam, board], DVec3::ZERO, DVec3::X, JointKind::Ball);
        rope.ends[0].place.position = v(x, 0.0, 0.0);
        rope.ends[1].place.position = v(x, 0.1, z);
        rope.kind = JointKind::Rope { longest: v(0.0, 3.9, z).length(), gives: 0.03 };
        rope.strength = Some(Strength { pull: 20_000.0, bend: None });
        rope.touch = true;
        world.add_joint(&rope).unwrap();
    }
    let post = world.add_body(&fixed(cuboid(0.1, 1.0, 0.1), at(10.0, 1.0, 0.0))).unwrap();
    // Its edge is inside the post.
    let gate = world.add_body(&loose(cuboid(0.75, 0.9, 0.05), at(10.8, 1.0, 0.0), 40.0)).unwrap();
    let hinge = world.add_joint(&joint_at(&world, [post, gate], v(10.1, 1.0, 0.0), DVec3::Y, DOOR)).unwrap();
    let person = |x: f64, y: f64, z: f64| CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: v(x, y, z) };
    let stands = world.add_character(&person(0.3, 1.1, 0.0)).unwrap();
    let walks = world.add_character(&person(11.1, 0.0, -2.0)).unwrap();
    let mut open: f64 = 0.0;
    // Each is told the same as the world it was saved from, for a while.
    let mut copies = Vec::new();
    for step in 0..360 {
        let walk = DVec3::Z * if step < 200 { 1.4 } else { -1.4 };
        if step % 20 == 0 {
            copies.push((step, copy(&world)));
        }
        for world in copies.iter_mut().map(|(_, copy)| copy).chain([&mut world]) {
            world.set_character_input(walks, CharacterInput { walk, ..Default::default() }).unwrap();
            world.step().unwrap();
        }
        if step % 20 == 19 && copies.len() == 2 {
            let (since, copy) = copies.remove(0);
            assert!(world.save().unwrap() == copy.save().unwrap(), "saved at step {since}: goes on differently");
        }
        open = open.max(world.joint(hinge).unwrap().open.abs());
        if step == 199 {
            assert!(world.character(walks).unwrap().position.z > 1.0, "nobody gets through the gate");
        }
    }
    assert!(open > 0.8, "the gate opened by {open:.2} rad");
    let on = world.character(stands).unwrap();
    assert!(on.position.y > 0.9 && on.position.x.hypot(on.position.z) < 1.0, "fell off: {on:?}");
    assert!(world.body(board).unwrap().pose.position.y > 0.8);
}

#[test]
fn a_file_with_wrong_joints_is_refused() {
    let mut world = World::new();
    let post = world.add_body(&fixed(cuboid(0.1, 1.0, 0.1), at(0.0, 1.0, 0.0))).unwrap();
    let gate = world.add_body(&loose(cuboid(0.5, 0.9, 0.05), at(0.7, 1.0, 0.0), 40.0)).unwrap();
    let mut add = |y| world.add_joint(&joint_at(&world, [post, gate], v(0.1, y, 0.0), DVec3::Y, DOOR)).unwrap();
    let [low, high] = [add(0.3), add(1.7)];
    run(&mut world, 5);
    let text = world.save().unwrap();
    assert!(World::load(&mend(&text), &|_| None).unwrap().exact);
    let refused = |from: &str, to: &str, says: &str| {
        assert!(text.contains(from), "no {from} in the save");
        let why = World::load(&mend(&text.replacen(from, to, 1)), &|_| None).err();
        let why = why.unwrap_or_else(|| panic!("loaded one with {to} for {from}")).to_string();
        assert!(why.contains(says), "{to} for {from}: {why}");
    };
    let entry = |id: JointId| format!("(({}), (\n", id.0);
    refused(&entry(high), &entry(low), "the same id");
    refused(&entry(high), &entry(high).replace(&high.0.to_string(), "77"), "wasn't given out");
    refused(&entry(high), &entry(high).replace(&high.0.to_string(), &gate.0.to_string()), "the same id");
    refused("grip: 0.0", "grip: -1.0", "a grip of -1");
    refused("limits: None", "limits: Some((1.0, 2.0))", "0 has to be between");
    let more = |what: &str| format!("{what},\n    characters: [");
    for what in ["settling: {(77): 3}", "over: {(77): 3}", "fresh: [(77)]"] {
        refused("characters: [", &more(what), "isn't there");
    }
    // It has no strength.
    refused("characters: [", &more(&format!("over: {{({}): 3}}", low.0)), "settles that doesn't");
}

#[test]
fn a_wheel_goes_inside_its_cart_and_nothing_else_does() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let cart = world.add_body(&loose(cuboid(0.8, 0.2, 1.5), at(0.0, 0.8, 0.0), 200.0)).unwrap();
    let crate_near = world.add_body(&loose(cuboid(0.3, 0.3, 0.3), at(-0.9, 0.3, 1.0), 20.0)).unwrap();
    let wheel = |x, z| loose(Shape::Sphere { radius: 0.4 }, at(x, 0.42, z), 30.0);
    let wheels = [wheel(0.7, -1.0), wheel(0.7, 1.0), wheel(-0.7, -1.0), wheel(-0.7, 1.0), wheel(0.6, 1.1)];
    let all = |within: &[Vec<BodyId>]| -> Vec<bool> {
        let mut world = copy(&world);
        let answers = world.add_where_free(&wheels, within);
        assert!(answers.iter().all(|answer| matches!(answer, Ok(_) | Err(PhysicsError::NoRoom))));
        answers.iter().map(Result::is_ok).collect()
    };
    assert_eq!(all(&[]), [false; 5]);
    // The fourth is in a crate as well, the fifth in the second.
    let mine = vec![cart];
    assert_eq!(all(&vec![mine.clone(); 5]), [true, true, true, false, false]);
    assert_eq!(all(&[mine.clone(), vec![], mine.clone(), vec![], mine]), [true, false, true, false, true]);
    world.remove_body(crate_near).unwrap();
    let ids: Vec<_> =
        world.add_where_free(&wheels[..4], &vec![vec![cart]; 4]).into_iter().map(Result::unwrap).collect();
    let tie = |world: &mut World, wheel| {
        let place = world.body(wheel).unwrap().pose.position;
        world.add_joint(&joint_at(world, [cart, wheel], place, DVec3::X, DOOR)).unwrap()
    };
    let axles: Vec<_> = ids.iter().map(|wheel| tie(&mut world, *wheel)).collect();
    world.add_impulse(cart, ForceAt { force: v(0.0, 0.0, 900.0), point: v(0.0, 0.8, 0.0) }).unwrap();
    run(&mut world, 60);
    let far = world.body(cart).unwrap().pose.position;
    assert!(far.z > 1.5 && (far.y - 0.78).abs() < 0.05, "it doesn't roll: {far}");
    assert!(axles.iter().all(|axle| gap(&world, *axle) < 0.005));
    goes_on_the_same(&mut world, 60);
}

/// Two that sleep against each other and then pass through each other both wake, or the crate would hang in the air.
#[test]
fn nothing_hangs_in_the_air() {
    for kind in [BodyKind::Dynamic, BodyKind::Static] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let mut shelf = loose(cuboid(1.0, 0.5, 1.0), at(0.0, 0.5, 0.0), 100.0);
        shelf.kind = kind;
        let shelf = world.add_body(&shelf).unwrap();
        let [low, high] =
            [1.41, 2.22].map(|y| world.add_body(&loose(cuboid(0.4, 0.4, 0.4), at(0.0, y, 0.0), 20.0)).unwrap());
        run(&mut world, 200);
        assert!(asleep(&world, low) && asleep(&world, high));
        // The rope keeps nobody up.
        let mut desc = joint_at(&world, [shelf, low], v(0.0, 1.0, 0.0), DVec3::Y, JointKind::Ball);
        desc.kind = JointKind::Rope { longest: 5.0, gives: 0.0 };
        desc.touch = false;
        world.add_joint(&desc).unwrap();
        assert!(!asleep(&world, low));
        goes_on_the_same(&mut world, 100);
        let [low, high] = [low, high].map(|id| world.body(id).unwrap().pose.position.y);
        assert!(low < 0.45 && high < 1.65, "{kind:?}: they hang at {low:.2} and {high:.2}");
    }
}

/// A new middle doesn't move a hinge, and what goes away and comes back keeps its 0.
#[test]
fn hinges_stay_where_they_are() {
    let mut world = World::new();
    let parts = |from: i32| -> Shape {
        let part = |i: i32| (at(f64::from(i) * 2.0 + 1.0, 0.0, 0.0), cuboid(1.0, 1.0, 0.2));
        Shape::Compound { parts: (from..5).map(part).collect() }
    };
    let hull = world.add_body(&loose(parts(0), at(0.0, 50.0, 0.0), 50_000.0)).unwrap();
    let limits = JointKind::Hinge { limits: Some((-0.2, FRAC_PI_2)), grip: 5.0, drive: Drive::Off, effort: 500.0 };
    let doors: Vec<_> = (1..5)
        .map(|i| {
            let x = f64::from(i) * 2.0;
            let door = loose(cuboid(0.4, 0.8, 0.05), at(x + 0.5, 50.0, 0.3), 30.0);
            let door = world.add_body(&door).unwrap();
            world.add_joint(&joint_at(&world, [hull, door], v(x + 0.1, 50.0, 0.3), DVec3::Y, limits)).unwrap()
        })
        .collect();
    let hold = JointWork { drive: Some(Drive::Place(0.8)), ..Default::default() };
    world.work_joint(doors[0], &hold).unwrap();
    // As it falls, nothing pulls on them.
    run(&mut world, 90);
    let before: Vec<_> = doors.iter().map(|id| world.joint(*id).unwrap()).collect();
    assert!((before[0].open - 0.8).abs() < 0.05, "{:?}", before[0]);
    let places = |world: &World| bodies(world).iter().map(|id| world.body(*id).unwrap().pose).collect::<Vec<_>>();
    let stood = places(&world);
    let center = world.body(hull).unwrap().center_of_mass;
    let changed = world.change_body(hull, &NewShape { shape: parts(1), mass: 40_000.0, center_of_mass: None }, &[]);
    assert!(changed.unwrap().lost_joints.is_empty());
    assert!((world.body(hull).unwrap().center_of_mass.distance(center) - 1.0).abs() < 1e-3);
    assert_eq!(places(&world), stood);
    for (id, before) in doors.iter().zip(&before) {
        let now = world.joint(*id).unwrap();
        assert!(now.desc == before.desc && (now.open - before.open).abs() < 1e-3 && gap(&world, *id) < 1e-3);
    }
    goes_on_the_same(&mut world, 30);
    assert!(doors.iter().all(|id| gap(&world, *id) < 1e-3));

    // The open one goes away and comes back.
    let JointState { desc, open, .. } = world.joint(doors[0]).unwrap();
    let door = desc.ends[1].body;
    let BodyState { pose, motion, .. } = world.body(door).unwrap();
    assert_eq!(world.remove_body(door).unwrap(), [doors[0]]);
    let mut again = loose(cuboid(0.4, 0.8, 0.05), pose, 30.0);
    again.motion = motion;
    let door = world.add_body(&again).unwrap();
    let ends = [desc.ends[0], JointEnd { body: door, ..desc.ends[1] }];
    let id = world.add_joint(&JointDesc { ends, ..desc }).unwrap();
    let now = world.joint(id).unwrap().open;
    assert!((now - open).abs() < 1e-3, "it was {open:.4} open and is {now:.4}");
    for (to, least, most) in [(3.0, 1.55, 1.6), (-3.0, -0.23, -0.18)] {
        world.work_joint(id, &JointWork { drive: Some(Drive::Speed(to)), ..Default::default() }).unwrap();
        run(&mut world, 120);
        let open = world.joint(id).unwrap().open;
        assert!((least..most).contains(&open), "pushed to {to}, it stops at {open:.3}");
    }
}

/// A drive, a latch and a rope do as they say.
#[test]
fn joints_do_what_they_are_told() {
    let mut world = World::new();
    let post = world.add_body(&fixed(cuboid(0.1, 1.0, 0.1), at(0.0, 5.0, 0.0))).unwrap();
    let door = world.add_body(&loose(cuboid(0.5, 0.9, 0.05), at(0.6, 5.0, 0.0), 40.0)).unwrap();
    let kind = JointKind::Hinge { limits: None, grip: 350.0, drive: Drive::Off, effort: 200.0 };
    let hinge = world.add_joint(&joint_at(&world, [post, door], v(0.1, 5.0, 0.0), DVec3::Y, kind)).unwrap();
    let push = |world: &mut World, steps: u32| {
        for _ in 0..steps {
            world.add_force(door, ForceAt { force: DVec3::Z * 306.0, point: v(1.1, 5.0, 0.0) }).unwrap();
            world.step().unwrap();
        }
        world.joint(hinge).unwrap().open.abs()
    };
    let held = push(&mut world, 30);
    assert!(held < 1e-3, "opened by {held}");
    world.work_joint(hinge, &JointWork { grip: Some(250.0), ..Default::default() }).unwrap();
    assert!(push(&mut world, 30) > 0.05);
    for to in [1.2, -0.6] {
        world.work_joint(hinge, &JointWork { drive: Some(Drive::Place(to)), ..Default::default() }).unwrap();
        run(&mut world, 240);
        let open = world.joint(hinge).unwrap().open;
        assert!((open - to).abs() < 0.01, "asked for {to}, got {open}");
        let seen = world.body(door).unwrap().pose.rotation.to_scaled_axis().y;
        assert!((seen - open).abs() < 0.01, "it says {open} and stands at {seen}");
    }

    let beam = world.add_body(&fixed(cuboid(0.1, 0.1, 0.1), at(20.0, 5.0, 0.0))).unwrap();
    for (z, strength, sinks) in [(0.0, None, 0.0), (9.0, Some(Strength { pull: 10_000.0, bend: None }), 0.0677)] {
        let weight = world.add_body(&loose(cuboid(0.3, 0.3, 0.3), at(20.0, 0.4, z), 500.0)).unwrap();
        let mut rope = joint_at(&world, [beam, weight], DVec3::ZERO, DVec3::X, JointKind::Ball);
        rope.ends[0].place.position = v(0.0, 0.0, z);
        rope.ends[1].place.position = DVec3::ZERO;
        rope = JointDesc { kind: JointKind::Rope { longest: 4.6, gives: 0.03 }, strength, touch: true, ..rope };
        let id = world.add_joint(&rope).unwrap();
        run(&mut world, 600);
        assert!((gap(&world, id) - 4.6 - sinks).abs() < 0.002, "{strength:?}: hangs at {}", gap(&world, id));
    }
}

/// Only the two of a joint pass through each other, not all that hang on the same thing.
#[test]
fn two_on_the_same_post_still_meet() {
    let mut world = World::new();
    let post = world.add_body(&fixed(cuboid(0.1, 1.0, 0.1), at(0.0, 1.0, 0.0))).unwrap();
    let turns = |speed| JointKind::Hinge { limits: None, grip: 0.0, drive: Drive::Speed(speed), effort: 20.0 };
    let [left, right] = [(-0.6, 1.0), (0.6, -1.0)].map(|(x, speed)| {
        let door = world.add_body(&loose(cuboid(0.5, 0.9, 0.05), at(x, 1.0, 0.0), 20.0)).unwrap();
        world.add_joint(&joint_at(&world, [post, door], v(0.0, 1.0, 0.0), DVec3::Y, turns(speed))).unwrap()
    });
    run(&mut world, 300);
    let [left, right] = [left, right].map(|id| world.joint(id).unwrap().open);
    println!("{left:.2} {right:.2}");
    // Half a turn apart at first. The doors are 0.1 m thick.
    assert!(left > 1.0 && right < -1.0 && left - right < 3.1, "they opened by {left:.2} and {right:.2}");
    goes_on_the_same(&mut world, 30);
}

/// Two that were inside each other are pushed apart gently once nothing joins them any more.
#[test]
fn nothing_is_flung_when_a_joint_goes() {
    for kind in [DOOR, JointKind::Fixed] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let cart = world.add_body(&loose(cuboid(0.8, 0.2, 1.5), at(0.0, 0.4, 0.0), 200.0)).unwrap();
        let wheel = world.add_body(&loose(Shape::Sphere { radius: 0.4 }, at(0.7, 0.4, 0.9), 20.0)).unwrap();
        let axle = world.add_joint(&joint_at(&world, [cart, wheel], v(0.7, 0.4, 0.9), DVec3::X, kind)).unwrap();
        run(&mut world, 60);
        world.remove_joint(axle).unwrap();
        let mut fastest: f64 = 0.0;
        for _ in 0..180 {
            world.step().unwrap();
            fastest = fastest.max(world.body(wheel).unwrap().motion.linear.length());
        }
        println!("{fastest:.2} m/s");
        let [cart, wheel] = [cart, wheel].map(|id| world.body(id).unwrap().pose.position);
        assert!(fastest < 3.0 && cart.distance(wheel) > 0.9, "{fastest:.2} m/s, from {cart} to {wheel}");
    }
}

#[test]
fn so_many_hang_together_and_no_more() {
    let mut world = World::new();
    let quay = world.add_body(&fixed(cuboid(500.0, 0.5, 5.0), at(0.0, 10.0, 0.0))).unwrap();
    let things: Vec<_> = (0..4096)
        .map(|i| {
            let place = at(f64::from(i % 1024) * 0.9 - 460.0, 0.0, f64::from(i / 1024));
            world.add_body(&loose(cuboid(0.2, 0.2, 0.2), place, 5.0)).unwrap()
        })
        .collect();
    let desc = |thing| {
        let mut desc =
            joint_at(&world, [quay, thing], DVec3::ZERO, DVec3::Y, JointKind::Rope { longest: 20.0, gives: 0.0 });
        // Straight above it.
        desc.ends[0].place.position = world.body(thing).unwrap().pose.position * DVec3::X;
        (desc.ends[1].place.position, desc.touch) = (DVec3::ZERO, false);
        desc
    };
    let descs: Vec<_> = things.iter().map(|thing| desc(*thing)).collect();
    let ids: Vec<_> = descs[..4095].iter().map(|desc| world.add_joint(desc).unwrap()).collect();
    assert!(matches!(world.add_joint(&descs[4095]), Err(PhysicsError::NoRoom)));
    // Ropes whose ends still push each other are in no group.
    world.add_joint(&JointDesc { touch: true, ..descs[4095] }).unwrap();
    world.step().unwrap();
    copy(&world);
    world.remove_joint(ids[0]).unwrap();
    world.add_joint(&descs[4095]).unwrap();
}

/// Something asleep on a rope, whose fixed end is put elsewhere.
#[test]
fn what_hangs_on_a_moved_post_wakes() {
    let mut world = World::new();
    let post = world.add_body(&fixed(cuboid(0.1, 0.1, 0.1), at(0.0, 5.0, 0.0))).unwrap();
    let thing = world.add_body(&loose(cuboid(0.2, 0.2, 0.2), at(0.0, 4.0, 0.0), 5.0)).unwrap();
    let hinge = world.add_joint(&joint_at(&world, [post, thing], v(0.0, 5.0, 0.0), DVec3::X, DOOR)).unwrap();
    run(&mut world, 200);
    assert!(asleep(&world, thing));
    world.set_pose(post, at(0.2, 5.0, 0.0)).unwrap();
    run(&mut world, 200);
    assert!(gap(&world, hinge) < 0.01, "it is {:.2} m from its hinge", gap(&world, hinge));
}

/// Told to stand at an angle, a lid stands there: light, heavy, far out, upside down. One that is too weak hangs where its
/// effort and its weight are equal.
#[test]
fn a_lid_stands_where_it_is_told() {
    // Half as long as this, in metres, kilograms, and how far its near edge is from the hinge.
    let lids = [(0.4_f32, 40.0, 0.0_f64), (0.1, 0.5, 0.0), (1.5, 4_000.0, 0.0), (0.3, 40.0, 3.0), (0.2, 300.0, 1.0)];
    let mut world = World::new();
    let mut ids = Vec::new();
    for (i, (half, mass, out)) in lids.into_iter().enumerate() {
        // It lies flat and opens upwards or, under a ceiling, downwards.
        for (j, to) in [100.0_f64, 30.0, 5.0, -100.0, -30.0].into_iter().enumerate() {
            let (x, z) = (i as f64 * 20.0, j as f64 * 10.0);
            let post = world.add_body(&fixed(cuboid(0.05, 0.05, 0.05), at(x, 20.0, z))).unwrap();
            let middle = out + f64::from(half);
            let lid = world.add_body(&loose(cuboid(half, 0.03, 0.3), at(x + middle, 20.0, z), mass)).unwrap();
            let effort = 12.0 * mass * GRAVITY * middle;
            let kind = JointKind::Hinge { limits: None, grip: 0.0, drive: Drive::Place(to.to_radians()), effort };
            let id = world.add_joint(&joint_at(&world, [post, lid], v(x, 20.0, z), DVec3::Z, kind)).unwrap();
            ids.push((id, to, format!("{mass} kg, {middle} m out, told {to}")));
        }
    }
    let mut past = vec![0.0_f64; ids.len()];
    for _ in 0..600 {
        world.step().unwrap();
        for ((id, to, _), past) in ids.iter().zip(&mut past) {
            *past = past.max(world.joint(*id).unwrap().open.to_degrees() / to - 1.0);
        }
    }
    goes_on_the_same(&mut world, 30);
    for ((id, to, what), past) in ids.iter().zip(past) {
        let open = world.joint(*id).unwrap().open.to_degrees();
        assert!((open - to).abs() < 1.0 && past * to.abs() < 1.0, "{what}: it stands at {open}, after {past}");
    }
}

#[test]
fn a_weak_drive_lets_a_lid_hang() {
    let mut world = World::new();
    let post = world.add_body(&fixed(cuboid(0.05, 0.05, 0.05), at(0.0, 20.0, 0.0))).unwrap();
    let hanging = Pose { position: v(0.0, 19.0, 0.0), rotation: DQuat::from_rotation_z(-FRAC_PI_2) };
    let lid = world.add_body(&loose(cuboid(1.0, 0.03, 0.3), hanging, 40.0)).unwrap();
    let kind = JointKind::Hinge { limits: None, grip: 0.0, drive: Drive::Place(3.0), effort: 0.0 };
    let id = world.add_joint(&joint_at(&world, [post, lid], v(0.0, 20.0, 0.0), DVec3::Z, kind)).unwrap();
    // Slowly more, so that it doesn't swing.
    for step in 0..1200 {
        let effort = 0.5 * 40.0 * GRAVITY * f64::from(step.min(900)) / 900.0;
        world.work_joint(id, &JointWork { effort: Some(effort), ..Default::default() }).unwrap();
        world.step().unwrap();
    }
    let open = world.joint(id).unwrap().open.to_degrees();
    assert!((open - 30.0).abs() < 1.0, "half of what it takes to hold it level, and it hangs at {open}");
}

/// Jolt works out where a thing is from its middle. When that moves, rounding mustn't move the thing.
#[test]
fn a_new_shape_leaves_a_thing_where_it_is() {
    let parts = |from: i32| -> Shape {
        let part = |i: i32| (at(f64::from(i) * 2.0 + 1.0, 0.0, 0.0), cuboid(1.0, 1.0, 0.2));
        Shape::Compound { parts: (from..5).map(part).collect() }
    };
    for n in 0..200 {
        let mut world = World::new();
        let mut desc = loose(parts(0), at(0.0, 50.0, 0.0), 50_000.0);
        desc.motion.angular = v(0.011, 0.0137, -0.007) * f64::from(n);
        let hull = world.add_body(&desc).unwrap();
        run(&mut world, 30);
        let before = world.body(hull).unwrap().pose;
        world.change_body(hull, &NewShape { shape: parts(1), mass: 40_000.0, center_of_mass: None }, &[]).unwrap();
        assert_eq!(world.body(hull).unwrap().pose, before, "hull {n}");
    }
}

/// A row that sleeps is woken at one plank. Its one joint with a strength must not feel the others wake one by one.
#[test]
fn a_joint_feels_no_row_wake() {
    for strong in 1..=6 {
        for woken in 1..=6 {
            let mut world = World::new();
            let mut row = vec![world.add_body(&fixed(cuboid(0.5, 0.5, 0.5), at(0.0, 5.0, 0.0))).unwrap()];
            let mut joints = vec![];
            for i in 1..=6 {
                let x = i as f64;
                let plank = world.add_body(&loose(cuboid(0.5, 0.05, 0.1), at(x, 5.0, 0.0), 10.0)).unwrap();
                let ends = [row[i - 1], plank];
                let mut desc = joint_at(&world, ends, v(x - 0.5, 5.0, 0.0), DVec3::X, JointKind::Fixed);
                desc.strength = (i == strong).then_some(Strength { pull: 1e9, bend: Some(1e9) });
                joints.push(world.add_joint(&desc).unwrap());
                row.push(plank);
            }
            run(&mut world, 600);
            assert!(row[1..].iter().all(|plank| asleep(&world, *plank)));
            let beyond = (7 - strong) as f64;
            let load = beyond * 10.0 * GRAVITY * beyond / 2.0;
            // Jolt wakes nobody for no motion at all.
            world.set_motion(row[woken], Motion { linear: DVec3::Y * 1e-3, ..Motion::default() }).unwrap();
            assert!(!asleep(&world, row[woken]));
            let most = (0..30).map(|_| {
                world.step().unwrap();
                world.joint(joints[strong - 1]).unwrap().held.bend / load
            });
            let most = most.fold(0.0, f64::max);
            println!("{strong} {woken} times {most:.2}");
            assert!(most < 1.1, "joint {strong}, plank {woken} woken: {most:.2} times its load");
        }
    }
}

#[test]
fn what_is_not_a_number_holds_nothing() {
    let strength = Strength { pull: 10.0, bend: Some(5.0) };
    let held = |pull, bend| Held { pull, bend, ..Held::default() };
    assert!(strength.bears(&held(10.0, 5.0), 1.0) && strength.bears(&held(20.0, 10.0), 2.0));
    for (pull, bend) in [(10.1, 0.0), (0.0, 5.1), (f64::NAN, 0.0), (0.0, f64::NAN), (f64::INFINITY, 0.0)] {
        assert!(!strength.bears(&held(pull, bend), 1.0), "{pull} N, {bend} N m");
    }
}

/// A post stands on a raft, its foot joined with this strength. Four metres from it lids of these masses are joined in one
/// step, and so much lies or stands on the first. Whether the foot settles anew.
fn shaken(strength: Strength, lids: &[f64], lies: f64, stands: f64) -> bool {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let raft = world.add_body(&loose(cuboid(5.0, 0.5, 5.0), at(0.0, 0.5, 0.0), 5_000.0)).unwrap();
    let post = world.add_body(&loose(cuboid(0.1, 0.5, 0.1), at(0.0, 1.5, 0.0), 1.0)).unwrap();
    let foot = joint_at(&world, [raft, post], v(0.0, 1.0, 0.0), DVec3::Y, JointKind::Fixed);
    let foot = world.add_joint(&JointDesc { strength: Some(strength), ..foot }).unwrap();
    let place = |i: usize| at(i as f64, 1.05, 4.0);
    let lids: Vec<_> =
        lids.iter().enumerate().map(|(i, mass)| (i, loose(cuboid(0.4, 0.05, 0.4), place(i), *mass))).collect();
    let lids: Vec<_> = lids.iter().map(|(i, lid)| (*i, world.add_body(lid).unwrap())).collect();
    if lies > 0.0 {
        world.add_body(&loose(cuboid(0.2, 0.2, 0.2), at(0.0, 1.3, 4.0), lies)).unwrap();
    }
    if stands > 0.0 {
        world
            .add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: stands, position: v(0.0, 1.1, 4.0) })
            .unwrap();
    }
    run(&mut world, 100);
    assert!(!world.joint(foot).unwrap().settling, "it is still new");
    for (i, lid) in lids {
        let joint = joint_at(&world, [raft, lid], place(i).position - DVec3::Y * 0.05, DVec3::Y, JointKind::Fixed);
        world.add_joint(&joint).unwrap();
    }
    world.step().unwrap();
    world.joint(foot).unwrap().settling
}

/// What is joined anew shakes a joint only if ten times its weight, or that times how far it is away, is over the strength.
#[test]
fn only_what_is_heavy_enough_for_a_joint_makes_it_settle() {
    let weight = 10.0 * 10.0 * GRAVITY;
    let (strong, far) = (1e9, 4.0);
    for (times, settles) in [(0.97, true), (1.03, false)] {
        let pull = Strength { pull: weight * times, bend: Some(strong) };
        assert_eq!(shaken(pull, &[10.0], 0.0, 0.0), settles, "one lid, pull {times}");
        assert_eq!(shaken(pull, &[4.0, 3.0, 3.0], 0.0, 0.0), settles, "three lids in one step, pull {times}");
        assert_eq!(shaken(pull, &[5.0], 5.0, 0.0), settles, "a crate on the lid, pull {times}");
        assert_eq!(shaken(pull, &[5.0], 0.0, 5.0), settles, "somebody on the lid, pull {times}");
        let bend = Strength { pull: strong, bend: Some(weight * far * times) };
        assert_eq!(shaken(bend, &[10.0], 0.0, 0.0), settles, "one lid, bend {times}");
    }
}
