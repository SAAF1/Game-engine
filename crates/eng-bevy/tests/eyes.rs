//! The picture from a player's eyes: live, in a replay, and after a crash.
//! Written from the plan (docs/specs/SOUND-AND-CONTROLS.md, step 2) by someone who hadn't read the code.

use eng_bevy::controls::{Controls, Steered, usual_keys};
use eng_bevy::eyes::Eyes;
use eng_bevy::play::Player;
use eng_bevy::replayed::Replayed;
use eng_bevy::scene::{Eye, Hits};
use eng_core::{DQuat, DT, DVec3};
use eng_input::{Device, PlayerId, Recording};
use eng_physics::PhysicsApi;
use eng_rules::{NoRules, Ruled};
use eng_sim::{Event, Frame, Sim, SimApi};
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MOUSE: Device = Device::KeyboardMouse(0);
const ANN: PlayerId = PlayerId(0);
/// Radians for one unit of mouse movement. To the right is a smaller yaw.
const TURN: f64 = 0.002;
/// Ann's height, and how tall she is with the crouching key down (`controls.ron`).
const TALL: f64 = 1.8;
const CROUCHED: f64 = 1.2;
/// The eyes are at this part of it.
const EYES: f64 = 0.94;
/// What the plan allows: 1 mm and 0.01 degrees.
const NEAR: f64 = 0.001;
const SAME_WAY: f64 = 0.01 * PI / 180.0;
/// Time is counted in whole ticks of 1/720 s, so nothing is rounded. At 144 pictures a second one comes every 5.
const STEP: u32 = 12;
const PICTURE: u32 = 5;
/// In steps: how often a recording is written.
const TEN_SECONDS: u64 = 600;
/// Far more than writing a small file takes.
const PATIENCE: Duration = Duration::from_secs(20);

fn file(name: &str) -> PathBuf {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("eyes-{name}.ron"));
    let _ = std::fs::remove_file(&file);
    file
}

/// Ann on a field. With `floor` she stands 1.5 m from the middle of a floor 1 m up, which moves and turns with these speeds.
fn scene(name: &str, floor: Option<(DVec3, f64)>, events: &str) -> PathBuf {
    let body = |name: &str, kind: &str, half: f64, y: f64, speed: DVec3, turn: f64| {
        let DVec3 { x, y: up, z } = speed;
        format!(
            "(name: \"{name}\", body: (kind: {kind}, layer: World, shape: Box(half: ({half:?}, 0.25, {half:?})),
            pose: (position: (0.0, {y:?}, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
            motion: (linear: ({x:?}, {up:?}, {z:?}), angular: (0.0, {turn:?}, 0.0)), mass: 100.0, center_of_mass: None,
            friction: 0.8, restitution: 0.0, continuous: false), float: None, model: None),"
        )
    };
    let moving = floor.map_or(String::new(), |(speed, turn)| body("floor", "Kinematic", 4.0, 0.75, speed, turn));
    let (x, y) = if floor.is_some() { (1.5, 1.05) } else { (0.0, 0.05) };
    let text = format!(
        "#![enable(implicit_some)]
        (seed: 1, duration: 60.0, objects: [{} {moving}], characters: [(name: \"ann\", value: (height: {TALL:?},
        radius: 0.3, mass: 80.0, position: ({x:?}, {y:?}, 0.0)))], events: [{events}], cameras: [], shots: [])",
        body("field", "Static", 60.0, -0.25, DVec3::ZERO, 0.0),
    );
    let file = file(&format!("{name}.scenario"));
    std::fs::write(&file, text).unwrap();
    file
}

/// Ann is the only player. With a file it is recorded.
fn start(scene: &Path, controls: &Controls, file: Option<&Path>) -> (Steered<NoRules>, Eyes) {
    let ruled = Ruled::plain(scene, &["ann".into()]).unwrap();
    let mut steered = Steered::new(ruled, usual_keys(false), controls.clone());
    file.iter().for_each(|file| steered.record(file).unwrap());
    let eyes = steered.eyes(ANN).unwrap();
    (steered, eyes)
}

/// How tall ann is after the last step.
fn height(player: &Player<Steered<NoRules>>) -> f64 {
    let sim = player.sim().ruled().sim();
    sim.physics().character(sim.characters()[0]).unwrap().height
}

/// Ahead, then round the upright axis, then up.
fn view(ahead: DQuat, yaw: f64, pitch: f64) -> DQuat {
    ahead * DQuat::from_rotation_y(yaw) * DQuat::from_rotation_x(pitch)
}

#[track_caller]
fn assert_place(eye: Eye, place: DVec3, when: &str) {
    assert!(eye.position.distance(place) < NEAR, "{when}: {} isn't {place}", eye.position);
}

/// Small angles are as long as the way that the ends of two axes of length 1 are apart.
#[track_caller]
fn assert_way(eye: Eye, way: DQuat, when: &str) {
    for axis in [DVec3::NEG_Z, DVec3::Y] {
        let (is, wanted) = (eye.rotation * axis, way * axis);
        assert!(is.distance(wanted) < SAME_WAY, "{when}: {axis} is at {is}, not at {wanted}");
    }
}

#[track_caller]
fn assert_same(a: Eye, b: Eye, when: &str) {
    assert_place(a, b.position, when);
    assert_way(a, b.rotation, when);
}

/// Plays live for 5 s with 144 pictures a second, and compares each with the person and the floor drawn in it. `act` is
/// asked before each picture and says how far the mouse moves, right and up. Gives the feet and the height of the eyes
/// above them in each.
fn watch(scene: &Path, mut act: impl FnMut(u32, &Controls) -> [f64; 2]) -> Vec<(DVec3, f64)> {
    let controls = Controls::default();
    let (steered, eyes) = start(scene, &controls, None);
    let mut player = Player::new(steered);
    let (mut waiting, mut mouse) = (0, [0.0; 2]);
    let mut tall = [height(&player); 2];
    let draw = |picture| {
        let [right, up] = act(picture, &controls);
        controls.turn(MOUSE, right, up);
        mouse = [mouse[0] + right, mouse[1] + up];
        waiting += PICTURE;
        if waiting >= STEP {
            waiting -= STEP;
            player.step(&mut Hits::default()).unwrap();
            tall = [tall[1], height(&player)];
        }
        let part = f64::from(waiting) / f64::from(STEP);
        let (frame, when) = (player.between(part), format!("picture {picture}"));
        let eye = eyes.at(&frame).unwrap();
        let feet = frame.characters[0].value.position;
        assert_place(eye, feet + DVec3::Y * EYES * (tall[0] + (tall[1] - tall[0]) * part), &when);
        // She looked along -Z when she came, and so did the floor.
        let floor = frame.objects.iter().find(|object| object.name == "floor");
        let ahead = floor.map_or(DQuat::IDENTITY, |floor| floor.value.rotation);
        assert_way(eye, view(ahead, -mouse[0] * TURN, mouse[1] * TURN), &when);
        (feet, eye.position.y - feet.y)
    };
    (1..=5 * 144).map(draw).collect()
}

/// So that no test passes because nothing happened.
fn went_far(seen: &[(DVec3, f64)]) -> bool {
    seen.iter().any(|(feet, _)| feet.distance(seen[0].0) > 1.0)
}

#[test]
fn walking_and_crouching_the_eyes_are_where_the_drawn_person_has_them() {
    let seen = watch(&scene("walk", None, ""), |picture, controls| {
        controls.press(MOUSE, "KeyW", true);
        controls.press(MOUSE, "KeyC", (200..500).contains(&picture));
        // 4.3 radians to the right in all, so yaw goes round once.
        [3.0, 0.5]
    });
    assert!(went_far(&seen));
    // All three were seen: standing, crouched, and on the way.
    let (low, high) = (EYES * CROUCHED, EYES * TALL);
    assert!(seen.iter().any(|(_, up)| (up - low).abs() < NEAR) && seen.iter().any(|(_, up)| (up - high).abs() < NEAR));
    let between =
        |range: std::ops::Range<usize>| seen[range].iter().any(|(_, up)| *up > low + NEAR && *up < high - NEAR);
    assert!(between(190..220) && between(490..520), "down and up again");
}

#[test]
fn on_a_turning_floor_the_view_turns_along() {
    // 0.8 radians a second are 4 in all, so this too goes past half a turn.
    for (name, speed) in [("turning", DVec3::ZERO), ("moving", DVec3::new(1.0, 0.0, -0.5))] {
        let scene = scene(name, Some((speed, 0.8)), "");
        assert!(went_far(&watch(&scene, |_, _| [0.0; 2])), "{name}");
        // And with the mouse too.
        watch(&scene, |picture, _| if picture % 7 == 0 { [-11.0, 5.0] } else { [0.0; 2] });
    }
}

#[test]
fn the_mouse_turns_the_picture_at_once_and_only_once() {
    let controls = Controls::default();
    let (steered, eyes) = start(&scene("mouse", None, ""), &controls, None);
    let mut player = Player::new(steered);
    let see = |player: &Player<_>, part| eyes.clone().at(&player.between(part)).unwrap();
    controls.press(MOUSE, "KeyW", true);
    let (mut yaw, mut pitch) = (0.0, 0.0);
    for (right, up) in [(25.0, 10.0), (-400.0, 90.0), (0.0, 0.0), (3.0, -250.0), (1000.0, 30.0)] {
        for part in [0.0, 0.4, 1.0] {
            assert_way(see(&player, part), view(DQuat::IDENTITY, yaw, pitch), "before");
        }
        let before = see(&player, 1.0);
        controls.turn(MOUSE, right, up);
        (yaw, pitch) = (yaw - right * TURN, pitch + up * TURN);
        let moved = see(&player, 1.0);
        assert_place(moved, before.position, "only the mouse has moved");
        assert_way(moved, view(DQuat::IDENTITY, yaw, pitch), "at once");
        player.step(&mut Hits::default()).unwrap();
        // This is the same moment as before the step.
        assert_same(see(&player, 0.0), moved, "the step has taken the movement");
        assert_way(see(&player, 1.0), moved.rotation, "after the step");
    }
}

/// Plays and records this many steps and closes it. Gives what was seen at 0.4 of each step and at its end.
fn recorded(scene: &Path, file: &Path, steps: u64, act: impl Fn(u64, &Controls)) -> Vec<[Option<Eye>; 2]> {
    let controls = Controls::default();
    let (steered, eyes) = start(scene, &controls, Some(file));
    let mut player = Player::new(steered);
    let play = |step| {
        act(step, &controls);
        player.step(&mut Hits::default()).unwrap();
        [0.4, 1.0].map(|part| eyes.at(&player.between(part)))
    };
    (0..steps).map(play).collect()
}

fn replay(scene: &Path, file: &Path) -> (Player<Replayed>, Eyes) {
    let replayed = Replayed::open(scene, file).unwrap();
    let eyes = replayed.eyes(ANN).unwrap();
    (Player::remembering(replayed, 34), eyes)
}

/// The picture at `step`, which may be between two.
fn picture(player: &mut Player<Replayed>, step: f64) -> Frame {
    player.play_to(step * DT, &mut Hits::default()).unwrap()
}

/// A bit of everything, on a floor that moves and turns.
fn busy(step: u64, controls: &Controls) {
    controls.press(MOUSE, "KeyW", (20..60).contains(&step));
    controls.press(MOUSE, "KeyC", (80..120).contains(&step));
    // A whole degree in each step, so that the look of a wrong step shows.
    controls.turn(MOUSE, 9.0, if step < 60 { 4.0 } else { -4.0 });
}

#[test]
fn a_replay_shows_the_same_also_going_back_and_ends_with_its_fingerprint() {
    const STEPS: u64 = 150;
    let scene = scene("replay", Some((DVec3::new(1.0, 0.0, -0.5), 0.8)), "");
    let file = file("replay");
    let live = recorded(&scene, &file, STEPS, busy);
    let (mut player, eyes) = replay(&scene, &file);
    assert!((player.sim().seconds() - STEPS as f64 * DT).abs() < 1e-9);
    let mut see = |step: u64| {
        let [between, whole] = [0.4, 1.0].map(|part| eyes.at(&picture(&mut player, step as f64 + part)).unwrap());
        if let Some(before) = step.checked_sub(1) {
            let start = eyes.at(&picture(&mut player, step as f64)).unwrap();
            assert_same(start, live[before as usize][1].unwrap(), &format!("before step {step}"));
        }
        let [live_between, live_whole] = live[step as usize].map(Option::unwrap);
        // Live, the mouse is already where the next step finds it, so only the place can be compared in between.
        assert_place(between, live_between.position, &format!("in step {step}"));
        assert_same(whole, live_whole, &format!("after step {step}"));
        [between, whole]
    };
    let mut first = Vec::new();
    for step in 0..STEPS {
        first.push(see(step));
        // Back to where it was 32 steps ago, in the middle and at the very end, and on from there.
        if step == 100 || step == STEPS - 1 {
            for back in step - 31..=step {
                let again = see(back);
                (0..2).for_each(|i| assert_same(again[i], first[back as usize][i], &format!("again in step {back}")));
            }
        }
    }
    // Its last step has compared the fingerprints. Here they are compared by the simulation's own replay too.
    let recording = Recording::from_ron(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(recording.fingerprint().is_some() && recording.steps() == STEPS);
    eng_sim::replay(&mut Sim::load(&scene).unwrap(), &recording).unwrap();

    assert!(player.step(&mut Hits::default()).is_err(), "there is no step after the last one");
    assert!(player.play_to((STEPS + 60) as f64 * DT, &mut Hits::default()).is_err(), "nor by asking for a later time");
}

#[test]
fn a_replay_turns_the_short_way_round_between_steps() {
    let (scene, file) = (scene("round", None, ""), file("round"));
    // To 0.1 short of half a turn, looking up by 0.5, and then across it and back.
    let moves = [(PI - 0.1, 0.5), (0.2, 0.0), (-0.2, 0.0)];
    recorded(&scene, &file, 3, |step, controls| {
        let (right, up) = moves[step as usize];
        controls.turn(MOUSE, right / TURN, up / TURN);
    });
    let (mut player, eyes) = replay(&scene, &file);
    for (step, over) in [(1.0, -0.1), (1.25, -0.05), (1.5, 0.0), (1.75, 0.05), (2.0, 0.1), (2.5, 0.0), (3.0, -0.1)] {
        let eye = eyes.at(&picture(&mut player, step)).unwrap();
        assert_way(eye, view(DQuat::IDENTITY, -(PI + over), 0.5), &format!("step {step}"));
    }
}

#[test]
fn a_recording_that_does_not_fit_is_refused_or_fails() {
    let (here, file) = (scene("fits", None, ""), file("fits"));
    recorded(&here, &file, 20, busy);
    let other = scene("other", Some((DVec3::ZERO, 0.1)), "");
    assert!(Replayed::open(&other, &file).is_err(), "another scenario");

    let mut recording = Recording::from_ron(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let wrong = recording.fingerprint().unwrap().chars().map(|c| if c == '0' { '1' } else { '0' }).collect();
    recording.set_fingerprint(Some(wrong));
    std::fs::write(&file, recording.to_ron().unwrap()).unwrap();
    // It may be refused at once, but if not, then it is the last step that fails.
    if let Ok(mut replayed) = Replayed::open(&here, &file) {
        (0..19).for_each(|_| replayed.step().unwrap());
        assert!(replayed.step().is_err(), "another fingerprint");
    }
}

/// The recording in this file, if there is one. Half a one is a failure.
fn written(file: &Path) -> Option<Recording> {
    let text = std::fs::read_to_string(file).ok()?;
    Some(Recording::from_ron(&text).unwrap_or_else(|error| panic!("only part of it is there: {error}")))
}

/// Plays this many steps, and another that fails if asked to, and never closes the recording. Then at least `kept` steps are
/// in the file, and it plays again to its end.
fn crash(name: &str, steps: u64, fails: bool, kept: u64) {
    let (scene, file, controls) = (scene(name, None, ""), file(name), Controls::default());
    let (mut steered, eyes) = start(&scene, &controls, Some(&file));
    // Round and round.
    controls.press(MOUSE, "KeyW", true);
    let mut live = Vec::new();
    for step in 0..steps {
        controls.turn(MOUSE, 10.0, 0.0);
        steered.step().unwrap();
        live.push(eyes.at(steered.frame()).unwrap());
        if step % 10 == 0 {
            written(&file);
        }
    }
    if fails {
        // To turn round no axis makes no sense.
        let (at, objects) = (steered.ruled().sim().time(), vec!["field".to_owned()]);
        let nonsense = Event::Turn { at, objects, about: DVec3::ZERO, axis: DVec3::ZERO, degrees: 1.0, takes: 1.0 };
        steered.ruled_mut().order(nonsense).unwrap();
        assert!(steered.step().is_err());
    }
    std::mem::forget(steered);
    // Another thread may still be writing.
    let begin = Instant::now();
    while written(&file).is_none_or(|recording| recording.steps() < kept) {
        assert!(begin.elapsed() < PATIENCE, "{kept} steps should have been written by now");
        std::thread::sleep(Duration::from_millis(20));
    }
    let (mut player, eyes) = replay(&scene, &file);
    let all = (player.sim().seconds() / DT).round();
    let frame = picture(&mut player, all);
    assert_same(eyes.at(&frame).unwrap(), live[all as usize - 1], "at its end");
}

#[test]
fn after_a_crash_all_but_the_last_ten_seconds_play_again() {
    // A little more than 25 s.
    crash("crash", 1510, false, 1510 - TEN_SECONDS);
}

#[test]
fn when_a_step_fails_everything_before_it_is_written() {
    crash("fails", 30, true, 30);
}

#[test]
fn errors_say_why() {
    let (scene, file) = (scene("errors", None, ""), file("errors"));
    let (mut steered, _) = start(&scene, &Controls::default(), None);
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-folder").join("walk.ron");
    let error = steered.record(&nowhere).unwrap_err().to_string();
    assert!(error.contains("no-such-folder"), "{error}");
    recorded(&scene, &file, 5, |_, _| ());
    let replayed = Replayed::open(&scene, &file).unwrap();
    for nobody in [steered.eyes(PlayerId(7)), replayed.eyes(PlayerId(7))] {
        let error = nobody.err().unwrap().to_string();
        assert!(error.contains("player") && error.contains('7'), "{error}");
    }
}

#[test]
fn someone_put_elsewhere_is_there_at_once_and_nobody_is_seen_while_away() {
    let back = |at: f64, x: f64| {
        format!(
            "Back(at: {at:?}, object: \"ann\", place: (position: ({x:?}, 0.05, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)))"
        )
    };
    // In one step to 20, and later away for half a second and then to -20.
    let away = "object: \"ann\"";
    let events = format!("Away(at: 0.5, {away}), {}, Away(at: 1.0, {away}), {}", back(0.5, 20.0), back(1.5, -20.0));
    let (scene, file) = (scene("carried", None, &events), file("carried"));
    let check = |frame: &Frame, eye: Option<Eye>| -> Option<f64> {
        let person = frame.characters.first().map(|ann| ann.value.position);
        assert_eq!(eye.is_some(), person.is_some(), "at {}", frame.time);
        let (eye, feet) = (eye?, person?);
        assert_place(eye, feet + DVec3::Y * EYES * TALL, "as drawn");
        assert_way(eye, DQuat::IDENTITY, "she looks the same way as before");
        let places = [0.0, 20.0, -20.0];
        Some(places.into_iter().find(|x| (eye.position.x - x).abs() < NEAR).expect("nowhere in between"))
    };
    let live = recorded(&scene, &file, 120, |_, _| ());
    let (mut player, eyes) = replay(&scene, &file);
    let mut seen = Vec::new();
    for (step, live) in live.iter().enumerate() {
        for (part, live) in [0.4, 1.0].into_iter().zip(live) {
            let frame = picture(&mut player, step as f64 + part);
            seen.push(check(&frame, eyes.at(&frame)));
            assert_eq!(check(&frame, *live), seen[seen.len() - 1], "live and again");
        }
    }
    seen.dedup();
    assert_eq!(seen, [Some(0.0), Some(20.0), None, Some(-20.0)]);
}
