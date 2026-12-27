//! What the physics lane found missing when it reviewed this crate.

use eng_input::*;
use std::collections::BTreeMap;

const KEYS: Device = Device::KeyboardMouse(0);
const MAPPING: &str = r#"(version: 1, bindings: [(
    player: 0, device: KeyboardMouse(0),
    height: Some((buttons: ["KeyC"], crouched: 1.1, toggle: true)),
    climb: Some((binding: (positive: ["KeyW"], negative: ["KeyS"]), speed: 1.5, let_go: ["KeyX"])),
)])"#;

fn mapper() -> Mapper {
    Mapper::new(Mapping::from_ron(MAPPING).unwrap())
}
fn press(keys: &[&str], look_delta: [f64; 2]) -> BTreeMap<Device, DeviceInput> {
    let buttons = keys.iter().map(|k| k.to_string()).collect();
    BTreeMap::from([(KEYS, DeviceInput { buttons, look_delta, ..DeviceInput::default() })])
}

#[test]
fn people_can_hold_still_on_a_ladder() {
    let mut mapper = mapper();
    let cases: [(&[&str], Option<f64>); 8] = [
        (&["KeyW"], Some(1.5)),
        (&[], Some(0.0)),
        (&["KeyW", "KeyS"], Some(0.0)),
        (&["KeyS"], Some(-1.5)),
        (&["KeyS", "KeyX"], None),
        // Still falling with the key held, until it has been up once.
        (&["KeyS"], None),
        (&[], Some(0.0)),
        (&["KeyS"], Some(-1.5)),
    ];
    for (step, (keys, climb)) in cases.into_iter().enumerate() {
        assert_eq!(mapper.sample(step as u64, &press(keys, [0.0; 2]))[0].climb, climb, "{step}: {keys:?}");
    }
    for bad in ["speed: 0.0", "speed: -1.0", "speed: inf"] {
        assert!(Mapping::from_ron(&MAPPING.replace("speed: 1.5", bad)).is_err(), "{bad}");
    }
}

#[test]
fn a_recording_knows_how_long_it_is() {
    let two = || vec!["ann".to_owned(), "ben".to_owned()];
    let mut live = Recording::new(DEFAULT_DT, "land", "hash", two()).unwrap();
    for step in 0..600 {
        for player in 0..2 {
            let walk = if step < 10 { [0.0, 1.0] } else { [0.0; 2] };
            live.record(&Command { walk, ..Command::idle(step, PlayerId(player)) }).unwrap();
        }
    }
    let text = live.to_ron().unwrap();
    let mut read = Recording::from_ron(&text).unwrap();
    assert_eq!((live.steps(), read.steps(), live == read), (600, 600, true));
    let mut player = read.player(0);
    let mut played = 0;
    while !player.is_over() {
        player.next_step();
        played += 1;
    }
    assert_eq!(played, 600);
    for recording in [&mut live, &mut read] {
        assert!(recording.record(&Command::idle(20, PlayerId(0))).is_err(), "step 20 a second time");
        recording.record(&Command::idle(600, PlayerId(1))).unwrap();
        assert!(recording.record(&Command::idle(600, PlayerId(0))).is_err(), "out of order");
        assert!(recording.record(&Command::idle(u64::MAX, PlayerId(0))).is_err());
    }
    for endless in [MAX_STEPS + 1, u64::MAX] {
        let error = Recording::from_ron(&text.replace("steps: 600", &format!("steps: {endless}"))).unwrap_err();
        assert!(error.message.contains("steps") && error.line > Some(7), "{error}");
    }
    assert!(Recording::from_ron(&text.replace("steps: 600", &format!("steps: {MAX_STEPS}"))).is_ok());
    let error = Recording::from_ron(&text.replace("steps: 600", "steps: 10")).unwrap_err();
    assert!(error.message.contains("steps") && error.line > Some(7), "{error}");
}

/// 3.2 hours in which both views change in every step.
#[test]
fn whatever_was_written_can_be_read() {
    let mut recording = Recording::new(DEFAULT_DT, "land", "hash", vec!["ann".into(), "ben".into()]).unwrap();
    for step in 0..691_200u64 {
        for player in 0..2 {
            let mut command = Command::idle(step, PlayerId(player));
            let turned = step as f64 * 0.013_7 + f64::from(player);
            command.look = Look { yaw: libm::sin(turned) * 3.0, pitch: libm::cos(turned) };
            recording.record(&command).unwrap();
        }
    }
    let text = recording.to_ron().unwrap();
    assert!(text.len() > 64 * 1024 * 1024, "{}", text.len());
    assert!(Recording::from_ron(&text).unwrap() == recording);
}

#[test]
fn bad_commands_cannot_fill_the_memory() {
    let mut queue = CommandQueue::new([PlayerId(0)], 0, 8);
    for _ in 0..10_000 {
        assert!(!queue.push(Command::idle(999, PlayerId(0))).unwrap());
    }
    assert_eq!(queue.unkept(), 10_000 - MAX_NOTICES as u64);
    assert_eq!((queue.drain_anomalies().len(), queue.unkept()), (MAX_NOTICES, 0));
}

#[test]
fn a_saved_game_can_go_on() {
    // Mid-crouch, the key still down, looking somewhere.
    let mut mapper = mapper();
    mapper.sample(0, &press(&["KeyC", "KeyX"], [100.0, 50.0]));
    let text = ron::to_string(mapper.state()).unwrap();
    let mut other = Mapper::new(Mapping::from_ron(MAPPING).unwrap());
    other.restore(ron::from_str(&text).unwrap()).unwrap();
    for (step, keys) in [&["KeyC", "KeyW"][..], &[], &["KeyC"]].into_iter().enumerate() {
        let input = press(keys, [3.0, -7.0]);
        let (a, b) = (mapper.sample(step as u64, &input), other.sample(step as u64, &input));
        assert!(a[0].bits_eq(&b[0]), "{a:?} {b:?}");
    }
    assert!(other.restore(ron::from_str(&text.replacen("yaw:-0.2", "yaw:inf", 1)).unwrap()).is_err());

    let mut queue = CommandQueue::new([PlayerId(0), PlayerId(1)], 0, 8);
    let walking = Command { walk: [0.0, 1.0], ..Command::idle(0, PlayerId(0)) };
    queue.push(walking).unwrap();
    queue.push(Command { jump: true, ..Command::idle(3, PlayerId(1)) }).unwrap();
    queue.take_step();
    let text = ron::to_string(&queue).unwrap();
    let mut other: CommandQueue = ron::from_str(&text).unwrap();
    assert_eq!(queue, other);
    for _ in 0..5 {
        assert_eq!(queue.take_step(), other.take_step());
    }
    for (from, to) in [("step:3", "step:4"), ("(3,1)", "(3,7)"), ("walk:(0.0,1.0)", "walk:(0.0,2.0)")] {
        assert!(text.contains(from), "{text}");
        assert!(ron::from_str::<CommandQueue>(&text.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn new_keys_keep_the_view() {
    let mut mapper = mapper();
    // Right turns clockwise, up looks up.
    let before = mapper.sample(0, &press(&[], [100.0, 50.0]))[0].look;
    assert!(before.yaw < 0.0 && before.pitch > 0.0, "{before:?}");
    mapper.rebind(Mapping::from_ron(&MAPPING.replace("KeyW", "ArrowUp")).unwrap());
    let after = &mapper.sample(1, &press(&["ArrowUp"], [0.0; 2]))[0];
    assert_eq!((after.look, after.climb), (before, Some(1.5)));
}
