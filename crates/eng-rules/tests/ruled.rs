//! What `docs/specs/GAME-RULES.md` wants of step 2. Written before the inside was there.

mod common;

use common::*;
use eng_core::*;
use eng_input::{PlayerId, Recording};
use eng_rules::*;
use eng_sim::*;
use std::collections::BTreeSet;
use std::path::Path;

/// More than anybody plays.
const LONG: f64 = 1e6;

type Fine = Ruled<Gate<FINE>>;

fn again<R: Rules>(file: &Path, run: &Ruled<R>) -> Ruled<R> {
    let (copy, exact) = Ruled::resume(file, &run.save().unwrap()).unwrap();
    assert!(exact);
    copy
}

fn error<T>(result: Result<T, SimError>) -> String {
    result.err().expect("this has to be refused").to_string()
}

/// All that has to be the same at the end.
fn end<const KIND: u8>(run: &Ruled<Gate<KIND>>) -> (u64, Memory, String, u64) {
    (run.sim().fingerprint().unwrap(), run.rules().memory.clone(), format!("{:?}", run.missed()), run.misses())
}

/// Saves at every 20th step, before and after commands and orders were given for it. How many of them end otherwise, and
/// how often both players pressed "use" as the rules count it.
fn compare_saves<const KIND: u8>(test: &str) -> (usize, [u64; 2]) {
    let folder = Folder::new(test, LONG, |_| {});
    let file = &folder.game;
    let mut live = Ruled::<Gate<KIND>>::load(file).unwrap();
    let mut ends = Vec::new();
    for step in (0..END).step_by(20) {
        go(&mut live, step);
        let mut early = again(file, &live);
        give(&mut live);
        let mut late = again(file, &live);
        late.step().unwrap();
        live.step().unwrap();
        for copy in [&mut early, &mut late] {
            go(copy, END);
            ends.push(end(copy));
        }
    }
    go(&mut live, END);
    let wanted = end(&live);
    (ends.iter().filter(|end| **end != wanted).count(), live.rules().memory.presses)
}

/// The recording of a whole run.
fn record<const KIND: u8>(file: &Path) -> (Ruled<Gate<KIND>>, Recording) {
    let mut run = Ruled::load(file).unwrap();
    run.record_to(run.new_recording("gate").unwrap()).unwrap();
    go(&mut run, END);
    let recording = run.recording().unwrap().clone();
    (run, recording)
}

fn orders(recording: &Recording) -> Vec<Vec<&str>> {
    (0..recording.steps()).map(|step| recording.orders(step).collect()).collect()
}

fn presses() -> [u64; 2] {
    USE.map(|steps| steps.len() as u64)
}

#[test]
fn a_run_goes_on_from_any_save_as_if_nothing_had_happened() {
    assert_eq!(compare_saves::<FINE>("saves"), (0, presses()));
}

#[test]
fn the_same_commands_give_the_same_orders_which_play_without_the_rules() {
    let folder = Folder::new("anew", LONG, |_| {});
    let ((run, first), (_, second)) = (record::<FINE>(&folder.game), record::<FINE>(&folder.game));
    assert_eq!(orders(&first), orders(&second));
    assert!(first == second && first.order_count() > 40, "{}", first.order_count());
    let Memory { presses: pressed, held, .. } = run.rules().memory;
    assert_eq!((pressed, held), (presses(), THROW.map(|(from, until)| until - from)));

    assert_eq!((first.steps(), &first.header().players), (END, &players()));
    let read = Recording::from_ron(&first.to_ron().unwrap()).unwrap();
    let mut plain = Sim::load(&folder.scene).unwrap();
    replay(&mut plain, &read).unwrap();
    assert_eq!(plain.fingerprint().unwrap(), run.sim().fingerprint().unwrap());
}

/// Without these, the two tests above could be blind.
#[test]
fn faults_on_purpose_are_noticed() {
    assert!(compare_saves::<NO_TIMER>("no-timer").0 > 0);
    // Played anew they count twice again, so only saves and the count itself show it.
    let (differ, pressed) = compare_saves::<TWICE>("twice");
    assert!(differ > 0 && pressed != presses(), "{differ} {pressed:?}");
    assert!(compare_saves::<CLOCK>("clock").0 > 0);
    let folder = Folder::new("clock-anew", LONG, |_| {});
    let ((_, first), (_, second)) = (record::<CLOCK>(&folder.game), record::<CLOCK>(&folder.game));
    assert_ne!(orders(&first), orders(&second));
}

#[test]
fn a_recording_begins_or_goes_on_after_a_load() {
    let folder = Folder::new("middle", LONG, |_| {});
    let file = &folder.game;
    let (whole, wanted) = record::<FINE>(file);
    let mut live = Fine::load(file).unwrap();
    live.record_to(live.new_recording("gate").unwrap()).unwrap();
    go(&mut live, 180);
    // A press and an order wait.
    give(&mut live);
    let mut plain = Sim::resume(&folder.scene, &live.sim().save().unwrap()).unwrap().sim;

    let mut begun = again(file, &live);
    assert!(begun.recording().is_none());
    begun.record_to(begun.new_recording("gate").unwrap()).unwrap();
    begun.step().unwrap();
    go(&mut begun, END);
    let recording = Recording::from_ron(&begun.recording().unwrap().to_ron().unwrap()).unwrap();
    let mut replay = Replay::new(&mut plain, &recording).unwrap();
    while !replay.is_over() {
        replay.give(&mut plain).unwrap();
        plain.step().unwrap();
    }
    assert_eq!((plain.tick(), plain.fingerprint().unwrap()), (END, whole.sim().fingerprint().unwrap()));

    let mut gone_on = again(file, &live);
    let old = live.recording().unwrap().to_ron().unwrap();
    gone_on.record_to(Recording::from_ron(&old).unwrap()).unwrap();
    gone_on.step().unwrap();
    go(&mut gone_on, END);
    assert!(*gone_on.recording().unwrap() == wanted);
}

#[test]
fn a_recording_that_does_not_fit_is_refused() {
    let folder = Folder::new("unfit", LONG, |_| {});
    let mut run = Fine::load(&folder.game).unwrap();
    let start = run.new_recording("gate").unwrap();
    let hash = run.sim().scenario_hash();
    let mut late = start.clone();
    late.end(3).unwrap();
    let other_scene = Recording::new(DT, "gate", "0", players()).unwrap();
    let other_players = Recording::new(DT, "gate", hash, vec!["ben".into(), "ann".into()]).unwrap();
    for recording in [late, other_scene, other_players] {
        error(run.record_to(recording));
        assert!(run.recording().is_none());
    }
    go(&mut run, 2);
    error(run.record_to(start));
    run.record_to(run.new_recording("gate").unwrap()).unwrap();
    go(&mut run, 4);
    assert_eq!(run.recording().unwrap().steps(), 4);
}

#[test]
fn without_rules_it_is_a_plain_sim() {
    // A short scenario is fine here.
    let folder = Folder::new("plain", 10.0, |_| {});
    let scene = &folder.scene;
    for names in [players(), vec![]] {
        let mut plain = Sim::load(scene).unwrap();
        plain.set_players(&names).unwrap();
        let mut run = Ruled::plain(scene, &names).unwrap();
        run.record_to(run.new_recording("gate").unwrap()).unwrap();
        for step in 0..END {
            if step == 180 {
                run = again(scene, &run);
            }
            let wanted = if names.is_empty() { vec![] } else { commands(step) };
            plain.command(&wanted).unwrap();
            run.command(&wanted).unwrap();
            for order in others(&plain) {
                plain.order(order.clone()).unwrap();
                run.order(order).unwrap();
            }
            plain.step().unwrap();
            run.step().unwrap();
            assert_eq!(plain.fingerprint().unwrap(), run.sim().fingerprint().unwrap(), "in step {step}");
            assert!(plain.answers() == run.sim().answers() && run.told().is_empty());
        }
    }
}

#[test]
fn what_is_told_is_there_after_that_step_only() {
    let folder = Folder::new("told", LONG, |_| {});
    let mut run = Fine::load(&folder.game).unwrap();
    for step in 0..12 {
        go(&mut run, step + 1);
        assert!(run.told().is_empty(), "in step {step}");
    }
    let frame = run.sim().frame();
    let place = |name: &str| frame.characters.iter().find(|who| who.name == name).map(|who| who.value.position);
    let told = |player, name| Told { text: "pressed 1".into(), player: Some(PlayerId(player)), place: place(name) };
    let both = [told(0, "ann"), told(1, "ben")];
    give(&mut run);
    let mut waiting = again(&folder.game, &run);
    assert!(waiting.told().is_empty());
    waiting.step().unwrap();
    run.step().unwrap();
    assert_eq!((run.told(), waiting.told()), (&both[..], &both[..]));
    assert!(again(&folder.game, &run).told().is_empty());
    go(&mut run, 14);
    assert!(run.told().is_empty());
}

#[test]
fn what_could_not_be_done_is_listed() {
    let folder = Folder::new("missed", LONG, |game| {
        game.also = vec![(3, "gaet".into()), (3, "gate".into())];
        game.also.extend((0..MISSED).map(|_| (9, "gaet".into())));
    });
    let mut run = Fine::load(&folder.game).unwrap();
    (0..5).for_each(|_| run.step().unwrap());
    let (at, scene) = (run.sim().time(), run.sim().scenario());
    let add = |name: &str, model: Option<&str>| {
        let object = Object { name: name.into(), model: model.map(Into::into), ..scene.objects[1].clone() };
        Event::Add { at, object: object.into(), joints: vec![] }
    };
    let orders = [
        Event::Vanish { at, object: "nobody".into(), drop: false },
        Event::Back { at, object: "crate".into(), place: None, motion: None },
        add("bare", Some("unknown")),
        add("second", None),
    ];
    orders.into_iter().for_each(|order| run.order(order).unwrap());
    run.step().unwrap();
    let check = |run: &Fine| {
        let list = run.missed();
        let who: Vec<_> = list.iter().take(5).map(|missed| (missed.step, missed.by_rules)).collect();
        assert_eq!(who, [(3, true), (5, false), (5, false), (5, false), (5, false)]);
        assert!(matches!(&list[0].order, Event::Turn { objects, .. } if objects == &["gaet"]));
        assert!(matches!(&list[1].order, Event::Vanish { object, .. } if *object == "nobody".into()));
        assert_eq!((&list[0].answer, &list[1].answer), (&Answer::Gone, &Answer::Gone));
        assert!(matches!(list[2].answer, Answer::NotNow(_)) && matches!(list[3].answer, Answer::NotReady(_)));
        assert_eq!(list[4].answer, Answer::Full);
    };
    check(&run);
    assert_eq!((run.missed().len(), run.misses()), (5, 5));
    for _ in 0..2 {
        run = again(&folder.game, &run);
        check(&run);
        (0..5).for_each(|_| run.step().unwrap());
        assert_eq!((run.missed().len(), run.misses()), (MISSED, MISSED as u64 + 5));
        // The first ones stay.
        assert_eq!(run.missed()[MISSED - 1].step, 9);
    }
}

#[test]
fn an_order_that_makes_no_sense_ends_the_run() {
    let name = <Gate<FINE> as Rules>::NAME;
    let ended = |run: &mut Fine, parts: &[&str]| {
        let why = error(run.step());
        assert!(parts.iter().all(|part| why.contains(part)), "{why}");
        for _ in 0..2 {
            assert_eq!(error(run.step()), why);
        }
        error(run.save());
    };
    // What is fixed can't be turned, and no angle is no number.
    for (test, object, degrees) in [("fixed", "field", 90.0), ("no-angle", "gate", f64::NAN)] {
        let folder = Folder::new(test, LONG, |game| {
            game.also = vec![(4, object.into())];
            game.degrees = degrees;
        });
        let mut run = Fine::load(&folder.game).unwrap();
        go(&mut run, 4);
        ended(&mut run, &[name, object]);
    }
}

#[test]
fn a_senseless_order_from_outside_never_ends_the_run() {
    let folder = Folder::new("by-others", 10.0, |_| {});
    let new = || Fine::load_short(&folder.game).unwrap();
    let (mut run, mut same) = (new(), new());
    go(&mut run, 5);
    go(&mut same, 5);
    let at = 5.0 * DT;
    // No number: refused at once, and nothing has happened.
    assert!(error(run.order(turn(at, "gate", f64::NAN))).contains("degrees"));
    go(&mut run, 60);
    go(&mut same, 60);
    assert_eq!(end(&run), end(&same));
    // What is fixed can't be turned. That shows in the step, which goes on.
    run.order(turn(60.0 * DT, "field", 90.0)).unwrap();
    run.step().unwrap();
    same.step().unwrap();
    assert!(
        matches!(run.missed(), [.., Missed { step: 60, by_rules: false, answer: Answer::Refused(_), .. }]),
        "{:?}",
        run.missed()
    );
    assert_eq!(run.sim().fingerprint().unwrap(), same.sim().fingerprint().unwrap());
    // After the scene's end no order is taken any more.
    let after = (10.0 / DT).round() as u64 + 3;
    let steps = |run: &mut Fine, until| (run.sim().tick()..until).for_each(|_| run.step().unwrap());
    go(&mut run, 500);
    steps(&mut run, after);
    assert!(error(run.order(turn(after as f64 * DT, "gate", 90.0))).contains("before the end"));
    let mut copy = again(&folder.game, &run);
    steps(&mut copy, after + 50);
    steps(&mut run, after + 50);
    assert_eq!(end(&copy), end(&run));
}

/// Each makes sense as numbers, and physics would refuse it later in the step or some steps on.
#[test]
fn an_order_from_outside_that_physics_would_not_take_never_ends_the_run() {
    let guard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../xtask/scenarios/guard.scenario.ron");
    let new = || Ruled::plain(&guard, &[]).unwrap();
    let (mut run, mut same) = (new(), new());
    let steps = |run: &mut Ruled<NoRules>, until| (run.sim().tick()..until).for_each(|_| run.step().unwrap());
    // The scene swings the door from 2 s to 5 s, and that goes on as if nobody had said anything.
    steps(&mut run, 130);
    steps(&mut same, 130);
    let hinge = DVec3::new(-11.0, 4.0, 0.0);
    let swing = |about, degrees, takes| {
        move |at| Event::Turn { at, objects: vec!["door".into()], about, axis: DVec3::Y, degrees, takes }
    };
    let drive = |share| move |at| Event::Drive { at, object: "raft staying".into(), share };
    let orders: [Box<dyn Fn(f64) -> Event>; 10] = [
        Box::new(swing(hinge, 90.0, 0.01)),
        // Slow enough in itself, but not so far from the line.
        Box::new(swing(DVec3::X * 20.0, 30.0, 0.01)),
        Box::new(swing(DVec3::X * 1e5, 90.0, 1.0)),
        Box::new(swing(DVec3::X * 1e9, 90.0, 1e9)),
        Box::new(swing(hinge, 1e9, 1.0)),
        Box::new(swing(hinge, 1e300, 1e308)),
        Box::new(swing(hinge, 90.0, 1e-300)),
        Box::new(drive(1e30)),
        Box::new(drive(-1e300)),
        Box::new(drive(1e7)),
    ];
    for order in &orders {
        let at = run.sim().time();
        run.order(order(at)).unwrap();
        run.step().unwrap();
        same.step().unwrap();
        assert!(
            matches!(run.missed(), [.., Missed { by_rules: false, answer: Answer::Refused(_), .. }]),
            "{:?}: {:?}",
            order(at),
            run.sim().answers()
        );
        assert_eq!(run.sim().fingerprint().unwrap(), same.sim().fingerprint().unwrap(), "{:?}", order(at));
    }
    assert_eq!(run.misses(), orders.len() as u64);
    // The same 30 degrees in one step close to the line, a swing so slow that it never ends, and nearly as hard a push
    // as is taken.
    for order in [swing(hinge, 30.0, 0.01), swing(hinge, 90.0, 1e308)] {
        run.order(order(run.sim().time())).unwrap();
        run.step().unwrap();
        assert!(matches!(run.sim().answers(), [Answer::Done]), "{:?}", run.sim().answers());
    }
    // After the last of the scene's own orders, for a raft that fast can't be shot from.
    steps(&mut run, 900);
    run.order(drive(4e3)(run.sim().time())).unwrap();
    run.step().unwrap();
    assert!(matches!(run.sim().answers(), [Answer::Done]), "{:?}", run.sim().answers());
    steps(&mut run, 1190);
}

#[test]
fn the_same_order_in_a_scenario_ends_the_run_aloud() {
    let folder = Folder::new("own-order", 10.0, |_| {});
    let mut scene = Scenario::load(&folder.scene).unwrap();
    let Event::Turn { at, objects, about, axis, degrees, .. } = turn(0.5, "gate", 90.0) else { panic!() };
    scene.events.push(Event::Turn { at, objects, about, axis, degrees, takes: 0.01 });
    std::fs::write(&folder.scene, ron::to_string(&scene).unwrap()).unwrap();
    let mut run = Fine::load_short(&folder.game).unwrap();
    let why = error((0..60).try_for_each(|_| run.step()));
    assert!(why.contains("event 0") && why.contains("`gate` can't be turned"), "{why}");
}

#[test]
fn a_scenario_shortened_since_the_save_is_refused_at_loading() {
    let folder = Folder::new("shortened", 10.0, |_| {});
    let mut run = Fine::load_short(&folder.game).unwrap();
    go(&mut run, 30);
    let save = run.save().unwrap();
    let scene = std::fs::read_to_string(&folder.scene).unwrap();
    let lasting = |seconds: &str| {
        let new = scene.replacen("duration:10.0", &format!("duration:{seconds}"), 1).replacen(
            "duration: 10.0",
            &format!("duration: {seconds}"),
            1,
        );
        assert_ne!(new, scene);
        std::fs::write(&folder.scene, new).unwrap();
        Fine::resume(&folder.game, &save)
    };
    let why = error(lasting("9.0"));
    assert!(why.contains("9 s") && why.contains("10 s"), "{why}");
    lasting("12.0").unwrap();
}

#[test]
fn an_order_for_another_step_changes_nothing() {
    let folder = Folder::new("other-step", LONG, |_| {});
    let (mut run, mut same) = (Fine::load(&folder.game).unwrap(), Fine::load(&folder.game).unwrap());
    go(&mut run, 5);
    for step in [4.0, 6.0, 50.0] {
        error(run.order(turn(step * DT, "gate", 90.0)));
    }
    go(&mut run, 60);
    go(&mut same, 60);
    assert_eq!(end(&run), end(&same));
}

#[test]
fn a_save_that_does_not_fit_is_refused_and_says_why() {
    let folder = Folder::new("broken", LONG, |_| {});
    let file = &folder.game;
    let mut run = Fine::load(file).unwrap();
    go(&mut run, 30);
    let save = run.save().unwrap();
    let refused = |save: &str| error(Fine::resume(file, save));
    // Another letter at this place.
    let damaged = |place: usize| {
        let (place, old) = save.char_indices().find(|(at, _)| *at >= place).unwrap();
        let new = if old == 'x' { "y" } else { "x" };
        format!("{}{new}{}", &save[..place], &save[place + old.len_utf8()..])
    };
    // The version is the first number in it.
    let from = save.find(|c: char| c.is_ascii_digit()).unwrap();
    let digits = save[from..].chars().take_while(char::is_ascii_digit).count();
    let version = format!("{}999{}", &save[..from], &save[from + digits..]);
    let mut errors = vec![
        refused("something else"),
        refused(&version),
        refused(&damaged(save.len() * 3 / 4)),
        error(Ruled::<Gate<OTHERS>>::resume(file, &save)),
        error(Ruled::<Gate<LATER>>::resume(file, &save)),
    ];
    // Both files that the rules read, each changed in a way that they don't mind.
    for name in ["gate.ron", "words.txt"] {
        let text = std::fs::read_to_string(folder.game.with_file_name(name)).unwrap();
        std::fs::write(folder.game.with_file_name(name), format!("{text}\n")).unwrap();
        errors.push(refused(&save));
        std::fs::write(folder.game.with_file_name(name), text).unwrap();
        again(file, &run);
    }
    errors.pop();
    assert_eq!(errors.iter().collect::<BTreeSet<_>>().len(), 6, "{errors:#?}");

    (0..16).for_each(|part| _ = refused(&damaged(save.len() * part / 16)));
    for other in ["", "\n", &save[..save.len() / 2], &save[..save.len() - 9], &run.sim().save().unwrap()] {
        refused(other);
    }
}

#[test]
fn a_scenario_under_an_hour_is_only_for_tests() {
    let (short, hour) = (Folder::new("short", 3599.0, |_| {}), Folder::new("hour", 3600.0, |_| {}));
    error(Fine::load(&short.game));
    Fine::load_short(&short.game).unwrap().step().unwrap();
    Fine::load(&hour.game).unwrap().step().unwrap();
    Ruled::<NoRules>::load(&short.scene).unwrap().step().unwrap();
    Ruled::plain(&short.scene, &players()).unwrap().step().unwrap();
}

#[test]
fn rules_come_first_and_see_their_own_answers_only() {
    let folder = Folder::new("answers", LONG, |game| game.also = vec![(3, "gaet".into()), (3, "gate".into())]);
    let mut run = Fine::load(&folder.game).unwrap();
    (0..3).for_each(|_| run.step().unwrap());
    let at = run.sim().time();
    // Given before the rules are asked. The last one to turn the gate has its way.
    for order in [throw(at, "crate", 2.0), turn(at, "gate", -20.0)] {
        run.order(order).unwrap();
    }
    run.step().unwrap();
    assert!(matches!(run.sim().answers(), [Answer::Gone, Answer::Done, Answer::Added(_), Answer::Done]));
    run.order(throw(run.sim().time(), "crate", 2.0)).unwrap();
    for mut run in [again(&folder.game, &run), run] {
        run.step().unwrap();
        assert_eq!(run.rules().memory.seen, ["Gone", "Done"]);
        run.step().unwrap();
        assert!(run.rules().memory.seen.is_empty());
        (0..30).for_each(|_| run.step().unwrap());
        let gate = run.sim().frame().object(Name::made("gate")).unwrap().value.rotation;
        assert!(gate.angle_between(DQuat::from_rotation_y(-20_f64.to_radians())) < 1e-6, "{gate}");
    }
}

/// Orders these, and then lets the rules look. Gives what they found.
fn look(run: &mut Fine, orders: Vec<Event>) -> String {
    orders.into_iter().for_each(|order| run.order(order).unwrap());
    run.step().unwrap();
    assert!(run.missed().is_empty(), "{:?}", run.missed());
    let frame = run.sim().frame().clone();
    run.step().unwrap();
    let at = |place| match place {
        Place::Object(at) => (frame.names[at], &frame.objects[at].name),
        Place::Person(at) => (frame.people[at], &frame.characters[at].name),
    };
    let mut found = Vec::new();
    for (name, (text, named, called)) in &run.rules().looks {
        if let Some(place) = *named {
            assert_eq!((at(place), *called), ((*name, text), *named));
            found.push(text.as_str());
        } else if let Some(place) = *called {
            // Another has its everyday name now.
            assert!(at(place).0 != *name && at(place).1 == text, "{text}");
        }
    }
    found.sort_unstable();
    found.join(" ")
}

#[test]
fn things_and_people_are_found_while_they_are_there() {
    let folder = Folder::new("looks", LONG, |_| {});
    let mut run = Fine::load(&folder.game).unwrap();
    let (thing, mut eve) = (run.sim().scenario().objects[1].clone(), run.sim().scenario().characters[0].clone());
    assert_eq!(look(&mut run, vec![]), "ann ben crate dropped field gate post walker");

    let add = |at, x| {
        let mut object = Object { name: "new".into(), ..thing.clone() };
        object.body.pose.position = DVec3::new(x, 0.4, 9.0);
        Event::Add { at, object: object.into(), joints: vec![] }
    };
    let vanish = |at, object: &str| Event::Vanish { at, object: object.into(), drop: false };
    let away = |at, object: &str| Event::Away { at, object: object.into(), holder: None, place: None };
    let back = |at, object: &str| Event::Back { at, object: object.into(), place: None, motion: None };
    (eve.name, eve.value.position) = ("eve".into(), DVec3::new(-9.0, 0.05, 9.0));
    let at = run.sim().time();
    // The first two keep their rows in the list. A ball is neither an object nor a person.
    let mut orders = vec![vanish(at, "crate"), away(at, "dropped"), vanish(at, "walker"), away(at, "ann")];
    orders.extend([add(at, 9.0), Event::AddPerson { at, person: eve.into() }, throw(at, "post", 2.0)]);
    assert_eq!(look(&mut run, orders), "ben eve field gate new post");

    // Another with the same everyday name, and those who were away are back.
    let at = run.sim().time();
    let orders = vec![vanish(at, "new"), add(at, 12.0), back(at, "dropped"), back(at, "ann")];
    assert_eq!(look(&mut run, orders), "ann ben dropped eve field gate new post");
}

#[test]
fn what_is_wrong_in_a_games_file_names_the_file() {
    let folder = Folder::new("wrong-file", LONG, |_| {});
    let file = &folder.game;
    let save = Fine::load(file).unwrap().save().unwrap();
    let fine = std::fs::read_to_string(file).unwrap();
    let says = |why: String, part: &str| {
        assert!(why.starts_with(&file.display().to_string()) && why.contains(part), "{why}");
    };
    for (from, to, part) in [("seed", "sede", "`seed`"), ("words.txt", "gone.txt", "can't read")] {
        let wrong = fine.replacen(from, to, 1);
        assert_ne!(wrong, fine);
        std::fs::write(file, wrong).unwrap();
        says(error(Fine::load(file)), part);
        says(error(Fine::load_short(file)), part);
        says(error(Fine::resume(file, &save)), part);
    }
    // The game's file can be read, but names somebody or a model that isn't there.
    for (test, change) in [("nobody", true), ("no-model", false)] {
        let folder = Folder::new(test, LONG, |game| match change {
            true => game.players[0] = "nobody here".into(),
            false => game.models.push("no-model".into()),
        });
        let why = error(Fine::load(&folder.game));
        assert!(why.starts_with(&folder.game.display().to_string()) && why.contains("no"), "{why}");
    }
}
