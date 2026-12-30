use eng_input::{Action, Command, DEFAULT_DT, Look, PlayerId, Recording};
use std::collections::BTreeMap;
use std::f64::consts::{E, PI, SQRT_2};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn roundtrip_bytes(rec: &Recording) -> (String, Recording) {
    let first = rec.to_ron().expect("first write");
    let parsed = Recording::from_ron(&first).expect("read back");
    let second = parsed.to_ron().expect("second write");
    assert_eq!(first.as_bytes(), second.as_bytes(), "RON round-trip must be byte-for-byte identical");
    (first, parsed)
}

#[test]
fn byte_for_byte_round_trip_with_uneven_and_extreme_floats() {
    let specials = [
        0.0_f64,
        -0.0_f64,
        1.0 / 3.0,
        1.0 / 7.0,
        0.1 + 0.2,
        PI,
        -PI,
        E,
        SQRT_2,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        f64::from_bits(0x000f_ffff_ffff_ffff),
        f64::MAX,
        f64::MIN,
    ];
    let mut rec =
        Recording::new(DEFAULT_DT, "float \"check\" \\ \nλ", "sha256:abc", vec!["ann".into(), "ben".into()]).unwrap();

    for (i, &val) in specials.iter().enumerate() {
        let mut actions = BTreeMap::new();
        actions.insert("gain".into(), Action::Hold(val));
        actions.insert("tap".into(), Action::Pulse(val));
        let cmd = Command {
            step: i as u64,
            player: PlayerId(0),
            walk: if val.abs() <= 1.0 { [val, -0.0] } else { [1.0 / 3.0, -1.0 / 7.0] },
            look: Look { yaw: val, pitch: -val },
            jump: i % 2 == 0,
            height: if val > 0.0 { Some(val) } else { None },
            climb: Some(val),
            actions,
        };
        rec.record(&cmd).unwrap();
    }
    // Also exercise 2,000 random finite f64 bit patterns across exponents and subnormals.
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut step = specials.len() as u64;
    for _ in 0..2_000 {
        let bits = rng.next();
        let val = f64::from_bits(bits);
        if !val.is_finite() {
            continue;
        }
        let mut actions = BTreeMap::new();
        actions.insert("analog".into(), Action::Hold(val));
        rec.record(&Command {
            step,
            player: PlayerId(1),
            walk: [0.0, 0.0],
            look: Look { yaw: val, pitch: 0.0 },
            jump: false,
            height: None,
            climb: Some(val),
            actions,
        })
        .unwrap();
        step += 1;
    }
    rec.set_fingerprint(Some("0123456789abcdef".into()));

    let (_, parsed) = roundtrip_bytes(&rec);
    assert_eq!(parsed.fingerprint(), Some("0123456789abcdef"));
    assert!(parsed.matches_scenario_hash("sha256:abc"));
    assert!(!parsed.matches_scenario_hash("sha256:other"));

    let mut p_orig = rec.player(0);
    let mut p_read = parsed.player(0);
    for _ in 0..step {
        let a = p_orig.next_step();
        let b = p_read.next_step();
        assert_eq!(a.len(), b.len());
        for (ca, cb) in a.iter().zip(&b) {
            assert!(ca.bits_eq(cb), "mismatch at step {}: {ca:?} vs {cb:?}", ca.step);
        }
    }
}

#[test]
fn replay_is_bit_exact_starting_from_any_step_with_held_and_pulse() {
    let mut rec = Recording::new(DEFAULT_DT, "mid_seek", "hash_1", vec!["ann".into(), "ben".into()]).unwrap();
    let mut expected: Vec<Vec<Command>> = Vec::new();
    let total_steps = 120u64;

    let mut hold_a = false;
    let mut hold_b = 0.0_f64;
    let mut walk_a = [0.0, 0.0];
    let mut look_a = Look::default();
    let mut look_b = Look::default();
    let mut height_a = None;
    let mut climb_b = None;

    for step in 0..total_steps {
        match step {
            2 => walk_a = [0.5, 0.5],
            5 => hold_a = true,
            10 => height_a = Some(1.2),
            12 => walk_a = [-0.0, 1.0 / 3.0],
            15 => hold_b = 1.0 / 7.0,
            20 => climb_b = Some(1.5),
            30 => hold_a = false,
            40 => height_a = None,
            50 => climb_b = Some(-0.75),
            65 => climb_b = None,
            70 => walk_a = [0.0, 0.0],
            80 => hold_b = -0.0,
            _ => {}
        }
        if step % 7 == 0 {
            look_a = Look { yaw: (step as f64) * 0.13, pitch: -0.25 + (step as f64) * 0.003 };
        }
        if step % 11 == 0 {
            look_b = Look { yaw: -(step as f64) * 0.19, pitch: 0.1 };
        }

        let mut act_a = BTreeMap::new();
        if hold_a {
            act_a.insert("primary".into(), Action::Hold(1.0));
        }
        // Switch held action directly to pulse on step 30 (hold_a just turned false).
        if step == 30 || step == 31 || step == 60 {
            act_a.insert("primary".into(), Action::Pulse(0.75));
        }
        if step == 10 || step == 11 || step == 95 {
            act_a.insert("use".into(), Action::Pulse(1.0));
        }
        let cmd_a = Command {
            step,
            player: PlayerId(0),
            walk: walk_a,
            look: look_a,
            jump: step == 10 || step == 11 || step == 45,
            height: height_a,
            climb: None,
            actions: act_a,
        };

        let mut act_b = BTreeMap::new();
        if (15..80).contains(&step) {
            act_b.insert("secondary".into(), Action::Hold(hold_b));
        } else if (80..90).contains(&step) {
            act_b.insert("secondary".into(), Action::Hold(-0.0));
        }
        if step == 20 || step == 50 {
            act_b.insert("ping".into(), Action::Pulse(1.0 / 3.0));
        }
        let cmd_b = Command {
            step,
            player: PlayerId(1),
            walk: if step > 10 { [0.0, 0.8] } else { [0.0, 0.0] },
            look: look_b,
            jump: step == 20,
            height: None,
            climb: climb_b,
            actions: act_b,
        };

        rec.record(&cmd_a).unwrap();
        rec.record(&cmd_b).unwrap();
        expected.push(vec![cmd_a, cmd_b]);
    }

    let (_, parsed) = roundtrip_bytes(&rec);
    // Start at every single step (including on pulses, right after pulses, and past the end).
    for start in 0..=(total_steps + 3) {
        let mut player = parsed.player(start);
        assert_eq!(player.current_step(), start);
        for step in start..total_steps {
            let got = player.next_step();
            let want = &expected[step as usize];
            for (g, w) in got.iter().zip(want) {
                assert!(g.bits_eq(w), "start={start} step={step} p={}: {g:?} != {w:?}", w.player.0);
            }
        }
        let tail = player.next_step();
        assert!(!tail[0].jump && !tail[1].jump);
        assert!(tail[0].actions.values().all(|a| !a.is_pulse()));
        assert!(tail[1].actions.values().all(|a| !a.is_pulse()));
    }

    // Backwards seek works too.
    let mut player = parsed.player(100);
    let _ = player.next_step();
    player.seek(10);
    let at_10 = player.next_step();
    assert!(at_10[0].bits_eq(&expected[10][0]));
    assert!(at_10[1].bits_eq(&expected[10][1]));
    let at_11 = player.next_step();
    assert!(at_11[0].bits_eq(&expected[11][0]));
    assert!(at_11[1].bits_eq(&expected[11][1]));
}

#[test]
fn one_hour_two_players_under_5mb() {
    const STEPS: u64 = 60 * 60 * 60; // 216,000 steps @ 60 Hz
    let mut rec = Recording::new(DEFAULT_DT, "one_hour", "hash_1h", vec!["ann".into(), "ben".into()]).unwrap();
    let mut rng = Rng(0xcafe_babe_d00d_f00d);

    let mut walk = [[0.0_f64; 2]; 2];
    let mut look = [Look::default(); 2];
    let mut height = [None; 2];
    let mut hold_fire = [false; 2];

    for step in 0..STEPS {
        for p in 0..2usize {
            let mut jump = false;
            let mut actions = BTreeMap::new();
            // Each player walks half the time (alternating 5 s walking / 5 s standing).
            let walking = ((step / 300) + p as u64).is_multiple_of(2);
            if walking && step % 60 == (p as u64) * 30 {
                let angle = ((rng.next() % 360) as f64).to_radians();
                walk[p] = [libm::sin(angle), libm::cos(angle)];
            } else if !walking {
                walk[p] = [0.0, 0.0];
            }
            // Each player turns their view 10 times per second (every 6 steps @ 60 Hz) with non-even f64 angles.
            if step % 6 == (p as u64) * 3 {
                let yaw = libm::sin(step as f64 * 0.0173 + p as f64) * PI;
                let pitch = libm::cos(step as f64 * 0.0131 + p as f64) * 1.1;
                look[p] = Look { yaw, pitch };
            }
            if step % 300 == (p as u64) * 120 {
                jump = true;
            }
            if step % 600 == (p as u64) * 300 {
                height[p] = if height[p].is_some() { None } else { Some(1.2) };
            }
            if step % 450 == (p as u64) * 200 {
                hold_fire[p] = !hold_fire[p];
            }
            if hold_fire[p] {
                actions.insert("fire".into(), Action::Hold(1.0));
            }
            if step % 360 == (p as u64) * 180 {
                actions.insert("use".into(), Action::Pulse(1.0));
            }
            rec.record(&Command {
                step,
                player: PlayerId(p as u32),
                walk: walk[p],
                look: look[p],
                jump,
                height: height[p],
                climb: None,
                actions,
            })
            .unwrap();
        }
    }

    let (text, parsed) = roundtrip_bytes(&rec);
    let bytes = text.len();
    println!(
        "1 hour 10 Hz turns + 50% walk ({} deltas): {} bytes ({:.2} MiB / {:.2} MB)",
        parsed.delta_count(),
        bytes,
        bytes as f64 / (1024.0 * 1024.0),
        bytes as f64 / 1_000_000.0
    );
    assert!(bytes < 5 * 1000 * 1000, "expected < 5 MB (5,000,000 B), got {bytes} bytes");
}

#[test]
fn one_hour_both_views_every_step_size_report() {
    const STEPS: u64 = 60 * 60 * 60; // 216,000 steps @ 60 Hz
    let mut rec = Recording::new(DEFAULT_DT, "every_step", "hash_60hz", vec!["ann".into(), "ben".into()]).unwrap();
    for step in 0..STEPS {
        for p in 0..2usize {
            let yaw = libm::sin(step as f64 * 0.0031 + p as f64) * PI;
            let pitch = libm::cos(step as f64 * 0.0023 + p as f64) * 1.1;
            rec.record(&Command {
                step,
                player: PlayerId(p as u32),
                walk: [0.0, 0.0],
                look: Look { yaw, pitch },
                jump: false,
                height: None,
                climb: None,
                actions: BTreeMap::new(),
            })
            .unwrap();
        }
    }
    let text = rec.to_ron().unwrap();
    let bytes = text.len();
    println!(
        "1 hour every-step views ({} deltas): {} bytes ({:.2} MiB / {:.2} MB)",
        rec.delta_count(),
        bytes,
        bytes as f64 / (1024.0 * 1024.0),
        bytes as f64 / 1_000_000.0
    );
}

#[test]
fn empty_recording_round_trip_and_append_after_load() {
    let empty = Recording::new(DEFAULT_DT, "empty", "hash_0", vec!["ann".into()]).unwrap();
    let (_, empty_rt) = roundtrip_bytes(&empty);
    assert_eq!(empty_rt, empty);
    assert_eq!(empty_rt.delta_count(), 0);
    assert_eq!(empty_rt.player(42).next_step(), vec![Command::idle(42, PlayerId(0))]);

    // Record held state + pulse, save, reload, verify equality, then continue recording onto it.
    let mut rec = Recording::new(DEFAULT_DT, "append", "hash_a", vec!["ann".into(), "ben".into()]).unwrap();
    let hold_cmd = Command {
        step: 0,
        player: PlayerId(0),
        walk: [0.0, 0.5],
        look: Look { yaw: 0.25, pitch: -0.1 },
        jump: true,
        height: Some(1.2),
        climb: Some(0.8),
        actions: BTreeMap::from([("aim".into(), Action::Hold(0.6)), ("ping".into(), Action::Pulse(1.0))]),
    };
    rec.record(&hold_cmd).unwrap();
    // Invalid record calls rejected cleanly.
    assert!(rec.record(&Command::idle(0, PlayerId(0))).is_err()); // duplicate (step, player)
    assert!(rec.record(&Command::idle(0, PlayerId(9))).is_err()); // unknown player
    assert!(rec.record(&Command { walk: [f64::NAN, 0.0], ..Command::idle(1, PlayerId(0)) }).is_err());

    let (_, mut reloaded) = roundtrip_bytes(&rec);
    assert_eq!(reloaded, rec);
    let count_before = reloaded.delta_count();

    // Unchanged held state on step 1 (with jump/pulse cleared) must NOT emit a redundant delta.
    let step1 = hold_cmd.carried_to(1);
    reloaded.record(&step1).unwrap();
    assert_eq!(reloaded.delta_count(), count_before);

    // Release hold and flip walk sign (+0.0 -> -0.0) on step 2.
    let step2 = Command {
        step: 2,
        player: PlayerId(0),
        walk: [-0.0, 0.5],
        look: hold_cmd.look,
        jump: false,
        height: None,
        climb: None,
        actions: BTreeMap::new(),
    };
    reloaded.record(&step2).unwrap();
    assert_eq!(reloaded.delta_count(), count_before + 1);

    let (_, final_rt) = roundtrip_bytes(&reloaded);
    let mut p = final_rt.player(0);
    assert!(p.next_step()[0].bits_eq(&hold_cmd));
    assert!(p.next_step()[0].bits_eq(&step1));
    assert!(p.next_step()[0].bits_eq(&step2));
}

#[test]
fn a_recording_can_end_after_its_last_command() {
    let mut rec = Recording::new(DEFAULT_DT, "end", "hash", vec!["ann".into(), "ben".into()]).unwrap();
    let walk = |step, player| Command { walk: [0.0, 1.0], ..Command::idle(step, PlayerId(player)) };
    rec.record(&walk(4, 0)).unwrap();
    assert!(rec.end(4).is_err() && rec.end(u64::MAX).is_err());
    // Ending where it is changes nothing: the other player may still come.
    rec.end(5).unwrap();
    rec.record(&walk(4, 1)).unwrap();
    rec.end(100).unwrap();
    assert!(rec.record(&walk(99, 1)).is_err(), "that step is over");
    let text = rec.to_ron().unwrap();
    let mut read = Recording::from_ron(&text).unwrap();
    assert_eq!((read.steps(), read.to_ron().unwrap()), (100, text));
    let mut player = read.player(99);
    assert!(!player.is_over());
    assert!(player.next_step().iter().all(|c| c.walk == [0.0, 1.0]));
    assert!(player.is_over());
    read.record(&walk(100, 0)).unwrap();
    assert_eq!(read.steps(), 101);
}

#[test]
fn orders_and_later_players_are_kept() {
    let walk = |step, player, x| Command { walk: [x, 0.0], ..Command::idle(step, PlayerId(player)) };
    let mut rec = Recording::new(DEFAULT_DT, "orders", "hash", vec!["ann".into()]).unwrap();
    let plain = rec.to_ron().unwrap();
    assert!(!plain.contains("seats:") && !plain.contains("orders:"), "old files stay as they were");
    rec.record(&walk(0, 0, 1.0)).unwrap();
    assert!(rec.record(&walk(1, 1, 1.0)).is_err(), "nobody sits there yet");
    rec.seat(2);
    rec.order(3, "first \"quoted\"\nline").unwrap();
    rec.order(3, "second").unwrap();
    rec.record(&walk(3, 1, 0.5)).unwrap();
    assert!(rec.record(&walk(3, 0, 0.5)).is_err());
    assert!(rec.order(2, "too late").is_err() && rec.order(4, "").is_err());
    rec.end(9).unwrap();
    let text = rec.to_ron().unwrap();
    let mut read = Recording::from_ron(&text).unwrap();
    assert_eq!((&read, read.to_ron().unwrap(), read.seats()), (&rec, text.clone(), 2));
    assert_eq!(read.orders(3).collect::<Vec<_>>(), ["first \"quoted\"\nline", "second"]);
    assert_eq!(read.orders(2).chain(read.orders(4)).count(), 0);
    assert_eq!(read.player(3).next_step()[1].walk, [0.5, 0.0]);
    assert_eq!(read.player(0).next_step()[1].walk, [0.0, 0.0]);
    read.order(9, "third").unwrap();
    assert_eq!((read.steps(), read.order_count()), (10, 3));

    // What is over stays over, also after an order in the last step.
    let mut again = Recording::from_ron(&read.to_ron().unwrap()).unwrap();
    assert!(again.record(&walk(9, 0, 0.0)).is_err());

    // Damage is found, with its line.
    let line = |text: &str, find: &str| text.lines().position(|l| l.contains(find)).unwrap() + 1;
    let late = text.replace("(3,\"second\")", "(9,\"second\")");
    let error = Recording::from_ron(&late).unwrap_err().to_string();
    assert!(error.contains(&line(&late, "second").to_string()), "{error}");
    assert!(Recording::from_ron(&text.replace("(3,\"second\")", "(2,\"second\")")).is_err());
    assert!(Recording::from_ron(&text.replace("(3,\"second\")", "(3,\"\")")).is_err());
    assert!(Recording::from_ron(&text.replace("Some(2)", "Some(0)")).is_err());
    assert!(Recording::from_ron(&text.replace("Some(2)", "Some(1)")).is_err());
    assert!(Recording::from_ron(&text.replace("Some(2)", "Some(4000000000)")).is_err());

    // Without players, orders are all there is.
    let mut rec = Recording::without_players(DEFAULT_DT, "orders", "hash").unwrap();
    assert!(rec.to_ron().is_err());
    rec.order(0, "go").unwrap();
    rec.seat(1);
    rec.record(&walk(0, 0, 1.0)).unwrap();
    let read = Recording::from_ron(&rec.to_ron().unwrap()).unwrap();
    assert_eq!((&read, read.header().players.len()), (&rec, 0));
}
