//! What rules can read: what each player wants, whom they move, and the lasting names in the reports.
//! Step 1 of `docs/specs/GAME-RULES.md`.

mod common;

use common::*;
use eng_core::*;
use eng_input::{Action, Command, Look, PlayerId};
use eng_physics::*;
use eng_sim::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const ONE: PlayerId = PlayerId(0);
const TWO: PlayerId = PlayerId(1);

/// The field with the walker, ann and ben, who stand far apart.
fn crowd(name: &str) -> (Sim, PathBuf) {
    sim_at(&format!("names-{name}"), |scene| {
        for (text, x) in [("ann", -10.0), ("ben", 10.0)] {
            let who = scene.characters[0].clone();
            let value = CharacterDesc { position: DVec3::new(x, 0.05, 5.0), ..who.value };
            scene.characters.push(Person { name: text.into(), value, ..who });
        }
    })
}

fn someone(sim: &Sim, name: &str, x: f64) -> Event {
    add_person(sim, person(sim, name, DVec3::new(x, 0.05, 10.0)))
}

/// Saved and loaded.
fn again(path: &Path, sim: &Sim) -> Sim {
    let Resumed { sim, exact } = Sim::resume(path, &sim.save().unwrap()).unwrap();
    assert!(exact);
    sim
}

fn play(player: PlayerId, person: Option<Whom>) -> impl FnOnce(&Sim) -> Event {
    move |sim| Event::Play { at: sim.time(), player: player.0, person }
}

fn away(sim: &Sim, who: &str) -> Event {
    Event::Away { at: sim.time(), object: who.into(), holder: None, place: None }
}

fn back(sim: &Sim, who: &str) -> Event {
    Event::Back { at: sim.time(), object: who.into(), place: None, motion: None }
}

/// Orders one thing for the coming step and takes it.
fn done(sim: &mut Sim, event: impl FnOnce(&Sim) -> Event) {
    let event = event(sim);
    assert_eq!(order(sim, vec![event]), [Answer::Done]);
}

/// The same for something that comes. Returns its name.
fn born(sim: &mut Sim, event: impl FnOnce(&Sim) -> Event) -> Name {
    let event = event(sim);
    let answers = order(sim, vec![event]);
    let [Answer::Added(name)] = answers[..] else { panic!("{answers:?}") };
    name
}

#[test]
fn a_press_is_seen_in_one_step_and_a_held_key_in_all() {
    let (mut sim, path) = crowd("wanted");
    assert_eq!((sim.wanted(ONE), sim.moves(ONE)), (None, None), "nobody plays yet");
    sim.set_players(&["ann".into(), "ben".into()]).unwrap();
    let grab = || ("grab".to_owned(), Action::Hold(1.0));
    let press = || ("use".to_owned(), Action::Pulse(1.0));
    let look = Look { yaw: 0.4, pitch: -0.1 };
    let ann = |step| Command { walk: [0.0, 0.5], look, jump: true, ..Command::idle(step, ONE) };
    let ben = |step| Command { walk: [-0.3, 0.0], height: Some(1.2), climb: Some(0.5), ..Command::idle(step, TWO) };
    let given = [
        Command { actions: [grab(), press()].into(), ..ann(0) },
        ben(7),
        // Two presses, one right after the other, and ben's first is in the same step as ann's.
        Command { actions: [press()].into(), ..ann(40) },
        Command { actions: [grab(), press()].into(), jump: true, ..ben(40) },
        ann(41),
        // ann lets go of everything.
        Command::idle(90, ONE),
    ];
    let mut last = [Command::idle(0, ONE), Command::idle(0, TWO)];
    let (mut jumps, mut uses) = ([0; 2], [0; 2]);
    for step in 0..120 {
        for command in given.iter().filter(|command| command.step == step) {
            sim.command(std::slice::from_ref(command)).unwrap();
            last[command.player.0 as usize] = command.clone();
        }
        // Between a command and its step too, also before the very first step.
        if [0, 1, 7, 40, 41, 42, 100].contains(&step) {
            sim = again(&path, &sim);
        }
        for (number, last) in last.iter().enumerate() {
            let wanted = sim.wanted(PlayerId(number as u32)).unwrap();
            let mut expected = Command { step, ..last.clone() };
            if last.step != step {
                expected.jump = false;
                expected.actions.remove("use");
            }
            assert_eq!(wanted, expected, "player {number} in step {step}");
            jumps[number] += u32::from(wanted.jump);
            uses[number] += u32::from(wanted.actions.contains_key("use"));
        }
        assert_eq!(sim.wanted(PlayerId(2)), None);
        sim.step().unwrap();
    }
    assert_eq!((jumps, uses), ([3, 1], [2, 1]));
}

#[test]
fn whom_a_player_moves() {
    let (mut sim, path) = crowd("moves");
    let [walker, ann, ben] = ["walker", "ann", "ben"].map(Name::made);
    let three = PlayerId(2);
    sim.set_players(&["ann".into(), "ben".into()]).unwrap();
    let moved = |sim: &Sim| {
        let loaded = again(&path, sim);
        [ONE, TWO, three].map(|player| {
            assert_eq!(loaded.moves(player), sim.moves(player));
            sim.moves(player)
        })
    };
    assert_eq!(moved(&sim), [Some(ann), Some(ben), None]);
    done(&mut sim, play(ONE, Some("walker".into())));
    assert_eq!(moved(&sim), [Some(walker), Some(ben), None]);
    done(&mut sim, play(ONE, None));
    assert_eq!(moved(&sim), [None, Some(ben), None]);
    assert!(sim.wanted(ONE).is_some(), "a player without anybody is still a player");
    // A new player, who hasn't said anything yet.
    done(&mut sim, play(three, Some("ann".into())));
    assert_eq!(moved(&sim), [None, Some(ben), Some(ann)]);
    assert_eq!(sim.wanted(three), Some(Command::idle(sim.tick(), three)));

    // Put away, brought back, put away again and then removed.
    for change in [away, back, away] {
        done(&mut sim, |sim| change(sim, "ben"));
        assert_eq!(moved(&sim), [None, Some(ben), Some(ann)]);
    }
    done(&mut sim, |sim| vanish(sim, "ben"));
    assert_eq!(moved(&sim), [None, None, Some(ann)]);

    // Someone else who gets the same everyday name isn't the one they moved.
    let first = born(&mut sim, |sim| someone(sim, "cat", 3.0));
    done(&mut sim, play(TWO, Some(first.into())));
    assert_eq!(moved(&sim), [None, Some(first), Some(ann)]);
    done(&mut sim, |sim| vanish(sim, "cat"));
    assert_eq!(moved(&sim)[1], None);
    let second = born(&mut sim, |sim| someone(sim, "cat", 6.0));
    assert_eq!(moved(&sim)[1], None);
    done(&mut sim, play(TWO, Some("cat".into())));
    assert_eq!(moved(&sim), [None, Some(second), Some(ann)]);
}

fn wall(sim: &Sim) -> Event {
    let mut wall = thing(sim, "wall", DVec3::new(-10.0, 1.6, -10.0));
    (wall.body.kind, wall.body.shape) = (BodyKind::Kinematic, Shape::Box { half: Vec3::new(1.5, 1.5, 0.5) });
    add(sim, wall)
}

/// A ball that flies at the wall. Its start is as seen from the middle of the field, 1 m down.
fn ball(sim: &Sim) -> Event {
    let (from, offset, direction) = ("field".into(), DVec3::new(-10.0, 3.0, -5.0), DVec3::NEG_Z);
    Event::Launch { at: sim.time(), from, offset, direction, speed: 30.0, radius: 0.1, mass: 5.0 }
}

#[test]
fn a_ball_that_hits_a_wall_is_found_by_both_names() {
    let (mut sim, path) = crowd("wall");
    let mut before: Option<(Name, BodyId)> = None;
    for _ in 0..2 {
        // The second wall has the everyday name of the first, which is gone.
        if before.is_some() {
            done(&mut sim, |sim| vanish(sim, "wall"));
        }
        let wall = born(&mut sim, wall);
        let ball = born(&mut sim, ball);
        let ours = |sim: &Sim| {
            let hits = &sim.frame().impacts;
            hits.iter().find(|hit| hit.names.expect("an impact without names")[0] == ball).cloned()
        };
        let last = sim.tick() + 60;
        while ours(&sim).is_none() {
            assert!(sim.tick() < last, "the ball hit nothing");
            sim.step().unwrap();
        }
        let hit = ours(&sim).unwrap();
        assert_eq!((hit.names, &*hit.object), (Some([ball, wall]), "wall"));
        let [round, flat] = [ball, wall].map(|name| sim.body_named(name).unwrap());
        assert_eq!([round, flat].map(|body| sim.name_of(body)), [Some(ball), Some(wall)]);
        let place = |body| sim.physics().body(body).unwrap().pose.position;
        assert!(place(round).distance(hit.point) < 1.0 && place(flat).z == -10.0, "{}", place(round));
        assert_eq!(again(&path, &sim).frame().impacts, sim.frame().impacts);
        for (body, name) in sim.bodies().iter().zip(&sim.frame().names) {
            assert_eq!((sim.name_of(*body), sim.body_named(*name)), (Some(*name), Some(*body)));
        }
        if let Some((old, body)) = before {
            assert!(old != wall && sim.body_named(old).is_none() && sim.name_of(body) != Some(old));
        }
        before = Some((wall, flat));
        done(&mut sim, |sim| Event::Vanish { at: sim.time(), object: ball.into(), drop: false });
        assert_eq!(sim.body_named(ball), None);
    }
    // While it is away it has no body, and then it is the same wall again.
    let (wall, _) = before.unwrap();
    done(&mut sim, |sim| away(sim, "wall"));
    assert_eq!(sim.body_named(wall), None);
    done(&mut sim, |sim| back(sim, "wall"));
    assert_eq!(sim.name_of(sim.body_named(wall).unwrap()), Some(wall));
    assert_eq!(sim.body_named(Name::made("walker")), None, "people have no bodies");
}

#[test]
fn names_of_people_stay_in_step_with_them() {
    let (mut sim, path) = crowd("people");
    let mut known: BTreeMap<String, Name> =
        ["walker", "ann", "ben"].map(|text| (text.to_owned(), Name::made(text))).into();
    for step in 0..50 {
        let events = match step {
            5 => vec![someone(&sim, "cat", 0.0), someone(&sim, "dan", 3.0)],
            10 => vec![away(&sim, "ann")],
            15 => vec![vanish(&sim, "cat")],
            // Another cat.
            20 => vec![someone(&sim, "cat", 6.0)],
            25 => vec![back(&sim, "ann"), away(&sim, "dan")],
            30 => vec![vanish(&sim, "walker"), back(&sim, "dan"), someone(&sim, "eve", 9.0)],
            35 => vec![away(&sim, "cat"), vanish(&sim, "ben")],
            40 => vec![vanish(&sim, "cat"), vanish(&sim, "dan")],
            _ => vec![],
        };
        for (event, answer) in events.clone().iter().zip(order(&mut sim, events)) {
            if let (Event::AddPerson { person, .. }, Answer::Added(name)) = (event, &answer) {
                known.insert(person.name.clone(), *name);
            } else {
                assert_eq!(answer, Answer::Done, "in step {step}");
            }
        }
        let frame = sim.frame();
        let count = [3, 5, 4, 3, 4, 4, 5, 3, 2, 2][step / 5];
        assert_eq!((frame.characters.len(), frame.people.len()), (count, count), "in step {step}");
        let expected: Vec<Name> = frame.characters.iter().map(|person| known[&person.name]).collect();
        assert_eq!(frame.people, expected, "in step {step}");
        assert_eq!(again(&path, &sim).frame().people, expected, "loaded after step {step}");
    }
}

/// Without everything from `from` to the end of the next `to`.
fn without(text: &str, from: &str, to: &str) -> String {
    let start = text.find(from).unwrap_or_else(|| panic!("no {from:?} in the save"));
    let end = start + text[start..].find(to).unwrap() + to.len();
    [&text[..start], &text[end..]].concat()
}

/// As it was written before people and impacts had lasting names, with a checksum that fits (FNV-1a).
fn older(save: &str) -> String {
    let save = without(save, "\n        people: [", "\n        ],");
    let save = without(&save, ", names: Some((", "))");
    let (head, body) = save.split_once('\n').unwrap();
    let sum = body.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{} {sum:016x}\n{body}", head.rsplit_once(' ').unwrap().0)
}

#[test]
fn an_older_save_gets_the_names_of_its_people_and_goes_on_the_same() {
    let (mut sim, path) = crowd("older");
    sim.set_players(&["ann".into(), "walker".into()]).unwrap();
    let events = vec![wall(&sim), someone(&sim, "cat", 0.0), someone(&sim, "dan", 3.0), away(&sim, "ann")];
    order(&mut sim, events);
    born(&mut sim, ball);
    // In which step will it hit?
    let mut ahead = again(&path, &sim);
    while ahead.frame().impacts.is_empty() {
        assert!(ahead.tick() < 60);
        ahead.step().unwrap();
    }
    while sim.tick() + 1 < ahead.tick() {
        sim.step().unwrap();
    }
    // People come and go in that very step.
    let events =
        vec![vanish(&sim, "ben"), vanish(&sim, "cat"), back(&sim, "ann"), away(&sim, "dan"), someone(&sim, "eve", 6.0)];
    let answers = order(&mut sim, events);
    let [Answer::Done, Answer::Done, Answer::Done, Answer::Done, Answer::Added(eve)] = answers[..] else {
        panic!("{answers:?}")
    };
    assert_eq!((sim.frame().impacts.len(), sim.frame().people.len()), (1, 3));

    let mut old = Sim::resume(&path, &older(&sim.save().unwrap())).unwrap().sim;
    let impact = Impact { names: None, ..sim.frame().impacts[0].clone() };
    assert_eq!(old.frame().impacts, [impact]);
    let known = BTreeMap::from([("walker", Name::made("walker")), ("ann", Name::made("ann")), ("eve", eve)]);
    let expected: Vec<Name> = old.frame().characters.iter().map(|person| known[&*person.name]).collect();
    assert_eq!(old.frame().people, expected);
    assert_eq!(sim.frame().people, expected);
    for step in 0..120 {
        for sim in [&mut sim, &mut old] {
            if step == 10 {
                let walk = [0.0, 1.0];
                sim.command(&[Command { walk, jump: true, ..Command::idle(sim.tick(), ONE) }]).unwrap();
            }
            let events = match step {
                20 => vec![back(sim, "dan"), ball(sim)],
                50 => vec![vanish(sim, "walker"), someone(sim, "cat", 9.0)],
                _ => vec![],
            };
            order(sim, events);
        }
        // The frame is in it, with all names.
        assert!(old.save().unwrap() == sim.save().unwrap(), "the saves differ after step {step}");
    }

    // One that really is older.
    let kept = |name: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept").join(name);
    let save = std::fs::read_to_string(kept("island.save")).unwrap();
    let sim = Sim::resume(&kept("island.ron"), &save).unwrap().sim;
    let texts = sim.frame().people.iter().map(|name| &*sim.register().entry(*name).unwrap().text);
    assert_eq!(texts.collect::<Vec<_>>(), ["walker", "ann"]);
}
