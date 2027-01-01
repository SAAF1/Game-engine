//! Far sounds come later, and heavy things sound heavy. Measured from the recorded sound. Written before the code, from
//! step 3 of `docs/specs/SOUND-AND-CONTROLS.md`.

use eng_audio::*;
use eng_core::*;
use eng_physics::*;

/// Values of both ears in one simulation step.
const STEP: usize = 1600;
/// A bang that is over within its step, so that every step can be judged alone.
const SHORT: f64 = 0.012;
const LONG: f64 = 4.0;
const TEXT: &str = include_str!("../banks/plain.sounds.ron");

/// Every "thud" is the same plain tone of about 1000 Hz. Equal ones that start together add up exactly.
fn bank(seconds: f64, loudness_db: f64) -> Bank {
    let mut bank = Bank::from_ron(TEXT).unwrap();
    let thud = bank.sounds.get_mut("thud").unwrap();
    (thud.loudness_db, thud.loudness_spread_db, thud.pitch_spread) = (loudness_db, 0.0, 0.0);
    let modes = vec![Mode { hz: 1000.0, fade: 60.0, level: 1.0 }];
    thud.samples = Samples::Made { variants: 1, recipe: Recipe { seconds, modes, noise: vec![] } };
    bank
}

fn bang(id: u64, strength: f64, position: DVec3) -> Event {
    let kind = Kind::Named { sound: "thud".into(), strength };
    Event { id, position, kind, bodies: vec![], mass: None }
}

fn hit(impulse: f64, mass: Option<f64>, position: DVec3) -> Event {
    let kind = Kind::Impact { materials: ["wood".into(), "grass".into()], impulse };
    Event { id: 7, position, kind, bodies: vec![], mass }
}

/// These events in step 0, nothing after.
fn once(events: Vec<Event>) -> impl Fn(usize) -> Vec<Event> {
    move |step| if step == 0 { events.clone() } else { vec![] }
}

/// Plays `steps` steps in still air. Both the place of the ears and the events depend on the step.
fn play(bank: Bank, steps: usize, ears: impl Fn(usize) -> DVec3, events: impl Fn(usize) -> Vec<Event>) -> Player {
    let mut player = Player::record(bank).unwrap();
    for step in 0..steps {
        let listener = Listener { position: ears(step), rotation: DQuat::IDENTITY };
        player.step(&listener, &events(step), &Weather::default(), &Open).unwrap();
    }
    player
}

fn still(_: usize) -> DVec3 {
    DVec3::ZERO
}

fn peak(sound: &[f32]) -> f64 {
    sound.iter().fold(0.0f64, |p, v| p.max(f64::from(v.abs())))
}

/// The first step in which something is heard.
fn first(sound: &[f32]) -> Option<usize> {
    let least = peak(sound) / 100.0;
    sound.iter().position(|v| f64::from(v.abs()) > least).map(|at| at / STEP)
}

/// Give or take one step, as the plan allows.
fn near(step: Option<usize>, expected: usize) -> bool {
    step.is_some_and(|step| step.abs_diff(expected) <= 1)
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// Waves per second in the left ear, over the half second that begins at step `from`.
fn hz(sound: &[f32], from: usize) -> f64 {
    let left: Vec<f32> = sound[from * STEP..(from + 30) * STEP].iter().step_by(2).copied().collect();
    left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 * 2.0
}

#[test]
fn sound_takes_its_time() {
    for (metres, expected) in [(0.0f64, 0), (1.0, 0), (1.9, 0), (5.0, 1), (57.0, 10), (171.5, 30), (600.0, 105)] {
        let player = play(bank(SHORT, 10.0), 120, still, once(vec![bang(1, 1.0, DVec3::X * metres)]));
        let sound = player.recording();
        let heard = first(sound);
        println!("{metres} m: heard after {heard:?} steps");
        assert!(near(heard, expected), "{metres} m: {heard:?}, not {expected}");
        assert!(metres >= 2.0 || heard == Some(0), "{metres} m away is at once");
        let ear = |side: usize| peak(&sound.iter().skip(side).step_by(2).copied().collect::<Vec<_>>());
        assert!(metres < 2.0 || ear(1) > 2.0 * ear(0), "it is on the right");
    }
    // Until it is here it is on its way, and doesn't take a voice.
    let count = |steps: usize| {
        let player = play(bank(LONG, 10.0), steps, still, once(vec![bang(1, 1.0, DVec3::X * 171.5)]));
        (player.on_the_way(), player.playing(), player.dropped())
    };
    assert_eq!((count(1), count(25), count(35)), ((1, 0, 0), (1, 0, 0), (0, 1, 0)));
}

/// What counts is where the listener is when the sound gets there, not where they were at the bang.
#[test]
fn moving_ears_hear_it_sooner_or_later() {
    let after = |away: &dyn Fn(f64) -> f64| {
        let ears = |step: usize| DVec3::Z * away(step as f64);
        first(play(bank(SHORT, 10.0), 80, ears, once(vec![bang(1, 1.0, DVec3::ZERO)])).recording())
    };
    for (how, heard, expected) in [
        ("stays", after(&|_| 171.5), 30),
        ("flies away at 100 m/s", after(&|k| 171.5 + 100.0 * DT * k), 42),
        ("comes at 100 m/s", after(&|k| 171.5 - 100.0 * DT * k), 23),
        ("comes at 300 m/s, still slower than sound", after(&|k| 171.5 - 300.0 * DT * k), 16),
        ("flies away from step 20 on", after(&|k| 171.5 + 100.0 * DT * (k - 20.0).max(0.0)), 35),
        ("jumps to twice as far in step 10", after(&|k| if k < 10.0 { 171.5 } else { 343.0 }), 60),
    ] {
        println!("a listener who {how}: {heard:?}");
        assert!(near(heard, expected), "a listener who {how}: {heard:?}, not {expected}");
    }
}

#[test]
fn a_camera_cut_starts_no_crowd() {
    const CUT: usize = 150;
    // One bang in every step. From 600 m to 100 m away, the cut skips about 87 of them.
    let ears = |step: usize| DVec3::Z * if step < CUT { 600.0 } else { 100.0 };
    let player = play(bank(SHORT, 10.0), 200, ears, |step| vec![bang(step as u64, 1.0, DVec3::ZERO)]);
    let one = play(bank(SHORT, 10.0), 40, |_| DVec3::Z * 100.0, once(vec![bang(1, 1.0, DVec3::ZERO)]));
    let one = peak(one.recording());
    let count = |step: usize| (peak(&player.recording()[step * STEP..(step + 1) * STEP]) / one).round() as usize;
    let begin: Vec<usize> = (CUT..200).map(count).collect();
    println!("sounds that begin in each step from the cut on: {begin:?}");
    assert!(begin[..3].iter().sum::<usize>() <= 3, "the cut starts a crowd");
    assert!(begin[3..].iter().all(|n| *n == 1), "what hadn't passed yet must still come, one in each step");

    // What happens beside the camera in the step of the cut is new, so it is heard.
    let ears = |step: usize| DVec3::Z * if step == 0 { 600.0 } else { 0.0 };
    let beside = |step: usize| if step == 1 { vec![bang(1, 1.0, DVec3::X)] } else { vec![] };
    assert_eq!(first(play(bank(SHORT, 10.0), 5, ears, beside).recording()), Some(1));
}

#[test]
fn of_too_many_the_loudest_are_heard() {
    let strength = |i: u64| (500 + i) as f64 / 1000.0;
    let hear = |order: Vec<u64>| {
        let events = order.into_iter().map(|i| bang(i, strength(i), DVec3::NEG_Z * 171.5)).collect();
        play(bank(SHORT, 8.0), 40, still, once(events))
    };
    let best = peak(hear((968..1000).collect()).recording());
    assert!(best < 0.9, "the limiter would hide the difference");
    for (order, ids) in [
        ("rising", (0..1000).collect::<Vec<u64>>()),
        ("falling", (0..1000).rev().collect()),
        ("mixed", (0..1000).map(|i| i * 617 % 1000).collect()),
    ] {
        let player = hear(ids);
        let less = db(best / peak(player.recording()));
        println!("{order}: {less:.2} dB below the loudest 32 alone, {} dropped", player.dropped());
        assert!(near(first(player.recording()), 30));
        assert!(less.abs() < 0.1, "{order}: others than the loudest 32 were heard");
        assert_eq!((player.dropped(), player.on_the_way()), (968, 0), "{order}: each one lost is counted once");
    }
    // A late one that is weaker at its source, but louder here because it is nearer, finds its place too.
    let events = |step: usize| -> Vec<Event> {
        match step {
            0 => (0..1000).map(|i| bang(i, 1.0, DVec3::NEG_Z * 600.0)).collect(),
            1 => vec![bang(5000, 0.5, DVec3::NEG_Z * 100.0)],
            _ => vec![],
        }
    };
    let heard = first(play(bank(SHORT, 10.0), 60, still, events).recording());
    assert!(near(heard, 19), "the near one came at {heard:?}");
}

#[test]
fn flying_away_doesnt_fill_the_memory() {
    // Slower and faster than sound. 200 m behind the listener, so that nothing arrives in this time.
    for speed in [300.0f64, 400.0] {
        let ears = |step: usize| DVec3::Z * speed * DT * step as f64;
        let events = |step: usize| {
            (0..100).map(|i| bang((step * 100 + i) as u64, 1.0, ears(step) - DVec3::Z * 200.0)).collect::<Vec<_>>()
        };
        let [half, all] = [100, 200].map(|steps| {
            let player = play(bank(SHORT, 10.0), steps, ears, events);
            assert_eq!(peak(player.recording()), 0.0);
            let waiting = player.on_the_way();
            assert_eq!(waiting as u64 + player.dropped(), steps as u64 * 100, "each one pushed out is counted");
            waiting
        });
        println!("{speed} m/s: {half} on their way after 10,000 bangs, {all} after 20,000");
        assert!(all > 0 && all <= half.max(1000), "the list grows without end");
    }
}

#[test]
fn heavy_hits_grow_louder_but_gently() {
    let hear = |impulse: f64| {
        let event = hit(impulse, None, DVec3::NEG_Z * 171.5);
        peak(play(bank(SHORT, -30.0), 40, still, once(vec![event])).recording())
    };
    assert!((db(hear(1000.0) / hear(500.0)) - 6.02).abs() < 0.3, "as before up to 1,000 Ns");
    let points = [1e3, 1.1e3, 2e3, 5e3, 1e4, 2e4, 5e4, 1e5];
    let levels = points.map(hear);
    assert!(levels[7] < 0.9, "the limiter would hide the difference");
    for (level, point) in levels.windows(2).zip(points.windows(2)) {
        let (louder, before) = (db(level[1] / level[0]), db(point[1] / point[0]));
        println!("{} to {} Ns: {louder:.2} dB louder", point[0], point[1]);
        assert!(louder > 0.0 && louder < before, "it must grow, but more gently than below 1,000 Ns");
    }
    for tenfold in [levels[4] / levels[0], levels[7] / levels[4]] {
        assert!(db(tenfold) > 1.0 && db(tenfold) < 20.0, "{:.1} dB for ten times the blow", db(tenfold));
    }
    for impulse in [2e5, 1e6, 1e9] {
        assert!(db(hear(impulse) / levels[7]).abs() < 0.01, "{impulse} Ns should be as loud as 100,000");
    }
}

#[test]
fn pitch_falls_with_the_mass() {
    let plain = bank(LONG, -8.0);
    assert!(plain.pitch_falls > 0.0, "the plain bank turns it on");
    let off = Bank { pitch_falls: 0.0, ..plain.clone() };
    let hear = |bank: &Bank, mass: Option<f64>| {
        hz(play(bank.clone(), 40, still, once(vec![hit(100.0, mass, DVec3::NEG_Z)])).recording(), 5)
    };
    let same = |a: f64, b: f64| (a / b - 1.0).abs() < 0.01;
    let usual = hear(&off, None);
    assert!((900.0..1100.0).contains(&usual));
    assert!(same(hear(&plain, None), usual), "if the mass isn't known, the pitch stays");
    assert!(same(hear(&plain, Some(plain.pitch_mass_kg)), usual), "at this mass the sample plays as it is");
    for mass in [1.0, 1000.0, 20_000.0] {
        assert!(same(hear(&off, Some(mass)), usual), "0 turns it off, also for {mass} kg");
    }
    let [light, tonne, heavy] = [1.0, 1000.0, 20_000.0].map(|mass| hear(&plain, Some(mass)));
    println!("1 kg {light} Hz, 1 t {tonne} Hz, 20 t {heavy} Hz, unknown {usual} Hz");
    assert!(light >= tonne && heavy < 0.97 * tonne);

    // Banks from before know neither number.
    let old: Vec<&str> = TEXT.lines().filter(|l| !l.contains("pitch_falls") && !l.contains("pitch_mass_kg")).collect();
    assert_eq!(Bank::from_ron(&old.join("\n")).unwrap().pitch_falls, 0.0);
}

#[test]
fn an_impossible_mass_is_refused() {
    let mut player = Player::record(bank(SHORT, 0.0)).unwrap();
    let listener = Listener { position: DVec3::ZERO, rotation: DQuat::IDENTITY };
    for mass in [0.0, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let events = [bang(1, 1.0, DVec3::X * 50.0), hit(100.0, Some(mass), DVec3::X * 50.0)];
        assert!(player.step(&listener, &events, &Weather::default(), &Open).is_err(), "{mass} kg");
        assert_eq!((player.on_the_way(), player.recording().len()), (0, 0), "a refused step must do nothing");
    }
}

fn block(kind: BodyKind, half: Vec3, height: f64, mass: f64) -> BodyDesc {
    BodyDesc {
        kind,
        layer: if kind == BodyKind::Static { Layer::World } else { Layer::Prop },
        shape: Shape::Box { half },
        pose: Pose { position: DVec3::Y * height, ..Pose::IDENTITY },
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.6,
        restitution: 0.0,
        continuous: false,
    }
}

/// Wooden blocks on wide ground of grass, heard through `Foley`.
struct Scene {
    world: World,
    foley: Foley,
    player: Player,
    tick: u64,
    masses: Vec<Option<f64>>,
}

impl Scene {
    fn new(bank: Bank) -> Self {
        let (world, foley) = (World::new(), Foley::new(&bank));
        let mut scene = Self { world, foley, player: Player::record(bank).unwrap(), tick: 0, masses: vec![] };
        scene.add(&block(BodyKind::Static, Vec3::new(200.0, 1.0, 200.0), -1.0, 0.0), "grass");
        scene
    }

    fn add(&mut self, desc: &BodyDesc, material: &str) {
        let id = self.world.add_body(desc).unwrap();
        self.foley.made_of(id, material).unwrap();
    }

    /// A cube of 1 m whose lower side is at this height.
    fn cube(&mut self, height: f64, mass: f64) {
        self.add(&block(BodyKind::Dynamic, Vec3::splat(0.5), height + 0.5, mass), "wood");
    }

    fn hear(&mut self, steps: usize, ears: DVec3) -> Vec<f32> {
        let start = self.player.recording().len();
        for _ in 0..steps {
            self.world.step().unwrap();
            self.tick += 1;
            let events = self.foley.listen(&self.world, &[], self.tick);
            self.masses.extend(events.iter().map(|e| e.mass));
            let listener = Listener { position: ears, rotation: DQuat::IDENTITY };
            let space = Physical { world: &self.world, ignore: &[] };
            self.player.step(&listener, &events, &Weather::default(), &space).unwrap();
        }
        self.player.recording()[start..].to_vec()
    }
}

#[test]
fn a_far_landing_is_heard_later() {
    let land = |ears: DVec3| {
        let mut scene = Scene::new(Bank::from_ron(TEXT).unwrap());
        scene.cube(5.0, 200.0);
        first(&scene.hear(150, ears)).expect("it lands in silence")
    };
    // Right above where it lands, less than 2 m away.
    let (here, far) = (land(DVec3::Y * 1.2), land(DVec3::new(0.0, 1.2, 170.0)));
    println!("landing heard in step {here} beside it, in step {far} from 170 m");
    assert!(near(Some(far), here + 30));
}

#[test]
fn a_block_of_20_t_sounds_lower_and_louder_than_one_of_1_t() {
    let fall = |mass: f64| {
        let mut scene = Scene::new(bank(LONG, -66.0));
        scene.cube(2.0, mass);
        let sound = scene.hear(100, DVec3::new(0.0, 1.2, 4.0));
        let landed = first(&sound).expect("it lands in silence");
        assert!(scene.masses.iter().all(|m| m.is_some_and(|m| (m / mass - 1.0).abs() < 0.01)), "{:?}", scene.masses);
        (hz(&sound, landed + 3), peak(&sound))
    };
    let (small, big) = (fall(1000.0), fall(20_000.0));
    println!("1 t: {} Hz, 20 t: {} Hz and {:.1} dB louder", small.0, big.0, db(big.1 / small.1));
    assert!(big.0 < 0.97 * small.0 && db(big.1 / small.1) > 1.0);

    // The mass is that of the thing that fell, not of what it fell on.
    let mut scene = Scene::new(bank(LONG, -66.0));
    scene.cube(0.0, 20_000.0);
    scene.cube(3.0, 20.0);
    scene.hear(120, DVec3::new(0.0, 1.2, 4.0));
    assert!(!scene.masses.is_empty() && scene.masses.iter().all(|m| m.is_some_and(|m| (m - 20.0).abs() < 0.2)));
}

#[test]
fn heavy_things_at_rest_are_silent() {
    let ears = DVec3::new(0.0, 1.2, 4.0);
    let mut scene = Scene::new(Bank::from_ron(TEXT).unwrap());
    scene.cube(0.0, 20_000.0);
    scene.cube(1.0, 20_000.0);
    assert!(peak(&scene.hear(120, ears)) < 1e-3, "a stack that only stands there");
    scene.cube(3.0, 20_000.0);
    assert!(peak(&scene.hear(240, ears)) > 0.05, "a third one falls on it");
    assert!(peak(&scene.hear(180, ears)) < 1e-3, "all three rest again");
}
