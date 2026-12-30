//! A run that was saved goes on as if nothing had happened, and so does the replay of one.

mod common;

use common::*;
use eng_core::*;
use eng_input::{Command, Look, PlayerId, Recording};
use eng_physics::*;
use eng_sim::*;
use std::path::Path;

/// Stands in for the rules of a game: it gives orders of every kind at random, also many that make no sense just then.
/// What it knows is only `state`.
struct Rules {
    state: u64,
}

const NAMES: [&str; 8] = ["a", "b", "c", "d", "post", "ann", "ben", "walker"];

impl Rules {
    fn below(&mut self, limit: u64) -> u64 {
        self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.state >> 33) % limit
    }

    fn name(&mut self) -> &'static str {
        NAMES[self.below(NAMES.len() as u64) as usize]
    }

    fn place(&mut self) -> DVec3 {
        let mut metres = || self.below(160) as f64 / 10.0 - 8.0;
        DVec3::new(metres(), metres() / 4.0 + 3.0, metres())
    }

    fn event(&mut self, sim: &Sim) -> Event {
        let at = sim.time();
        let (name, place) = (self.name(), self.place());
        match self.below(14) {
            0..3 => {
                let mut object = thing(sim, name, place);
                object.body.shape = Shape::Box { half: Vec3::new(0.3, 0.5, 0.2) };
                add(sim, object)
            }
            3 => {
                let mut post = thing(sim, "post", place);
                post.body.kind = BodyKind::Kinematic;
                let [bottom, top] = [-0.4, 0.4].map(|y| DVec3::new(0.0, y, 0.4));
                post.ladders.push(LadderDesc { bottom, top, facing: DVec3::Z, width: 0.6 });
                add(sim, post)
            }
            4 => add_person(sim, person(sim, name, place)),
            5 => Event::Vanish { at, object: name.into(), drop: self.below(2) == 0 },
            6 | 7 => {
                let holder = (self.below(2) == 0).then(|| self.name().into());
                Event::Away { at, object: name.into(), holder, place: None }
            }
            8 | 9 => {
                let place = (self.below(2) == 0).then_some(Pose { position: place, ..Pose::IDENTITY });
                Event::Back { at, object: name.into(), place, motion: None }
            }
            10 => {
                let mut piece = thing(sim, self.name(), DVec3::new(0.0, 1.0, 0.0));
                piece.body.shape = Shape::Box { half: Vec3::splat(0.1) };
                let pieces = vec![Piece { object: piece, ladders: Vec::new() }];
                let shape = Shape::Box { half: Vec3::new(0.3, 0.2, 0.2) };
                let lost_ladders = Vec::new();
                let to = NewBody { shape, mass: 9.0, center_of_mass: None, float: None, lost_ladders, pieces };
                Event::Change { at, object: name.into(), to: to.into() }
            }
            11 => {
                let (about, axis) = (DVec3::Y, DVec3::Y);
                Event::Turn { at, objects: vec!["post".into()], about, axis, degrees: 50.0, takes: 0.7 }
            }
            12 => launch(sim, "field", place, 20.0),
            _ => {
                let person = (self.below(4) != 0).then(|| name.into());
                Event::Play { at, player: self.below(4) as u32, person }
            }
        }
    }

    /// Gives a third of the steps an order or two, and each player something to do. `seats` is how many there are.
    fn decide(&mut self, sim: &mut Sim, seats: u32) {
        while self.below(3) == 0 {
            let event = self.event(sim);
            // It says no to what never makes sense, such as a push for something without one.
            drop(sim.order(event));
        }
        for player in 0..seats {
            if self.below(20) == 0 {
                let walk = [self.below(3) as f64 - 1.0, self.below(3) as f64 - 1.0].map(|share| share * 0.7);
                let climb = (self.below(2) == 0).then_some(1.0);
                let look = Look { yaw: self.below(6) as f64, pitch: 0.0 };
                let jump = self.below(3) == 0;
                sim.command(&[Command { walk, climb, look, jump, ..Command::idle(sim.tick(), PlayerId(player)) }])
                    .unwrap();
            }
        }
    }
}

/// How many players there are after a step: a new one has the next number.
fn seats(sim: &Sim) -> u32 {
    (0..).take_while(|player| sim.ahead(PlayerId(*player)).is_some()).count() as u32
}

/// All that anybody can see of a step.
fn seen(sim: &Sim) -> String {
    format!("{:?} {:?}", sim.frame(), sim.answers())
}

fn again(path: &Path, sim: &Sim) -> Sim {
    let Resumed { sim, exact } = Sim::resume(path, &sim.save().unwrap()).unwrap();
    assert!(exact);
    sim
}

fn assert_alike(one: &Sim, other: &Sim) {
    let step = one.tick();
    // Printing both would hide where they differ.
    let (one, other) = (seen(one), seen(other));
    let place = one.bytes().zip(other.bytes()).position(|(a, b)| a != b);
    let around = |text: &str, place: usize| {
        String::from_utf8_lossy(&text.as_bytes()[place.saturating_sub(150)..text.len().min(place + 80)]).into_owned()
    };
    if let Some(place) = place {
        panic!("in step {step}:\n{}\n{}", around(&one, place), around(&other, place));
    }
    assert_eq!(one.len(), other.len(), "in step {step}");
}

#[test]
fn a_run_with_orders_of_every_kind_goes_on_the_same_wherever_it_is_saved() {
    let mut done = [0; 7];
    for seed in 0..6 {
        let (start, path) = sim_at(&format!("saving-{seed}"), |_| {});
        let mut live = start;
        let mut rules = Rules { state: seed };
        let mut copies: Vec<(Sim, Rules)> = Vec::new();
        for step in 0..400 {
            // Also with orders that wait, for the step goes on after the save.
            let count = seats(&live);
            rules.decide(&mut live, count);
            copies.iter_mut().for_each(|(copy, rules)| rules.decide(copy, count));
            if step % 97 == seed {
                let copy = again(&path, &live);
                assert_eq!(copy.save().unwrap(), live.save().unwrap(), "in step {step}");
                copies.push((copy, Rules { state: rules.state }));
            }
            live.step().unwrap();
            for answer in live.answers() {
                done[match answer {
                    Answer::Done => 0,
                    Answer::Added(_) => 1,
                    Answer::Changed(_) => 2,
                    Answer::Full => 3,
                    Answer::Gone => 4,
                    Answer::NotNow(_) => 5,
                    _ => 6,
                }] += 1;
            }
            for (copy, _) in &mut copies {
                copy.step().unwrap();
                assert_alike(&live, copy);
            }
        }
        for (copy, _) in &copies {
            assert_eq!(copy.save().unwrap(), live.save().unwrap());
        }
    }
    println!("{done:?}");
    assert!(done[0] > 200 && done[1] > 100 && done[2] > 5 && done[4] > 20 && done[5] > 50, "{done:?}");
}

/// A model beside the scenarios of these tests, which none of them uses.
fn model(name: &str) -> std::path::PathBuf {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.model.ron"));
    std::fs::copy(scenario("../assets/cooked/public_man/public_man.model.ron"), &file).unwrap();
    file
}

#[test]
fn a_replay_gives_every_order_again_from_the_start_or_from_the_middle() {
    let (mut live, path) = sim_at("saving-replay", |_| {});
    let (mut rules, mut saves) = (Rules { state: 77 }, Vec::new());
    model("saving-replay");
    live.set_players(&["walker".into()]).unwrap();
    let mut recording = Recording::new(DT, "saving", live.scenario_hash(), vec!["walker".into()]).unwrap();
    let mut recorder = Recorder::new(&live);
    for step in 0..500 {
        if step == 40 {
            live.announce("saving-replay").unwrap();
        }
        let count = seats(&live);
        rules.decide(&mut live, count);
        if step == 120 {
            // Whoever takes over the recording goes on from here.
            live = again(&path, &live);
        }
        if step % 130 == 0 {
            saves.push(live.save().unwrap());
        }
        live.record(&mut recording).unwrap();
        live.step().unwrap();
        recorder.observe(&live).unwrap();
    }
    assert!(recording.order_count() > 100 && seats(&live) > 1);
    recording.set_fingerprint(Some(recorder.report(&live).unwrap().fingerprint));
    let read = Recording::from_ron(&recording.to_ron().unwrap()).unwrap();
    replay(&mut Sim::load(&path).unwrap(), &read).unwrap();
    for save in saves {
        let mut sim = Sim::resume(&path, &save).unwrap().sim;
        let mut replay = Replay::new(&mut sim, &read).unwrap();
        while !replay.is_over() {
            replay.give(&mut sim).unwrap();
            sim.step().unwrap();
        }
        assert_alike(&live, &sim);
        assert_eq!(sim.save().unwrap(), live.save().unwrap());
    }
    // One step more is one too many.
    assert!(live.step().is_ok() && Replay::new(&mut live, &read).is_err());
}

#[test]
fn scenarios_go_on_the_same_at_sea_and_on_land() {
    std::thread::scope(|scope| {
        for (name, steps, saved) in
            [("come_and_go", 480, 247), ("raft", 300, 120), ("splash", 300, 100), ("doors", 300, 90)]
        {
            scope.spawn(move || {
                let path = scenario(&format!("{name}.scenario.ron"));
                let mut live = Sim::load(&path).unwrap();
                (0..saved).for_each(|_| live.step().unwrap());
                let mut copy = again(&path, &live);
                for _ in saved..steps {
                    live.step().unwrap();
                    copy.step().unwrap();
                    assert_alike(&live, &copy);
                }
                assert_eq!(copy.save().unwrap(), live.save().unwrap());
            });
        }
    });
}

/// Among them the step in which a ball falls out of the world, and those in which things come and go.
#[test]
fn every_step_of_a_run_can_be_saved() {
    let path = scenario("come_and_go.scenario.ron");
    let mut live = Sim::load(&path).unwrap();
    for _ in 0..480 {
        let mut copy = again(&path, &live);
        live.step().unwrap();
        copy.step().unwrap();
        assert_alike(&live, &copy);
    }
}

#[test]
fn someone_who_joins_gets_a_player_who_can_change_people() {
    let mut sim = field();
    let play = |sim: &Sim, player, person: Option<&str>| Event::Play {
        at: sim.time(),
        player,
        person: person.map(Whom::from),
    };
    let at = |sim: &Sim, name: &str| {
        let person = sim.frame().characters.iter().find(|person| person.name == name);
        person.map(|person| person.value.position)
    };
    let events = ["ann", "ben"].map(|name| {
        let x = if name == "ann" { 3.0 } else { -3.0 };
        add_person(&sim, person(&sim, name, DVec3::new(x, 0.05, 0.0)))
    });
    order(&mut sim, events.into());
    let orders =
        [(1, Some("ann")), (0, Some("field")), (0, Some("nobody")), (0, Some("ann")), (1, Some("ann")), (1, None)];
    let orders = orders.map(|(player, person)| play(&sim, player, person));
    let answers = order(&mut sim, orders.into());
    assert!(matches!(&answers[0], Answer::NotNow(why) if why.contains("number 0")), "{answers:?}");
    assert!(matches!(&answers[1], Answer::NotNow(why) if why.contains("only a person")), "{answers:?}");
    assert_eq!(answers[2..4], [Answer::Gone, Answer::Done]);
    // The next new one takes nobody who is taken, but may wait for somebody.
    assert!(matches!(&answers[4], Answer::NotNow(why) if why.contains("another player")), "{answers:?}");
    assert_eq!(answers[5], Answer::Done);

    let walk = |sim: &Sim| Command { walk: [0.0, 1.0], ..Command::idle(sim.tick(), PlayerId(0)) };
    let command = walk(&sim);
    sim.command(&[command]).unwrap();
    steps(&mut sim, 60);
    let ann = at(&sim, "ann").unwrap();
    assert!(ann.with_y(0.0).distance(DVec3::X * 3.0) > 0.5, "{ann}");
    // The key is still down, so ben walks now, and ann stops.
    let event = play(&sim, 0, Some("ben"));
    assert_eq!(order(&mut sim, vec![event]), [Answer::Done]);
    steps(&mut sim, 60);
    let ben = at(&sim, "ben").unwrap();
    assert!(ben.with_y(0.0).distance(DVec3::X * -3.0) > 0.5, "{ben}");
    assert!(at(&sim, "ann").unwrap().distance(ann) < 0.3);
    // The scenario and a game move ann again.
    let input = CharacterInput { walk: DVec3::X, ..CharacterInput::default() };
    let event = Event::Walk { at: sim.time(), character: "ann".into(), input };
    order(&mut sim, vec![event]);
    steps(&mut sim, 60);
    assert!(at(&sim, "ann").unwrap().x > ann.x + 0.5);
    // Who is away can't be taken, but whoever is put away keeps their player.
    let away = |sim: &Sim, name: &str| Event::Away { at: sim.time(), object: name.into(), holder: None, place: None };
    let events = vec![away(&sim, "ann"), play(&sim, 1, Some("ann")), away(&sim, "ben")];
    let answers = order(&mut sim, events);
    assert!(matches!(&answers[1], Answer::NotNow(why) if why.contains("away")), "{answers:?}");
    let event = Event::Back { at: sim.time(), object: "ben".into(), place: None, motion: None };
    order(&mut sim, vec![event]);
    let ben = at(&sim, "ben").unwrap();
    steps(&mut sim, 60);
    assert!(at(&sim, "ben").unwrap().distance(ben) > 0.5);
    // A player whose person has gone gets another.
    let events = vec![vanish(&sim, "ben"), play(&sim, 0, Some("walker"))];
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done]);
}

#[test]
fn what_cannot_be_saved_or_loaded_is_refused_by_name() {
    let wet = Sim::load(&scenario("loose_water.scenario.ron")).unwrap();
    let holder = wet.scenario().objects.iter().find(|object| object.loose.is_some()).unwrap();
    let error = wet.save().unwrap_err().to_string();
    assert!(error.contains(&format!("`{}` has loose water", holder.name)), "{error}");

    let (mut sim, path) = sim_at("saving-refused", |_| {});
    let file = model("saving-refused");
    sim.announce("saving-refused").unwrap();
    steps(&mut sim, 3);
    let save = sim.save().unwrap();
    let refused = |path: &Path, save: &str| Sim::resume(path, save).err().unwrap().to_string();
    assert!(refused(&path, "").contains("isn't a save"));
    assert!(refused(&path, &save[..save.len() - 9]).contains("damaged"));
    assert!(refused(&path, &save.replacen("tick:", "tock:", 1)).contains("damaged"));
    assert!(refused(&path, &save.replacen("eng-sim save 1", "eng-sim save 9", 1)).contains("version 9"));
    let (_, other) = sim_at("saving-other", |scene| scene.objects[1].body.mass += 1.0);
    assert!(refused(&other, &save).contains("scenario has changed"));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(refused(&path, &save).contains("no such model"));
    let heavier = text.replacen("center_of_mass: None", "center_of_mass: Some((0.0, 0.5, 0.0))", 1);
    assert_ne!(heavier, text);
    std::fs::write(&file, heavier).unwrap();
    assert!(refused(&path, &save).contains("`saving-refused` has changed"));
}
