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
            strength: Some(Strength { pull: 1e6, bend: Some(load * times) }),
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
    let from = "gun".to_owned();
    let offset = DVec3::new(plank as f64 - 4.0, -0.4, 0.0);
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

#[test]
fn what_lands_on_a_row_breaks_it_at_once_if_it_is_heavy() {
    let guarded = |wait: usize| {
        let mut sim = row("hit-row", 4, 1.2);
        let mut gun = block(&sim, "gun", DVec3::new(4.0, 6.2, 9.0), Vec3::splat(0.2), 1.0);
        gun.body.kind = BodyKind::Static;
        let orders = vec![add(&sim, gun)];
        assert!(done(&order(&mut sim, orders)));
        assert_eq!(broken_in(&mut sim, wait), 0);
        sim
    };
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
