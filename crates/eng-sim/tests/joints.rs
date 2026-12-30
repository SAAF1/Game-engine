//! Orders about joints, and those about things that are given a joint's name.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;

fn rope(name: &str, a: &str, b: &str) -> Joint {
    Joint {
        name: name.into(),
        a: a.into(),
        b: b.into(),
        at: DVec3::ZERO,
        kind: Tie::Rope { to: DVec3::ZERO, longest: 3.0, gives: 0.0 },
        grip: 0.0,
        drive: Turns::Off,
        effort: 0.0,
        strength: None,
        touch: None,
    }
}

/// Two things on a rope called `knot`, and a third beside them.
fn tied(name: &str) -> Sim {
    let mut sim = sim(name, |_| {});
    let things = [("a", 0.0), ("b", 2.0), ("c", 4.0)];
    let orders = things.map(|(name, x)| add(&sim, thing(&sim, name, DVec3::new(x, 1.0, 5.0))));
    let mut orders = Vec::from(orders);
    orders.push(Event::Join { at: 0.0, joint: rope("knot", "a", "b") });
    let answers = order(&mut sim, orders);
    assert!(
        matches!(answers[..], [Answer::Added(_), Answer::Added(_), Answer::Added(_), Answer::Added(_)]),
        "{answers:?}"
    );
    sim
}

/// Every order that takes a name, once with the joint's where a thing or a person belongs, or where a new name does.
fn all_with(sim: &Sim, knot: &Whom) -> Vec<Event> {
    let at = sim.time();
    let text = || "knot".to_owned();
    let (offset, direction, speed, radius, mass) = (DVec3::Y * 9.0, DVec3::Y, 5.0, 0.1, 5.0);
    let (point, course) = (DVec3::ZERO, vec![(0.0, 0.0), (9.0, 9.0)]);
    let body = |joints: Vec<Whom>, lost_joints: Vec<Whom>| {
        let shape = Shape::Box { half: Vec3::splat(0.2) };
        let object = thing(sim, "piece", DVec3::Y * 3.0);
        let pieces = vec![Piece { object, ladders: vec![], joints }];
        Box::new(NewBody {
            shape,
            mass: 9.0,
            center_of_mass: None,
            float: None,
            lost_ladders: vec![],
            lost_joints,
            pieces,
        })
    };
    let hung = |a: &Whom, b: &Whom| Joint { a: a.clone(), b: b.clone(), ..rope("other", "a", "b") };
    let (a, c, new) = (Whom::from("a"), Whom::from("c"), Whom::from("new"));
    let smoke = Smoke { amount: 1.0, speed: 1.0, width: 0.2, heat: 0.0, lasts: 1.0, color: [1.0; 3] };
    vec![
        Event::Walk { at, character: text(), input: CharacterInput::default() },
        Event::Launch { at, from: text(), offset, direction, speed, radius, mass },
        Event::LaunchAt { at, from: text(), offset, target: "a".into(), point, speed, radius, mass },
        Event::LaunchAt { at, from: "a".into(), offset, target: text(), point, speed, radius, mass },
        Event::Smoke { at, from: text(), offset, direction, smoke },
        Event::Steer { at, object: text(), course },
        Event::Drive { at, object: text(), share: 1.0 },
        Event::Turn { at, objects: vec![text()], about: point, axis: DVec3::Y, degrees: 9.0, takes: 1.0 },
        add(sim, thing(sim, "knot", DVec3::new(0.0, 9.0, 0.0))),
        Event::Add { at, object: thing(sim, "new", DVec3::Y * 9.0).into(), joints: vec![hung(&new, knot)] },
        Event::Add { at, object: thing(sim, "new", DVec3::Y * 9.0).into(), joints: vec![rope("knot", "new", "c")] },
        add_person(sim, person(sim, "knot", DVec3::new(9.0, 0.1, 0.0))),
        Event::Away { at, object: knot.clone(), holder: None, place: None },
        Event::Away { at, object: c.clone(), holder: Some(knot.clone()), place: None },
        Event::Back { at, object: knot.clone(), place: None, motion: None },
        Event::Change { at, object: knot.clone(), to: body(vec![], vec![]) },
        // It isn't one of this thing's.
        Event::Change { at, object: c.clone(), to: body(vec![knot.clone()], vec![]) },
        Event::Change { at, object: c.clone(), to: body(vec![], vec![knot.clone()]) },
        Event::Play { at, player: 0, person: Some(knot.clone()) },
        Event::Join { at, joint: hung(knot, &c) },
        Event::Join { at, joint: hung(&a, knot) },
        Event::Join { at, joint: rope("knot", "a", "c") },
    ]
}

#[test]
fn an_order_that_is_given_a_joint_instead_of_a_thing_says_so() {
    for waits in [false, true] {
        let mut sim = tied("joint-names");
        let name = sim.frame().joints[0].name;
        if waits {
            let away = Event::Away { at: sim.time(), object: "b".into(), holder: None, place: None };
            assert_eq!(order(&mut sim, vec![away]), [Answer::Done]);
            assert!(sim.frame().joints.is_empty());
        }
        for knot in [Whom::from("knot"), Whom::Named(name)] {
            let count = all_with(&sim, &knot).len();
            for nth in 0..count {
                let event = all_with(&sim, &knot).swap_remove(nth);
                let told = format!("{event:?}");
                let answers = order(&mut sim, vec![event]);
                println!("{} -> {answers:?}", &told[..told.len().min(60)]);
                assert!(matches!(answers[..], [Answer::NotNow(_)]), "{told} {answers:?}");
            }
            // It is still there, and can be worked.
            let work = Event::Work { at: sim.time(), joint: knot.clone(), drive: None, effort: None, grip: None };
            let answers = order(&mut sim, vec![work]);
            assert!(!matches!(answers[..], [Answer::Gone]), "{answers:?}");
        }
        assert_eq!(names(&sim).iter().filter(|name| ["new", "piece", "knot"].contains(name)).count(), 0);
        // And it can be taken off.
        let twice = vec![vanish(&sim, "knot"), vanish(&sim, "knot")];
        let answers = order(&mut sim, twice);
        assert_eq!(answers, [Answer::Done, Answer::Gone]);
        steps(&mut sim, 10);
    }
}

fn block(sim: &Sim, name: &str, position: DVec3, half: Vec3, mass: f64) -> Object {
    let mut object = thing(sim, name, position);
    (object.body.shape, object.body.mass) = (Shape::Box { half }, mass);
    object
}

fn away(sim: &Sim, name: &str) -> Event {
    Event::Away { at: sim.time(), object: name.into(), holder: None, place: None }
}

fn back(sim: &Sim, name: &str, place: Option<Pose>) -> Event {
    Event::Back { at: sim.time(), object: name.into(), place, motion: None }
}

fn done(answers: &[Answer]) -> bool {
    answers.iter().all(|answer| matches!(answer, Answer::Done | Answer::Added(_) | Answer::Joined(..)))
}

#[test]
fn what_comes_back_out_of_reach_of_its_joint_isnt_put_inside_its_partner() {
    let mut sim = sim("wheel", |_| {});
    let cart = block(&sim, "cart", DVec3::new(0.0, 0.6, 9.0), Vec3::new(1.0, 0.4, 0.5), 300.0);
    let wheel = block(&sim, "wheel", DVec3::new(0.7, 0.6, 9.45), Vec3::new(0.3, 0.3, 0.1), 10.0);
    let axle = Joint {
        at: DVec3::new(0.7, 0.0, 0.45),
        kind: Tie::Hinge { axis: DVec3::Z, limits: None },
        ..rope("axle", "cart", "wheel")
    };
    let wheel = Event::Add { at: 0.0, object: wheel.into(), joints: vec![axle] };
    let orders = vec![add(&sim, cart), wheel];
    let answers = order(&mut sim, orders);
    assert!(done(&answers), "{answers:?}");
    steps(&mut sim, 60);
    let old = sim.frame().objects.iter().find(|object| object.name == "wheel").unwrap().value;
    let orders = vec![away(&sim, "wheel")];
    assert!(done(&order(&mut sim, orders)));
    steps(&mut sim, 60);
    let aside = Pose { position: old.position + DVec3::X * 0.1, ..old };
    let orders = vec![back(&sim, "wheel", Some(aside))];
    assert_eq!(order(&mut sim, orders), [Answer::Full]);
    // The joint still waits, and holds again where it fits.
    assert!(sim.frame().broken.is_empty() && sim.frame().joints.is_empty());
    let orders = vec![back(&sim, "wheel", Some(old))];
    assert_eq!(order(&mut sim, orders), [Answer::Done]);
    assert!(sim.frame().broken.is_empty() && sim.frame().joints.len() == 1);
}

/// `count` planks of 10 kg and 1 m in a row that sticks out from a wall. Each joint bears so many times its load.
fn row(name: &str, count: usize, times: f64) -> Sim {
    row_with(name, count, count, times)
}

/// The same, where only the first few joints have a strength.
fn row_with(name: &str, count: usize, strong: usize, times: f64) -> Sim {
    let mut sim = sim(name, |scene| scene.duration = 100.0);
    let mut wall = block(&sim, "plank 0", DVec3::new(0.0, 5.0, 9.0), Vec3::splat(0.5), 1.0);
    wall.body.kind = BodyKind::Static;
    let mut orders = vec![add(&sim, wall)];
    for i in 1..=count {
        let place = DVec3::new(i as f64, 5.0, 9.0);
        orders.push(add(&sim, block(&sim, &format!("plank {i}"), place, Vec3::new(0.5, 0.05, 0.1), 10.0)));
        let beyond = (count - i + 1) as f64;
        let load = beyond * 10.0 * GRAVITY * beyond / 2.0;
        let joint = Joint {
            at: DVec3::X * 0.5,
            kind: Tie::Fixed,
            strength: (i <= strong).then_some(Strength { pull: 1e6, bend: Some(load * times) }),
            ..rope(&format!("joint {i}"), &format!("plank {}", i - 1), &format!("plank {i}"))
        };
        orders.push(Event::Join { at: 0.0, joint });
    }
    assert!(done(&order(&mut sim, orders)));
    sim
}

/// How many joints broke in so many steps.
fn broken_in(sim: &mut Sim, count: usize) -> usize {
    let steps = (0..count).map(|_| {
        sim.step().unwrap();
        sim.frame().broken.len()
    });
    steps.sum()
}

#[test]
fn a_row_holds_what_it_can_bear_and_no_more() {
    for count in 1..=6 {
        let mut strong = row("strong-row", count, 1.2);
        assert_eq!(broken_in(&mut strong, 400), 0, "{count} planks");
        // One of them is put away and comes back, and its joints are made again.
        for plank in [1, count] {
            let plank = format!("plank {plank}");
            let orders = vec![away(&strong, &plank)];
            assert!(done(&order(&mut strong, orders)));
            let orders = vec![back(&strong, &plank, None)];
            let answers = order(&mut strong, orders);
            // Meanwhile whatever hung on it fell a little, so its other joint may not fit any more.
            assert!(done(&answers) && strong.frame().joints.len() == count, "{count} {answers:?}");
            assert_eq!(broken_in(&mut strong, 400), 0, "{count} planks, {plank} came back");
        }
        let mut weak = row("weak-row", count, 0.8);
        assert_ne!(weak.frame().broken.len() + broken_in(&mut weak, 200), 0, "{count} planks");
    }
}

/// Shoots down at a plank, and takes steps up to the one in which it is hit.
fn shoot(sim: &mut Sim, plank: usize, mass: f64) {
    shoot_from(sim, plank, mass, 0.0);
}

/// The same from this much higher.
fn shoot_from(sim: &mut Sim, plank: usize, mass: f64, higher: f64) {
    let from = "gun".to_owned();
    let offset = DVec3::new(plank as f64 - 4.0, higher - 0.4, 0.0);
    let (at, direction) = (sim.time(), DVec3::NEG_Y);
    let ball = Event::Launch { at, from, offset, direction, speed: 8.0, radius: 0.1, mass };
    assert!(done(&order(sim, vec![ball])));
    let plank = format!("plank {plank}");
    let hit = (0..60).any(|_| {
        assert!(sim.frame().broken.is_empty());
        sim.step().unwrap();
        sim.frame().impacts.iter().any(|impact| impact.object == plank)
    });
    assert!(hit);
}

/// A row that bears 1.2 times its load, below a gun, after so many steps.
fn guarded(count: usize, strong: usize, wait: usize) -> Sim {
    let mut sim = row_with("hit-row", count, strong, 1.2);
    let mut gun = block(&sim, "gun", DVec3::new(4.0, 6.2, 9.0), Vec3::splat(0.2), 1.0);
    gun.body.kind = BodyKind::Static;
    let orders = vec![add(&sim, gun)];
    assert!(done(&order(&mut sim, orders)));
    assert_eq!(broken_in(&mut sim, wait), 0);
    sim
}

#[test]
fn what_lands_on_a_row_breaks_it_at_once_if_it_is_heavy() {
    let guarded = |wait| guarded(4, 4, wait);
    // Long at rest, or while its joints still settle.
    for wait in [400, 5] {
        let mut sim = guarded(wait);
        shoot(&mut sim, 3, 0.01);
        assert_eq!(sim.frame().broken.len() + broken_in(&mut sim, 10), 0, "10 g after {wait} steps");
        shoot(&mut sim, 4, 40.0);
        assert!(!sim.frame().broken.is_empty(), "40 kg after {wait} steps");
    }
    // Where it sleeps, a hit late in a step wakes it only for the next.
    let mut sim = guarded(400);
    shoot(&mut sim, 4, 40.0);
    assert_ne!(sim.frame().broken.len() + broken_in(&mut sim, 1), 0);
}

/// Something light wakes a row in any part of a step. All of it has to wake before the next part, or what is awake would
/// hang on too few joints.
#[test]
fn a_touch_breaks_no_sleeping_row() {
    // All joints with a strength, or only the first.
    for (count, strong) in [(4, 4), (6, 6), (4, 1), (6, 1)] {
        for moment in 0..24 {
            let mut sim = guarded(count, strong, 400);
            // The ball flies 13 cm in a step.
            shoot_from(&mut sim, count, 0.01, f64::from(moment) * 0.0055);
            let broken = sim.frame().broken.len() + broken_in(&mut sim, 30);
            assert_eq!(broken, 0, "{count} planks, {strong} strong, touched at moment {moment}");
        }
    }
}

/// Makes a plank anew every so often, as if it had lost a splinter. Returns the step in which the first joint broke.
fn remade(mut sim: Sim, plank: usize, half: Vec3, every: usize) -> Option<usize> {
    (1..=1200).find(|step| {
        if step % every == 0 {
            let to = NewBody {
                shape: Shape::Box { half },
                mass: 10.0,
                center_of_mass: None,
                float: None,
                lost_ladders: vec![],
                lost_joints: vec![],
                pieces: vec![],
            };
            let object = Whom::from(&*format!("plank {plank}"));
            let change = vec![Event::Change { at: sim.time(), object, to: Box::new(to) }];
            assert!(matches!(order(&mut sim, change)[..], [Answer::Changed(_)]));
        } else {
            sim.step().unwrap();
        }
        !sim.frame().broken.is_empty()
    })
}

/// Whoever is remade over and over neither lives for ever nor breaks what is sound.
#[test]
fn remaking_a_plank_saves_no_weak_row_and_breaks_no_sound_one() {
    for (count, plank) in [(4, 1), (4, 4), (6, 1), (6, 3), (6, 6)] {
        for every in [20, 45, 60, 89] {
            let after = |times| remade(row("remade-row", count, times), plank, Vec3::new(0.5, 0.05, 0.1), every);
            let what = format!("{count} planks, number {plank} remade every {every} steps");
            assert!(after(0.8).is_some_and(|step| step < 180), "{what}: a weak row broke in {:?}", after(0.8));
            assert_eq!(after(1.2), None, "{what}: a sound row broke");
        }
    }
}

/// Three planks that hang below each other. Each joint bears so many times its load.
fn hanging(times: f64) -> Sim {
    let mut sim = sim("hanging", |scene| scene.duration = 100.0);
    let plank = |sim: &Sim, i: usize| {
        block(sim, &format!("plank {i}"), DVec3::new(0.0, 9.0 - i as f64, 9.0), Vec3::new(0.05, 0.5, 0.1), 10.0)
    };
    let mut beam = plank(&sim, 0);
    beam.body.kind = BodyKind::Static;
    let mut orders = vec![add(&sim, beam)];
    for i in 1..=3 {
        orders.push(add(&sim, plank(&sim, i)));
        let load = (4 - i) as f64 * 10.0 * GRAVITY;
        let joint = Joint {
            at: DVec3::Y * -0.5,
            kind: Tie::Fixed,
            strength: Some(Strength { pull: load * times, bend: None }),
            ..rope(&format!("joint {i}"), &format!("plank {}", i - 1), &format!("plank {i}"))
        };
        orders.push(Event::Join { at: 0.0, joint });
    }
    assert!(done(&order(&mut sim, orders)));
    sim
}

#[test]
fn remaking_the_lowest_saves_none_that_hang() {
    for every in [60, 88] {
        for (times, breaks) in [(0.42, true), (0.8, true), (1.2, false)] {
            let after = remade(hanging(times), 3, Vec3::new(0.05, 0.5, 0.1), every);
            assert_eq!(after.is_some(), breaks, "{times} times, every {every} steps: {after:?}");
        }
    }
}

/// An arm sticks out from a loose hull. Every second a lid is joined anew at the other end, 30 m away.
#[test]
fn a_lid_far_away_saves_no_weak_arm() {
    for (times, breaks) in [(0.67, true), (1.2, false)] {
        let mut sim = sim("arm", |scene| scene.duration = 100.0);
        let hull = block(&sim, "hull", DVec3::new(0.0, 0.5, 9.0), Vec3::new(16.0, 0.5, 2.0), 50_000.0);
        let lid = block(&sim, "lid", DVec3::new(14.0, 1.1, 9.0), Vec3::new(0.5, 0.1, 0.5), 10.0);
        let orders = vec![add(&sim, hull), add(&sim, lid)];
        assert!(done(&order(&mut sim, orders)));
        steps(&mut sim, 60);
        let joint = |name: &str, to: &str, at: DVec3, bend: f64| Joint {
            at,
            kind: Tie::Fixed,
            strength: Some(Strength { pull: 1e6, bend: Some(bend) }),
            ..rope(name, "hull", to)
        };
        let arm = block(&sim, "arm", DVec3::new(-16.5, 0.8, 9.0), Vec3::new(0.5, 0.05, 0.1), 10.0);
        let shoulder = joint("shoulder", "arm", DVec3::new(-16.0, 0.3, 0.0), 10.0 * GRAVITY * 0.5 * times);
        let orders = vec![add(&sim, arm), Event::Join { at: sim.time(), joint: shoulder }];
        assert!(done(&order(&mut sim, orders)));
        let broke = (1..1200).any(|step| {
            if step % 60 == 0 {
                let off = Event::Vanish { at: sim.time(), object: "hinge".into(), drop: false };
                let on = Event::Join { at: sim.time(), joint: joint("hinge", "lid", DVec3::new(14.0, 0.5, 0.0), 1e6) };
                let orders = if step > 60 { vec![off, on] } else { vec![on] };
                assert!(done(&order(&mut sim, orders)));
            } else {
                sim.step().unwrap();
            }
            !sim.frame().broken.is_empty()
        });
        assert_eq!(broke, breaks, "{times} times: {:?}", sim.frame().broken);
    }
}

/// A weight swings on a rope beside a hull 500 times as heavy, and a lid at the hull's far end is joined anew every second.
/// The rope bears so many times the most that pulls at it. After how many steps it broke.
fn swinging(times: f64) -> Option<usize> {
    let mut sim = sim("swinging", |scene| scene.duration = 100.0);
    let hull = block(&sim, "hull", DVec3::new(0.0, 4.0, 9.0), Vec3::new(16.0, 4.0, 2.0), 50_000.0);
    let lid = block(&sim, "lid", DVec3::new(14.0, 8.1, 9.0), Vec3::new(0.5, 0.1, 0.5), 10.0);
    let (sin, cos) = 80_f64.to_radians().sin_cos();
    let place = DVec3::new(3.0 * sin, 7.9 - 3.0 * cos, 11.6);
    let weight = block(&sim, "weight", place, Vec3::splat(0.2), 100.0);
    // From rest at that angle, this pulls at the rope in the lowest place.
    let most = 100.0 * GRAVITY * (3.0 - 2.0 * cos);
    let line = Joint {
        at: DVec3::new(0.0, 3.9, 2.6),
        strength: Some(Strength { pull: most * times, bend: None }),
        ..rope("line", "hull", "weight")
    };
    let orders = vec![add(&sim, hull), add(&sim, lid), add(&sim, weight), Event::Join { at: 0.0, joint: line }];
    assert!(done(&order(&mut sim, orders)));
    for step in 1..=1_200 {
        if step % 60 == 0 {
            let at = sim.time();
            let hinge = Joint { at: DVec3::new(14.0, 4.0, 0.0), kind: Tie::Fixed, ..rope("hinge", "hull", "lid") };
            let mut orders = vec![Event::Vanish { at, object: "hinge".into(), drop: false }];
            orders.push(Event::Join { at, joint: hinge });
            assert_eq!(order(&mut sim, orders).last().map(|answer| matches!(answer, Answer::NotNow(_))), Some(false));
        } else {
            sim.step().unwrap();
        }
        if !sim.frame().broken.is_empty() {
            return Some(step);
        }
    }
    None
}

#[test]
fn a_load_that_comes_and_goes_breaks_what_is_too_weak() {
    // It hangs in its lowest place about every 1.9 s, and pulls too hard for a small part of the time.
    for times in [0.45, 0.65, 0.8, 0.9] {
        let broke = swinging(times);
        println!("a rope of {times} times the pull broke after {broke:?} steps");
        assert!(broke.is_some_and(|step| step < 300), "{times}: {broke:?}");
    }
    assert_eq!(swinging(1.1), None);
}

/// A heavy beam hangs on a light bracket at each end, and one of them is made anew over and over. Each bears so many times
/// its half. After how many steps something broke, within 1,200.
fn bracketed(times: f64, every: usize) -> Option<usize> {
    let mut sim = sim("bracketed", |scene| scene.duration = 100.0);
    let mut wall = block(&sim, "wall", DVec3::new(0.0, 8.0, 9.0), Vec3::new(3.0, 0.5, 0.5), 1.0);
    wall.body.kind = BodyKind::Static;
    let beam = block(&sim, "beam", DVec3::new(0.0, 6.0, 9.0), Vec3::new(2.5, 0.2, 0.2), 1_000.0);
    let mut orders = vec![add(&sim, wall), add(&sim, beam)];
    let strength = Some(Strength { pull: 510.0 * GRAVITY * times, bend: None });
    for (name, x) in [("plank 1", -2.0), ("plank 2", 2.0)] {
        let half = Vec3::new(0.1, 0.65, 0.1);
        orders.push(add(&sim, block(&sim, name, DVec3::new(x, 6.85, 9.0), half, 10.0)));
        for (to, y) in [("wall", 0.65), ("beam", -0.65)] {
            let joint = Joint {
                at: DVec3::Y * y,
                kind: Tie::Fixed,
                strength,
                ..rope(&format!("{name} to the {to}"), name, to)
            };
            orders.push(Event::Join { at: 0.0, joint });
        }
    }
    assert!(done(&order(&mut sim, orders)));
    remade(sim, 1, Vec3::new(0.1, 0.65, 0.1), every)
}

/// Each new bracket is joined to a beam that already hangs, so it takes a little less than its half. After 25 to 40 of them
/// the other one really bears 1.2 times as much and breaks, long after this. See `docs/specs/JOINTS.md`.
#[test]
fn twenty_new_brackets_break_no_sound_one_beside_them() {
    for every in [45, 60, 89] {
        assert_eq!(bracketed(1.2, every), None, "every {every}");
        let broke = bracketed(0.8, every);
        assert!(broke.is_some_and(|step| step < 180), "every {every}: {broke:?}");
    }
}

/// A heavy mast stands on a hull, or a post on a wall that nothing can push. An arm of light planks sticks out from it to
/// one side, and nearly all that bends its foot. The foot bears so many times the bend of the arm.
fn arm(on: BodyKind, mast: f64, planks: usize, times: f64) -> Sim {
    let mut sim = sim("mast", |scene| scene.duration = 100.0);
    let mut hull = block(&sim, "hull", DVec3::new(0.0, 0.5, 9.0), Vec3::new(8.0, 0.5, 3.0), 50_000.0);
    hull.body.kind = on;
    let mast = block(&sim, "mast", DVec3::new(0.0, 4.0, 9.0), Vec3::new(0.25, 3.0, 0.25), mast);
    let bend = (1..=planks).map(|i| 10.0 * GRAVITY * (i as f64 - 0.25)).sum::<f64>() * times;
    let foot = Joint {
        at: DVec3::Y * 0.5,
        kind: Tie::Fixed,
        strength: Some(Strength { pull: 1e6, bend: Some(bend) }),
        ..rope("foot", "hull", "mast")
    };
    let mut orders = vec![add(&sim, hull), add(&sim, mast), Event::Join { at: 0.0, joint: foot }];
    for i in 1..=planks {
        let place = DVec3::new(i as f64 - 0.25, 6.0, 9.0);
        orders.push(add(&sim, block(&sim, &format!("plank {i}"), place, Vec3::new(0.5, 0.05, 0.1), 10.0)));
        let (a, at) = match i {
            1 => ("mast".into(), DVec3::new(0.25, 2.0, 0.0)),
            _ => (format!("plank {}", i - 1), DVec3::X * 0.5),
        };
        let joint = Joint { at, kind: Tie::Fixed, ..rope(&format!("arm {i}"), &a, &format!("plank {i}")) };
        orders.push(Event::Join { at: 0.0, joint });
    }
    assert!(done(&order(&mut sim, orders)));
    steps(&mut sim, 300);
    sim
}

/// The arm is light, but far out it is all that bends the foot.
#[test]
fn a_new_plank_in_a_light_arm_breaks_no_sound_mast() {
    for (on, mast) in [(BodyKind::Dynamic, 1_000.0), (BodyKind::Dynamic, 3_000.0), (BodyKind::Static, 1_800.0)] {
        for planks in [3, 4, 6] {
            for every in [20, 45, 89, 700] {
                let sim = arm(on, mast, planks, 1.2);
                assert!(sim.frame().joints.iter().any(|joint| joint.text == "foot"));
                let broke = remade(sim, 1, Vec3::new(0.5, 0.05, 0.1), every);
                assert_eq!(broke, None, "{mast} kg on {on:?}, {planks} planks, one new every {every} steps");
            }
        }
    }
}

/// A plate is held to a wall by two bolts that bear only a pull. An arm of light planks turns it, so the upper bolt bears far
/// more than the planks weigh. Each bolt bears so many times what it holds at rest.
fn bolted(mass: f64, planks: usize, times: f64) -> Sim {
    let build = |pull: f64| {
        let mut sim = sim("bolted", |scene| scene.duration = 100.0);
        let mut wall = block(&sim, "wall", DVec3::new(0.0, 5.0, 9.0), Vec3::splat(0.5), 1.0);
        wall.body.kind = BodyKind::Static;
        let plate = block(&sim, "plate", DVec3::new(0.6, 5.0, 9.0), Vec3::new(0.1, 0.3, 0.3), mass);
        let mut orders = vec![add(&sim, wall), add(&sim, plate)];
        for (name, y) in [("upper", 0.25), ("lower", -0.25)] {
            let strength = Some(Strength { pull, bend: None });
            let bolt = Joint { at: DVec3::new(0.5, y, 0.0), kind: Tie::Ball, strength, ..rope(name, "wall", "plate") };
            orders.push(Event::Join { at: 0.0, joint: bolt });
        }
        for i in 1..=planks {
            let place = DVec3::new(0.2 + i as f64, 5.0, 9.0);
            orders.push(add(&sim, block(&sim, &format!("plank {i}"), place, Vec3::new(0.5, 0.05, 0.1), 10.0)));
            let (a, at) = match i {
                1 => ("plate".into(), DVec3::X * 0.1),
                _ => (format!("plank {}", i - 1), DVec3::X * 0.5),
            };
            let joint = Joint { at, kind: Tie::Fixed, ..rope(&format!("arm {i}"), &a, &format!("plank {i}")) };
            orders.push(Event::Join { at: 0.0, joint });
        }
        assert!(done(&order(&mut sim, orders)));
        steps(&mut sim, 300);
        sim
    };
    let rest = build(1e9);
    let most = rest.frame().strained.iter().map(|joint| joint.held.pull).fold(0.0, f64::max);
    build(most * times)
}

#[test]
fn a_new_plank_in_a_light_arm_breaks_no_sound_bolt() {
    for (mass, planks) in [(400.0, 4), (600.0, 6)] {
        for every in [20, 45, 89, 700] {
            let sim = bolted(mass, planks, 1.2);
            assert!(sim.frame().broken.is_empty() && sim.frame().joints.len() == 2 + planks);
            let broke = remade(sim, 1, Vec3::new(0.5, 0.05, 0.1), every);
            assert_eq!(broke, None, "{mass} kg, {planks} planks, one new every {every} steps");
        }
    }
}

/// A light board on a post, and something of 500 kg that only lies on it. What lies there shakes the post's foot as well.
#[test]
fn a_new_table_top_under_a_heavy_load_breaks_no_sound_foot() {
    for (aside, bend) in [(0.0, 1e6), (0.4, 1_963.0 * 1.2)] {
        for every in [60, 600] {
            let mut sim = sim("table", |scene| scene.duration = 100.0);
            let base = block(&sim, "base", DVec3::new(0.0, 0.5, 9.0), Vec3::new(1.0, 0.5, 1.0), 5_000.0);
            let post = block(&sim, "post", DVec3::new(0.0, 1.5, 9.0), Vec3::new(0.1, 0.5, 0.1), 10.0);
            let half = Vec3::new(0.8, 0.05, 0.8);
            let board = block(&sim, "plank 1", DVec3::new(0.0, 2.05, 9.0), half, 10.0);
            let mut load = block(&sim, "load", DVec3::new(aside, 2.35, 9.0), Vec3::splat(0.25), 500.0);
            load.body.friction = 0.9;
            let strength = Some(Strength { pull: 520.0 * GRAVITY * 1.2, bend: Some(bend) });
            let up = |name: &str, a: &str, b: &str| Joint { at: DVec3::Y * 0.5, kind: Tie::Fixed, ..rope(name, a, b) };
            let foot = Joint { strength, ..up("foot", "base", "post") };
            let mut orders: Vec<_> = [base, post, board, load].into_iter().map(|thing| add(&sim, thing)).collect();
            orders.extend([foot, up("top", "post", "plank 1")].map(|joint| Event::Join { at: 0.0, joint }));
            assert!(done(&order(&mut sim, orders)));
            steps(&mut sim, 300);
            assert!(sim.frame().broken.is_empty());
            assert_eq!(remade(sim, 1, half, every), None, "{aside} m aside, a new board every {every} steps");
        }
    }
}
