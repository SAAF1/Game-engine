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
                assert!(matches!(answers[..], [Answer::NotNow(_) | Answer::Refused(_)]), "{told} {answers:?}");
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
