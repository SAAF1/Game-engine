//! Sounds that go on, measured from the recording.

use eng_audio::*;
use eng_core::*;
use eng_physics::*;

const STEP: usize = 1600;
const HERE: Listener = Listener { position: DVec3::ZERO, rotation: DQuat::IDENTITY };

/// Level 20 dB below full at 4 m/s, 18 dB more at twice the speed, and tones that follow the speed.
const RUSH: &str =
    "loudness_db: -30.0, at_mps: 4.0, level_power: 3.0, low_hz: 300.0, high_hz: 1200.0, pitch_power: 1.0";

fn bank(flow: &str) -> Result<Bank, AudioError> {
    let text = include_str!("../banks/plain.sounds.ron");
    let i = text.find("  flows: {").unwrap();
    let end = text.find("  sounds: {").unwrap();
    Bank::from_ron(&format!("{}  flows: {{\"rush\": ({flow}), \"hum\": ({RUSH})}},\n{}", &text[..i], &text[end..]))
}

fn rush(id: u64, position: DVec3, speed: f64) -> Flow {
    Flow { id, sound: "rush".into(), position, speed, bodies: vec![] }
}

struct Ears(Player);

impl Ears {
    fn new(flow: &str) -> Self {
        Self(Player::record(bank(flow).unwrap()).unwrap())
    }

    fn hear(&mut self, steps: usize, flows: &[Flow], space: &impl Space) -> Vec<f32> {
        let start = self.0.recording().len();
        self.0.flows(flows.to_vec()).unwrap();
        for _ in 0..steps {
            self.0.step(&HERE, &[], &Weather::default(), space).unwrap();
        }
        self.0.recording()[start..].to_vec()
    }

    /// After it has settled.
    fn settled(&mut self, flows: &[Flow]) -> Vec<f32> {
        self.hear(60, flows, &Open);
        self.hear(240, flows, &Open)
    }
}

fn level(sound: &[f32], ear: usize) -> f64 {
    let values = sound.iter().skip(ear).step_by(2);
    10.0 * (values.map(|v| f64::from(*v).powi(2)).sum::<f64>() / (sound.len() / 2) as f64).max(1e-20).log10()
}

fn brightness(sound: &[f32]) -> f64 {
    let left: Vec<f64> = sound.iter().step_by(2).map(|v| f64::from(*v)).collect();
    let change: f64 = left.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    (change / left.iter().map(|v| v * v).sum::<f64>()).sqrt()
}

#[test]
fn it_is_as_loud_as_the_bank_says_and_follows_the_speed() {
    // Straight ahead at 1 m, where each ear gets the whole level.
    let hear = |flow: &str, speed: f64| Ears::new(flow).settled(&[rush(1, DVec3::NEG_Z, speed)]);
    let wide = RUSH.replace("pitch_power: 1.0", "pitch_power: 0.0");
    for (low, high) in [(300.0, 1200.0), (20.0, 90.0), (2000.0, 9000.0)] {
        let flow = wide.replace("300.0", &format!("{low:.1}")).replace("1200.0", &format!("{high:.1}"));
        let at = level(&hear(&flow, 4.0), 0);
        println!("{low} to {high} Hz: {at:.1} dB");
        assert!((at + 30.0).abs() < 1.0);
    }
    let [slow, usual, fast] = [2.0, 4.0, 8.0].map(|speed| hear(RUSH, speed));
    println!("{:.1}, {:.1}, {:.1} dB", level(&slow, 0), level(&usual, 0), level(&fast, 0));
    assert!((level(&fast, 0) - level(&usual, 0) - 18.0).abs() < 1.0);
    assert!((level(&usual, 0) - level(&slow, 0) - 18.0).abs() < 1.0);
    let ratio = brightness(&fast) / brightness(&usual);
    println!("{ratio:.2} times as bright at twice the speed");
    assert!((1.5..2.3).contains(&ratio));
    // It has a limit, here 6 dB, and none of it plays when nothing moves.
    let limited = hear(&format!("{RUSH}, most_db: 6.0"), 400.0);
    assert!((level(&limited, 0) + 24.0).abs() < 1.5);
    assert!(hear(RUSH, 0.0).iter().all(|v| *v == 0.0));
}

#[test]
fn it_moves_with_its_thing_without_a_click() {
    let mut ears = Ears::new(RUSH);
    // It passes from left to right, 2 m ahead, in 4 s.
    let mut all = Vec::new();
    for i in 0..240 {
        let x = f64::from(i) / 239.0 * 20.0 - 10.0;
        all.extend(ears.hear(1, &[rush(5, DVec3::new(x, 0.0, -2.0), 4.0)], &Open));
    }
    let part = |i: usize| &all[i * 60 * STEP..(i + 1) * 60 * STEP];
    assert!(level(part(0), 0) > level(part(0), 1) + 6.0 && level(part(3), 1) > level(part(3), 0) + 6.0);
    assert!(level(part(1), 0) > level(part(0), 0) + 3.0, "nearer is louder");
    // It starts and ends softly: nowhere does the sound jump by more than it does all the time.
    let jump = |s: &[f32]| s.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0f32, f32::max);
    let end = ears.hear(90, &[], &Open);
    let near = jump(&all[100 * STEP..140 * STEP]);
    assert!(jump(&all[..STEP]) <= near && jump(&end) <= near);
    assert!(level(&end[70 * STEP..], 0) < -100.0 && end[89 * STEP..].iter().all(|v| *v == 0.0), "it never ends");
}

#[test]
fn walls_muffle_it_but_not_the_thing_it_runs_along() {
    let mut world = World::new();
    let wall = BodyDesc {
        kind: BodyKind::Static,
        layer: Layer::World,
        shape: Shape::Box { half: Vec3::new(20.0, 20.0, 0.1) },
        pose: Pose { position: DVec3::NEG_Z, ..Pose::IDENTITY },
        motion: Motion::default(),
        mass: 0.0,
        center_of_mass: None,
        friction: 0.5,
        restitution: 0.0,
        continuous: false,
    };
    let wall = world.add_body(&wall).unwrap();
    let hear = |bodies: Vec<BodyId>| {
        let flow = Flow { bodies, ..rush(1, DVec3::NEG_Z * 2.0, 4.0) };
        let mut ears = Ears::new(RUSH);
        let space = Physical { world: &world, ignore: &[] };
        ears.hear(60, std::slice::from_ref(&flow), &space);
        ears.hear(120, &[flow], &space)
    };
    let (behind, along) = (hear(vec![]), hear(vec![wall]));
    println!("{:.1} dB less behind the wall", level(&along, 0) - level(&behind, 0));
    assert!(level(&along, 0) - level(&behind, 0) > 12.0 && brightness(&behind) < brightness(&along));
}

#[test]
fn it_flutters_as_much_as_it_should() {
    let spread = |flow: &str| {
        let sound = Ears::new(flow).settled(&[rush(1, DVec3::NEG_Z, 4.0)]);
        let levels: Vec<f64> = sound.chunks(6 * STEP).map(|part| level(part, 0)).collect();
        levels.iter().copied().fold(f64::MIN, f64::max) - levels.iter().copied().fold(f64::MAX, f64::min)
    };
    let (steady, fluttering) = (spread(RUSH), spread(&format!("{RUSH}, flutter: 0.7, flutter_seconds: 0.4")));
    println!("{steady:.1} dB between softest and loudest, {fluttering:.1} with flutter");
    assert!(steady < 3.0 && fluttering > steady + 3.0);
}

#[test]
fn when_there_are_too_many_the_loudest_are_heard() {
    let far = |n: u64| (0..n).map(|i| rush(i, DVec3::new(0.0, 0.0, -60.0), 4.0)).collect::<Vec<_>>();
    let mut flows = far(40);
    flows.push(rush(99, DVec3::X * 2.0, 4.0));
    let sound = Ears::new(RUSH).settled(&flows);
    assert!(level(&sound, 1) > level(&sound, 0) + 6.0, "the near one on the right is lost");
    // One that comes later takes the place of a softer one.
    let mut ears = Ears::new(RUSH);
    ears.settled(&far(40));
    assert!(level(&ears.settled(&flows), 1) > -45.0);
}

#[test]
fn it_is_the_same_twice_and_two_flows_differ() {
    let hear = |id: u64| Ears::new(RUSH).hear(60, &[rush(id, DVec3::NEG_Z, 4.0)], &Open);
    assert!(hear(1) == hear(1));
    // Two at one place are 3 dB louder than one. If they were alike, it would be 6.
    let two = Ears::new(RUSH).settled(&[rush(1, DVec3::NEG_Z, 4.0), rush(2, DVec3::NEG_Z, 4.0)]);
    let one = Ears::new(RUSH).settled(&[rush(1, DVec3::NEG_Z, 4.0)]);
    assert!((level(&two, 0) - level(&one, 0) - 3.0).abs() < 1.0);
}

#[test]
fn mistakes_are_refused_and_the_old_ones_go_on() {
    let mut ears = Ears::new(RUSH);
    let good = rush(1, DVec3::NEG_Z, 4.0);
    ears.settled(std::slice::from_ref(&good));
    for (bad, reason) in [
        (vec![rush(2, DVec3::NAN, 4.0)], "place or speed"),
        (vec![rush(2, DVec3::X, f64::INFINITY)], "place or speed"),
        (vec![Flow { sound: "rusk".into(), ..good.clone() }], "`rusk`"),
        (vec![good.clone(), good.clone()], "two with this id"),
    ] {
        let error = ears.0.flows(bad).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        ears.0.step(&HERE, &[], &Weather::default(), &Open).unwrap();
        let sound = ears.0.recording();
        assert!(level(&sound[sound.len() - STEP..], 0) > -40.0);
    }
    for (from, to) in [
        ("at_mps: 4.0", "at_mps: 0.0"),
        ("high_hz: 1200.0", "high_hz: 200.0"),
        ("level_power: 3.0", "level_power: 9.0"),
    ] {
        let error = bank(&RUSH.replace(from, to)).unwrap_err().to_string();
        assert!(error.contains("flow `rush`"), "{error}");
    }
}

/// The loudest simulation step of a sound, dB.
fn loudest(sound: &[f32]) -> f64 {
    sound.chunks(STEP).map(|step| level(step, 0)).fold(f64::MIN, f64::max)
}

#[test]
fn a_change_of_scene_is_heard_at_once() {
    let scene =
        |first: u64, away: f64| (first..first + 16).map(|i| rush(i, DVec3::NEG_Z * away, 4.0)).collect::<Vec<_>>();
    // All 16 places are taken by soft ones. A loud one comes, or a whole new scene.
    let mut ears = Ears::new(RUSH);
    ears.settled(&scene(0, 60.0));
    let mut more = scene(0, 60.0);
    more.push(rush(99, DVec3::NEG_Z, 4.0));
    let soon = level(&ears.hear(9, &more, &Open)[6 * STEP..], 0);
    ears.settled(&scene(100, 1.0));
    let swapped = ears.hear(12, &scene(200, 1.0), &Open);
    let deepest = swapped.chunks(STEP).map(|step| level(step, 0)).fold(f64::MAX, f64::min);
    println!("{soon:.1} dB after 0.1 s; {deepest:.1} dB at least while everything changes");
    assert!(soon > -33.0);
    // Sixteen at -30 dB together are 12 dB louder than one.
    assert!(deepest > -24.0);
    // Even when they all change in every step, something is heard.
    for round in 0..60 {
        ears.hear(1, &scene(1000 + 16 * round, 1.0), &Open);
    }
    assert!(level(&ears.hear(10, &scene(9000, 1.0), &Open)[8 * STEP..], 0) > -24.0);
}

#[test]
fn nothing_bursts_out_while_its_tones_change() {
    // As loud at every speed, but tones that follow it.
    let even = RUSH.replace("level_power: 3.0", "level_power: 0.0");
    for (from, to) in [(0.0, 100.0), (100.0, 0.0), (1.0, 40.0), (4.0, 0.4)] {
        let mut ears = Ears::new(&even);
        ears.settled(&[rush(1, DVec3::NEG_Z, from)]);
        let change = loudest(&ears.hear(60, &[rush(1, DVec3::NEG_Z, to)], &Open));
        // Low noise swings a lot by itself.
        let usual = [from, to].map(|speed| loudest(&Ears::new(&even).settled(&[rush(1, DVec3::NEG_Z, speed)])));
        println!("{from} to {to} m/s: {change:.1} dB at most, {:.1} and {:.1} before and after", usual[0], usual[1]);
        assert!(change < usual[0].max(usual[1]) + 1.5);
    }
    // The same one with another sound.
    let mut ears = Ears::new(&even.replace("300.0", "20.0").replace("1200.0", "60.0"));
    ears.settled(&[rush(1, DVec3::NEG_Z, 4.0)]);
    let hum = Flow { sound: "hum".into(), ..rush(1, DVec3::NEG_Z, 4.0) };
    assert!(loudest(&ears.hear(60, &[hum], &Open)) < -30.0 + 4.0);
}

#[test]
fn it_follows_softly() {
    let mut ears = Ears::new(RUSH);
    ears.settled(&[rush(1, DVec3::NEG_Z, 4.0)]);
    let louder = ears.hear(30, &[rush(1, DVec3::NEG_Z, 8.0)], &Open);
    let [first, last] = [0, 29].map(|i| level(&louder[i * STEP..(i + 1) * STEP], 0));
    println!("{first:.1} dB in the first step, {last:.1} dB after half a second");
    assert!(first < last - 5.0 && (last + 12.0).abs() < 2.5);
}
