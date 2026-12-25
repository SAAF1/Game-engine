//! Hits and footsteps of a physics world, measured from the recorded sound. Nothing here counts events, so every test
//! fails when its sound can't be heard.

use eng_audio::*;
use eng_core::*;
use eng_physics::*;

/// Values of both ears in one simulation step.
const STEP: usize = 1600;
/// The softest sound that counts as one, as the average level of a simulation step. The softest footstep of the
/// bank is ten times as loud from 1.7 m.
const AUDIBLE: f64 = 3e-4;

const TEXT: &str = include_str!("../banks/plain.sounds.ron");

fn bank() -> Bank {
    Bank::from_ron(TEXT).unwrap()
}

/// The bank with only these sounds left loud enough to hear.
fn only(names: &[&str]) -> Bank {
    let mut bank = bank();
    for (name, sound) in &mut bank.sounds {
        if !names.contains(&name.as_str()) {
            sound.loudness_db = -80.0;
        }
    }
    bank
}

fn at(x: f64, y: f64, z: f64) -> Pose {
    Pose { position: DVec3::new(x, y, z), ..Pose::IDENTITY }
}

fn block(x: f32, y: f32, z: f32) -> Shape {
    Shape::Box { half: Vec3::new(x, y, z) }
}

fn fixed(shape: Shape, pose: Pose) -> BodyDesc {
    BodyDesc {
        kind: BodyKind::Static,
        layer: Layer::World,
        shape,
        pose,
        motion: Motion::default(),
        mass: 0.0,
        center_of_mass: None,
        friction: 0.6,
        restitution: 0.0,
        continuous: false,
    }
}

fn loose(shape: Shape, pose: Pose, mass: f64) -> BodyDesc {
    BodyDesc { kind: BodyKind::Dynamic, layer: Layer::Prop, mass, ..fixed(shape, pose) }
}

struct Scene {
    world: World,
    foley: Foley,
    player: Player,
    people: Vec<CharacterId>,
    tick: u64,
}

impl Scene {
    fn new(bank: Bank) -> Self {
        let foley = Foley::new(&bank);
        Self { world: World::new(), foley, player: Player::record(bank).unwrap(), people: vec![], tick: 0 }
    }

    /// With ground at height 0.
    fn on(bank: Bank, material: &str) -> Self {
        let mut scene = Self::new(bank);
        scene.add(&fixed(block(200.0, 1.0, 200.0), at(0.0, -1.0, 0.0)), material);
        scene
    }

    fn add(&mut self, desc: &BodyDesc, material: &str) -> BodyId {
        let id = self.world.add_body(desc).unwrap();
        self.foley.made_of(id, material).unwrap();
        id
    }

    fn person(&mut self, x: f64, y: f64, z: f64) -> CharacterId {
        let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, y, z) };
        let id = self.world.add_character(&desc).unwrap();
        self.people.push(id);
        id
    }

    fn walk(&mut self, who: CharacterId, x: f64) {
        self.world.set_character_input(who, CharacterInput { walk: DVec3::X * x, ..Default::default() }).unwrap();
    }

    fn step(&mut self, ears: DVec3) {
        self.world.step().unwrap();
        self.tick += 1;
        let events = self.foley.listen(&self.world, &self.people, self.tick);
        let listener = Listener { position: ears, rotation: DQuat::IDENTITY };
        let space = Physical { world: &self.world, ignore: &[] };
        self.player.step(&listener, &events, &Weather::default(), &space).unwrap();
    }

    /// What someone at `ears` hears in these seconds.
    fn hear(&mut self, seconds: f64, ears: DVec3) -> Vec<f32> {
        let start = self.player.recording().len();
        for _ in 0..(seconds / DT).round() as usize {
            self.step(ears);
        }
        self.player.recording()[start..].to_vec()
    }

    /// The same, with the ears of a person.
    fn follow(&mut self, seconds: f64, who: CharacterId) -> Vec<f32> {
        let start = self.player.recording().len();
        for _ in 0..(seconds / DT).round() as usize {
            let feet = self.world.character(who).unwrap().position;
            self.step(feet + DVec3::Y * 1.7);
        }
        self.player.recording()[start..].to_vec()
    }
}

/// Average level of each simulation step.
fn levels(sound: &[f32]) -> Vec<f64> {
    let level = |s: &[f32]| (s.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / s.len() as f64).sqrt();
    sound.chunks(STEP).map(level).collect()
}

fn loudest(sound: &[f32]) -> f64 {
    levels(sound).into_iter().fold(0.0, f64::max)
}

/// How many sounds begin: steps at least twice as loud as the one before.
fn beginnings(sound: &[f32]) -> usize {
    let levels = levels(sound);
    let begins = |i: usize| levels[i] > AUDIBLE && (i == 0 || levels[i] > 2.0 * levels[i - 1]);
    // A sound that begins late in a step gets louder in the next one too.
    (0..levels.len()).filter(|i| begins(*i) && !(*i > 0 && begins(*i - 1))).count()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

const NEAR: DVec3 = DVec3::new(0.0, 1.7, 4.0);

#[test]
fn a_landing_is_one_thud() {
    let table = || {
        let leg = |x: f64, z: f64| (at(x, 0.0, z), block(0.1, 0.4, 0.1));
        Shape::Compound {
            parts: vec![
                (at(0.0, 0.5, 0.0), block(0.8, 0.1, 0.8)),
                leg(0.7, 0.7),
                leg(-0.7, 0.7),
                leg(0.7, -0.7),
                leg(-0.7, -0.7),
            ],
        }
    };
    let crate_ = || block(0.4, 0.4, 0.4);
    // A click instead of the thud, too short to cover up a second one.
    let mut click = only(&["thud"]);
    let Some(Sound { samples: Samples::Made { recipe, .. }, .. }) = click.sounds.get_mut("thud") else { panic!() };
    *recipe = Recipe { seconds: 0.01, modes: vec![Mode { hz: 1000.0, fade: 0.01, level: 1.0 }], noise: vec![] };
    for height in [0.7, 1.0, 1.6, 2.5, 5.0] {
        // Tilted a little, the corners land one after the other.
        for tilt_deg in [0.0f64, 0.3, 1.0, 2.0] {
            for (name, shape) in [("crate", crate_()), ("table", table())] {
                let mut scene = Scene::on(click.clone(), "grass");
                let tilt = DQuat::from_rotation_z(tilt_deg.to_radians()) * DQuat::from_rotation_x(tilt_deg / 100.0);
                scene.add(&loose(shape, Pose { rotation: tilt, ..at(0.0, height, 0.0) }, 60.0), "wood");
                let sound = scene.hear(2.5, NEAR);
                let landed = levels(&sound).iter().position(|level| *level > AUDIBLE).expect("it lands in silence");
                // After that it may well bounce: a table from 5 m does, half a second later.
                let thuds = beginnings(&sound[landed * STEP..(landed + 24) * STEP]);
                assert_eq!(thuds, 1, "a {name} from {height} m, tilted by {tilt_deg} degrees");
            }
        }
    }
}

#[test]
fn harder_landings_are_louder() {
    let fall = |height: f64| {
        let mut scene = Scene::on(only(&["thud"]), "grass");
        scene.add(&loose(block(0.4, 0.4, 0.4), at(0.0, 0.4 + height, 0.0), 40.0), "wood");
        loudest(&scene.hear(2.0, NEAR))
    };
    // Four times as high is twice as fast.
    let louder = db(fall(2.0) / fall(0.5));
    println!("{louder:.1} dB");
    assert!((3.0..9.0).contains(&louder));
}

#[test]
fn a_tumbling_crate_thuds_a_few_times_and_then_rests() {
    let mut scene = Scene::on(bank(), "grass");
    let tilted = Pose { rotation: DQuat::from_rotation_z(0.6) * DQuat::from_rotation_x(0.4), ..at(0.0, 2.0, 0.0) };
    scene.add(&loose(block(0.4, 0.4, 0.4), tilted, 60.0), "wood");
    let thuds = beginnings(&scene.hear(4.0, NEAR));
    let later = loudest(&scene.hear(3.0, NEAR));
    println!("{thuds} thuds");
    assert!((1..=4).contains(&thuds));
    assert!(later < AUDIBLE, "it rests and still sounds");
}

#[test]
fn things_that_lie_there_are_silent_until_something_falls() {
    for mass in [5.0, 500.0, 50_000.0] {
        let mut scene = Scene::on(bank(), "stone");
        for i in 0..6 {
            scene.add(&loose(block(0.5, 0.5, 0.5), at(f64::from(i) * 1.5 - 4.0, 0.5, -1.0), mass), "wood");
        }
        // Two on top of others.
        scene.add(&loose(block(0.5, 0.5, 0.5), at(-4.0, 1.5, -1.0), mass), "wood");
        scene.add(&loose(block(0.5, 0.5, 0.5), at(-2.5, 1.5, -1.0), mass), "wood");
        assert!(loudest(&scene.hear(2.0, NEAR)) < AUDIBLE, "{mass} kg");
        scene.add(&loose(block(0.5, 0.5, 0.5), at(0.0, 3.0, 1.0), mass), "wood");
        assert!(loudest(&scene.hear(2.0, NEAR)) > 10.0 * AUDIBLE, "{mass} kg");
    }
}

/// Seen from afar, the ground is nearly in line with whatever lies on it, and a hard hit goes a little way into it.
#[test]
fn flat_ground_muffles_nothing_that_lands_on_it() {
    let hear = |ears: DVec3, open: bool| {
        let mut scene = Scene::on(only(&["thud"]), "grass");
        scene.add(&loose(block(0.4, 0.4, 0.4), at(0.0, 12.0, 0.0), 60.0), "wood");
        if open {
            // Somebody else has to listen, because `Scene` asks its world for walls.
            for _ in 0..120 {
                scene.world.step().unwrap();
                let events = scene.foley.listen(&scene.world, &[], scene.tick + 1);
                scene.tick += 1;
                let listener = Listener { position: ears, rotation: DQuat::IDENTITY };
                scene.player.step(&listener, &events, &Weather::default(), &Open).unwrap();
            }
            return loudest(scene.player.recording());
        }
        loudest(&scene.hear(2.0, ears))
    };
    for distance in [3.0, 20.0, 60.0] {
        let ears = DVec3::new(0.0, 1.7, distance);
        let (real, open) = (hear(ears, false), hear(ears, true));
        assert!(real > AUDIBLE && db(open / real).abs() < 0.1, "{distance} m: {:.1} dB", db(open / real));
    }
}

/// Ground, four walls and a roof in a single body, as a map often is. A crate falls outside, on the roof or indoors.
#[test]
fn walls_muffle_what_lands_on_the_ground_they_stand_on() {
    let hear = |walls: bool, drop: DVec3, ears: DVec3| {
        let mut parts = vec![(at(0.0, -1.0, 0.0), block(100.0, 1.0, 100.0))];
        if walls {
            parts.extend([
                (at(3.0, 1.5, 0.0), block(0.1, 1.5, 3.0)),
                (at(-3.0, 1.5, 0.0), block(0.1, 1.5, 3.0)),
                (at(0.0, 1.5, 3.0), block(3.0, 1.5, 0.1)),
                (at(0.0, 1.5, -3.0), block(3.0, 1.5, 0.1)),
                (at(0.0, 3.1, 0.0), block(3.1, 0.1, 3.1)),
            ]);
        }
        let mut scene = Scene::new(only(&["thud"]));
        scene.add(&fixed(Shape::Compound { parts }, Pose::IDENTITY), "grass");
        let fall = Pose { position: drop, ..Pose::IDENTITY };
        scene.add(&loose(block(0.3, 0.3, 0.3), fall, 40.0), "wood");
        loudest(&scene.hear(1.5, ears))
    };
    let (indoors, outdoors) = (DVec3::new(0.0, 1.7, 0.0), DVec3::new(12.0, 1.7, 0.0));
    let [beside, inside, roof] = [DVec3::new(6.0, 1.5, 0.0), DVec3::new(0.0, 1.5, -1.5), DVec3::new(0.0, 4.5, 0.0)];
    let quieter = |drop: DVec3, ears: DVec3| {
        let (free, behind) = (hear(false, drop, ears), hear(true, drop, ears));
        assert!(behind > AUDIBLE && free > 10.0 * AUDIBLE);
        db(free / behind)
    };
    let outside = quieter(beside, indoors);
    println!("a wall takes {outside:.1} dB");
    assert!(outside > 10.0);
    assert!(quieter(beside, outdoors).abs() < 0.1, "nothing is in between");
    assert!(quieter(inside, indoors).abs() < 0.1, "nothing is in between");
    // As far above the roof as below it.
    let (below, above) = (hear(true, roof, indoors), hear(true, roof, DVec3::Y * 5.0));
    println!("a roof takes {:.1} dB", db(above / below));
    assert!(below > AUDIBLE && above > 4.0 * below);
}

#[test]
fn footsteps_follow_the_distance_and_people_who_run_take_longer_ones() {
    // Speed, footsteps in 8 s. Real people take about 2 a second when they walk and 4 to 5 when they sprint.
    for (speed, fewest, most) in [(0.5, 7, 11), (1.5, 15, 17), (3.0, 21, 24), (6.0, 30, 34)] {
        let mut scene = Scene::on(only(&["step"]), "grass");
        let who = scene.person(-30.0, 0.0, 0.0);
        assert!(loudest(&scene.follow(1.0, who)) < AUDIBLE, "they stand still");
        scene.walk(who, speed);
        let steps = beginnings(&scene.follow(8.0, who));
        println!("{speed} m/s: {steps} footsteps in 8 s");
        assert!((fewest..=most).contains(&steps), "{speed} m/s: {steps}");
        scene.walk(who, 0.0);
        scene.follow(0.5, who);
        assert!(loudest(&scene.follow(2.0, who)) < AUDIBLE, "they stand still again");
    }
    // Feet that only creep make no sound.
    let mut scene = Scene::on(only(&["step"]), "grass");
    let who = scene.person(0.0, 0.0, 0.0);
    scene.walk(who, 0.12);
    assert!(loudest(&scene.follow(8.0, who)) < AUDIBLE);
}

#[test]
fn the_ground_chooses_the_footstep() {
    let walk = |material: &str, heard: &str| {
        let mut scene = Scene::on(only(&[heard]), material);
        let who = scene.person(0.0, 0.0, 0.0);
        scene.walk(who, 1.5);
        beginnings(&scene.follow(4.0, who))
    };
    assert!((7..=9).contains(&walk("wood", "step on wood")) && walk("wood", "step") == 0);
    assert!((7..=9).contains(&walk("grass", "step")) && walk("grass", "step on wood") == 0);
    assert!((7..=9).contains(&walk("stone", "step")), "stone isn't listed, so it sounds like the others");
}

/// A deck that drives, turns and heaves.
#[test]
fn only_steps_over_the_deck_count_not_its_own_way() {
    let ride = |speed: f64| {
        let mut scene = Scene::new(only(&["step on wood"]));
        let deck = BodyDesc {
            kind: BodyKind::Kinematic,
            layer: Layer::Hull,
            mass: 1e5,
            ..fixed(block(30.0, 0.5, 5.0), at(0.0, -0.5, 0.0))
        };
        let deck = scene.add(&deck, "wood");
        let who = scene.person(-10.0, 0.0, 0.0);
        let mut heard = Vec::new();
        for i in 0..600u32 {
            let t = f64::from(i + 1) * DT;
            let target = Pose {
                position: DVec3::new(6.0 * t, -0.5 + 0.5 * (t * 0.8).sin(), 0.0),
                rotation: DQuat::from_rotation_y(0.05 * t) * DQuat::from_rotation_z(0.1 * (t * 0.9).sin()),
            };
            scene.world.move_kinematic(deck, target).unwrap();
            // The deck gets going at once, so feet slip at first.
            scene.walk(who, if i > 120 { speed } else { 0.0 });
            let sound = scene.follow(DT, who);
            if i > 120 {
                heard.extend(sound);
            }
        }
        (loudest(&heard), beginnings(&heard))
    };
    assert!(ride(0.0).0 < AUDIBLE, "they stand still on it");
    let steps = ride(1.5).1;
    println!("{steps} footsteps in 8 s on the deck");
    assert!((15..=18).contains(&steps));
}

/// Feet that slide or fly don't walk, and don't catch up on their footsteps afterwards.
#[test]
fn slides_and_falls_have_no_footsteps() {
    // 40 m down a slope of 60 degrees, then flat ground.
    let mut scene = Scene::on(only(&["step"]), "grass");
    let slope = Pose { rotation: DQuat::from_rotation_z(-60f64.to_radians()), ..at(-10.0, 17.32, 0.0) };
    scene.add(&fixed(block(20.0, 0.1, 5.0), slope), "grass");
    let who = scene.person(-18.0, 32.5, 0.0);
    let sound = scene.follow(12.0, who);
    let end = scene.world.character(who).unwrap().position;
    println!("slid to {end:.1}, {} sounds", beginnings(&sound));
    assert!(end.y < 0.1);
    assert_eq!(beginnings(&sound), 1, "the feet land once at the bottom");

    // Off a cliff of 40 m while they run.
    let mut scene = Scene::on(only(&["step"]), "grass");
    scene.add(&fixed(block(5.0, 20.0, 5.0), at(-5.0, 20.0, 0.0)), "grass");
    let who = scene.person(-0.5, 40.0, 0.0);
    scene.walk(who, 3.0);
    scene.follow(1.5, who);
    scene.walk(who, 0.0);
    let sound = scene.follow(4.0, who);
    assert!(scene.world.character(who).unwrap().position.y < 0.1);
    assert_eq!(beginnings(&sound), 1, "they land once");
    println!("landing {:.4}", loudest(&sound));
}

#[test]
fn feet_are_heard_on_the_way_up_and_down_stairs() {
    let mut scene = Scene::on(only(&["step"]), "grass");
    for i in 0..20u8 {
        let top = 0.2 * f64::from(10 - (i.abs_diff(10)));
        scene.add(&fixed(block(0.15, 1.0, 2.0), at(2.0 + 0.3 * f64::from(i), top - 1.0, 0.0)), "stone");
    }
    let who = scene.person(0.0, 0.0, 0.0);
    scene.walk(who, 1.5);
    let steps = beginnings(&scene.follow(6.0, who));
    let gone = scene.world.character(who).unwrap().position.x;
    println!("{steps} footsteps over {gone:.1} m of stairs");
    assert!(gone > 8.5 && (10..=14).contains(&steps));
}

#[test]
fn everybody_near_is_heard() {
    let mut scene = Scene::on(only(&["step"]), "grass");
    for x in [-3.0, 3.0] {
        let who = scene.person(x, 0.0, -1.0);
        scene.world.set_character_input(who, CharacterInput { walk: DVec3::Z, ..Default::default() }).unwrap();
    }
    let sound = scene.hear(2.0, DVec3::Y * 1.7);
    let ear = |n: usize| sound.iter().skip(n).step_by(2).map(|v| f64::from(*v).powi(2)).sum::<f64>().sqrt();
    let both = loudest(&sound);
    println!("left {:.3}, right {:.3}", ear(0), ear(1));
    assert!(both > AUDIBLE && (0.5..2.0).contains(&(ear(0) / ear(1))));
}

#[test]
fn a_thing_that_breaks_when_it_hits_is_still_heard() {
    let mut scene = Scene::on(bank(), "stone");
    let ball = scene.add(&loose(Shape::Sphere { radius: 0.1 }, at(0.0, 2.0, 0.0), 20.0), "metal");
    while !scene.world.contacts().iter().any(|c| c.started) {
        assert!(scene.tick < 120);
        scene.step(NEAR);
    }
    // The game takes it away before anybody listens to the step, so do that step again.
    let mut again = Scene::on(only(&["metal-on-stone"]), "stone");
    let id = again.add(&loose(Shape::Sphere { radius: 0.1 }, at(0.0, 2.0, 0.0), 20.0), "metal");
    assert_eq!(id, ball);
    for _ in 1..scene.tick {
        again.step(NEAR);
    }
    again.world.step().unwrap();
    again.world.remove_body(id).unwrap();
    let events = again.foley.listen(&again.world, &[], 500);
    let listener = Listener { position: NEAR, rotation: DQuat::IDENTITY };
    let start = again.player.recording().len();
    again.player.step(&listener, &events, &Weather::default(), &Open).unwrap();
    assert!(loudest(&again.player.recording()[start..]) > 10.0 * AUDIBLE);
}

#[test]
fn wrong_names_are_refused_before_anything_sounds() {
    let refused = |from: &str, to: &str| {
        assert!(TEXT.contains(from), "{from}");
        Bank::from_ron(&TEXT.replace(from, to)).unwrap_err().to_string()
    };
    assert!(refused("\"wood\": \"step on wood\"", "\"wood\": \"step on wod\"").contains("`step on wod`"));
    assert!(refused("other: \"step\"", "other: \"stp\"").contains("`stp`"));
    assert!(refused("stride_m: 0.75", "stride_m: 0.0").contains("stride_m"));
    let mut foley = Foley::new(&bank());
    let problem = foley.made_of(BodyId(1), "wod").unwrap_err().to_string();
    assert!(problem.contains("`wod`"), "{problem}");
    for material in ["wood", "stone", "metal", "grass"] {
        foley.made_of(BodyId(1), material).unwrap();
    }
}
