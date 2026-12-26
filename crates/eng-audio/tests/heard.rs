//! Gate 7 and more, measured from the recorded sound: every event sounds within one step, from the right side,
//! without clipping, and the same twice.

use eng_audio::*;
use eng_core::*;
use eng_physics::*;

const PER_STEP: usize = 800;

fn bank() -> Bank {
    Bank::from_ron(include_str!("../banks/plain.sounds.ron")).unwrap()
}

/// Looks along -Z, so +X is to the right.
const HERE: Listener = Listener { position: DVec3::ZERO, rotation: DQuat::IDENTITY };
const CALM: Weather = Weather { wind: 0.0, rain_mm_h: 0.0 };

fn named(id: u64, sound: &str, position: DVec3) -> Event {
    Event { id, position, kind: Kind::Named { sound: sound.into(), strength: 1.0 }, bodies: vec![] }
}

fn impact(id: u64, a: &str, b: &str, impulse: f64) -> Event {
    let kind = Kind::Impact { materials: [a.into(), b.into()], impulse };
    Event { id, position: DVec3::NEG_Z * 2.0, kind, bodies: vec![] }
}

fn listen(events: &[Event], steps: usize, listener: &Listener, weather: &Weather, space: &impl Space) -> Vec<f32> {
    let mut player = Player::record(bank()).unwrap();
    for step in 0..steps {
        player.step(listener, if step == 0 { events } else { &[] }, weather, space).unwrap();
    }
    player.recording().to_vec()
}

/// Average level of one ear, 0 left, 1 right.
fn level(sound: &[f32], ear: usize) -> f64 {
    let ear = sound.iter().skip(ear).step_by(2);
    (ear.map(|v| f64::from(*v).powi(2)).sum::<f64>() / (sound.len() / 2) as f64).sqrt()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// Level of what changes from one sample to the next, against the whole: more for brighter sound.
fn brightness(sound: &[f32]) -> f64 {
    let left: Vec<f64> = sound.iter().step_by(2).map(|v| f64::from(*v)).collect();
    let change: f64 = left.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    (change / left.iter().map(|v| v * v).sum::<f64>()).sqrt()
}

#[test]
fn every_event_sounds_within_its_step() {
    let mut player = Player::record(bank()).unwrap();
    let names: Vec<String> = bank().sounds.into_keys().collect();
    let mut latest = 0;
    for id in 0..300u64 {
        // Let the last one fade, then play the next at some other place.
        while player.playing() > 0 {
            player.step(&HERE, &[], &CALM, &Open).unwrap();
        }
        let quiet = player.recording().len();
        let turn = id as f64 * 2.4;
        let position = DVec3::new(turn.sin(), 0.2, turn.cos()) * (1.0 + (id % 9) as f64);
        let event = named(id, &names[id as usize % names.len()], position);
        player.step(&HERE, &[event], &CALM, &Open).unwrap();
        let step = &player.recording()[quiet..];
        assert_eq!(step.len(), PER_STEP * 2);
        let loudest = step.iter().fold(0.0f32, |p, v| p.max(v.abs()));
        let first = step.iter().position(|v| v.abs() > loudest / 10.0).unwrap() / 2;
        latest = latest.max(first);
        assert!(loudest > 1e-3, "event {id}, {}: silent in its step", names[id as usize % names.len()]);
    }
    println!("the slowest is heard after {:.1} ms of the 16.7", latest as f64 / 48.0);
    // 192 of them are the limiter looking ahead.
    assert!(latest < 300);
}

#[test]
fn sounds_come_from_the_right_side() {
    for turn_deg in [0.0f64, 90.0, 180.0, 250.0] {
        let listener = Listener {
            position: DVec3::new(500.0, 3.0, -900.0),
            rotation: DQuat::from_rotation_y(turn_deg.to_radians()),
        };
        let from = |way: DVec3| {
            let position = listener.position + listener.rotation * way * 4.0;
            let sound = listen(&[named(1, "wood-on-wood", position)], 30, &listener, &CALM, &Open);
            db(level(&sound, 1) / level(&sound, 0))
        };
        let [right, left, ahead, behind, above] = [DVec3::X, DVec3::NEG_X, DVec3::NEG_Z, DVec3::Z, DVec3::Y].map(from);
        println!(
            "facing {turn_deg}: right ear louder by {right:.1} dB from the right, {left:.1} from the left, {ahead:.1} ahead"
        );
        assert!(right > 6.0 && left < -6.0);
        assert!([ahead, behind, above].iter().all(|v| v.abs() < 0.1));
        assert!(from(DVec3::new(0.5, 0.0, -0.87)) > 2.0 && from(DVec3::new(0.5, 0.0, -0.87)) < right);
    }
}

#[test]
fn a_turning_listener_hears_no_clicks() {
    let mut player = Player::record(bank()).unwrap();
    let blast = named(1, "blast", DVec3::X * 30.0);
    for step in 0..60 {
        // Half a turn in a third of a second.
        let rotation = DQuat::from_rotation_y((f64::from(step - 20).clamp(0.0, 20.0) / 20.0) * std::f64::consts::PI);
        let events = if step == 0 { std::slice::from_ref(&blast) } else { &[] };
        player.step(&Listener { rotation, ..HERE }, events, &CALM, &Open).unwrap();
    }
    let sound = player.recording();
    let part = |from: usize, to: usize| &sound[from * PER_STEP * 2..to * PER_STEP * 2];
    assert!(level(part(10, 20), 1) > 2.0 * level(part(10, 20), 0));
    assert!(level(part(45, 60), 0) > 2.0 * level(part(45, 60), 1));
    // A click would be a jump much larger than those of the sound itself.
    let jump = |s: &[f32]| s.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0, f32::max) as f64;
    let (turning, before) = (jump(part(20, 40)), jump(part(10, 20)));
    println!("largest jump {turning:.4} while turning, {before:.4} before");
    assert!(turning < 1.5 * before);
}

#[test]
fn loud_moments_never_clip() {
    let mut player = Player::record(bank()).unwrap();
    for step in 0..120u64 {
        let events: Vec<_> = (0..if step % 30 == 0 { 40 } else { 1 })
            .map(|i| named(step * 1000 + i, "blast", DVec3::new(i as f64 - 20.0, 0.0, -1.0)))
            .collect();
        player.step(&HERE, &events, &Weather { wind: 60.0, rain_mm_h: 100.0 }, &Open).unwrap();
    }
    let sound = player.recording();
    let peak = sound.iter().fold(0.0f32, |p, v| p.max(v.abs()));
    // Clipping leaves flat tops.
    let flat = sound.windows(5).filter(|w| w[0] == w[2] && w[2] == w[4] && w[0].abs() > 0.3).count();
    println!("peak {peak:.3}, {flat} flat tops");
    assert!(peak <= 0.951 && peak > 0.5 && flat == 0);
}

#[test]
fn the_same_events_make_the_same_file() {
    let file = |name: &str, first: u64| {
        let mut player = Player::record(bank()).unwrap();
        for step in 0..180u64 {
            let events: Vec<_> = (0..step % 4)
                .map(|i| named(first + step * 10 + i, "wood-on-stone", DVec3::new(i as f64, 0.0, -3.0)))
                .collect();
            player.step(&HERE, &events, &Weather { wind: 9.0, rain_mm_h: 4.0 }, &Open).unwrap();
        }
        let path = std::env::temp_dir().join(format!("eng-audio-{}-{name}.wav", std::process::id()));
        write_wav(&path, player.recording()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        bytes
    };
    let (once, twice, other) = (file("a", 0), file("b", 0), file("c", 1_000_000));
    assert_eq!(once.len(), 44 + 180 * PER_STEP * 4);
    assert!(once == twice, "two runs differ");
    assert!(once != other, "events with other ids should vary");
}

#[test]
fn twice_as_far_is_6_db_less() {
    let at = |distance: f64| level(&listen(&[named(3, "thud", DVec3::NEG_Z * distance)], 25, &HERE, &CALM, &Open), 0);
    for (near, far) in [(2.0, 4.0), (4.0, 8.0), (16.0, 32.0)] {
        let less = db(at(near) / at(far));
        println!("{near} m to {far} m: {less:.2} dB less");
        assert!((less - 6.02).abs() < 0.3);
    }
    // Far away, high tones go first.
    let bright =
        |distance: f64| brightness(&listen(&[named(3, "blast", DVec3::NEG_Z * distance)], 25, &HERE, &CALM, &Open));
    assert!(bright(600.0) < 0.6 * bright(5.0));
}

fn wall(half: Vec3, position: DVec3) -> BodyDesc {
    BodyDesc {
        kind: BodyKind::Static,
        layer: Layer::World,
        shape: Shape::Box { half },
        pose: Pose { position, ..Pose::IDENTITY },
        motion: Motion::default(),
        mass: 0.0,
        center_of_mass: None,
        friction: 0.5,
        restitution: 0.0,
        continuous: false,
    }
}

#[test]
fn walls_muffle_and_posts_hardly_do() {
    let hear = |obstacle: Option<BodyDesc>, makes_it: bool| {
        let mut world = World::new();
        let body = obstacle.map(|o| world.add_body(&o).unwrap());
        let mut event = named(5, "metal-on-stone", DVec3::NEG_Z * 6.0);
        event.bodies = body.filter(|_| makes_it).into_iter().collect();
        let sound = listen(&[event], 30, &HERE, &CALM, &Physical { world: &world, ignore: &[] });
        (level(&sound, 0), brightness(&sound))
    };
    let middle = DVec3::NEG_Z * 3.0;
    let open = hear(None, false);
    let walled = hear(Some(wall(Vec3::new(10.0, 10.0, 0.2), middle)), false);
    let posted = hear(Some(wall(Vec3::new(0.1, 10.0, 0.1), middle)), false);
    let own = hear(Some(wall(Vec3::new(10.0, 10.0, 0.2), middle)), true);
    let less = |x: (f64, f64)| db(open.0 / x.0);
    println!(
        "wall {:.1} dB less, brightness {:.3} instead of {:.3}; post {:.1} dB",
        less(walled),
        walled.1,
        open.1,
        less(posted)
    );
    assert!(less(walled) > 14.0 && walled.1 < 0.5 * open.1);
    assert!(less(posted) < 7.0 && less(posted) > 0.0);
    assert_eq!(own, open, "a thing doesn't muffle its own sound");
}

#[test]
fn each_pair_of_materials_sounds_different() {
    let hear = |a: &str, b: &str| {
        let sound = listen(&[impact(9, a, b, 100.0)], 30, &HERE, &CALM, &Open);
        (brightness(&sound), level(&sound[PER_STEP * 2 * 10..], 0) / level(&sound, 0))
    };
    let pairs = [
        ("wood", "wood"),
        ("wood", "stone"),
        ("metal", "wood"),
        ("metal", "metal"),
        ("metal", "stone"),
        ("wood", "grass"),
    ];
    let heard = pairs.map(|(a, b)| hear(a, b));
    for (i, (a, b)) in pairs.iter().enumerate() {
        println!("{a} on {b}: brightness {:.3}, {:.3} left after 1/6 s", heard[i].0, heard[i].1);
        assert_eq!(hear(b, a), heard[i], "the order of the two must not matter");
        for other in &heard[..i] {
            let differ = (heard[i].0 / other.0).ln().abs() + (heard[i].1 / other.1.max(1e-9)).ln().abs();
            assert!(differ > 0.2, "{a} on {b} sounds like another pair");
        }
    }
    assert_eq!(hear("wool", "glass"), hear("wood", "grass"), "unlisted pairs use the fallback");
}

#[test]
fn harder_hits_are_louder_and_touches_are_silent() {
    let hear = |impulse: f64| level(&listen(&[impact(9, "wood", "wood", impulse)], 20, &HERE, &CALM, &Open), 0);
    assert!((db(hear(100.0) / hear(50.0)) - 6.02).abs() < 0.3);
    assert_eq!(hear(1.0), 0.0);
}

#[test]
fn variations_differ_but_not_much() {
    let sounds: Vec<_> =
        (0..20).map(|id| listen(&[named(id, "step", DVec3::NEG_Z)], 15, &HERE, &CALM, &Open)).collect();
    for (i, a) in sounds.iter().enumerate() {
        assert!(sounds[..i].iter().all(|b| a != b), "step {i} repeats");
    }
    let levels: Vec<f64> = sounds.iter().map(|s| db(level(s, 0))).collect();
    let (low, high) =
        (levels.iter().copied().fold(f64::MAX, f64::min), levels.iter().copied().fold(f64::MIN, f64::max));
    println!("steps vary by {:.1} dB", high - low);
    assert!(high - low > 1.0 && high - low < 9.0);
}

#[test]
fn too_many_sounds_keep_the_ones_that_matter() {
    let mut player = Player::record(bank()).unwrap();
    let crowd: Vec<_> = (0..500).map(|i| named(i, "step", DVec3::NEG_Z * (3.0 + i as f64 / 50.0))).collect();
    player.step(&HERE, &crowd, &CALM, &Open).unwrap();
    assert_eq!((player.playing(), player.dropped()), (32, 468));
    let before = player.recording().len();
    player.step(&HERE, &[named(1000, "blast", DVec3::NEG_Z * 20.0)], &CALM, &Open).unwrap();
    assert_eq!(player.playing(), 32);
    let loud = level(&player.recording()[before..], 0);
    println!("after the blast {:.1} dB louder", db(loud / level(&player.recording()[..before], 0)));
    assert!(loud > 1.2 * level(&player.recording()[..before], 0));
    for _ in 0..240 {
        player.step(&HERE, &[], &CALM, &Open).unwrap();
    }
    assert_eq!(player.playing(), 0, "voices come free again");
}

/// A player with one voice, whose "thud" is this instead.
fn one_voice(thud: &str) -> Player {
    let text = include_str!("../banks/plain.sounds.ron").replace("voices: 32", "voices: 1");
    let start = text.find("\"thud\": (").unwrap();
    let end = text.find("\"step\": (").unwrap();
    Player::record(Bank::from_ron(&format!("{}\"thud\": ({thud}),{}", &text[..start], &text[end..])).unwrap()).unwrap()
}

/// A steady low hum of 4 s, in which any sudden change stands out.
const HUM: &str = "loudness_db: -8.0, samples: Made(variants: 1, recipe: (seconds: 4.0, modes: [(hz: 60.0, fade: 60.0, level: 1.0)]))";

fn hum() -> Player {
    one_voice(HUM)
}

/// The largest change from one value to the next, as a share of the loudest value. The hum itself has 0.8 %.
fn largest_jump(sound: &[f32]) -> f64 {
    let jump = sound.windows(3).map(|w| f64::from((w[2] - w[0]).abs())).fold(0.0, f64::max);
    jump / sound.iter().fold(0.0, |p, v| f64::max(p, v.abs().into()))
}

#[test]
fn turning_past_a_steady_sound_is_smooth() {
    let mut player = hum();
    for step in 0..90 {
        let rotation = DQuat::from_rotation_y(f64::from(step) * 0.15);
        let events = if step == 0 { vec![named(1, "thud", DVec3::NEG_Z * 5.0)] } else { vec![] };
        player.step(&Listener { rotation, ..HERE }, &events, &CALM, &Open).unwrap();
    }
    let jump = largest_jump(player.recording());
    println!("largest jump {:.1} % while turning past a hum", jump * 100.0);
    assert!(jump < 0.015);
}

#[test]
fn giving_way_makes_no_click() {
    let mut player = hum();
    for step in 0..60u64 {
        // Now and then three sounds in one step, each a little nearer than the last, take the only voice in turn.
        let count = if step % 7 == 3 { 3 } else { 0 };
        let events: Vec<_> =
            (0..count).map(|i| named(step * 10 + i, "thud", DVec3::NEG_Z * (30.0 - 0.4 * (step + i) as f64))).collect();
        player.step(&HERE, &events, &CALM, &Open).unwrap();
    }
    let jump = largest_jump(player.recording());
    println!("largest jump {:.1} % while giving way", jump * 100.0);
    assert!(jump < 0.015);
}

#[test]
fn a_bad_listener_or_space_does_no_harm() {
    let play = |bad: Option<Listener>| {
        let mut player = Player::record(bank()).unwrap();
        for step in 0..60 {
            let events = if step == 0 { vec![named(1, "blast", DVec3::NEG_Z * 5.0)] } else { vec![] };
            if let Some(bad) = bad.filter(|_| step == 10) {
                let late = named(2, "blast", DVec3::X);
                assert!(player.step(&bad, &[late], &Weather { wind: 30.0, rain_mm_h: 9.0 }, &Open).is_err());
            }
            player.step(&HERE, &events, &CALM, &Open).unwrap();
        }
        player.recording().to_vec()
    };
    let good = play(None);
    for bad in [
        Listener { position: DVec3::NAN, ..HERE },
        Listener { position: DVec3::X * f64::INFINITY, ..HERE },
        Listener { rotation: DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0), ..HERE },
        Listener { rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0), ..HERE },
    ] {
        assert!(play(Some(bad)) == good, "a refused step must leave no trace: {bad:?}");
    }

    struct Mad(f64);
    impl Space for Mad {
        fn blocked(&self, _: DVec3, _: DVec3, _: &[BodyId]) -> f64 {
            self.0
        }
        fn covered(&self, _: DVec3) -> f64 {
            self.0
        }
    }
    for answer in [f64::NAN, f64::INFINITY, -5.0, 7.0] {
        let weather = Weather { wind: 9.0, rain_mm_h: 4.0 };
        let sound = listen(&[named(1, "blast", DVec3::NEG_Z * 5.0)], 60, &HERE, &weather, &Mad(answer));
        let last = &sound[PER_STEP * 2 * 50..];
        assert!(level(last, 0) > 1e-4 && sound.iter().all(|v| v.is_finite()), "silenced by {answer}");
    }
}

#[test]
fn one_bad_event_holds_back_its_whole_step() {
    let good = [named(1, "blast", DVec3::NEG_Z * 5.0), named(2, "wood-on-wood", DVec3::X * 2.0)];
    let bad = [good[0].clone(), named(3, "quack", DVec3::ZERO), good[1].clone()];
    let (mut player, mut other) = (Player::record(bank()).unwrap(), Player::record(bank()).unwrap());
    player.step(&HERE, &[], &CALM, &Open).unwrap();
    other.step(&HERE, &[], &CALM, &Open).unwrap();
    let before = player.recording().len();
    assert!(player.step(&HERE, &bad, &Weather { wind: 20.0, rain_mm_h: 9.0 }, &Open).is_err());
    assert_eq!((player.playing(), player.recording().len()), (0, before), "a refused step must do nothing");
    for step in 0..30 {
        let events = if step == 0 { &good[..] } else { &[] };
        player.step(&HERE, events, &CALM, &Open).unwrap();
        other.step(&HERE, events, &CALM, &Open).unwrap();
    }
    assert!(player.recording() == other.recording(), "trying again must sound as if nothing had happened");
    assert!(level(player.recording(), 0) > 0.01);
}

#[test]
fn faded_sounds_give_way() {
    let knock = named(1000, "wood-on-wood", DVec3::NEG_Z * 2.0);
    let mut player = Player::record(bank()).unwrap();
    let blasts: Vec<_> = (0..32).map(|i| named(i, "blast", DVec3::NEG_Z * (5.0 + i as f64))).collect();
    player.step(&HERE, &blasts, &CALM, &Open).unwrap();
    for _ in 0..137 {
        player.step(&HERE, &[], &CALM, &Open).unwrap();
    }
    assert_eq!(player.playing(), 32, "the blasts should still be fading");
    let before = player.recording().len();
    let mut alone = Player::record(bank()).unwrap();
    for step in 0..15 {
        let events = if step == 0 { std::slice::from_ref(&knock) } else { &[] };
        player.step(&HERE, events, &CALM, &Open).unwrap();
        alone.step(&HERE, events, &CALM, &Open).unwrap();
    }
    let (among, alone) = (level(&player.recording()[before..], 0), level(alone.recording(), 0));
    println!("a knock among 32 faded blasts {among:.4}, alone {alone:.4}");
    assert!((db(among / alone)).abs() < 1.0);
    assert_eq!(player.dropped(), 0);
}

#[test]
fn sounds_end_without_a_click() {
    let mut player = hum();
    for step in 0..270 {
        let events = if step == 0 { vec![named(1, "thud", DVec3::NEG_Z * 2.0)] } else { vec![] };
        player.step(&HERE, &events, &CALM, &Open).unwrap();
    }
    assert_eq!(player.playing(), 0);
    let jump = largest_jump(player.recording());
    println!("largest jump {:.1} % up to the end of a hum", jump * 100.0);
    assert!(jump < 0.015);
}

#[test]
fn a_wall_comes_in_gently() {
    struct Wall(bool);
    impl Space for Wall {
        fn blocked(&self, _: DVec3, _: DVec3, _: &[BodyId]) -> f64 {
            f64::from(u8::from(self.0))
        }
        fn covered(&self, _: DVec3) -> f64 {
            0.0
        }
    }
    let mut player = hum();
    for step in 0..100 {
        let events = if step == 0 { vec![named(1, "thud", DVec3::NEG_Z * 2.0)] } else { vec![] };
        player.step(&HERE, &events, &CALM, &Wall(step >= 40)).unwrap();
    }
    let sound = player.recording();
    let part = |from: usize, to: usize| level(&sound[from * PER_STEP * 2..to * PER_STEP * 2], 0);
    let (soon, later) = (db(part(30, 40) / part(41, 43)), db(part(30, 40) / part(80, 100)));
    println!("behind a wall: {soon:.1} dB less after 1 to 3 steps, {later:.1} dB at the end");
    assert!(soon < 6.0 && later > 13.0);
}

#[test]
fn pitch_varies_as_the_bank_says() {
    let crossings = |id: u64, thud: &str| {
        let mut player = one_voice(thud);
        for step in 0..60 {
            let events = if step == 0 { vec![named(id, "thud", DVec3::NEG_Z)] } else { vec![] };
            player.step(&HERE, &events, &CALM, &Open).unwrap();
        }
        let left: Vec<f32> = player.recording().iter().step_by(2).copied().collect();
        left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64
    };
    let tone = HUM.replace("hz: 60.0", "hz: 600.0");
    let varied = format!("pitch_spread: 0.1, {tone}");
    let spread = |thud: &str| {
        let counts: Vec<f64> = (0..20).map(|id| crossings(id, thud)).collect();
        let (low, high) = counts.iter().fold((f64::MAX, 0.0f64), |(l, h), c| (l.min(*c), h.max(*c)));
        high / low
    };
    let (fixed, varied) = (spread(&tone), spread(&varied));
    println!("highest over lowest tone: {fixed:.3} without, {varied:.3} with a spread of 0.1");
    assert!(fixed < 1.005 && varied > 1.1 && varied < 1.23);
}

#[test]
fn recordings_of_every_kind_are_heard_as_they_are() {
    let folder = std::env::temp_dir().join(format!("eng-audio-kinds-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let tone = |hz: f64, rate: u32, n: u32| (f64::from(n) * hz * std::f64::consts::TAU / f64::from(rate)).sin() * 0.4;
    let play = |name: &str, rate: u32, channels: u16, value: &dyn Fn(u32, u16) -> f64| {
        let path = folder.join(name);
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let mut file = hound::WavWriter::create(&path, spec).unwrap();
        // Half a second and a quarter of a 60 Hz wave, so that it ends at its peak.
        for n in 0..rate / 2 + rate / 240 {
            for channel in 0..channels {
                file.write_sample((value(n, channel) * 8e6) as i32).unwrap();
            }
        }
        file.finalize().unwrap();
        let mut player = one_voice(&format!("loudness_db: -8.0, samples: Files([{path:?}])"));
        for step in 0..45 {
            let events = if step == 0 { vec![named(1, "thud", DVec3::NEG_Z)] } else { vec![] };
            player.step(&HERE, &events, &CALM, &Open).unwrap();
        }
        player.recording().to_vec()
    };
    // The same tone at any rate sounds the same.
    let usual = play("48.wav", 48_000, 1, &|n, _| tone(1000.0, 48_000, n));
    for rate in [22_050, 44_100, 96_000, 192_000] {
        let other = play("other.wav", rate, 1, &|n, _| tone(1000.0, rate, n));
        assert!((brightness(&other) / brightness(&usual) - 1.0).abs() < 0.02, "{rate}: wrong tone");
        assert!(db(level(&other, 0) / level(&usual, 0)).abs() < 0.5, "{rate}: wrong level");
    }
    // A tone too high to hear must not come back as a lower one: 30 kHz would become 18.
    let shrill = play("shrill.wav", 96_000, 1, &|n, _| tone(1000.0, 96_000, n) + tone(30_000.0, 96_000, n));
    println!("brightness {:.4} with a 30 kHz tone, {:.4} without", brightness(&shrill), brightness(&usual));
    assert!((brightness(&shrill) / brightness(&usual) - 1.0).abs() < 0.05);
    // Both channels count.
    for silent in [0, 1] {
        let half = play("half.wav", 48_000, 2, &|n, c| if c == silent { 0.0 } else { tone(1000.0, 48_000, n) });
        assert!(db(level(&half, 0) / level(&usual, 0)).abs() < 0.5, "channel {silent} is all that was read");
    }
    // One that stops at its peak doesn't click.
    let cut = play("cut.wav", 48_000, 1, &|n, _| tone(60.0, 48_000, n));
    println!("largest jump {:.1} % where a recording is cut off", largest_jump(&cut) * 100.0);
    assert!(largest_jump(&cut) < 0.02);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn wind_and_rain_are_as_loud_as_they_should_be() {
    let hear = |wind: f64, rain_mm_h: f64, space: &dyn Fn() -> World| {
        let world = space();
        let sound = listen(&[], 240, &HERE, &Weather { wind, rain_mm_h }, &Physical { world: &world, ignore: &[] });
        let settled = &sound[PER_STEP * 2 * 60..];
        (db(level(settled, 0)), brightness(settled), settled.to_vec())
    };
    let open = &World::new;
    let hut = &|| {
        let mut world = World::new();
        world.add_body(&wall(Vec3::new(3.0, 0.1, 3.0), DVec3::Y * 1.5)).unwrap();
        world
    };
    let (breeze, gale) = (hear(10.0, 0.0, open), hear(20.0, 0.0, open));
    let (shower, pour) = (hear(0.0, 10.0, open), hear(0.0, 40.0, open));
    let indoors = hear(0.0, 10.0, hut);
    println!(
        "wind 10 m/s {:.1} dB, 20 m/s {:.1}; rain 10 mm/h {:.1} dB, 40 mm/h {:.1}, under a roof {:.1}",
        breeze.0, gale.0, shower.0, pour.0, indoors.0
    );
    assert!((breeze.0 + 34.0).abs() < 1.0 && (shower.0 + 32.0).abs() < 1.0, "not as loud as the bank says");
    assert!((gale.0 - breeze.0 - 18.0).abs() < 1.5 && gale.1 > 1.2 * breeze.1);
    assert!((pour.0 - shower.0 - 6.0).abs() < 0.5);
    assert!(indoors.0 < shower.0 - 10.0 && indoors.1 < shower.1);
    assert!(hear(0.0, 0.0, open).2.iter().all(|v| *v == 0.0), "calm and dry is silent");
    assert_eq!(hear(0.0, 1e9, open).2, hear(0.0, 300.0, open).2, "rain has an upper limit");
    // The two ears differ, so it seems to come from all around.
    let (l, r): (Vec<f32>, Vec<f32>) = breeze.2.chunks(2).map(|c| (c[0], c[1])).unzip();
    let alike = l.iter().zip(&r).map(|(a, b)| f64::from(a * b)).sum::<f64>()
        / (level(&breeze.2, 0) * level(&breeze.2, 1) * l.len() as f64);
    assert!((0.2..0.8).contains(&alike), "{alike}");
}

#[test]
fn files_work_like_recipes_and_mistakes_are_explained() {
    let folder = std::env::temp_dir().join(format!("eng-audio-files-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let tone: Vec<f32> = (0..9600).flat_map(|n| [(f64::from(n) * 0.05).sin() as f32 * 0.5; 2]).collect();
    write_wav(&folder.join("tone.wav"), &tone).unwrap();
    let text = include_str!("../banks/plain.sounds.ron");
    let start = text.find("samples: Made(").unwrap();
    let end = start + text[start..].find("])),").unwrap() + 3;
    let load = |samples: &str| {
        let path = folder.join("test.sounds.ron");
        std::fs::write(&path, format!("{}{samples}{}", &text[..start], &text[end..])).unwrap();
        Player::record(Bank::load(&path)?)
    };
    let mut player = load(r#"samples: Files(["tone.wav"])"#).unwrap();
    player.step(&HERE, &[named(1, "wood-on-wood", DVec3::NEG_Z)], &CALM, &Open).unwrap();
    assert!(level(player.recording(), 0) > 0.1);
    let missing = load(r#"samples: Files(["gone.wav"])"#).err().unwrap().to_string();
    assert!(missing.contains("gone.wav"), "{missing}");
    std::fs::remove_dir_all(&folder).unwrap();

    for (from, to, reason) in [
        ("voices: 32", "voices: 0", "voices"),
        ("quieter_db: 14.0", "quieter_db: NaN", "quieter_db"),
        ("other_impacts: \"thud\"", "other_impacts: \"thump\"", "no sound called `thump`"),
        ("(\"metal\", \"wood\")", "(\"stone\", \"wood\")", "listed twice"),
        ("seconds: 0.5,", "seconds: 0.0,", "seconds"),
        ("loudness_db: -6.0", "loudness: -6.0", "loudness"),
    ] {
        assert!(text.contains(from), "{from}");
        let error = Bank::from_ron(&text.replacen(from, to, 1)).unwrap_err().to_string();
        assert!(error.contains(reason), "{to}: {error}");
    }
    let mut player = Player::record(bank()).unwrap();
    let error = player.step(&HERE, &[named(7, "quack", DVec3::ZERO)], &CALM, &Open).unwrap_err().to_string();
    assert!(error.contains("event 7") && error.contains("quack"));
    assert!(player.step(&HERE, &[named(8, "step", DVec3::NAN)], &CALM, &Open).is_err());
    for wrong in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let kind = Kind::Named { sound: "step".into(), strength: wrong };
        let event = Event { kind, ..named(9, "step", DVec3::X) };
        assert!(player.step(&HERE, &[event], &CALM, &Open).is_err(), "{wrong}");
        assert!(player.step(&HERE, &[impact(9, "wood", "wood", wrong)], &CALM, &Open).is_err(), "{wrong}");
    }
}

/// A creak is a row of small slips. The ear hears how fast they come.
#[test]
fn slips_come_as_often_as_the_recipe_says() {
    let hear = |slips: &str| {
        let text = include_str!("../banks/plain.sounds.ron").replace(
            "    \"splash\": (",
            &format!(
                "    \"creak\": (loudness_db: 0.0, samples: Made(variants: 1, recipe: (seconds: 2.0, slips: {slips}, \
                 modes: [(hz: 900.0, fade: 0.03, level: 1.0)]))),\n    \"splash\": ("
            ),
        );
        let mut player = Player::record(Bank::from_ron(&text)?)?;
        for step in 0..130 {
            let creak = [named(1, "creak", DVec3::NEG_Z)];
            player.step(&HERE, if step == 0 { &creak } else { &[] }, &CALM, &Open)?;
        }
        Ok::<_, AudioError>(player.recording().to_vec())
    };
    // Strikes between two times: places at least three times as loud as 4 ms before.
    let strikes = |sound: &[f32], from: f64, to: f64| {
        let part = &sound[(from * 96_000.0) as usize..(to * 96_000.0) as usize];
        let levels: Vec<f64> = part.chunks(2 * 192).map(|c| level(c, 0)).collect();
        let loudest = levels.iter().copied().fold(0.0, f64::max);
        (1..levels.len()).filter(|i| levels[*i] > 0.02 * loudest && levels[*i] > 3.0 * levels[*i - 1]).count()
    };
    let steady = hear("(per_second: (12.0, 12.0))").unwrap();
    let gliding = hear("(per_second: (24.0, 6.0))").unwrap();
    let [first, last] = [(0.1, 0.6), (1.4, 1.9)].map(|(from, to)| strikes(&gliding, from, to));
    println!("{} strikes in a second, {first} and {last} in half a second", strikes(&steady, 0.5, 1.5));
    assert!((11..=13).contains(&strikes(&steady, 0.5, 1.5)));
    assert!((9..=12).contains(&first) && (3..=6).contains(&last));
    // It swells from silence and ends in it.
    assert!(level(&steady[..1920], 0) < 0.3 * level(&steady[48_000..96_000], 0));
    assert!(steady[steady.len() - 9600..].iter().all(|v| *v == 0.0));
    // Uneven ones differ from a machine, and are the same in every run.
    let uneven = hear("(per_second: (12.0, 12.0), uneven: 0.6)").unwrap();
    assert!(uneven != steady && uneven == hear("(per_second: (12.0, 12.0), uneven: 0.6)").unwrap());
    for wrong in ["(per_second: (0.0, 9.0))", "(per_second: (9.0, 1e9))", "(per_second: (9.0, 9.0), uneven: 2.0)"] {
        assert!(hear(wrong).unwrap_err().to_string().contains("sound `creak`"), "{wrong}");
    }
}
