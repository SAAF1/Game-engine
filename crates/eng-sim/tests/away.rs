//! What is put away and comes back, what holds it, and what gets another body.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;

fn away(sim: &Sim, name: &str, holder: Option<&str>, place: Option<DVec3>) -> Event {
    let place = place.map(|position| Pose { position, ..Pose::IDENTITY });
    Event::Away { at: sim.time(), object: name.into(), holder: holder.map(Whom::from), place }
}

fn back(sim: &Sim, name: &str) -> Event {
    Event::Back { at: sim.time(), object: name.into(), place: None, motion: None }
}

fn change(sim: &Sim, name: &str, to: NewBody) -> Event {
    Event::Change { at: sim.time(), object: name.into(), to: to.into() }
}

fn cuboid(x: f32, y: f32, z: f32) -> Shape {
    Shape::Box { half: Vec3::new(x, y, z) }
}

fn new_body(shape: Shape, mass: f64) -> NewBody {
    let (lost_ladders, pieces) = (Vec::new(), Vec::new());
    NewBody { shape, mass, center_of_mass: None, float: None, lost_ladders, lost_joints: vec![], pieces }
}

fn refused(answer: &Answer) -> &str {
    if let Answer::Refused(why) | Answer::NotNow(why) = answer { why } else { panic!("{answer:?}") }
}

/// Where an object is, and how it moves.
fn state(sim: &Sim, name: &str) -> BodyState {
    let place = sim.frame().objects.iter().position(|object| object.name == name).unwrap();
    sim.physics().body(sim.bodies()[place]).unwrap()
}

fn feet(sim: &Sim, name: &str) -> DVec3 {
    sim.frame().characters.iter().find(|person| person.name == name).unwrap().value.position
}

fn news(sim: &Sim) -> Vec<Change> {
    let Since::Changes(news) = sim.frame().since(Some(sim.tick() - 1)) else { panic!("too late") };
    news.into_iter().cloned().collect()
}

fn entry(sim: &Sim, name: Name) -> Entry {
    sim.register().entry(name).unwrap().clone()
}

/// 6 m high, with a ladder all the way up and a man who is on his way up it.
fn climbed_post(sim: &mut Sim, kind: BodyKind) {
    let mut post = thing(sim, "post", DVec3::new(10.0, 3.0, 10.0));
    (post.body.kind, post.body.layer, post.body.mass) = (kind, Layer::World, 200.0);
    post.body.shape = cuboid(0.3, 3.0, 0.1);
    let ladder = |bottom, top| LadderDesc {
        bottom: DVec3::new(0.0, bottom, 0.1),
        top: DVec3::new(0.0, top, 0.1),
        facing: DVec3::Z,
        width: 0.6,
    };
    post.ladders = vec![ladder(-3.0, 3.0)];
    let events = vec![add(sim, post), add_person(sim, person(sim, "climber", DVec3::new(10.0, 0.05, 10.5)))];
    order(sim, events);
    climb(sim, 1.0);
    steps(sim, 180);
    assert!(feet(sim, "climber").y > 1.5, "{} m up", feet(sim, "climber").y);
    climb(sim, 0.0);
}

fn climb(sim: &mut Sim, speed: f64) {
    let input = CharacterInput { climb: Some(speed), ..CharacterInput::default() };
    let events = vec![Event::Walk { at: sim.time(), character: "climber".into(), input }];
    order(sim, events);
}

#[test]
fn what_is_put_away_comes_back_as_itself() {
    let mut sim = sim("apart", |scene| scene.objects[2].body.pose.position.x = 6.0);
    steps(&mut sim, 120);
    let (before, room) = (state(&sim, "crate"), sim.physics().room());
    let barrel = add(&sim, thing(&sim, "barrel", DVec3::new(9.0, 0.4, 0.0)));
    let answers = order(&mut sim, vec![barrel]);
    let [Answer::Added(barrel)] = answers[..] else { panic!("{answers:?}") };
    let events = vec![away(&sim, "crate", None, None), away(&sim, "barrel", None, None)];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done]);
    let made = Name::made("crate");
    assert!(matches!(news(&sim)[..], [Change::Away(one), Change::Away(other)] if (one, other) == (made, barrel)));
    assert_eq!((entry(&sim, made).state, entry(&sim, barrel).state), (State::Away, State::Away));
    // It costs physics nothing, and nobody sees it.
    assert_eq!(sim.physics().room(), room + 1);
    assert_eq!((names(&sim), &*sim.frame().gone), (vec!["field", "crate", "dropped"], &["crate".to_string()][..]));
    assert!(!sim.is_there(1) && sim.is_there(2));
    // Its name isn't free, and it can't do anything.
    let events = vec![add(&sim, thing(&sim, "barrel", DVec3::Y)), launch(&sim, "barrel", DVec3::Y, 5.0)];
    let answers = order(&mut sim, events);
    assert!(matches!(&answers[..], [Answer::NotNow(_), Answer::Gone]), "{answers:?}");
    let later = thing(&sim, "later", DVec3::new(15.0, 0.4, 0.0));
    let events = vec![add(&sim, later)];
    order(&mut sim, events);
    steps(&mut sim, 60);
    let events = vec![back(&sim, "barrel"), back(&sim, "crate")];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done]);
    assert!(matches!(news(&sim)[..], [Change::Back(one), Change::Back(other)] if (one, other) == (barrel, made)));
    // Each has its old name and its old place in the list.
    assert_eq!(names(&sim), ["field", "crate", "dropped", "barrel", "later"]);
    assert_eq!((sim.frame().names[3], sim.frame().gone.len()), (barrel, 0));
    assert!(state(&sim, "crate").pose.position.distance(before.pose.position) < 0.01);
    assert_eq!(sim.physics().room(), room - 2);
    let events = vec![back(&sim, "crate")];
    refused(&order(&mut sim, events)[0]);
    // It does what it did before, such as being pushed about.
    let events = vec![vanish(&sim, "crate"), vanish(&sim, "barrel")];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done]);
    assert_eq!(names(&sim), ["field", "crate", "dropped", "later"]);
}

#[test]
fn away_and_back_in_one_step_is_the_same_thing_in_another_place() {
    let mut sim = field();
    let place = Some(Pose { position: DVec3::new(-5.0, 0.4, 0.0), ..Pose::IDENTITY });
    let to = Event::Back { at: 0.0, object: "crate".into(), place, motion: None };
    let events = vec![away(&sim, "crate", None, None), to, away(&sim, "walker", None, None), back(&sim, "walker")];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done, Answer::Done, Answer::Done]);
    assert_eq!(names(&sim), ["field", "crate", "dropped"]);
    assert!((state(&sim, "crate").pose.position.x + 5.0).abs() < 0.01);
    assert_eq!((sim.characters().len(), sim.frame().characters.len(), sim.frame().gone.len()), (1, 1, 0));
    // Twice in one step works only once.
    let events = vec![away(&sim, "crate", None, None), back(&sim, "crate"), back(&sim, "crate")];
    let answers = order(&mut sim, events);
    assert!(matches!(&answers[..], [Answer::Done, Answer::Done, Answer::NotNow(_)]), "{answers:?}");
}

#[test]
fn what_is_held_goes_along_and_leaves_with_a_throw() {
    let mut sim = field();
    let hand = DVec3::new(0.0, 1.2, -1.0);
    let walk = CharacterInput { walk: DVec3::X, ..CharacterInput::default() };
    let events = vec![
        away(&sim, "crate", Some("walker"), Some(hand)),
        Event::Walk { at: 0.0, character: "walker".into(), input: walk },
    ];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done]);
    assert_eq!(entry(&sim, Name::made("crate")).holder, Some(Name::made("walker")));
    steps(&mut sim, 120);
    // They walk towards +X and look there, so the hand is on that side.
    let throw = Motion { linear: DVec3::new(0.0, 0.0, -5.0), angular: DVec3::ZERO };
    let events = vec![Event::Back { at: sim.time(), object: "crate".into(), place: None, motion: Some(throw) }];
    let walker = feet(&sim, "walker");
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    let thrown = state(&sim, "crate");
    assert!(thrown.pose.position.distance(walker + DVec3::new(1.0, 1.2, 0.0)) < 0.15, "{thrown:?} from {walker}");
    assert!((thrown.motion.linear.x - 6.0).abs() < 0.1, "their own speed and that of the throw: {thrown:?}");
    assert_eq!(entry(&sim, Name::made("crate")).holder, None);
}

#[test]
fn nothing_holds_its_own_holder_and_balls_hold_nothing() {
    let mut sim = field();
    let events = vec![launch(&sim, "field", DVec3::new(20.0, 9.0, 20.0), 1.0)];
    let Answer::Added(ball) = order(&mut sim, events)[0] else { panic!("no ball") };
    let events = vec![
        away(&sim, "crate", Some("dropped"), None),
        away(&sim, "dropped", Some("crate"), None),
        away(&sim, "dropped", Some("dropped"), None),
        Event::Away { at: sim.time(), object: ball.into(), holder: None, place: None },
        Event::Away { at: sim.time(), object: "dropped".into(), holder: Some(ball.into()), place: None },
        vanish(&sim, "walker"),
        Event::Away {
            at: sim.time(),
            object: "dropped".into(),
            holder: Some(Name::made("walker").into()),
            place: None,
        },
    ];
    let answers = order(&mut sim, events);
    assert_eq!((&answers[0], &answers[5], &answers[6]), (&Answer::Done, &Answer::Done, &Answer::Gone));
    answers[1..5].iter().for_each(|answer| assert!(!refused(answer).is_empty()));
    assert_eq!(names(&sim).len(), 3);
    assert!(sim.is_there(2) && sim.flights().len() == 1);
}

#[test]
fn what_is_in_a_chest_goes_with_it_unless_it_is_dropped() {
    for drop in [false, true] {
        let mut sim = field();
        let events = vec![
            add(&sim, thing(&sim, "purse", DVec3::new(-9.0, 0.4, 0.0))),
            add(&sim, thing(&sim, "coin", DVec3::new(-11.0, 0.4, 0.0))),
        ];
        let answers = order(&mut sim, events);
        let [Answer::Added(purse), Answer::Added(coin)] = answers[..] else { panic!("{answers:?}") };
        // The coin in the purse, and the purse with the crate in the chest.
        let events = vec![
            away(&sim, "coin", Some("purse"), None),
            away(&sim, "purse", Some("dropped"), Some(DVec3::X * 3.0)),
            away(&sim, "crate", Some("dropped"), Some(DVec3::X * -3.0)),
        ];
        assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done, Answer::Done]);
        steps(&mut sim, 120);
        let chest = state(&sim, "dropped").pose;
        let events = vec![Event::Vanish { at: sim.time(), object: "dropped".into(), drop }];
        assert_eq!(order(&mut sim, events), [Answer::Done]);
        let went = news(&sim).iter().filter(|change| matches!(change, Change::Went(_))).count();
        if drop {
            assert_eq!(went, 1);
            // What the purse holds is still in it.
            let lies = state(&sim, "purse").pose.position;
            assert!(lies.distance(chest.point_to_world(DVec3::X * 3.0)) < 0.01, "{lies}");
            assert_eq!((entry(&sim, coin).state, entry(&sim, coin).holder), (State::Away, Some(purse)));
            assert!(sim.is_there(1) && !sim.is_there(2));
        } else {
            assert_eq!(went, 4);
            assert!(sim.register().entry(purse).is_none() && sim.register().entry(coin).is_none());
            let mut gone = sim.frame().gone.clone();
            gone.sort();
            assert_eq!(gone, ["crate", "dropped"]);
        }
        let Since::All { gone, away, .. } = sim.frame().since(None) else { panic!("nothing was read") };
        assert_eq!((gone.len(), away.len()), if drop { (1, 1) } else { (2, 0) });
        sim.step().unwrap();
    }
}

#[test]
fn what_finds_no_room_stays_away() {
    let mut sim = field();
    steps(&mut sim, 60);
    let events = vec![
        away(&sim, "crate", None, None),
        add(&sim, thing(&sim, "other", DVec3::new(-20.0, 0.4, 0.0))),
        add(&sim, thing(&sim, "in the way", DVec3::new(2.0, 0.6, -4.0))),
        add(&sim, thing(&sim, "in it", DVec3::new(-20.2, 0.6, 0.0))),
        add_person(&sim, person(&sim, "in it too", DVec3::new(-20.0, 0.1, 0.0))),
        // Against each other as well.
        add(&sim, thing(&sim, "one", DVec3::new(-30.0, 1.0, 0.0))),
        add(&sim, thing(&sim, "two", DVec3::new(-30.3, 1.0, 0.0))),
    ];
    let answers = order(&mut sim, events);
    let full: Vec<_> = answers.iter().map(|answer| *answer == Answer::Full).collect();
    // `dropped` lies where the crate was, or on it.
    assert_eq!(full[..2], [false, false], "{answers:?}");
    assert_eq!(full[3..], [true, true, false, true], "{answers:?}");
    let there = DVec3::new(-20.0, 0.4, 0.0);
    let to = |sim: &Sim, position| {
        let place = Some(Pose { position, ..Pose::IDENTITY });
        Event::Back { at: sim.time(), object: "crate".into(), place, motion: None }
    };
    let events = vec![to(&sim, there)];
    assert_eq!(order(&mut sim, events), [Answer::Full]);
    assert_eq!(entry(&sim, Name::made("crate")).state, State::Away);
    assert!(news(&sim).is_empty() && !sim.is_there(1));
    let events = vec![to(&sim, there + DVec3::Z * 2.0)];
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    assert!(sim.is_there(1));
    // The same for people.
    let events = vec![away(&sim, "walker", None, Some(there))];
    order(&mut sim, events);
    let events = vec![back(&sim, "walker"), vanish(&sim, "other"), back(&sim, "walker")];
    assert_eq!(order(&mut sim, events), [Answer::Full, Answer::Done, Answer::Done]);
    assert!(feet(&sim, "walker").distance(there) < 0.5);
}

#[test]
fn people_come_back_in_their_place_and_go_on_with_what_they_did() {
    let mut sim = field();
    let events = vec![
        add_person(&sim, person(&sim, "one", DVec3::new(-10.0, 0.05, 10.0))),
        add_person(&sim, person(&sim, "two", DVec3::new(-14.0, 0.05, 10.0))),
    ];
    order(&mut sim, events);
    let walk = CharacterInput { walk: DVec3::X, ..CharacterInput::default() };
    let events = vec![Event::Walk { at: sim.time(), character: "one".into(), input: walk }];
    order(&mut sim, events);
    steps(&mut sim, 60);
    let left = feet(&sim, "one");
    let events = vec![away(&sim, "one", None, None)];
    order(&mut sim, events);
    let who = |sim: &Sim| sim.frame().characters.iter().map(|person| person.name.clone()).collect::<Vec<_>>();
    assert_eq!((who(&sim), sim.frame().strides.len()), (vec!["walker".to_string(), "two".into()], 2));
    steps(&mut sim, 60);
    let events = vec![back(&sim, "one")];
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    assert_eq!(who(&sim), ["walker", "one", "two"]);
    let ahead = sim.frame().characters[1].value.rotation * DVec3::NEG_Z;
    assert!(ahead.distance(DVec3::X) < 0.1, "looks towards {ahead}");
    steps(&mut sim, 60);
    let walked = feet(&sim, "one") - left;
    assert!((0.8..1.2).contains(&walked.x), "{walked}");
}

#[test]
fn a_cut_post_takes_along_the_man_on_its_ladder() {
    for kind in [BodyKind::Static, BodyKind::Kinematic] {
        let mut sim = field();
        climbed_post(&mut sim, kind);
        let before = feet(&sim, "climber");
        // Cut 1 m above the ground. The upper 5 m come off, tipping over, with the ladder.
        let mut top = thing(&sim, "top", DVec3::new(0.0, 0.5, 0.0));
        top.body.shape = cuboid(0.3, 2.5, 0.1);
        top.body.mass = 160.0;
        top.body.motion.angular = DVec3::new(-0.6, 0.0, 0.0);
        let stump = Shape::Compound {
            parts: vec![(Pose { position: DVec3::Y * -2.5, ..Pose::IDENTITY }, cuboid(0.3, 0.5, 0.1))],
        };
        let mut to = new_body(stump, 40.0);
        to.pieces = vec![Piece { object: top, ladders: vec![0], joints: vec![] }];
        let events = vec![change(&sim, "post", to)];
        let answers = order(&mut sim, events);
        let [Answer::Changed(pieces)] = &answers[..] else { panic!("{answers:?}") };
        let [piece] = pieces[..] else { panic!("{pieces:?}") };
        let changes = news(&sim);
        let [Change::Changed(post), Change::Came(top)] = &changes[..] else { panic!("{changes:?}") };
        assert_eq!((post.text(), top.text(), top.name, top.source), ("post", "top", piece, Some(post.name)));
        assert_eq!(entry(&sim, piece).source, Some(post.name));
        // In the step itself nobody moves by more than they were moving.
        assert!(feet(&sim, "climber").distance(before) < 0.1);
        let on = |sim: &Sim| {
            let place = sim.frame().characters.iter().position(|person| person.name == "climber").unwrap();
            let on = sim.physics().character(sim.characters()[place]).unwrap();
            (on.ladder.is_some(), on.ground)
        };
        let top = sim.bodies()[sim.frame().objects.iter().position(|object| object.name == "top").unwrap()];
        assert_eq!(on(&sim), (true, Some(top)), "on the ladder, which is the top's now");
        let mut along = 0;
        for _ in 0..180 {
            sim.step().unwrap();
            along += usize::from(on(&sim) == (true, Some(top)));
        }
        assert!(along > 20, "he let go after {along} steps");
        let fell = state(&sim, "top");
        let upright = fell.pose.rotation * DVec3::Y;
        assert!(upright.y < 0.5, "the top still stands: {fell:?}");
        assert!(feet(&sim, "climber").y < 0.8, "he hangs at {}", feet(&sim, "climber"));
        // The stump stands, and is lower.
        let from = DVec3::new(10.0, 5.0, 10.0);
        let hit = sim.physics().cast_ray(from, from - DVec3::Y * 4.9, &[top]).unwrap();
        assert!((hit.point.y - 1.0).abs() < 0.01, "{hit:?}");
    }
}

#[test]
fn whoever_is_on_a_lost_ladder_falls() {
    let mut sim = field();
    climbed_post(&mut sim, BodyKind::Static);
    let mut to = new_body(cuboid(0.3, 3.0, 0.1), 200.0);
    to.lost_ladders = vec![0];
    let events = vec![change(&sim, "post", to)];
    assert_eq!(order(&mut sim, events), [Answer::Changed(vec![])]);
    steps(&mut sim, 90);
    assert!(feet(&sim, "climber").y < 0.05);
    // It has none any more.
    let mut to = new_body(cuboid(0.3, 3.0, 0.1), 200.0);
    to.lost_ladders = vec![0];
    let events = vec![change(&sim, "post", to)];
    assert!(refused(&order(&mut sim, events)[0]).contains("ladder"));
}

#[test]
fn a_change_that_cant_be_changes_nothing() {
    let mut sim = field();
    climbed_post(&mut sim, BodyKind::Static);
    let (room, listed) = (sim.physics().room(), sim.register().entries().len());
    let piece =
        |sim: &Sim, name: &str| Piece { object: thing(sim, name, DVec3::ZERO), ladders: vec![], joints: vec![] };
    let with = |pieces| NewBody { pieces, ..new_body(cuboid(0.3, 1.0, 0.1), 1.0) };
    let mut modelled = piece(&sim, "plank");
    modelled.object.model = Some("no-such-plank".into());
    let mut twice = piece(&sim, "plank");
    twice.ladders = vec![0, 0];
    let flat = Shape::Hull { points: vec![Vec3::ZERO; 4] };
    let mut odd = piece(&sim, "splinter");
    odd.object.body.shape = flat.clone();
    let events = vec![
        change(&sim, "post", with(vec![piece(&sim, "crate")])),
        change(&sim, "post", with(vec![piece(&sim, "plank"), piece(&sim, "plank")])),
        change(&sim, "post", with(vec![modelled])),
        change(&sim, "post", with(vec![twice])),
        change(&sim, "post", new_body(flat, 1.0)),
        change(&sim, "post", with(vec![piece(&sim, "plank"), odd])),
        change(&sim, "climber", with(vec![])),
        change(&sim, "crate", new_body(cuboid(0.3, 1.0, 0.1), f64::NAN)),
        away(&sim, "dropped", None, None),
        change(&sim, "dropped", with(vec![])),
    ];
    let answers = order(&mut sim, events);
    assert_eq!((&answers[2], &answers[8]), (&Answer::NotReady("no-such-plank".into()), &Answer::Done));
    for (n, answer) in answers.iter().enumerate().filter(|(n, _)| ![2, 8].contains(n)) {
        // The name is taken, it is a person, and it is away: that may change.
        let not_now = [0, 6, 9].contains(&n);
        assert_eq!(matches!(answer, Answer::NotNow(_)), not_now, "{n}: {answer:?}");
        assert_eq!(matches!(answer, Answer::Refused(_)), !not_now, "{n}: {answer:?}");
    }
    assert_eq!((sim.physics().room(), sim.register().entries().len()), (room + 1, listed));
    assert!(matches!(news(&sim)[..], [Change::Away(_)]));
    steps(&mut sim, 60);
    assert!(feet(&sim, "climber").y > 1.5, "he is still on his ladder");
}

#[test]
fn a_changed_thing_goes_on_as_it_was_and_keeps_its_body_when_it_comes_back() {
    let mut sim = field();
    let mut log = thing(&sim, "log", DVec3::new(20.0, 5.0, 0.0));
    log.body.shape = cuboid(2.0, 0.2, 0.2);
    log.body.motion = Motion { linear: DVec3::Z * 3.0, angular: DVec3::Y * 2.0 };
    let events = vec![add(&sim, log)];
    order(&mut sim, events);
    let before = state(&sim, "log");
    // The end at +X comes off.
    let part = |x| Pose { position: DVec3::X * x, ..Pose::IDENTITY };
    let rest = Shape::Compound { parts: vec![(part(-0.5), cuboid(1.5, 0.2, 0.2))] };
    let mut end = thing(&sim, "end", DVec3::X * 1.5);
    end.body.shape = cuboid(0.5, 0.2, 0.2);
    end.body.mass = 5.0;
    let to = NewBody { pieces: vec![Piece { object: end, ladders: vec![], joints: vec![] }], ..new_body(rest, 15.0) };
    let events = vec![change(&sim, "log", to)];
    assert!(matches!(order(&mut sim, events)[..], [Answer::Changed(_)]));
    let speed = |sim: &Sim, name: &str| state(sim, name).motion;
    // Each part goes on as that part of the whole did: at half a metre from the middle, or at one and a half.
    let turned = before.pose.rotation;
    let at = |x: f64| before.motion.linear + before.motion.angular.cross(turned * DVec3::X * x);
    for (name, x) in [("log", -0.5), ("end", 1.5)] {
        let off = speed(&sim, name).linear.with_y(0.0) - at(x).with_y(0.0);
        assert!(off.length() < 0.15, "{name}: {off}");
    }
    let mass = state(&sim, "log").mass;
    assert_eq!(mass, Some(15.0));
    let events = vec![away(&sim, "log", None, None)];
    order(&mut sim, events);
    let events = vec![back(&sim, "log")];
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    let again = state(&sim, "log");
    assert_eq!(again.mass, mass);
    let center = again.pose.point_to_local(again.center_of_mass);
    assert!(center.distance(DVec3::X * -0.5) < 0.01, "{center}");
    assert!((again.motion.angular.y - 2.0).abs() < 0.2 && again.motion.linear.length() > 2.0, "{again:?}");
}

#[test]
fn a_scenario_can_put_away_bring_back_and_change() {
    let mut told = sim("cut", |scene| {
        let mut half = scene.objects[1].clone();
        half.name = "half".into();
        half.body.pose.position = DVec3::X * 0.2;
        half.body.shape = cuboid(0.2, 0.4, 0.4);
        let rest = Shape::Compound {
            parts: vec![(Pose { position: DVec3::X * -0.2, ..Pose::IDENTITY }, cuboid(0.2, 0.4, 0.4))],
        };
        let to =
            NewBody { pieces: vec![Piece { object: half, ladders: vec![], joints: vec![] }], ..new_body(rest, 10.0) };
        scene.events = vec![
            Event::Away { at: 0.5, object: "dropped".into(), holder: Some("walker".into()), place: None },
            Event::Change { at: 1.0, object: "crate".into(), to: Box::new(to) },
            Event::Away { at: 1.5, object: "half".into(), holder: None, place: None },
            Event::Back { at: 2.0, object: "half".into(), place: None, motion: None },
            Event::Vanish { at: 2.5, object: "walker".into(), drop: true },
        ];
    });
    let (mut live, events) = (field(), told.scenario().events.clone());
    for _ in 0..240 {
        let now: Vec<_> = events.iter().filter(|event| event.step() == live.tick()).cloned().collect();
        order(&mut live, now);
        told.step().unwrap();
    }
    assert_eq!(names(&told), ["field", "crate", "dropped", "half"]);
    assert!(told.is_there(2) && told.frame().characters.is_empty());
    assert!(told.physics().save().unwrap() == live.physics().save().unwrap());
}

/// Whatever only depends on how things went is an answer, also in a scenario.
#[test]
fn the_same_orders_live_and_told_end_the_same() {
    let there = |sim: &Sim| {
        let mut held = away(sim, "crate", Some("dropped"), None);
        if let Event::Away { place, .. } = &mut held {
            *place = Some(Pose::IDENTITY);
        }
        let shape = || new_body(cuboid(0.3, 0.3, 0.3), 10.0);
        let piece = Piece { object: thing(sim, "box", DVec3::Y), ladders: vec![], joints: vec![] };
        vec![
            add(sim, thing(sim, "box", DVec3::new(30.0, 0.4, 0.0))),
            away(sim, "crate", None, None),
            back(sim, "crate"),
            back(sim, "crate"),
            away(sim, "dropped", Some("dropped"), None),
            held,
            change(sim, "crate", shape()),
            away(sim, "dropped", Some("crate"), None),
            back(sim, "crate"),
            change(sim, "crate", NewBody { pieces: vec![piece], ..shape() }),
            change(sim, "crate", NewBody { lost_ladders: vec![0], ..shape() }),
            add(sim, thing(sim, "box", DVec3::new(33.0, 0.4, 0.0))),
            add_person(sim, person(sim, "box", DVec3::new(30.0, 0.1, 0.0))),
        ]
    };
    let mut live = field();
    let events = there(&live);
    let mut told = sim("told", |scene| scene.events = events.clone());
    let answers = order(&mut live, events);
    let not_now: Vec<_> = answers.iter().map(|answer| matches!(answer, Answer::NotNow(_))).collect();
    let done = |n: usize| [0, 1, 2, 5, 8].contains(&n);
    assert_eq!(not_now, (0..13).map(|n| !done(n)).collect::<Vec<_>>(), "{answers:?}");
    told.step().unwrap();
    steps(&mut live, 100);
    steps(&mut told, 100);
    assert!(told.physics().save().unwrap() == live.physics().save().unwrap());
    assert_eq!(names(&told), names(&live));
}

/// Also where nothing was when the scenario began.
#[test]
fn what_comes_back_far_below_holds_what_lies_on_it() {
    let mut sim = field();
    let mut platform = thing(&sim, "platform", DVec3::new(30.0, 5.0, 0.0));
    (platform.body.kind, platform.body.layer) = (BodyKind::Static, Layer::World);
    platform.body.shape = cuboid(3.0, 0.5, 3.0);
    let events = vec![add(&sim, platform), away(&sim, "platform", None, None)];
    assert!(matches!(order(&mut sim, events)[..], [Answer::Added(_), Answer::Done]));
    let place = Some(Pose { position: DVec3::new(30.0, -100.0, 0.0), ..Pose::IDENTITY });
    let low = Event::Back { at: sim.time(), object: "platform".into(), place, motion: None };
    let events = vec![low, add(&sim, thing(&sim, "deep", DVec3::new(30.0, -99.1, 0.0)))];
    assert!(matches!(order(&mut sim, events)[..], [Answer::Done, Answer::Added(_)]));
    steps(&mut sim, 120);
    assert!(sim.frame().lost.is_empty(), "{:?}", sim.frame().lost);
}

#[test]
fn what_was_away_floats_and_splashes_again() {
    let mut sim = Sim::load(&scenario("raft.scenario.ron")).unwrap();
    let raft = sim.scenario().objects.iter().find(|object| object.float.is_some()).unwrap().name.clone();
    steps(&mut sim, 60);
    let lay = state(&sim, &raft).pose;
    let events = vec![away(&sim, &raft, None, None)];
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    steps(&mut sim, 60);
    let events = vec![back(&sim, &raft)];
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    let mut splashes = Vec::new();
    for _ in 0..300 {
        sim.step().unwrap();
        splashes.extend(sim.frame().splashes.iter().map(|splash| splash.what.clone()));
    }
    let lies = state(&sim, &raft).pose;
    assert!(lies.position.y.abs() < 2.0, "it floats: {lies:?}");
    assert!(!splashes.contains(&Lost::Object(raft.clone())), "{splashes:?}");
    let high = Some(Pose { position: lay.position + DVec3::Y * 6.0, ..lay });
    let events = vec![
        away(&sim, &raft, None, None),
        Event::Back { at: sim.time(), object: raft.as_str().into(), place: high, motion: None },
    ];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done]);
    for _ in 0..180 {
        sim.step().unwrap();
        splashes.extend(sim.frame().splashes.iter().map(|splash| splash.what.clone()));
    }
    assert!(splashes.contains(&Lost::Object(raft)), "{splashes:?}");
}
