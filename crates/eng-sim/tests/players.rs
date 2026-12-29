//! Two players in the real simulation, live and from a recording. Gate 2 of `docs/specs/SPEC-M3-any-game.md`.

use eng_core::*;
use eng_input::{Command, Look, PlayerId, Recording};
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

const STEPS: u64 = 1200;

fn at(x: f64, y: f64, z: f64) -> Pose {
    Pose { position: DVec3::new(x, y, z), rotation: DQuat::IDENTITY }
}

/// The land scene with a tower that has a ladder, for ann, and a round trip on a heavy, turning platform, for ben.
fn scene(name: &str) -> PathBuf {
    let land = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/land.scenario.ron");
    let mut scene = Scenario::load(&land).unwrap();
    let mut add = |name: &str, half: Vec3, pose: Pose, body: BodyDesc| {
        let body = BodyDesc { shape: Shape::Box { half }, pose, ..body };
        let object = Object { name: name.into(), body, ..scene.objects[0].clone() };
        scene.objects.push(object);
        scene.objects.len() - 1
    };
    let field = Scenario::load(&land).unwrap().objects[0].body.clone();
    let tower = add("tower", Vec3::new(1.0, 1.5, 1.0), at(-20.0, 1.5, -2.0), field.clone());
    let motion = Motion { linear: DVec3::ZERO, angular: DVec3::Y * 0.3 };
    let heavy =
        BodyDesc { kind: BodyKind::Dynamic, layer: Layer::Hull, motion, mass: 200_000.0, friction: 0.0, ..field };
    add("platform", Vec3::new(8.0, 0.5, 8.0), at(20.0, 0.5, 0.0), heavy);
    let (bottom, top) = (DVec3::new(0.0, -1.5, 1.0), DVec3::new(0.0, 1.5, 1.0));
    scene.objects[tower].ladders.push(LadderDesc { bottom, top, facing: DVec3::Z, width: 0.6 });
    let walker = scene.characters[0].clone();
    for (name, position) in [("ann", DVec3::new(-20.0, 0.05, 1.0)), ("ben", DVec3::new(20.0, 1.05, 4.0))] {
        let value = CharacterDesc { position, ..walker.value };
        scene.characters.push(Person { name: name.into(), value, speed: 2.0, ..walker.clone() });
    }
    let path = std::env::temp_dir().join(format!("players-{name}-{}.scenario.ron", std::process::id()));
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    path
}

fn names() -> Vec<String> {
    vec!["ann".into(), "ben".into()]
}

/// ann climbs, rests, goes on, looks around and crouches. ben wanders over the platform, jumping.
fn script(step: u64) -> [Command; 2] {
    let time = step as f64 * DT;
    let ann = Command {
        walk: if !(290..=700).contains(&step) { [0.0, 1.0] } else { [0.0; 2] },
        climb: Some(match step {
            100..160 => 0.0,
            0..330 => 1.0,
            _ => 0.0,
        }),
        look: Look { yaw: if step > 400 { time * 0.7 } else { 0.0 }, pitch: 0.1 },
        height: (400..600).contains(&step).then_some(1.1),
        ..Command::idle(step, PlayerId(0))
    };
    let ben = Command {
        walk: [0.3, 0.6],
        look: Look { yaw: time, pitch: -0.2 },
        jump: step % 250 == 249,
        ..Command::idle(step, PlayerId(1))
    };
    [ann, ben]
}

#[test]
fn gate_2_a_recorded_session_replays_to_the_same_fingerprint_twice() {
    let path = scene("gate");
    let mut live = Sim::load(&path).unwrap();
    live.set_players(&names()).unwrap();
    let mut recording = Recording::new(DT, "players", live.scenario_hash(), names()).unwrap();
    let mut recorder = Recorder::new(&live);
    let person = |sim: &Sim, who: usize| sim.physics().character(sim.characters()[who]).unwrap();
    for step in 0..STEPS {
        for command in &script(step) {
            recording.record(command).unwrap();
        }
        live.command(&script(step)).unwrap();
        live.step().unwrap();
        recorder.observe(&live).unwrap();
        match step {
            150 => assert!(person(&live, 1).ladder.is_some() && person(&live, 1).velocity.length() < 1e-6),
            380 => assert!((person(&live, 1).position.y - 3.0).abs() < 0.01, "{}", person(&live, 1).position),
            590 => assert!(person(&live, 1).height < 1.2),
            _ => {}
        }
    }
    let fingerprint = recorder.report(&live).unwrap().fingerprint;
    recording.set_fingerprint(Some(fingerprint.clone()));
    let read = Recording::from_ron(&recording.to_ron().unwrap()).unwrap();
    for _ in 0..2 {
        let (report, _) = replay(&mut Sim::load(&path).unwrap(), &read).unwrap();
        assert_eq!((report.ticks, &report.fingerprint), (STEPS, &fingerprint));
    }

    // It notices when it isn't the same.
    let mut other = read.clone();
    other.set_fingerprint(Some("0".into()));
    assert!(replay(&mut Sim::load(&path).unwrap(), &other).unwrap_err().to_string().contains("ended with"));
    let mut late = Sim::load(&path).unwrap();
    late.step().unwrap();
    assert!(replay(&mut late, &read).unwrap_err().to_string().contains("begun"));
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("speed:2", "speed:3")).unwrap();
    assert!(replay(&mut Sim::load(&path).unwrap(), &read).unwrap_err().to_string().contains("changed"));
    std::fs::remove_file(path).unwrap();
}

/// Plays `commands` live, giving none in the steps without one, and then from the recording.
fn live_and_replayed(path: &Path, names: Vec<String>, commands: &[Command], steps: u64) {
    let mut live = Sim::load(path).unwrap();
    live.set_players(&names).unwrap();
    let mut recording = Recording::new(DT, "gaps", live.scenario_hash(), names).unwrap();
    let mut recorder = Recorder::new(&live);
    for step in 0..steps {
        for command in commands.iter().filter(|c| c.step == step) {
            recording.record(command).unwrap();
            live.command(std::slice::from_ref(command)).unwrap();
        }
        live.step().unwrap();
        recorder.observe(&live).unwrap();
    }
    recording.end(live.tick()).unwrap();
    recording.set_fingerprint(Some(recorder.report(&live).unwrap().fingerprint));
    let read = Recording::from_ron(&recording.to_ron().unwrap()).unwrap();
    assert_eq!(replay(&mut Sim::load(path).unwrap(), &read).unwrap().0.ticks, steps);
}

/// The Sim lane found that both of these ended differently.
#[test]
fn steps_without_a_command_replay_the_same() {
    let path = scene("gaps");
    let walk = |step| Command { walk: [0.0, 1.0], jump: step == 0, ..Command::idle(step, PlayerId(0)) };
    // ben, on the platform that turns, says nothing for 10 s.
    live_and_replayed(&path, vec!["ben".into()], &[walk(0), walk(599)], 600);
    // The scenario tells this one to walk after 1 s, but the player only comes after 5 s.
    live_and_replayed(&path, vec!["walker".into()], &[walk(300), walk(500)], 501);
    // Nobody says anything at the end, or at all.
    live_and_replayed(&path, vec!["ben".into()], &[walk(0)], 100);
    live_and_replayed(&path, vec!["ben".into()], &[], 60);
    std::fs::remove_file(path).unwrap();
}

/// Looking and walking ahead on something that turns means ahead on it, also in the air.
#[test]
fn ahead_turns_along_with_the_ground() {
    let path = scene("ahead");
    let mut sim = Sim::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    sim.set_players(&["ben".into()]).unwrap();
    let platform = sim.bodies()[4];
    let place = |sim: &Sim| {
        let feet = sim.physics().character(sim.characters()[2]).unwrap().position;
        sim.physics().body(platform).unwrap().pose.point_to_local(feet)
    };
    (0..60).for_each(|_| sim.step().unwrap());
    let from = place(&sim);
    for step in 60..260 {
        let jump = step == 120;
        sim.command(&[Command { walk: [0.0, 1.0], jump, ..Command::idle(step, PlayerId(0)) }]).unwrap();
        sim.step().unwrap();
    }
    let gone = place(&sim) - from;
    let turned = sim.physics().body(platform).unwrap().pose.rotation;
    assert!(turned.angle_between(DQuat::IDENTITY) > 0.8, "the platform hardly turned: {turned}");
    assert!(gone.z < -6.0 && gone.x.abs() < 0.3, "{gone}");
    assert!(sim.ahead(PlayerId(0)).unwrap().angle_between(turned) < 0.01);
    assert!(sim.ahead(PlayerId(1)).is_none());
}

/// On a platform that turns by 17 degrees a second, also when jumping.
#[test]
fn the_view_never_jumps() {
    let path = scene("view");
    let mut sim = Sim::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    sim.set_players(&["ben".into()]).unwrap();
    let (mut last, mut in_the_air) = (sim.ahead(PlayerId(0)).unwrap(), 0);
    for step in 0..600 {
        sim.command(&[Command { jump: step % 100 == 50, ..Command::idle(step, PlayerId(0)) }]).unwrap();
        sim.step().unwrap();
        let ahead = sim.ahead(PlayerId(0)).unwrap();
        let turned = ahead.angle_between(last);
        assert!(turned < 1.2 * 0.3 * DT, "{} degrees in step {step}", turned.to_degrees());
        last = ahead;
        in_the_air += u32::from(!sim.physics().character(sim.characters()[2]).unwrap().grounded);
    }
    assert!(in_the_air > 100, "{in_the_air}");
}

#[test]
fn a_leap_off_a_ladder_with_the_climbing_key_down() {
    let path = scene("leap");
    let mut sim = Sim::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    sim.set_players(&names()).unwrap();
    let mut on = Vec::new();
    for step in 0..400 {
        let climb = Some(if step == 300 { 0.0 } else { 1.0 });
        sim.command(&[Command { walk: [0.0, 1.0], climb, jump: step == 120, ..Command::idle(step, PlayerId(0)) }])
            .unwrap();
        sim.step().unwrap();
        on.push(sim.physics().character(sim.characters()[1]).unwrap().ladder.is_some());
    }
    assert!(on[119] && !on[120..=300].contains(&true), "took hold again at once");
    assert!(on[399], "never took hold again");
}

#[test]
fn wrong_commands_and_players_are_refused() {
    let path = scene("wrong");
    let mut sim = Sim::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(sim.set_players(&["nobody".into()]).is_err());
    assert!(sim.set_players(&["ann".into(), "ann".into()]).is_err());
    sim.set_players(&names()).unwrap();
    let fine = Command::idle(0, PlayerId(0));
    let cases = [
        Command { step: 1, ..fine.clone() },
        Command { player: PlayerId(2), ..fine.clone() },
        Command { walk: [2.0, 0.0], ..fine.clone() },
        Command { look: Look { yaw: f64::NAN, pitch: 0.0 }, ..fine.clone() },
    ];
    for wrong in cases {
        assert!(sim.command(&[fine.clone(), wrong.clone()]).is_err(), "{wrong:?}");
    }
    sim.command(&[fine]).unwrap();
    sim.step().unwrap();
    assert!(sim.set_players(&names()).is_err(), "too late");
}
