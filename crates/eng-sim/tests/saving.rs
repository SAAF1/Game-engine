//! A run that was saved goes on as if nothing had happened, and so does the replay of one.

mod common;

use common::*;
use eng_core::*;
use eng_input::{Command, Look, PlayerId, Recording};
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

/// Stands in for the rules of a game: it gives orders of every kind at random, also many that make no sense just then.
/// What it knows is only `state`.
struct Rules {
    state: u64,
    /// The model that some of its things have, whether it is ready or not.
    model: Option<String>,
}

const NAMES: [&str; 9] = ["a", "b", "c", "d", "post", "ann", "ben", "walker", "raft"];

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

    fn joint_name(&mut self) -> String {
        format!("joint {}", self.below(8))
    }

    /// Mostly something that is there.
    fn there(&mut self, sim: &Sim) -> String {
        let names = names(sim);
        if self.below(5) == 0 { self.name().into() } else { names[self.below(names.len() as u64) as usize].into() }
    }

    /// `other` is one of its two.
    fn joint(&mut self, sim: &Sim, other: &str) -> Joint {
        let kind = match self.below(5) {
            0 => Tie::Hinge { axis: DVec3::Y, limits: Some((-100.0, 60.0)) },
            1 => Tie::Hinge { axis: DVec3::X, limits: None },
            2 => Tie::Ball,
            3 => Tie::Fixed,
            _ => Tie::Rope { to: DVec3::ZERO, longest: 6.0, gives: 0.03 },
        };
        let hinge = matches!(kind, Tie::Hinge { .. });
        let strength = (self.below(2) == 0).then_some(Strength { pull: 400.0, bend: hinge.then_some(300.0) });
        let (a, b) = (self.there(sim).as_str().into(), other.into());
        let (a, b) = if self.below(2) == 0 { (a, b) } else { (b, a) };
        let touch = (self.below(4) == 0).then_some(true);
        let grip = if hinge { self.below(3) as f64 } else { 0.0 };
        let (name, at) = (self.joint_name(), DVec3::Y * 0.3);
        Joint { name, a, b, at, kind, grip, drive: Turns::Off, effort: 0.0, strength, touch, made: None }
    }

    fn event(&mut self, sim: &Sim) -> Event {
        let at = sim.time();
        let (name, place) = (self.name(), self.place());
        match self.below(24) {
            0..3 => {
                let mut object = thing(sim, name, place);
                object.body.shape = Shape::Box { half: Vec3::new(0.3, 0.5, 0.2) };
                object.model = self.model.clone().filter(|_| self.below(3) == 0);
                let joints = if self.below(3) == 0 { vec![self.joint(sim, name)] } else { vec![] };
                Event::Add { at, object: object.into(), joints }
            }
            3 => {
                let mut post = thing(sim, "post", place);
                post.float = None;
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
                let shape = Shape::Box { half: Vec3::new(0.3, 0.2, 0.2) };
                let lost_ladders = Vec::new();
                // Some of its joints go along, and one goes away.
                let of_it = sim.frame().joints.iter().filter(|joint| {
                    joint.ends.iter().any(|(end, _)| sim.register().entry(*end).is_some_and(|end| end.text == name))
                });
                let mut joints: Vec<Whom> = of_it.map(|joint| Whom::Named(joint.name)).collect();
                let lost_joints = if self.below(3) == 0 { joints.pop().into_iter().collect() } else { vec![] };
                joints.truncate(self.below(3) as usize);
                let pieces = vec![Piece { object: piece, ladders: Vec::new(), joints }];
                let to =
                    NewBody { shape, mass: 9.0, center_of_mass: None, float: None, lost_ladders, lost_joints, pieces };
                Event::Change { at, object: name.into(), to: to.into() }
            }
            11 => {
                let (about, axis) = (DVec3::Y, DVec3::Y);
                Event::Turn { at, objects: vec!["post".into()], about, axis, degrees: 50.0, takes: 0.7 }
            }
            12 => launch(sim, "field", place, 20.0),
            13 => Event::Drive { at, object: "raft".into(), share: self.below(4) as f64 },
            14 => {
                let mut point = || (self.below(40) as f64 - 20.0, self.below(40) as f64 - 20.0);
                Event::Steer { at, object: "raft".into(), course: vec![point(), point(), point()] }
            }
            16..21 => {
                let other = self.there(sim);
                Event::Join { at, joint: self.joint(sim, &other) }
            }
            21 => Event::Vanish { at, object: self.joint_name().as_str().into(), drop: false },
            22 => {
                let joint = self.joint_name().as_str().into();
                let drive = [None, Some(Turns::Off), Some(Turns::Speed(90.0)), Some(Turns::Place(30.0))];
                Event::Work { at, joint, drive: drive[self.below(4) as usize], effort: Some(20.0), grip: None }
            }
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

/// Kept beside this file: a small scene with a sea, and one save and one recording of it.
fn kept(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept").join(name)
}

/// Gives orders for 600 steps and saves now and then. Every copy has to go on as `live` does. Counts the answers, and at last the
/// joints that broke.
fn save_at_random(mut live: Sim, path: &Path, seed: u64, model: &str) -> [usize; 10] {
    let mut done = [0; 10];
    let mut rules = Rules { state: seed, model: Some(model.into()) };
    let mut copies: Vec<(Sim, Rules)> = Vec::new();
    for step in 0..600 {
        if step == 60 {
            live.announce(model).unwrap();
            copies.iter_mut().for_each(|(copy, _)| copy.announce(model).unwrap());
        }
        // Also with orders that wait, for the step goes on after the save.
        let count = seats(&live);
        rules.decide(&mut live, count);
        copies.iter_mut().for_each(|(copy, rules)| rules.decide(copy, count));
        if step % 97 == seed {
            let copy = again(path, &live);
            assert_eq!(copy.save().unwrap(), live.save().unwrap(), "in step {step}");
            copies.push((copy, Rules { state: rules.state, model: rules.model.clone() }));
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
                Answer::NotReady(_) => 6,
                Answer::Refused(_) => 7,
                Answer::Joined(..) => 8,
                Answer::Struck(_) => unreachable!("nobody strikes anything here"),
            }] += 1;
        }
        done[9] += live.frame().broken.len();
        for (copy, _) in &mut copies {
            copy.step().unwrap();
            assert_alike(&live, copy);
        }
    }
    for (copy, _) in &copies {
        assert_eq!(copy.save().unwrap(), live.save().unwrap());
    }
    done
}

#[test]
fn a_run_with_orders_of_every_kind_goes_on_the_same_wherever_it_is_saved() {
    let mut done = [0; 10];
    for seed in 0..6 {
        let name = format!("saving-{seed}");
        let (land, path) = sim_at(&name, |_| {});
        model(&name);
        let island = kept("island.ron");
        // The raft goes away, comes back and gets another body with its course and its share kept.
        let beside = "../../../../scenarios/fake-hull";
        let runs = [
            save_at_random(land, &path, seed, &name),
            save_at_random(Sim::load(&island).unwrap(), &island, seed, beside),
        ];
        for run in runs {
            done.iter_mut().zip(run).for_each(|(sum, count)| *sum += count);
        }
    }
    println!("{done:?}");
    assert!(done[8] >= 10 && done[9] > 20, "{done:?}");
    assert!(done[0] > 400 && done[1] > 200 && done[2] >= 8 && done[4] > 40 && done[5] > 100 && done[6] > 5, "{done:?}");
}

/// A model beside the scenarios of these tests, which none of them uses.
fn model(name: &str) -> PathBuf {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.model.ron"));
    std::fs::copy(scenario("../assets/cooked/public_man/public_man.model.ron"), &file).unwrap();
    file
}

#[test]
fn a_replay_gives_every_order_again_from_the_start_or_from_the_middle() {
    let (mut live, path) = sim_at("saving-replay", |_| {});
    let (mut rules, mut saves) = (Rules { state: 78, model: Some("saving-replay".into()) }, Vec::new());
    model("saving-replay");
    live.set_players(&["walker".into()]).unwrap();
    let mut recording = Recording::new(DT, "saving", live.scenario_hash(), vec!["walker".into()]).unwrap();
    let mut recorder = Recorder::new(&live);
    let mut held = 0;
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
        held += usize::from(!live.frame().joints.is_empty());
    }
    assert!(recording.order_count() > 100 && seats(&live) > 1 && held > 100, "{held} steps with joints");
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

fn play(sim: &mut Sim, recording: &Recording) {
    let mut replay = Replay::new(sim, recording).unwrap();
    while !replay.is_over() {
        replay.give(sim).unwrap();
        sim.step().unwrap();
    }
}

#[test]
fn a_recording_that_begins_at_a_save_knows_what_players_hold() {
    let (mut live, path) = sim_at("saving-held", |_| {});
    let names = vec!["walker".to_owned()];
    live.set_players(&names).unwrap();
    let hash = live.scenario_hash();
    // Told once, and then never again.
    let walk = Command { walk: [0.0, 1.0], height: Some(1.2), ..Command::idle(20, PlayerId(0)) };
    let mut save = String::new();
    let mut recording = Recording::new(DT, "held", &*hash, names.clone()).unwrap();
    for step in 0..120 {
        if step == 20 {
            live.command(std::slice::from_ref(&walk)).unwrap();
        }
        if step == 50 {
            save = live.save().unwrap();
            recording.end(50).unwrap();
        }
        if step >= 50 {
            live.record(&mut recording).unwrap();
        }
        live.step().unwrap();
    }
    assert_eq!(recording.delta_count(), 1);
    let read = Recording::from_ron(&recording.to_ron().unwrap()).unwrap();
    let mut sim = Sim::resume(&path, &save).unwrap().sim;
    play(&mut sim, &read);
    assert_alike(&live, &sim);
}

#[test]
fn a_recording_of_another_run_is_refused_at_once() {
    let (mut sim, _) = sim_at("saving-mixed", |_| {});
    let hash = sim.scenario_hash();
    sim.set_players(&["walker".into()]).unwrap();
    let refused = |sim: &Sim, hash: &str, players: &[&str]| {
        let mut recording = match players {
            [] => Recording::without_players(DT, "mixed", hash).unwrap(),
            _ => Recording::new(DT, "mixed", hash, players.iter().map(|&name| name.into()).collect()).unwrap(),
        };
        recording.end(sim.tick()).unwrap();
        sim.record(&mut recording).err().map(|error| error.to_string()).unwrap_or_default()
    };
    assert_eq!(refused(&sim, &hash, &["walker"]), "");
    assert!(refused(&sim, "another", &["walker"]).contains("scenario"));
    assert!(refused(&sim, &hash, &["ben"]).contains("other players"));
    assert!(refused(&sim, &hash, &[]).contains("other players"));
    steps(&mut sim, 5);
    assert_eq!(refused(&sim, &hash, &[]), "");
    assert!(refused(&sim, "another", &[]).contains("scenario"));
    assert!(refused(&sim, &hash, &["walker", "ben"]).contains("more players"));
}

/// Or an order would be done in the replay that was turned away in the recorded run.
#[test]
fn a_replay_announces_models_itself() {
    let (mut sim, path) = sim_at("saving-early", |_| {});
    model("saving-early");
    let mut recording = Recording::without_players(DT, "early", sim.scenario_hash()).unwrap();
    let mut object = thing(&sim, "a", DVec3::Y * 5.0);
    object.model = Some("saving-early".into());
    for step in 0..3 {
        if step == 1 {
            sim.announce("saving-early").unwrap();
        }
        sim.order(add(&sim, object.clone())).unwrap();
        sim.record(&mut recording).unwrap();
        sim.step().unwrap();
        assert_eq!(matches!(sim.answers(), [Answer::NotReady(_)]), step == 0);
    }
    let mut new = Sim::load(&path).unwrap();
    new.announce("saving-early").unwrap();
    let error = Replay::new(&mut new, &recording).err().unwrap().to_string();
    assert!(error.contains("`saving-early` is announced already"), "{error}");
    let mut new = Sim::load(&path).unwrap();
    play(&mut new, &recording);
    assert_alike(&sim, &new);
}

/// Where everything is at the end.
fn places(sim: &Sim) -> Vec<(String, DVec3)> {
    let frame = sim.frame();
    let objects = frame.objects.iter().map(|object| (object.name.clone(), object.value.position));
    objects.chain(frame.characters.iter().map(|person| (person.name.clone(), person.value.position))).collect()
}

/// A save and a recording made by an earlier version still load, and end as they did. If this fails, players would lose
/// theirs too. When that is meant, raise `VERSION` in `save.rs` if the save has changed, and write all three files anew:
/// `KEEP_ANEW=1 cargo test -p eng-sim --test saving still_load`
#[test]
fn a_save_and_a_recording_from_an_earlier_version_still_load() {
    let path = kept("island.ron");
    let files = ["island.save", "island.recording.ron", "island.end.ron"].map(kept);
    if std::env::var_os("KEEP_ANEW").is_some() {
        let mut sim = Sim::load(&path).unwrap();
        let names = vec!["walker".to_owned()];
        sim.set_players(&names).unwrap();
        let mut recording = Recording::new(DT, "island", sim.scenario_hash(), names).unwrap();
        for step in 0..150 {
            let at = sim.time();
            let events = match step {
                5 => {
                    let mut post = thing(&sim, "post", DVec3::new(-3.0, 2.0, -3.0));
                    (post.body.kind, post.float) = (BodyKind::Kinematic, None);
                    vec![
                        add(&sim, thing(&sim, "a", DVec3::new(0.0, 1.5, -3.0))),
                        add(&sim, post),
                        add_person(&sim, person(&sim, "ann", DVec3::new(-3.0, 1.05, 3.0))),
                    ]
                }
                20 => vec![
                    Event::Away { at, object: "crate".into(), holder: Some("walker".into()), place: None },
                    Event::Play { at, player: 1, person: Some("ann".into()) },
                    Event::Drive { at, object: "raft".into(), share: 2.0 },
                ],
                60 => {
                    let mut piece = thing(&sim, "piece", DVec3::new(0.0, 0.5, 1.5));
                    piece.body.shape = Shape::Box { half: Vec3::splat(0.2) };
                    let pieces = vec![Piece { object: piece, ladders: Vec::new(), joints: vec![] }];
                    let shape = Shape::Box { half: Vec3::new(1.0, 0.25, 1.6) };
                    let lost_ladders = Vec::new();
                    let to = NewBody {
                        shape,
                        mass: 1900.0,
                        center_of_mass: None,
                        float: None,
                        lost_ladders,
                        lost_joints: vec![],
                        pieces,
                    };
                    let (about, axis) = (DVec3::new(-3.0, 2.0, -3.0), DVec3::Y);
                    vec![
                        Event::Change { at, object: "raft".into(), to: to.into() },
                        Event::Steer { at, object: "raft".into(), course: vec![(20.0, 0.0), (20.0, 20.0)] },
                        Event::Turn { at, objects: vec!["post".into()], about, axis, degrees: 90.0, takes: 1.0 },
                        launch(&sim, "raft", DVec3::new(0.0, 1.0, -3.0), 10.0),
                    ]
                }
                100 => vec![Event::Back { at, object: "crate".into(), place: None, motion: None }, vanish(&sim, "a")],
                _ => Vec::new(),
            };
            events.into_iter().for_each(|event| sim.order(event).unwrap());
            let walk = |player, ahead| Command { walk: [0.0, ahead], ..Command::idle(step, PlayerId(player)) };
            match step {
                10 => sim.command(&[walk(0, 0.3)]).unwrap(),
                30 => sim.command(&[walk(1, -0.3)]).unwrap(),
                _ => {}
            }
            if step == 80 {
                std::fs::write(&files[0], sim.save().unwrap()).unwrap();
            }
            sim.record(&mut recording).unwrap();
            sim.step().unwrap();
            assert!(!sim.answers().iter().any(|a| !matches!(a, Answer::Done | Answer::Added(_) | Answer::Changed(_))));
        }
        std::fs::write(&files[1], recording.to_ron().unwrap()).unwrap();
        let style = ron::ser::PrettyConfig::new().depth_limit(1).new_line("\n");
        std::fs::write(&files[2], ron::ser::to_string_pretty(&places(&sim), style).unwrap() + "\n").unwrap();
    }
    let [save, recording, end] = files.map(|file| std::fs::read_to_string(file).unwrap());
    let recording = Recording::from_ron(&recording).unwrap();
    let end: Vec<(String, DVec3)> = ron::from_str(&end).unwrap();
    // Only the kind of processor and system that made them ends bit for bit the same.
    let Resumed { sim, exact } = Sim::resume(&path, &save).unwrap();
    for mut sim in [sim, Sim::load(&path).unwrap()] {
        play(&mut sim, &recording);
        for ((name, place), (wanted, at)) in places(&sim).iter().zip(&end) {
            assert_eq!(name, wanted);
            assert!(if exact { place == at } else { place.distance(*at) < 0.05 }, "`{name}` is at {place}, not {at}");
        }
        assert_eq!(places(&sim).len(), end.len());
    }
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
    assert!(refused(&path, &save.replacen("eng-sim save 2", "eng-sim save 9", 1)).contains("version 9"));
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
