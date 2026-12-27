use eng_input::{
    Action, Anomaly, Command, CommandQueue, DEFAULT_DT, Device, DeviceInput, Look, Mapper, Mapping, PlayerId,
};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI};

const SAMPLE_MAPPING: &str = r#"(
    version: 1,
    dt: 0.016666666666666666,
    bindings: [
        (
            player: 0,
            device: KeyboardMouse(0),
            walk_right: (positive: ["KeyD", "ArrowRight"], negative: ["KeyA", "ArrowLeft"]),
            walk_ahead: (positive: ["KeyW", "ArrowUp"], negative: ["KeyS", "ArrowDown"]),
            look: (pointer_sensitivity: 0.01, invert_pitch: true),
            jump: ["Space"],
            height: Some((buttons: ["ControlLeft", "KeyC"], crouched: 1.2, toggle: true)),
            climb: Some((binding: (positive: ["KeyW"], negative: ["KeyS"]), speed: 1.0)),
            actions: {
                "fire": (buttons: ["MouseLeft", "KeyF"], pulse: false),
                "use": (buttons: ["KeyE", "Enter"], pulse: true),
            },
        ),
        (
            player: 1,
            device: Gamepad(0),
            walk_right: (axes: ["LeftStickX"], dead_zone: 0.2),
            walk_ahead: (axes: ["LeftStickY"], dead_zone: 0.2, invert: true),
            look: (yaw_axes: ["RightStickX"], pitch_axes: ["RightStickY"], dead_zone: 0.15, stick_speed: 3.0),
            jump: ["ButtonSouth"],
            actions: {
                "fire": (axes: ["RightTrigger"], dead_zone: 0.1, pulse: false),
            },
        ),
    ],
)
"#;

#[test]
fn mapping_round_trip_and_device_behavior() {
    let mapping = Mapping::from_ron(SAMPLE_MAPPING).expect("parse mapping");
    let first = mapping.to_ron().expect("serialize");
    let parsed = Mapping::from_ron(&first).expect("reparse");
    let second = parsed.to_ron().expect("reserialize");
    assert_eq!(first.as_bytes(), second.as_bytes());

    let mut mapper = Mapper::new(parsed);
    let mut devices = BTreeMap::new();

    // Step 0: Player 0 holds W + D (diagonal -> unit length), presses Space/E/C/F, moves mouse right+up.
    // Player 1 stays inside dead zone.
    devices.insert(
        Device::KeyboardMouse(0),
        DeviceInput {
            buttons: ["KeyW", "ArrowRight", "Space", "KeyE", "KeyC", "KeyF"].into_iter().map(String::from).collect(),
            axes: BTreeMap::new(),
            look: None,
            look_delta: [10.0, 5.0],
        },
    );
    devices.insert(
        Device::Gamepad(0),
        DeviceInput {
            buttons: BTreeSet::new(),
            axes: [("LeftStickX", 0.19), ("LeftStickY", -0.2), ("RightStickX", 0.1), ("RightTrigger", 0.05)]
                .into_iter()
                .map(|(k, v)| (k.into(), v))
                .collect(),
            look: None,
            look_delta: [0.0, 0.0],
        },
    );

    let s0 = mapper.sample(0, &devices);
    assert_eq!(s0.len(), 2);
    let len0 = libm::hypot(s0[0].walk[0], s0[0].walk[1]);
    assert!((len0 - 1.0).abs() < 1e-12, "diagonal walk must normalize to 1.0, got {len0}");
    assert!((s0[0].look.yaw - (-0.1)).abs() < 1e-12); // right turns -yaw
    assert!((s0[0].look.pitch - (-0.05)).abs() < 1e-12); // invert_pitch flips +up to -pitch
    assert!(s0[0].jump);
    assert_eq!(s0[0].height, Some(1.2));
    assert_eq!(s0[0].climb, Some(1.0));
    assert_eq!(s0[0].action("fire"), Some(Action::Hold(1.0)));
    assert_eq!(s0[0].action("use"), Some(Action::Pulse(1.0)));
    assert_eq!(s0[1].walk, [0.0, 0.0], "inside dead zone must be 0");
    assert_eq!(s0[1].look, Look::default());
    assert_eq!(s0[1].action("fire"), None);

    // Step 1: Player 0 keeps holding same keys -> jump and pulse `use` do NOT re-fire; toggle crouch stays on.
    // Player 1 pushes sticks outside dead zone (LeftStickY inverted) and presses trigger.
    devices.get_mut(&Device::KeyboardMouse(0)).unwrap().look_delta = [0.0, 0.0];
    devices.insert(
        Device::Gamepad(0),
        DeviceInput {
            buttons: BTreeSet::new(),
            axes: [("LeftStickX", 0.6), ("LeftStickY", -1.0), ("RightStickX", -1.0), ("RightTrigger", 0.55)]
                .into_iter()
                .map(|(k, v)| (k.into(), v))
                .collect(),
            look: None,
            look_delta: [0.0, 0.0],
        },
    );
    let s1 = mapper.sample(1, &devices);
    assert!(!s1[0].jump, "jump must be a one-step pulse");
    assert_eq!(s1[0].action("use"), None, "pulse action must not repeat while held");
    assert_eq!(s1[0].action("fire"), Some(Action::Hold(1.0)));
    assert_eq!(s1[0].height, Some(1.2));
    // LeftStickX: (0.6 - 0.2) / 0.8 = 0.5; LeftStickY: -1.0 rescaled -> -1.0, inverted -> +1.0.
    // Normalized diagonal length <= 1.0:
    let expected_x = 0.5 / libm::hypot(0.5, 1.0);
    let expected_y = 1.0 / libm::hypot(0.5, 1.0);
    assert!((s1[1].walk[0] - expected_x).abs() < 1e-12);
    assert!((s1[1].walk[1] - expected_y).abs() < 1e-12);
    assert!((s1[1].look.yaw - 3.0 * DEFAULT_DT).abs() < 1e-12); // stick left turns +yaw
    assert!(matches!(s1[1].action("fire"), Some(Action::Hold(v)) if (v - 0.5).abs() < 1e-12));

    // Step 2: absolute look clamps pitch and wraps yaw; missing device yields idle.
    let mut only_p0 = BTreeMap::new();
    only_p0.insert(
        Device::KeyboardMouse(0),
        DeviceInput { look: Some(Look { yaw: 3.5 * PI, pitch: 5.0 }), ..DeviceInput::default() },
    );
    let s2 = mapper.sample(2, &only_p0);
    assert!((s2[0].look.yaw - (-0.5 * PI)).abs() < 1e-12);
    assert!((s2[0].look.pitch - FRAC_PI_2).abs() < 1e-12);
    assert_eq!(s2[0].height, Some(1.2)); // toggle crouch stayed on after key release
    assert_eq!(s2[1].walk, [0.0, 0.0]);
    assert_eq!(s2[1].action("fire"), None);
}

#[test]
fn walk_world_matches_right_handed_minus_z_forward() {
    let ahead = Command { walk: [0.0, 1.0], look: Look { yaw: 0.0, pitch: 0.0 }, ..Command::idle(0, PlayerId(0)) };
    let v = ahead.walk_world(4.0);
    assert!((v[0]).abs() < 1e-12 && (v[1]).abs() < 1e-12 && (v[2] + 4.0).abs() < 1e-12);

    let right = Command { walk: [1.0, 0.0], look: Look { yaw: 0.0, pitch: 0.0 }, ..Command::idle(0, PlayerId(0)) };
    let v = right.walk_world(4.0);
    assert!((v[0] - 4.0).abs() < 1e-12 && v[2].abs() < 1e-12);

    // Turning +PI/2 (CCW from above = left): ahead becomes -X, right becomes -Z.
    let ahead_left =
        Command { walk: [0.0, 1.0], look: Look { yaw: FRAC_PI_2, pitch: 0.0 }, ..Command::idle(0, PlayerId(0)) };
    let v = ahead_left.walk_world(3.0);
    assert!((v[0] + 3.0).abs() < 1e-12 && v[2].abs() < 1e-12);

    let right_left =
        Command { walk: [1.0, 0.0], look: Look { yaw: FRAC_PI_2, pitch: 0.0 }, ..Command::idle(0, PlayerId(0)) };
    let v = right_left.walk_world(3.0);
    assert!(v[0].abs() < 1e-12 && (v[2] + 3.0).abs() < 1e-12);
}

#[test]
fn command_queue_rules_late_duplicate_out_of_order_missing() {
    let mut q = CommandQueue::new([PlayerId(0), PlayerId(1)], 10, 4);

    // Out-of-order: push step 12 before 10 and 11.
    let mut actions10 = BTreeMap::new();
    actions10.insert("hold".into(), Action::Hold(0.8));
    actions10.insert("tap".into(), Action::Pulse(1.0));
    assert!(
        q.push(Command { step: 12, player: PlayerId(0), walk: [0.0, 1.0], ..Command::idle(12, PlayerId(0)) }).unwrap()
    );
    assert!(
        q.push(Command {
            step: 10,
            player: PlayerId(0),
            walk: [0.5, 0.0],
            jump: true,
            height: Some(1.2),
            actions: actions10,
            ..Command::idle(10, PlayerId(0))
        })
        .unwrap()
    );
    // Duplicate for (10, p0): first wins, duplicate dropped.
    assert!(
        !q.push(Command { step: 10, player: PlayerId(0), walk: [-1.0, 0.0], ..Command::idle(10, PlayerId(0)) })
            .unwrap()
    );
    // Late for step 9: dropped.
    assert!(!q.push(Command::idle(9, PlayerId(1))).unwrap());
    // Too far ahead (15 > 10 + 4): dropped.
    assert!(!q.push(Command::idle(15, PlayerId(1))).unwrap());
    // Unknown player errors.
    assert!(q.push(Command::idle(10, PlayerId(9))).is_err());

    let step10 = q.take_step();
    assert_eq!(step10[0].walk, [0.5, 0.0]);
    assert!(step10[0].jump);
    assert_eq!(step10[0].action("tap"), Some(Action::Pulse(1.0)));
    assert_eq!(step10[1], Command::idle(10, PlayerId(1)));
    assert_eq!(
        q.drain_anomalies(),
        vec![
            Anomaly::Duplicate { player: PlayerId(0), step: 10 },
            Anomaly::Late { player: PlayerId(1), step: 9, current_step: 10 },
            Anomaly::TooFarAhead { player: PlayerId(1), step: 15, current_step: 10 },
            Anomaly::Missing { player: PlayerId(1), step: 10 },
        ]
    );

    // Step 11 missing for both: player 0 keeps walk, height, and held action, clears jump and pulse.
    let step11 = q.take_step();
    assert_eq!(step11[0].walk, [0.5, 0.0]);
    assert_eq!(step11[0].height, Some(1.2));
    assert!(!step11[0].jump);
    assert_eq!(step11[0].action("hold"), Some(Action::Hold(0.8)));
    assert_eq!(step11[0].action("tap"), None);
    assert_eq!(
        q.drain_anomalies(),
        vec![Anomaly::Missing { player: PlayerId(0), step: 11 }, Anomaly::Missing { player: PlayerId(1), step: 11 },]
    );

    // Step 12 delivers the out-of-order command buffered earlier.
    let step12 = q.take_step();
    assert_eq!(step12[0].walk, [0.0, 1.0]);
    assert_eq!(q.current_step(), 13);
}

#[test]
fn rebinding_hold_vs_toggle_crouch_and_device_swap() {
    let rebound = r#"(
        version: 1,
        dt: 0.016666666666666666,
        bindings: [
            (
                player: 0,
                device: Gamepad(0),
                walk_ahead: (axes: ["LeftStickY"], dead_zone: 0.2),
                jump: ["ButtonWest"],
            ),
            (
                player: 1,
                device: KeyboardMouse(0),
                walk_ahead: (positive: ["KeyI"], negative: ["KeyK"]),
                look: (invert_yaw: true, pointer_sensitivity: 0.01),
                jump: ["KeyJ"],
                height: Some((buttons: ["KeyC"], crouched: 1.1, toggle: false)),
            ),
        ],
    )"#;
    let mut mapper = Mapper::new(Mapping::from_ron(rebound).expect("parse rebound"));
    let mut devices = BTreeMap::new();
    devices.insert(
        Device::KeyboardMouse(0),
        DeviceInput {
            // Old keys (KeyW, Space) must have no effect after rebinding.
            buttons: ["KeyW", "Space", "KeyI", "KeyJ", "KeyC"].into_iter().map(String::from).collect(),
            look_delta: [10.0, 5.0],
            ..DeviceInput::default()
        },
    );
    devices.insert(
        Device::Gamepad(0),
        DeviceInput {
            buttons: ["ButtonWest"].into_iter().map(String::from).collect(),
            axes: [("LeftStickY".into(), -0.6)].into_iter().collect(),
            ..DeviceInput::default()
        },
    );
    let s0 = mapper.sample(0, &devices);
    assert!((s0[0].walk[1] - (-0.5)).abs() < 1e-12); // p0 now reads Gamepad(0); negative axis rescaled
    assert!(s0[0].jump);
    assert_eq!(s0[1].walk, [0.0, 1.0]); // p1 now reads KeyboardMouse(0) KeyI
    assert!(s0[1].jump);
    assert_eq!(s0[1].height, Some(1.1));
    assert!((s0[1].look.yaw - 0.1).abs() < 1e-12); // invert_yaw flips right mouse to +yaw
    assert!((s0[1].look.pitch - 0.05).abs() < 1e-12); // invert_pitch false keeps +pitch

    // Release KeyC (hold crouch clears) and send only old keys (no movement).
    devices.insert(
        Device::KeyboardMouse(0),
        DeviceInput { buttons: ["KeyW", "Space"].into_iter().map(String::from).collect(), ..DeviceInput::default() },
    );
    let s1 = mapper.sample(1, &devices);
    assert_eq!(s1[1].walk, [0.0, 0.0]);
    assert!(!s1[1].jump);
    assert_eq!(s1[1].height, None);

    // Toggle crouch, jump, and pulse actions all reset on release and re-trigger on a second rising edge.
    let mut tmapper = Mapper::new(Mapping::from_ron(SAMPLE_MAPPING).expect("parse sample"));
    let press = BTreeMap::from([(
        Device::KeyboardMouse(0),
        DeviceInput {
            buttons: ["KeyC", "Space", "KeyE"].into_iter().map(String::from).collect(),
            ..DeviceInput::default()
        },
    )]);
    let c0 = &tmapper.sample(0, &press)[0];
    assert_eq!((c0.height, c0.jump, c0.action("use")), (Some(1.2), true, Some(Action::Pulse(1.0))));
    let c1 = &tmapper.sample(1, &press)[0]; // held: no repeat jump or pulse
    assert_eq!((c1.height, c1.jump, c1.action("use")), (Some(1.2), false, None));
    let c2 = &tmapper.sample(2, &BTreeMap::new())[0]; // released: toggle stays on
    assert_eq!((c2.height, c2.jump, c2.action("use")), (Some(1.2), false, None));
    let c3 = &tmapper.sample(3, &press)[0]; // second press: crouch toggles off, jump & use fire again
    assert_eq!((c3.height, c3.jump, c3.action("use")), (None, true, Some(Action::Pulse(1.0))));
    let c4 = &tmapper.sample(4, &BTreeMap::new())[0]; // released: stays standing
    assert_eq!(c4.height, None);
    let c5 = &tmapper.sample(5, &press)[0]; // third press: toggles back on
    assert_eq!(c5.height, Some(1.2));
}

#[test]
fn deadzone_filtering_look_overflow_and_walk_world_determinism() {
    let cfg = r#"(
        version: 1,
        bindings: [(
            player: 0,
            device: Gamepad(0),
            walk_right: (positive: ["BtnR"], axes: ["AxA", "AxB"], dead_zone: 0.2),
            walk_ahead: (axes: ["AxY"], dead_zone: 0.2),
            look: (yaw_axes: ["LookX"], pitch_axes: ["LookY"], pointer_sensitivity: 10.0),
        )],
    )"#;
    let mut mapper = Mapper::new(Mapping::from_ron(cfg).expect("parse"));
    let dev = Device::Gamepad(0);

    // NaN/inf axes ignored; negative axis inside dead zone -> 0; button still gives 1.0 despite dead zone.
    let d0 = DeviceInput {
        buttons: ["BtnR"].into_iter().map(String::from).collect(),
        axes: [("AxA".into(), f64::NAN), ("AxB".into(), f64::INFINITY), ("AxY".into(), -0.19)].into_iter().collect(),
        look_delta: [f64::MAX, f64::MAX], // multiplication with 10.0 overflows to inf; must not poison look
        ..DeviceInput::default()
    };
    let c0 = mapper.sample(0, &BTreeMap::from([(dev, d0)]))[0].clone();
    assert_eq!(c0.walk, [1.0, 0.0]);
    assert!(c0.look.yaw.is_finite() && c0.look.pitch.is_finite());
    assert_eq!(c0.look, Look::default());

    // Summed finite axes > 1.0 clamp to 1.0; huge stick axes stay finite.
    let d1 = DeviceInput {
        axes: [("AxA".into(), 0.8), ("AxB".into(), 0.9), ("LookX".into(), f64::MAX), ("LookY".into(), f64::MAX)]
            .into_iter()
            .collect(),
        ..DeviceInput::default()
    };
    let c1 = mapper.sample(1, &BTreeMap::from([(dev, d1)]))[0].clone();
    assert_eq!(c1.walk, [1.0, 0.0]);
    assert!(c1.look.yaw.is_finite() && c1.look.pitch.is_finite());

    // Determinism across angles: PI faces +Z, -PI/2 faces +X; repeated calls match bit-for-bit.
    let back = Command { walk: [0.0, 1.0], look: Look { yaw: PI, pitch: 0.0 }, ..Command::idle(0, PlayerId(0)) };
    let v_back = back.walk_world(2.5);
    assert!(v_back[0].abs() < 1e-12 && (v_back[2] - 2.5).abs() < 1e-12);
    assert_eq!(v_back.map(f64::to_bits), back.walk_world(2.5).map(f64::to_bits));

    let right =
        Command { walk: [0.0, 1.0], look: Look { yaw: -FRAC_PI_2, pitch: 0.0 }, ..Command::idle(0, PlayerId(0)) };
    let v_right = right.walk_world(3.0);
    assert!((v_right[0] - 3.0).abs() < 1e-12 && v_right[2].abs() < 1e-12);
}

#[test]
fn command_queue_edge_cases() {
    // max_ahead == 0 accepts only current_step.
    let mut q = CommandQueue::new([PlayerId(0)], u64::MAX, 0);
    assert!(q.push(Command::idle(u64::MAX, PlayerId(0))).unwrap());
    assert!(!q.push(Command::idle(u64::MAX, PlayerId(0))).unwrap()); // duplicate at u64::MAX
    assert!(!q.push(Command::idle(u64::MAX - 1, PlayerId(0))).unwrap()); // late
    let cmds = q.take_step();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].step, u64::MAX);
    assert_eq!(q.current_step(), u64::MAX); // saturates instead of wrapping
    assert_eq!(
        q.drain_anomalies(),
        vec![
            Anomaly::Duplicate { player: PlayerId(0), step: u64::MAX },
            Anomaly::Late { player: PlayerId(0), step: u64::MAX - 1, current_step: u64::MAX },
        ]
    );

    // Duplicate on an out-of-order future step keeps the first.
    let mut q2 = CommandQueue::new([PlayerId(0)], 0, 2);
    assert!(q2.push(Command { walk: [0.25, 0.0], ..Command::idle(2, PlayerId(0)) }).unwrap());
    assert!(!q2.push(Command { walk: [-0.25, 0.0], ..Command::idle(2, PlayerId(0)) }).unwrap());
    assert!(!q2.push(Command::idle(3, PlayerId(0))).unwrap());
    let _ = q2.take_step();
    let _ = q2.take_step();
    assert_eq!(q2.take_step()[0].walk, [0.25, 0.0]);

    // Empty player set works cleanly.
    let mut empty = CommandQueue::new([], 0, 4);
    assert!(empty.take_step().is_empty());
    assert_eq!(empty.current_step(), 1);
}
