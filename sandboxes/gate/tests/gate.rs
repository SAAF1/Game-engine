//! What the gate has to do, worked out from `scene/` and the promises of [`Gate`] before its rules were written.
//!
//! In steps of 1/60 s: it opens for 90 (1.5 s), stays for 300 (5 s), and closes for 90. So a press in step P has it open at
//! P + 90, closing from P + 390, and shut at P + 480.

use eng_core::*;
use eng_input::{Action, Command, PlayerId, Recording};
use eng_rules::{Ruled, Rules};
use eng_sim::*;
use gate::Gate;
use std::path::{Path, PathBuf};

type Run = Ruled<Gate>;
/// In which step after the start of a script, which player, and what they do with the key.
type Presses<'a> = &'a [(u64, usize, Action)];

const PEOPLE: [&str; 2] = ["ann", "ben"];
const PRESS: Action = Action::Pulse(1.0);
const OPEN: u64 = 90;
const CLOSES: u64 = 390;
const SHUT: u64 = 480;
/// Degrees. In its first step it turns by about 0.03.
const ANGLE: f64 = 0.01;
/// Metres.
const PLACE: f64 = 0.001;

fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scene/gate.game.ron")
}

fn object(run: &Run, name: &str) -> Pose {
    run.sim().frame().object(Name::made(name)).unwrap().value
}

/// Degrees round the axis of the hinge.
fn angle(run: &Run) -> f64 {
    object(run, "gate").rotation.to_scaled_axis().y.to_degrees()
}

fn is_at(run: &Run, degrees: f64) -> bool {
    (angle(run) - degrees).abs() < ANGLE
}

/// How far each of them is from the lever, measured level.
fn distances(run: &Run) -> [f64; 2] {
    let lever = object(run, "lever").position;
    PEOPLE.map(|name| {
        let who = run.sim().frame().characters.iter().find(|who| who.name == name).unwrap();
        let way = who.value.position - lever;
        way.x.hypot(way.z)
    })
}

/// How often each of them has opened it.
fn openings(run: &Run) -> [u32; 2] {
    PEOPLE.map(|name| run.rules().openings(Name::made(name)))
}

/// Both walk straight to the lever until they are this near, and stand still. Ann comes from +z and Ben from +x.
fn walk(run: &mut Run, near: [f64; 2]) {
    let (mut still, mut steps) = (0, 0);
    while still < 30 {
        let (step, far) = (run.sim().tick(), distances(run));
        let ways = [[0.0, 1.0], [-1.0, 0.0]];
        let commands = [0, 1].map(|player| Command {
            walk: if far[player] > near[player] { ways[player] } else { [0.0; 2] },
            ..Command::idle(step, PlayerId(player as u32))
        });
        still = if commands.iter().all(|command| command.walk == [0.0; 2]) { still + 1 } else { 0 };
        run.command(&commands).unwrap();
        run.step().unwrap();
        steps += 1;
        assert!(steps < 600 && run.told().is_empty(), "{far:?}");
    }
}

/// A run with both in reach, but so far off that it would be too far if it weren't measured level: the lever's middle is
/// 0.5 m above their feet.
fn ready(file: &Path) -> Run {
    let mut run = Run::load(file).unwrap();
    walk(&mut run, [0.95; 2]);
    let far = distances(&run);
    assert!(far.iter().all(|far| (0.88..0.99).contains(far)), "{far:?}");
    run
}

/// What is wanted in this step of a script.
fn commands(step: u64, start: u64, key: &str, presses: Presses) -> [Command; 2] {
    [0, 1].map(|player| {
        let mut command = Command::idle(step, PlayerId(player as u32));
        let pressed = presses.iter().find(|(at, who, _)| start + at == step && *who == player);
        command.actions.extend(pressed.map(|(.., how)| (key.to_owned(), *how)));
        command
    })
}

/// Plays a script that began in step `start` until it is `until` steps old. Gives what was told, and how old it was then.
fn play(run: &mut Run, key: &str, start: u64, until: u64, presses: Presses) -> Vec<(u64, String)> {
    let mut all = Vec::new();
    while run.sim().tick() < start + until {
        let (step, place) = (run.sim().tick(), object(run, "gate").position);
        run.command(&commands(step, start, key, presses)).unwrap();
        run.step().unwrap();
        for told in run.told() {
            assert!(told.player.is_none(), "{told:?}");
            assert!(told.place.unwrap().distance(place) < PLACE, "{told:?}, and the gate is at {place}");
            all.push((step - start, told.text.clone()));
        }
    }
    all
}

fn told(list: &[(u64, &str)]) -> Vec<(u64, String)> {
    list.iter().map(|(step, text)| (*step, (*text).to_owned())).collect()
}

#[test]
fn one_press_opens_it_and_it_closes_by_itself() {
    let mut run = ready(&file());
    let start = run.sim().tick();
    let (shut, open) = (DVec3::new(0.0, 1.0, -4.0), DVec3::new(-1.2, 1.0, -5.2));
    let mut all = Vec::new();
    // At both halves it has turned half the way, for it starts as gently as it ends.
    let angles = [(0, 0.0), (OPEN / 2, 45.0), (OPEN, 90.0), (240, 90.0), (CLOSES, 90.0), (435, 45.0), (SHUT, 0.0)];
    for (age, degrees) in angles {
        all.extend(play(&mut run, "use", start, age, &[(0, 0, PRESS)]));
        assert!(is_at(&run, degrees), "{} instead of {degrees} after {age} steps", angle(&run));
        let place = object(&run, "gate").position;
        assert!(degrees != 0.0 || place.distance(shut) < PLACE, "{place}");
        assert!(degrees != 90.0 || place.distance(open) < PLACE, "{place}");
        // Each movement begins in just that step.
        if [0, CLOSES].contains(&age) {
            all.extend(play(&mut run, "use", start, age + 1, &[(0, 0, PRESS)]));
            assert!(!is_at(&run, degrees), "it stands still in step {age}");
        }
    }
    all.extend(play(&mut run, "use", start, SHUT + 100, &[]));
    assert!(is_at(&run, 0.0));
    assert_eq!(all, told(&[(0, "opens"), (CLOSES, "closes")]));
    assert_eq!((openings(&run), run.misses()), ([1, 0], 0));
}

#[test]
fn only_a_single_press_in_reach_counts() {
    let mut run = Run::load(&file()).unwrap();
    assert_eq!(openings(&run), [0, 0]);
    // Ann is 4 m away and Ben 3.5 m, then both only a little too far.
    for near in [4.5, 1.08] {
        walk(&mut run, [near; 2]);
        let (start, far) = (run.sim().tick(), distances(&run));
        assert!(far.iter().all(|far| *far > 1.01 && *far < near), "{far:?}");
        assert!(play(&mut run, "use", start, 20, &[(3, 0, PRESS), (5, 0, PRESS), (5, 1, PRESS)]).is_empty());
    }
    // In reach, but held, or another key.
    walk(&mut run, [0.95; 2]);
    let start = run.sim().tick();
    let held: Vec<_> = (0..60).map(|step| (step, (step / 30) as usize, Action::Hold(1.0))).collect();
    assert!(play(&mut run, "use", start, 70, &held).is_empty());
    assert!(play(&mut run, "jump", start, 80, &[(75, 0, PRESS)]).is_empty());
    assert!(is_at(&run, 0.0));
    assert_eq!((openings(&run), run.misses()), ([0, 0], 0));
}

#[test]
fn whoever_is_in_reach_counts_if_both_press() {
    let mut run = Run::load(&file()).unwrap();
    walk(&mut run, [2.0, 0.95]);
    let start = run.sim().tick();
    let all = play(&mut run, "use", start, 10, &[(0, 0, PRESS), (0, 1, PRESS)]);
    assert_eq!((all, openings(&run)), (told(&[(0, "opens")]), [0, 1]));
}

/// Both press at once, then somebody presses in every phase, also in the last step before it is shut. Ben opens it in the
/// first step in which he can, and Ann some time after it is shut again.
const BUSY: Presses = &[
    (0, 0, PRESS),
    (0, 1, PRESS),
    (1, 1, PRESS),
    (45, 0, PRESS),
    (OPEN, 1, PRESS),
    (200, 0, PRESS),
    (200, 1, PRESS),
    (CLOSES, 0, PRESS),
    (435, 1, PRESS),
    (SHUT - 1, 0, PRESS),
    (SHUT, 1, PRESS),
    (SHUT + 300, 0, PRESS),
    (1000, 0, PRESS),
];
const BUSY_END: u64 = 1500;

#[test]
fn a_press_while_it_is_open_or_moves_does_nothing() {
    let mut run = ready(&file());
    let start = run.sim().tick();
    let mut all = play(&mut run, "use", start, SHUT, BUSY);
    assert!(is_at(&run, 0.0) && openings(&run) == [1, 0], "{} {:?}", angle(&run), openings(&run));
    all.extend(play(&mut run, "use", start, SHUT + OPEN, BUSY));
    assert!(is_at(&run, 90.0) && openings(&run) == [1, 1], "{} {:?}", angle(&run), openings(&run));
    all.extend(play(&mut run, "use", start, BUSY_END, BUSY));
    let wanted =
        [(0, "opens"), (CLOSES, "closes"), (SHUT, "opens"), (870, "closes"), (1000, "opens"), (1390, "closes")];
    assert_eq!(all, told(&wanted));
    assert!(is_at(&run, 0.0));
    assert_eq!((openings(&run), run.misses()), ([2, 1], 0));
}

#[test]
fn it_goes_on_from_a_save_and_plays_without_the_rules() {
    let mut run = ready(&file());
    let start = run.sim().tick();
    // From the very start, so a second run walks there too.
    let mut recorded = Run::load(&file()).unwrap();
    recorded.record_to(recorded.new_recording("gate").unwrap()).unwrap();
    walk(&mut recorded, [0.95; 2]);
    assert_eq!(recorded.sim().tick(), start);
    play(&mut recorded, "use", start, BUSY_END, BUSY);
    let end = |run: &Run| (run.sim().fingerprint().unwrap(), openings(run), run.rules().save().unwrap(), run.misses());
    let wanted = end(&recorded);

    // Shut, opening, open, closing and shut again, and around each change.
    for age in [0, 1, 45, 89, OPEN, 91, 240, CLOSES - 1, CLOSES, CLOSES + 1, 435, SHUT - 1, SHUT, 700, 990] {
        play(&mut run, "use", start, age, BUSY);
        // Once before the commands for this step are given, and once with them.
        let early = run.save().unwrap();
        run.command(&commands(start + age, start, "use", BUSY)).unwrap();
        for save in [early, run.save().unwrap()] {
            let (mut copy, exact) = Run::resume(&file(), &save).unwrap();
            assert!(exact && openings(&copy) == openings(&run));
            play(&mut copy, "use", start, BUSY_END, BUSY);
            assert_eq!(end(&copy), wanted, "saved after {age} steps");
        }
    }

    let recording = Recording::from_ron(&recorded.recording().unwrap().to_ron().unwrap()).unwrap();
    // Three times open and three times shut, and nothing else.
    assert_eq!(recording.order_count(), 6);
    let mut plain = Sim::load(&file().with_file_name("gate.scenario.ron")).unwrap();
    replay(&mut plain, &recording).unwrap();
    assert_eq!(plain.fingerprint().unwrap(), wanted.0);
}

/// The game with other texts in its file, in a temporary folder.
fn changed(test: &str, changes: &[(&str, &str)], check: impl FnOnce(&Path)) {
    let folder = std::env::temp_dir().join(format!("sandbox-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(file().with_file_name("gate.scenario.ron"), folder.join("gate.scenario.ron")).unwrap();
    let mut text = std::fs::read_to_string(file()).unwrap();
    for (old, new) in changes {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        text = text.replace(old, new);
    }
    let game = folder.join("gate.game.ron");
    std::fs::write(&game, text).unwrap();
    check(&game);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_name_that_is_not_in_the_scene_is_refused() {
    changed("unchanged", &[], |file| assert!(Gate::load(file).is_ok()));
    for (old, new, wrong) in [
        ("lever: \"lever\"", "lever: \"levre\"", "levre"),
        ("gate: \"gate\"", "gate: \"gaet\"", "gaet"),
        ("\"ann\"", "\"nan\"", "nan"),
        ("\"ben\"", "\"bne\"", "bne"),
    ] {
        changed(wrong, &[(old, new)], |file| {
            let why = Gate::load(file).err().expect("this has to be refused");
            assert!(why.contains(&format!("`{wrong}`")) || why.contains(&format!("{wrong:?}")), "{why}");
        });
    }
}

#[test]
fn a_gate_that_can_not_swing_is_refused() {
    for (number, (old, new, wrong)) in [
        ("gate: \"gate\"", "gate: \"lever\"", "`lever` has to be `Kinematic`"),
        ("axis: (0.0, 1.0, 0.0)", "axis: (0.0, 0.0, 0.0)", "`axis` needs a length"),
        ("opens: 90.0", "opens: NaN", "`opens`"),
        ("hinge: (-1.2,", "hinge: (inf,", "`hinge`"),
    ]
    .into_iter()
    .enumerate()
    {
        changed(&format!("no-swing-{number}"), &[(old, new)], |file| {
            let why = Gate::load(file).err().expect("this has to be refused");
            assert!(why.contains(wrong) && why.contains("gate.game.ron"), "{why}");
        });
    }
}

#[test]
fn the_numbers_come_from_the_file() {
    // 0.51 s are 30.6 steps, so 31. With the second that it stays it begins to close after 90.6, so 91.
    let changes = [("opens: 90.0", "opens: -60.0"), ("takes: 1.5", "takes: 0.51"), ("stays: 5.0", "stays: 1.0")];
    let more = [("press: \"use\"", "press: \"pull\""), ("reach: 1.0", "reach: 2.5")];
    changed("numbers", &[&changes[..], &more].concat(), |file| {
        let mut run = Run::load(file).unwrap();
        walk(&mut run, [2.3; 2]);
        let start = run.sim().tick();
        let mut all = Vec::new();
        for (age, degrees) in [(0, 0.0), (31, -60.0), (91, -60.0), (122, 0.0)] {
            all.extend(play(&mut run, "pull", start, age, &[(0, 1, PRESS)]));
            assert!(is_at(&run, degrees), "{} instead of {degrees} after {age} steps", angle(&run));
        }
        assert_eq!((all, openings(&run)), (told(&[(0, "opens"), (91, "closes")]), [0, 1]));
    });
}
