//! What can be asked for while a scene runs, and what is answered: things, people and balls that come and go.

use eng_core::*;
use eng_input::{Command, PlayerId};
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

fn scenario(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name)
}

/// The field of `land.scenario.ron`, 120 m wide with its top at 0. Its walker has nothing to do.
fn field() -> Sim {
    sim("field", |_| {})
}

fn sim(name: &str, change: impl Fn(&mut Scenario)) -> Sim {
    let mut scene = Scenario::load(&scenario("land.scenario.ron")).unwrap();
    scene.events.clear();
    change(&mut scene);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("orders-{name}.scenario.ron"));
    // Tests run side by side, so each needs a name of its own, but any may write the field.
    let own = path.with_extension(format!("{:?}", std::thread::current().id()));
    std::fs::write(&own, ron::to_string(&scene).unwrap()).unwrap();
    std::fs::rename(&own, &path).unwrap();
    Sim::load(&path).unwrap()
}

fn thing(sim: &Sim, name: &str, position: DVec3) -> Object {
    let mut object = Object { name: name.into(), ..sim.scenario().objects[1].clone() };
    object.body.pose.position = position;
    object
}

fn person(sim: &Sim, name: &str, position: DVec3) -> Person {
    let person = sim.scenario().characters[0].clone();
    Person { name: name.into(), value: CharacterDesc { position, ..person.value }, ..person }
}

fn add(sim: &Sim, object: Object) -> Event {
    Event::Add { at: sim.time(), object: object.into() }
}

fn add_person(sim: &Sim, person: Person) -> Event {
    Event::AddPerson { at: sim.time(), person: person.into() }
}

fn vanish(sim: &Sim, name: &str) -> Event {
    Event::Vanish { at: sim.time(), object: name.into() }
}

fn launch(sim: &Sim, from: &str, offset: DVec3, speed: f64) -> Event {
    let (at, from, direction) = (sim.time(), from.into(), DVec3::NEG_Y);
    Event::Launch { at, from, offset, direction, speed, radius: 0.1, mass: 5.0 }
}

/// Orders all of it for the coming step, takes it, and returns the answers.
fn order(sim: &mut Sim, events: Vec<Event>) -> Vec<Answer> {
    events.into_iter().for_each(|event| sim.order(event).unwrap());
    sim.step().unwrap();
    sim.answers().to_vec()
}

fn steps(sim: &mut Sim, count: usize) {
    (0..count).for_each(|_| sim.step().unwrap());
}

fn names(sim: &Sim) -> Vec<&str> {
    sim.frame().objects.iter().map(|object| &*object.name).collect()
}

#[test]
fn a_name_is_free_again_once_its_thing_has_gone() {
    let mut sim = field();
    let one = add(&sim, thing(&sim, "barrel", DVec3::new(9.0, 0.4, 0.0)));
    let events = vec![one.clone(), one.clone(), vanish(&sim, "barrel"), one];
    let answers = order(&mut sim, events);
    let [Answer::Added(first), Answer::Refused(why), Answer::Done, Answer::Added(second)] = &answers[..] else {
        panic!("{answers:?}")
    };
    assert!(why.contains("barrel") && first != second && second.is_born(), "{answers:?}");
    assert_eq!(names(&sim), ["field", "crate", "dropped", "barrel"]);
    assert!(sim.frame().object(*first).is_none() && sim.frame().object(*second).is_some());
    for answer in [Answer::Done, Answer::Gone] {
        let event = vanish(&sim, "barrel");
        assert_eq!(order(&mut sim, vec![event]), [answer]);
    }
    // What the scenario starts with keeps its name for good, and its row.
    let events = vec![vanish(&sim, "crate"), add(&sim, thing(&sim, "crate", DVec3::Y))];
    let answers = order(&mut sim, events);
    assert!(matches!(&answers[..], [Answer::Done, Answer::Refused(_)]), "{answers:?}");
    assert_eq!((names(&sim), &sim.frame().gone[..]), (vec!["field", "crate", "dropped"], &["crate".to_string()][..]));
}

#[test]
fn what_cant_be_added_leaves_no_trace() {
    let mut sim = field();
    let before = sim.register().entries().len();
    let mut modelled = thing(&sim, "ship", DVec3::Y);
    modelled.model = Some("no-such-ship".into());
    let mut climbed = thing(&sim, "post", DVec3::Y);
    climbed.ladders = vec![LadderDesc { bottom: DVec3::ZERO, top: DVec3::ZERO, facing: DVec3::Z, width: 1.0 }];
    let stranger = Person { model: Some("no-such-man".into()), ..person(&sim, "stranger", DVec3::Y) };
    let events = vec![add(&sim, modelled), add(&sim, climbed), add_person(&sim, stranger)];
    let answers = order(&mut sim, events);
    assert!(
        matches!(&answers[..], [Answer::NotReady(ship), Answer::Refused(_), Answer::NotReady(man)] if ship == "no-such-ship" && man == "no-such-man"),
        "{answers:?}"
    );
    let Since::Changes(news) = sim.frame().since(Some(0)) else { panic!("too late after one step") };
    assert!(news.is_empty(), "{news:?}");
    sim.step().unwrap();
    assert_eq!((sim.register().entries().len(), sim.frame().objects.len()), (before, 3));
    assert_eq!(sim.physics().room(), field().physics().room());
    assert!(sim.announce("no-such-ship").unwrap_err().to_string().contains("no-such-ship"));
    // Nonsense is refused at the door.
    let mut heavy = thing(&sim, "anvil", DVec3::Y);
    heavy.body.mass = f64::NAN;
    assert!(sim.order(add(&sim, heavy)).unwrap_err().to_string().contains("mass"));
}

#[test]
fn a_model_is_ready_once_it_is_announced() {
    let mut sim = Sim::load(&scenario("land.scenario.ron")).unwrap();
    let mut hull = thing(&sim, "hull", DVec3::new(20.0, 5.0, 20.0));
    hull.model = Some("fake-hull".into());
    let event = add(&sim, hull.clone());
    let answers = order(&mut sim, vec![event]);
    assert_eq!(answers, [Answer::NotReady("fake-hull".into())]);
    sim.announce("fake-hull").unwrap();
    let event = add(&sim, hull);
    assert!(matches!(order(&mut sim, vec![event])[..], [Answer::Added(_)]));
    assert!(sim.model("hull").unwrap().interior_mask.is_some());
    let event = vanish(&sim, "hull");
    order(&mut sim, vec![event]);
    assert!(sim.model("hull").is_none());
}

#[test]
fn ten_thousand_in_one_step_and_no_more_than_there_is_room_for() {
    let mut sim = field();
    let crates = |sim: &Sim, from: usize, count: usize| -> Vec<Event> {
        let place = |i: usize| DVec3::new((i % 110) as f64 - 55.0, 5.0, (i / 110) as f64 - 55.0);
        (from..from + count).map(|i| add(sim, thing(sim, &format!("crate {i}"), place(i)))).collect()
    };
    let room = sim.physics().room();
    let events = crates(&sim, 0, 10_001);
    let answers = order(&mut sim, events);
    let added = |answers: &[Answer]| answers.iter().filter(|a| matches!(a, Answer::Added(_))).count();
    assert_eq!((added(&answers), &answers[10_000]), (10_000, &Answer::Full));
    // The next step may do as much again, but physics has only so many places.
    let events = crates(&sim, 10_000, 300);
    let answers = order(&mut sim, events);
    assert_eq!(added(&answers), room - 10_000);
    assert!(answers[room - 10_000..].iter().all(|answer| *answer == Answer::Full));
    assert_eq!(sim.frame().objects.len(), 3 + room);
    // What was turned away can be asked for again.
    let events = (0..10_000).map(|i| vanish(&sim, &format!("crate {i}"))).collect();
    assert!(order(&mut sim, events).iter().all(|answer| *answer == Answer::Done));
    let events = crates(&sim, room, 100);
    assert_eq!(added(&order(&mut sim, events)), 100);
    assert_eq!(sim.frame().objects.len(), 3 + room - 10_000 + 100);
    let there: Vec<BodyId> = sim.bodies().to_vec();
    assert!(there.iter().all(|body| sim.physics().body(*body).is_ok()));
}

#[test]
fn balls_come_and_go_like_anything_else() {
    let mut sim = field();
    let things = sim.register().entries().len();
    // The first misses the field and falls out of the world. The second hits something that was added.
    let block = thing(&sim, "target", DVec3::new(20.0, 0.4, 20.0));
    let events = vec![
        add(&sim, block),
        launch(&sim, "field", DVec3::new(70.0, 1.0, 0.0), 30.0),
        launch(&sim, "field", DVec3::new(20.0, 6.0, 20.0), 20.0),
    ];
    let answers = order(&mut sim, events);
    let [Answer::Added(_), Answer::Added(lost), Answer::Added(kept)] = answers[..] else { panic!("{answers:?}") };
    let ids: Vec<u64> = sim.flights().iter().map(|flight| flight.id).collect();
    assert_eq!(ids, [1, 2], "the target was born before them");
    let (mut struck, mut sunk) = (Vec::new(), None);
    for _ in 0..240 {
        sim.step().unwrap();
        struck.extend(sim.frame().impacts.iter().map(|hit| (hit.projectile, hit.object.clone())));
        if sim.flights()[0].has_gone() {
            let Since::Changes(news) = sim.frame().since(Some(sim.tick() - 1)) else { panic!("too late") };
            assert!(matches!(news[..], [Change::Went(name)] if *name == lost), "{news:?}");
            assert_eq!(sim.frame().lost, [Lost::Projectile(1)]);
            sunk = Some(sim.tick());
        }
    }
    assert_eq!(struck[0], (2, "target".into()));
    assert_eq!(sim.flights().iter().map(|flight| flight.id).collect::<Vec<_>>(), [2]);
    assert!(sunk.is_some() && sim.register().entry(lost).is_none() && sim.register().entry(kept).is_some());
    assert_eq!(sim.register().entries().len(), things + 2);
}

#[test]
fn a_ball_that_sank_is_still_in_the_report() {
    let mut sim = sim("report", |scene| {
        let shot = |at: f64, x: f64| Event::Launch {
            at,
            from: "field".into(),
            offset: DVec3::new(x, 6.0, 20.0),
            direction: DVec3::NEG_Y,
            speed: 30.0,
            radius: 0.1,
            mass: 5.0,
        };
        scene.events = vec![shot(0.0, 20.0), shot(0.5, 70.0), shot(1.0, 25.0)];
    });
    let (report, _) = play(&mut sim, 5.0).unwrap();
    assert_eq!(sim.flights().len(), 2);
    let shots: Vec<_> = report.shots.shots.iter().map(|shot| (shot.projectile, shot.hit.is_some())).collect();
    assert_eq!(shots, [(0, true), (1, false), (2, true)]);
}

#[test]
fn a_spent_ball_can_be_taken_away_and_stays_in_the_report() {
    let mut sim = field();
    let things = sim.register().entries().len();
    let mut recorder = Recorder::new(&sim);
    let events = vec![launch(&sim, "field", DVec3::new(20.0, 6.0, 20.0), 20.0)];
    let answers = order(&mut sim, events);
    let [Answer::Added(ball)] = answers[..] else { panic!("{answers:?}") };
    recorder.observe(&sim).unwrap();
    for _ in 0..120 {
        sim.step().unwrap();
        recorder.observe(&sim).unwrap();
    }
    let room = sim.physics().room();
    let away = |sim: &Sim| vec![Event::Vanish { at: sim.time(), object: ball.into() }];
    let events = away(&sim);
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    recorder.observe(&sim).unwrap();
    let Since::Changes(news) = sim.frame().since(Some(sim.tick() - 1)) else { panic!("too late") };
    assert!(matches!(news[..], [Change::Went(name)] if *name == ball), "{news:?}");
    // It didn't fall out of the world.
    assert!(sim.frame().projectiles.is_empty() && sim.frame().lost.is_empty() && sim.frame().gone.is_empty());
    assert_eq!(sim.physics().room(), room + 1);
    let events = away(&sim);
    assert_eq!(order(&mut sim, events), [Answer::Gone]);
    recorder.observe(&sim).unwrap();
    assert_eq!((sim.flights().len(), sim.register().entries().len()), (0, things));
    let shots = recorder.report(&sim).unwrap().shots.shots;
    assert!(matches!(&shots[..], [shot] if shot.hit.is_some()), "{shots:?}");
}

#[test]
fn a_name_never_means_the_next_one_of_that_text() {
    let mut sim = field();
    let one = add(&sim, thing(&sim, "barrel", DVec3::new(9.0, 0.4, 0.0)));
    let events = vec![one.clone(), vanish(&sim, "barrel"), one];
    let answers = order(&mut sim, events);
    let [Answer::Added(first), Answer::Done, Answer::Added(second)] = answers[..] else { panic!("{answers:?}") };
    let named = |sim: &Sim, name: Name| Event::Vanish { at: sim.time(), object: name.into() };
    // Whoever meant the first comes too late.
    let events = vec![named(&sim, first)];
    assert_eq!(order(&mut sim, events), [Answer::Gone]);
    assert!(names(&sim).contains(&"barrel"));
    // As it would be written down and read again.
    let text = ron::to_string(&named(&sim, second)).unwrap();
    let read: Event = ron::from_str(&text).unwrap();
    assert!(matches!(&read, Event::Vanish { object: Whom::Named(name), .. } if *name == second), "{text}");
    assert_eq!(order(&mut sim, vec![read]), [Answer::Done]);
    assert!(!names(&sim).contains(&"barrel"));
    let read: Event = ron::from_str("Vanish(at: 1.0, object: \"wall\")").unwrap();
    assert!(matches!(read, Event::Vanish { object: Whom::Called(text), .. } if text == "wall"));
}

#[test]
fn whoever_climbs_a_post_falls_when_it_goes() {
    let mut sim = field();
    let mut post = thing(&sim, "post", DVec3::new(10.0, 3.0, 10.0));
    (post.body.kind, post.body.layer) = (BodyKind::Static, Layer::World);
    post.body.shape = Shape::Box { half: Vec3::new(0.3, 3.0, 0.1) };
    let (bottom, top) = (DVec3::new(0.0, -3.0, 0.1), DVec3::new(0.0, 3.0, 0.1));
    post.ladders = vec![LadderDesc { bottom, top, facing: DVec3::Z, width: 0.6 }];
    let events = vec![add(&sim, post), add_person(&sim, person(&sim, "climber", DVec3::new(10.0, 0.05, 10.5)))];
    order(&mut sim, events);
    let input = CharacterInput { climb: Some(1.0), ..CharacterInput::default() };
    let events = vec![Event::Walk { at: sim.time(), character: "climber".into(), input }];
    order(&mut sim, events);
    let height =
        |sim: &Sim| sim.frame().characters.iter().find(|person| person.name == "climber").unwrap().value.position.y;
    steps(&mut sim, 120);
    let high = height(&sim);
    assert!(high > 1.0, "only {high} m up");
    let events = vec![vanish(&sim, "post")];
    assert_eq!(order(&mut sim, events), [Answer::Done]);
    steps(&mut sim, 120);
    assert!(height(&sim).abs() < 0.05, "{} m up without a post", height(&sim));
}

#[test]
fn people_come_and_go_and_fall_from_what_goes() {
    let mut sim = field();
    let mut block = thing(&sim, "block", DVec3::new(10.0, 1.5, 10.0));
    (block.body.kind, block.body.layer) = (BodyKind::Static, Layer::World);
    block.body.shape = Shape::Box { half: Vec3::new(2.0, 1.5, 2.0) };
    let events = vec![
        add(&sim, block),
        add_person(&sim, person(&sim, "guard", DVec3::new(10.0, 3.05, 10.0))),
        add_person(&sim, person(&sim, "guest", DVec3::new(-10.0, 0.05, 10.0))),
    ];
    assert!(order(&mut sim, events).iter().all(|answer| matches!(answer, Answer::Added(_))));
    let height = |sim: &Sim, name: &str| {
        sim.frame().characters.iter().find(|person| person.name == name).map(|person| person.value.position.y)
    };
    // Long enough for the guard to rest.
    steps(&mut sim, 240);
    assert!((height(&sim, "guard").unwrap() - 3.0).abs() < 0.05);
    let walk = Event::Walk {
        at: sim.time(),
        character: "guest".into(),
        input: CharacterInput { walk: DVec3::X, ..CharacterInput::default() },
    };
    let events = vec![vanish(&sim, "walker"), vanish(&sim, "block"), walk];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done, Answer::Done]);
    assert_eq!((sim.frame().characters.len(), sim.frame().strides.len()), (2, 2));
    assert!(height(&sim, "walker").is_none());
    steps(&mut sim, 120);
    assert!(height(&sim, "guard").unwrap().abs() < 0.05);
    // The input went to the one it was meant for, though the lists have moved.
    let guest = sim.frame().characters.iter().find(|person| person.name == "guest").unwrap();
    assert!((guest.value.position.x + 8.0).abs() < 0.3, "{}", guest.value.position);
    let events = vec![Event::Walk { at: sim.time(), character: "walker".into(), input: CharacterInput::default() }];
    assert_eq!(order(&mut sim, events), [Answer::Gone]);
}

#[test]
fn a_run_goes_on_and_is_measured_without_its_player() {
    let mut sim = sim("player", |scene| {
        scene.events = vec![Event::Vanish { at: 1.0, object: "walker".into() }];
    });
    sim.set_players(&["walker".into()]).unwrap();
    let mut recorder = Recorder::new(&sim);
    for step in 0..120 {
        sim.command(&[Command { walk: [0.0, 1.0], ..Command::idle(step, PlayerId(0)) }]).unwrap();
        sim.step().unwrap();
        recorder.observe(&sim).unwrap();
    }
    let report = recorder.report(&sim).unwrap();
    assert!(sim.frame().characters.is_empty() && report.characters[0].walked_m > 0.5);
}

#[test]
fn what_is_added_in_the_water_doesnt_splash_but_what_falls_in_does() {
    let mut sim = Sim::load(&scenario("raft.scenario.ron")).unwrap();
    let events = vec![
        add(&sim, thing(&sim, "sinking", DVec3::new(30.0, -3.0, 0.0))),
        add(&sim, thing(&sim, "falling", DVec3::new(-30.0, 6.0, 0.0))),
    ];
    order(&mut sim, events);
    let mut splashes = Vec::new();
    for _ in 0..110 {
        splashes.extend(sim.frame().splashes.iter().map(|splash| splash.what.clone()));
        sim.step().unwrap();
    }
    assert_eq!(splashes, [Lost::Object("falling".into())]);
}

#[test]
fn a_scenario_and_live_orders_give_the_same_run() {
    let base = field();
    let mut door = thing(&base, "door", DVec3::new(-20.0, 1.0, 0.0));
    (door.body.kind, door.body.layer) = (BodyKind::Kinematic, Layer::World);
    let turn = |at| Event::Turn {
        at,
        objects: vec!["door".into()],
        about: DVec3::ZERO,
        axis: DVec3::Y,
        degrees: 90.0,
        takes: 1.0,
    };
    let at = |step: u64| step as f64 * DT;
    let vanish = |step, name: &str| Event::Vanish { at: at(step), object: name.into() };
    let events = vec![
        Event::Add { at: at(5), object: Box::new(door.clone()) },
        Event::Add { at: at(5), object: Box::new(thing(&base, "a", DVec3::new(2.0, 5.0, -4.0))) },
        turn(at(10)),
        // In the middle of its swing.
        vanish(40, "door"),
        Event::Add { at: at(40), object: Box::new(door) },
        turn(at(50)),
        Event::AddPerson { at: at(60), person: Box::new(person(&base, "late", DVec3::new(3.0, 0.05, 3.0))) },
        vanish(70, "a"),
        vanish(80, "late"),
    ];
    let mut told = sim("told", |scene| scene.events.clone_from(&events));
    let mut live = field();
    // All about `a` comes live, so in one step the scenario adds something and so does an order.
    let (ordered, written): (Vec<_>, Vec<_>) = (0..events.len()).partition(|i| [1, 7].contains(i));
    let mut both = sim("both", |scene| scene.events = written.iter().map(|i| events[*i].clone()).collect());
    for step in 0..200 {
        let now = |i: &usize| events[*i].step() == step;
        (0..events.len()).filter(now).for_each(|i| live.order(events[i].clone()).unwrap());
        ordered.iter().filter(|i| now(i)).for_each(|i| both.order(events[*i].clone()).unwrap());
        for sim in [&mut live, &mut told, &mut both] {
            sim.step().unwrap();
            assert!(sim.answers().iter().all(|answer| matches!(answer, Answer::Done | Answer::Added(_))));
        }
    }
    assert_eq!(names(&live), ["field", "crate", "dropped", "door"]);
    let end = told.physics().save().unwrap();
    assert!(live.physics().save().unwrap() == end && both.physics().save().unwrap() == end);
    assert_eq!(names(&both), names(&live));
}

#[test]
fn a_scenario_says_whom_its_events_are_about() {
    let wrong = |name: &str, change: &dyn Fn(&mut Scenario)| {
        let mut scene = Scenario::load(&scenario("land.scenario.ron")).unwrap();
        change(&mut scene);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("orders-{name}.scenario.ron"));
        std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
        Scenario::load(&path).unwrap_err().to_string()
    };
    let base = field();
    let error = wrong("taken", &|scene| scene.events = vec![add(&base, thing(&base, "crate", DVec3::Y))]);
    assert!(error.contains("`crate`, which keeps that name for good"), "{error}");
    let error = wrong("nameless", &|scene| scene.events = vec![add_person(&base, person(&base, "", DVec3::Y))]);
    assert!(error.contains("needs a `name`"), "{error}");
    let error = wrong("unknown", &|scene| {
        scene.events = vec![add(&base, thing(&base, "barrel", DVec3::Y)), vanish(&base, "barrle")];
    });
    assert!(error.contains("this scenario has: field, crate, dropped, barrel"), "{error}");
}
