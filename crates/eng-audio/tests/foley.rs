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
    let click = clicks(&["thud"]);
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
fn footsteps_follow_the_distance_and_nobody_shuffles_aloud() {
    // Runners take the short steps of walkers until there is a clip for running, so they make 9 a second.
    for speed in [0.5, 1.5, 3.0, 6.0] {
        let mut scene = Scene::on(clicks(&["step"]), "grass");
        let who = scene.person(-30.0, 0.0, 0.0);
        assert!(loudest(&scene.follow(1.0, who)) < AUDIBLE, "they stand still");
        scene.walk(who, speed);
        let steps = beginnings(&scene.follow(8.0, who));
        println!("{speed} m/s: {steps} footsteps in 8 s");
        let wanted = 8.0 * speed / STEP_LENGTH;
        assert!((steps as f64 - wanted).abs() <= 1.5, "{speed} m/s: {steps} instead of {wanted:.1}");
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
    assert!((8..=10).contains(&walk("wood", "step on wood")) && walk("wood", "step") == 0);
    assert!((8..=10).contains(&walk("grass", "step")) && walk("grass", "step on wood") == 0);
    assert!((8..=10).contains(&walk("stone", "step")), "stone isn't listed, so it sounds like the others");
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
    assert!((18..=20).contains(&steps));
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
    // Up and down counts in part, as on a slope.
    assert!(gone > 8.5 && (15..=19).contains(&steps));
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
    for ball_first in [false, true] {
        let mut scene = Scene::new(only(&["metal-on-stone"]));
        let ball = loose(Shape::Sphere { radius: 0.1 }, at(0.0, 2.0, 0.0), 20.0);
        let ground = fixed(block(20.0, 1.0, 20.0), at(0.0, -1.0, 0.0));
        let ball = if ball_first {
            let ball = scene.add(&ball, "metal");
            scene.add(&ground, "stone");
            ball
        } else {
            scene.add(&ground, "stone");
            scene.add(&ball, "metal")
        };
        // The game takes the ball away before anybody listens to the step in which it hits.
        loop {
            scene.world.step().unwrap();
            scene.tick += 1;
            assert!(scene.tick < 120);
            let hits = scene.world.contacts().iter().any(|c| c.started);
            if hits {
                scene.world.remove_body(ball).unwrap();
            }
            let events = scene.foley.listen(&scene.world, &[], scene.tick);
            let listener = Listener { position: NEAR, rotation: DQuat::IDENTITY };
            scene.player.step(&listener, &events, &Weather::default(), &Open).unwrap();
            if hits {
                break;
            }
        }
        assert!(loudest(scene.player.recording()) > 10.0 * AUDIBLE, "ball first: {ball_first}");
    }
}

#[test]
fn wrong_names_are_refused_before_anything_sounds() {
    let refused = |from: &str, to: &str| {
        assert!(TEXT.contains(from), "{from}");
        Bank::from_ron(&TEXT.replace(from, to)).unwrap_err().to_string()
    };
    assert!(refused("\"wood\": \"step on wood\"", "\"wood\": \"step on wod\"").contains("`step on wod`"));
    assert!(refused("other: \"step\"", "other: \"stp\"").contains("`stp`"));
    let mut foley = Foley::new(&bank());
    let problem = foley.made_of(BodyId(1), "wod").unwrap_err().to_string();
    assert!(problem.contains("`wod`"), "{problem}");
    for material in ["wood", "stone", "metal", "grass"] {
        foley.made_of(BodyId(1), material).unwrap();
    }
}

/// A click instead of each sound, too short to cover up a second one, and always as loud.
fn clicks(names: &[&str]) -> Bank {
    let mut bank = only(names);
    for sound in bank.sounds.values_mut() {
        let recipe = Recipe { seconds: 0.01, modes: vec![Mode { hz: 1000.0, fade: 0.01, level: 1.0 }], noise: vec![] };
        sound.samples = Samples::Made { recipe, variants: 1 };
        (sound.loudness_spread_db, sound.pitch_spread) = (0.0, 0.0);
    }
    bank
}

/// Every triangle and part that something rolls onto is a new contact, but no hit.
#[test]
fn rolling_is_silent() {
    let height_map = || Shape::Ground(HeightGround::from_fn(65, 1.0, |_, _| 0.0));
    let planks = || {
        let plank = |i: i32| (at(f64::from(i) * 0.5, -0.5, 0.0), block(0.25, 0.5, 20.0));
        Shape::Compound { parts: (-60..60).map(plank).collect() }
    };
    let mesh = || {
        let corner = |x: i32, z: i32| Vec3::new(x as f32, 0.0, z as f32);
        let mut vertices = Vec::new();
        for x in -30..30 {
            for z in -5..5 {
                vertices.extend([corner(x, z), corner(x, z + 1), corner(x + 1, z)]);
                vertices.extend([corner(x + 1, z), corner(x, z + 1), corner(x + 1, z + 1)]);
            }
        }
        let triangles = (0..vertices.len() as u32 / 3).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
        Shape::Mesh { vertices, triangles }
    };
    for (name, ground) in [("height map", height_map()), ("planks", planks()), ("mesh", mesh())] {
        for radius in [0.05f32, 0.1, 0.2, 0.5] {
            for speed in [1.0, 2.0, 3.7, 4.0, 6.0] {
                for declared in [true, false] {
                    let mut scene = Scene::new(clicks(&["thud"]));
                    let id = scene.world.add_body(&fixed(ground.clone(), Pose::IDENTITY)).unwrap();
                    if declared {
                        scene.foley.made_of(id, "grass").unwrap();
                    }
                    let mut ball = loose(Shape::Sphere { radius }, at(-15.0, radius.into(), 0.3), 50.0);
                    let spin = DVec3::NEG_Z * speed / f64::from(radius);
                    // Physics limits spin, and rounds the edges of boxes by 5 cm, so between planks there are grooves
                    // that the smallest ball really falls into.
                    if spin.length() > 45.0 || (radius < 0.1 && name == "planks") {
                        continue;
                    }
                    ball.motion = Motion { linear: DVec3::X * speed, angular: spin };
                    let ball = scene.world.add_body(&ball).unwrap();
                    if declared {
                        scene.foley.made_of(ball, "wood").unwrap();
                    }
                    let sound = scene.hear(4.0, NEAR);
                    let gone = scene.world.body(ball).unwrap().pose.position.x + 15.0;
                    let far = if radius < 0.2 { 2.0 } else { 2.5 };
                    assert!(gone > speed * far, "it only got {gone:.1} m on the {name}");
                    assert_eq!(beginnings(&sound), 0, "{radius} m at {speed} m/s on a {name}, declared: {declared}");
                }
            }
        }
    }
}

/// The spin of a rolling thing is no reason not to hear it land.
#[test]
fn what_rolls_off_a_ledge_or_against_a_wall_is_heard() {
    let roll = |radius: f64, speed: f64, from: DVec3| {
        let mut ball = loose(Shape::Sphere { radius: radius as f32 }, Pose { position: from, ..Pose::IDENTITY }, 50.0);
        ball.motion = Motion { linear: DVec3::X * speed, angular: DVec3::NEG_Z * speed / radius };
        ball
    };
    for (radius, speed) in [(0.2, 3.0), (0.2, 6.0), (0.2, 8.0), (0.5, 8.0)] {
        // Eight starts, so that it lands at another moment of the step each time.
        for start in 0..8 {
            let x = -2.0 - 0.03 * f64::from(start);
            let mut scene = Scene::on(clicks(&["metal-on-stone"]), "stone");
            scene.add(&fixed(block(10.0, 0.3, 5.0), at(-10.0, 0.3, 0.0)), "grass");
            scene.add(&roll(radius, speed, DVec3::new(x, 0.6 + radius, 0.0)), "metal");
            let sound = scene.hear(1.6, NEAR);
            assert!(beginnings(&sound) >= 1, "{radius} m at {speed} m/s off a ledge, start {start}");

            let mut scene = Scene::on(clicks(&["metal-on-wood"]), "stone");
            scene.add(&fixed(block(0.5, 3.0, 5.0), at(0.5, 3.0, 0.0)), "wood");
            scene.add(&roll(radius, speed, DVec3::new(x, radius, 0.0)), "metal");
            assert_eq!(
                beginnings(&scene.hear(1.5, NEAR)),
                1,
                "{radius} m at {speed} m/s against a wall, start {start}"
            );
        }
    }
}

#[test]
fn a_landing_on_many_planks_is_as_loud_as_on_one_floor() {
    let fall = |width: f64, second: &str| {
        let mut scene = Scene::new(clicks(&["wood-on-wood", "wood-on-stone"]));
        let count = (6.0 / width).round() as i32;
        for i in 0..count {
            let x = (f64::from(i) + 0.5) * width - 3.0;
            let half = width as f32 / 2.0;
            scene.add(&fixed(block(half, 0.5, 3.0), at(x, -0.5, 0.0)), if i % 2 == 0 { "wood" } else { second });
        }
        scene.add(&loose(block(0.4, 0.4, 0.4), at(0.03, 1.4, 0.0), 40.0), "wood");
        let sound = scene.hear(1.5, NEAR);
        assert_eq!(beginnings(&sound), 1, "planks of {width} m");
        loudest(&sound)
    };
    let floor = fall(6.0, "wood");
    for (width, second) in [(0.2, "wood"), (0.1, "wood"), (0.2, "stone")] {
        let more = db(fall(width, second) / floor);
        println!("{more:.1} dB more on planks of {width} m, wood and {second}");
        assert!(more.abs() < 2.0);
    }
}

#[test]
fn a_heavy_thing_does_not_muffle_its_own_landing_on_a_board() {
    let hear = |ears: DVec3, thick: f32, pivot: f32| {
        // Soft enough that the limiter has nothing to do.
        let mut bank = clicks(&["wood-on-stone"]);
        bank.sounds.get_mut("wood-on-stone").unwrap().loudness_db = -30.0;
        let mut scene = Scene::on(bank, "grass");
        if pivot > 0.0 {
            scene.add(&fixed(block(0.05, pivot / 2.0, 0.6), at(0.0, f64::from(pivot) / 2.0, 0.0)), "grass");
        }
        scene.add(&loose(block(1.2, thick / 2.0, 0.6), at(0.0, f64::from(pivot + thick / 2.0), 0.0), 30.0), "wood");
        scene.add(&loose(block(0.3, 0.3, 0.3), at(if pivot > 0.0 { 0.4 } else { 0.0 }, 1.3, 0.0), 500.0), "stone");
        loudest(&scene.hear(1.0, ears))
    };
    // All of these are 4 m from the board's top. Straight above nothing but the block can be in the way.
    // On a pivot the board gives way and is thrown about more than the block.
    for (thick, pivot) in [(0.05f32, 0.0f32), (0.1, 0.0), (0.05, 0.03), (0.05, 0.1)] {
        let above = hear(DVec3::Y * (4.0 + f64::from(thick + pivot)), thick, pivot);
        for ears in [DVec3::new(0.0, 1.7, 3.62), DVec3::new(3.62, 1.7, 0.0)] {
            let less = db(above / hear(ears, thick, pivot));
            println!("{less:.1} dB less from the side than from above, pivot {pivot} m");
            assert!(above > 10.0 * AUDIBLE && less.abs() < 1.0);
        }
    }
}

#[test]
fn a_jump_sounds_the_same_on_a_deck_that_rises_or_sinks() {
    let jump = |rises: f64| {
        let mut scene = Scene::new(clicks(&["step on wood"]));
        let deck = BodyDesc {
            kind: BodyKind::Kinematic,
            layer: Layer::Hull,
            mass: 1e5,
            ..fixed(block(5.0, 0.5, 5.0), at(0.0, -0.5, 0.0))
        };
        let deck = scene.add(&deck, "wood");
        let who = scene.person(0.0, 0.0, 0.0);
        let mut heard = Vec::new();
        for i in 0..180u32 {
            let y = f64::from(i + 1) * DT * rises - 0.5;
            scene.world.move_kinematic(deck, at(0.0, y, 0.0)).unwrap();
            let input = CharacterInput { jump: i == 60, ..Default::default() };
            scene.world.set_character_input(who, input).unwrap();
            heard.extend(scene.follow(DT, who));
        }
        assert_eq!(beginnings(&heard), 1, "at {rises} m/s");
        loudest(&heard)
    };
    let still = jump(0.0);
    for rises in [-4.0, -2.0, 2.0, 3.0] {
        let more = db(jump(rises) / still);
        println!("{more:.1} dB more on a deck that rises at {rises} m/s");
        assert!(more.abs() < 1.5);
    }
}

#[test]
fn planks_do_not_swallow_footsteps() {
    let walk = |width: f64| {
        let mut scene = Scene::new(only(&["step on wood"]));
        for i in 0..(40.0 / width).round() as i32 {
            let x = (f64::from(i) + 0.5) * width - 2.0;
            scene.add(&fixed(block(width as f32 / 2.0, 0.5, 1.0), at(x, -0.5, 0.0)), "wood");
        }
        let who = scene.person(0.0, 0.0, 0.0);
        scene.walk(who, 4.0);
        beginnings(&scene.follow(6.0, who))
    };
    let floor = walk(40.0);
    for width in [0.1, 0.25, 1.0] {
        let steps = walk(width);
        println!("{steps} footsteps on planks of {width} m, {floor} on one floor");
        assert!(steps.abs_diff(floor) <= 1);
    }
}

#[test]
fn a_paused_world_is_silent_and_nobody_counts_twice() {
    let mut scene = Scene::on(clicks(&["thud"]), "grass");
    scene.add(&loose(block(0.4, 0.4, 0.4), at(0.0, 1.5, 0.0), 40.0), "wood");
    while !scene.world.contacts().iter().any(|c| c.started) {
        assert!(scene.tick < 120);
        scene.step(NEAR);
    }
    assert!(scene.foley.listen(&scene.world, &[], scene.tick).is_empty(), "the same hit again");
    assert!(loudest(scene.player.recording()) > 10.0 * AUDIBLE);

    let mut scene = Scene::on(only(&["step"]), "grass");
    let who = scene.person(0.0, 0.0, 0.0);
    scene.people = vec![who, who, who];
    scene.walk(who, 1.5);
    let mut heard = Vec::new();
    for _ in 0..240 {
        heard.extend(scene.follow(DT, who));
        assert!(scene.foley.listen(&scene.world, &[who], scene.tick).is_empty());
    }
    assert!((8..=10).contains(&beginnings(&heard)));
}

/// It throws the board about more than it is slowed itself, and is still the one that fell.
#[test]
fn a_heavy_thing_on_the_end_of_a_light_seesaw_is_heard() {
    let mut scene = Scene::on(clicks(&["wood-on-stone"]), "grass");
    scene.add(&fixed(block(0.05, 0.15, 0.5), at(0.0, 0.15, 0.0)), "grass");
    scene.add(&loose(block(1.2, 0.025, 0.5), at(0.0, 0.325, 0.0), 5.0), "wood");
    scene.hear(1.0, NEAR);
    scene.add(&loose(block(0.3, 0.3, 0.3), at(0.8, 1.65, 0.0), 500.0), "stone");
    let loud = loudest(&scene.hear(1.0, NEAR));
    println!("{loud:.3}");
    assert!(loud > 100.0 * AUDIBLE);
}

#[test]
fn a_ball_between_two_walls_hits_both() {
    let mut scene = Scene::new(clicks(&["metal-on-stone"]));
    for x in [-1.5, 1.5] {
        scene.add(&fixed(block(0.5, 20.0, 5.0), at(x, 0.0, 0.0)), "stone");
    }
    let mut ball = loose(Shape::Sphere { radius: 0.1 }, at(0.0, 10.0, 0.0), 5.0);
    (ball.motion.linear, ball.restitution) = (DVec3::X * 12.0, 0.9);
    scene.add(&ball, "metal");
    // Some 7 ways of 1.8 m. Physics slows the ball at each wall.
    let hits = beginnings(&scene.hear(1.0, DVec3::new(0.0, 7.0, 4.0)));
    println!("{hits} hits in a second");
    assert!((3..=7).contains(&hits));
}

/// Every kerb and stair is heard, and a barrel on the stairs doesn't fall silent in the middle.
#[test]
fn kerbs_and_stairs_are_heard() {
    let barrel = |radius: f32, speed: f64, from: DVec3| {
        let lying = Pose { position: from, rotation: DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2) };
        let mut barrel = loose(Shape::Capsule { half_height: 0.3, radius }, lying, 40.0);
        barrel.motion = Motion { linear: DVec3::X * speed, angular: DVec3::NEG_Z * speed / f64::from(radius) };
        barrel
    };
    for kerb in [0.08f32, 0.12, 0.2] {
        for start in 0..8 {
            let mut scene = Scene::on(clicks(&["wood-on-stone"]), "stone");
            scene.add(&fixed(block(10.0, kerb / 2.0, 3.0), at(-10.0, f64::from(kerb) / 2.0, 0.0)), "stone");
            let from = DVec3::new(-1.0 - 0.013 * f64::from(start), f64::from(kerb) + 0.25, 0.0);
            scene.add(&barrel(0.25, 2.0, from), "wood");
            assert!(beginnings(&scene.hear(2.0, NEAR)) >= 1, "a kerb of {kerb} m, start {start}");
        }
    }
    for (rise, tread) in [(0.08f64, 0.35), (0.18, 0.3)] {
        let mut scene = Scene::on(clicks(&["wood-on-stone"]), "stone");
        let top = 12.0 * rise;
        scene.add(&fixed(block(2.0, 1.0, 2.0), at(-2.0, top - 1.0, 0.0)), "stone");
        for i in 0..11u8 {
            let i = f64::from(i);
            let stair = at((i + 0.5) * tread, top - (i + 1.0) * rise - 1.0, 0.0);
            scene.add(&fixed(block(tread as f32 / 2.0, 1.0, 2.0), stair), "stone");
        }
        let id = scene.add(&barrel(0.25, 1.5, DVec3::new(-0.5, top + 0.25, 0.0)), "wood");
        let (mut heard, mut fell, mut down) = (Vec::new(), 0, 0.0);
        while scene.world.body(id).unwrap().pose.position.x < 11.0 * tread && scene.tick < 600 {
            let before = scene.world.body(id).unwrap().motion.linear.y;
            heard.extend(scene.hear(DT, NEAR));
            // A thump that nobody could miss: more than 1 m/s down, and then stopped.
            fell += u32::from(before < -1.0 && scene.world.body(id).unwrap().motion.linear.y > -0.3);
            down = f64::min(down, before);
        }
        let thumps = beginnings(&heard);
        println!("stairs of {rise} m: {thumps} heard, {fell} thumps of more than 1 m/s, fastest {down:.1} m/s");
        assert!(fell >= 3 && thumps as u32 >= fell);
    }
}

/// Every event counts here, not only what can be told apart by ear. What a landing gives is the mass times the speed.
#[test]
fn no_landing_is_counted_twice() {
    for width in [0.2, 6.0] {
        for tilt_deg in [0.0f64, 1.0, 3.0, 6.0] {
            for start in 0..10 {
                let mut scene = Scene::new(bank());
                for i in 0..(6.0f64 / width).round() as i32 {
                    let x = (f64::from(i) + 0.5) * width - 3.0;
                    scene.add(&fixed(block(width as f32 / 2.0, 0.5, 3.0), at(x, -0.5, 0.0)), "stone");
                }
                let tilt = Pose {
                    rotation: DQuat::from_rotation_z(tilt_deg.to_radians()),
                    ..at(0.03, 1.4 + 0.011 * f64::from(start), 0.0)
                };
                let id = scene.add(&loose(block(0.4, 0.4, 0.4), tilt, 40.0), "wood");
                let (mut given, mut fastest) = (0.0, 0.0f64);
                for tick in 1..=60 {
                    scene.world.step().unwrap();
                    fastest = fastest.max(-scene.world.body(id).unwrap().motion.linear.y);
                    for event in scene.foley.listen(&scene.world, &[], tick) {
                        let Kind::Impact { impulse, .. } = event.kind else { panic!("nobody walks here") };
                        given += impulse;
                    }
                }
                let real = 40.0 * (fastest + GRAVITY * DT);
                assert!(given > 0.4 * real && given < 1.25 * real, "{given:.0} of {real:.0} Ns, {width} m, {tilt_deg}");
            }
        }
    }
}

/// It never leaves the ground, and doesn't fall along the slope it lies on. Still the floor stops it hard.
#[test]
fn a_barrel_that_comes_down_a_ramp_is_heard_on_the_floor() {
    let slope = 30f64.to_radians();
    for speed in [2.0, 4.0, 6.0] {
        for start in 0..8 {
            let mut scene = Scene::on(clicks(&["wood-on-stone"]), "stone");
            let ramp = DQuat::from_rotation_z(-slope);
            // The top of the ramp ends at the origin.
            let middle = ramp * DVec3::new(-5.0, -0.5, 0.0);
            scene.add(&fixed(block(5.0, 0.5, 3.0), Pose { position: middle, rotation: ramp }), "stone");
            let along = -3.0 - 0.013 * f64::from(start);
            let lying = Pose {
                position: ramp * DVec3::new(along, 0.25, 0.0),
                rotation: DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
            };
            let mut barrel = loose(Shape::Capsule { half_height: 0.3, radius: 0.25 }, lying, 40.0);
            barrel.motion = Motion { linear: ramp * DVec3::X * speed, angular: DVec3::NEG_Z * speed / 0.25 };
            let id = scene.add(&barrel, "wood");
            // The first steps on the ramp aren't the point.
            scene.hear(0.2, NEAR);
            let sound = scene.hear(2.0, NEAR);
            assert!(scene.world.body(id).unwrap().pose.position.x > 1.0, "it never got to the floor");
            assert!(beginnings(&sound) >= 1, "{speed} m/s, start {start}");
        }
    }
}

/// Its foot never leaves the ground.
#[test]
fn a_pole_that_tips_over_slams_down() {
    for push in [0.3, 0.6, 1.0] {
        let mut scene = Scene::on(clicks(&["wood-on-stone"]), "stone");
        let mut pole = loose(block(0.05, 2.0, 0.05), at(0.0, 2.0, 0.0), 40.0);
        pole.motion = Motion { linear: DVec3::X * push * 2.0, angular: DVec3::NEG_Z * push };
        scene.add(&pole, "wood");
        // The first steps, in which it only stands there, aren't the point.
        scene.hear(0.2, NEAR);
        let slam = loudest(&scene.hear(4.0, NEAR));
        assert!(slam > 100.0 * AUDIBLE, "{slam:.4} at {push} rad/s");
    }
}

/// The picture puts a foot down when `Stride::footfalls` grows, on a deck that drives and rolls as well.
#[test]
fn a_footstep_sounds_in_the_very_step_in_which_the_foot_comes_down() {
    let mut scene = Scene::new(bank());
    let deck = BodyDesc {
        kind: BodyKind::Kinematic,
        layer: Layer::Hull,
        mass: 1e5,
        ..fixed(block(30.0, 0.5, 5.0), at(0.0, -0.5, 0.0))
    };
    let deck = scene.add(&deck, "wood");
    let people = [scene.person(-8.0, 0.0, -1.0), scene.person(-9.0, 0.0, 1.0)];
    let mut before = people.map(|who| scene.world.character(who).unwrap().stride.footfalls());
    let mut all = 0;
    for tick in 1..=600u32 {
        let t = f64::from(tick) * DT;
        let rotation = DQuat::from_rotation_z(0.15 * (t * 0.9).sin());
        scene.world.move_kinematic(deck, Pose { position: DVec3::new(4.0 * t, -0.5, 0.0), rotation }).unwrap();
        for who in people {
            scene.walk(who, 1.3);
        }
        scene.world.step().unwrap();
        let heard = scene.foley.listen(&scene.world, &people, tick.into()).len();
        let now = people.map(|who| scene.world.character(who).unwrap().stride.footfalls());
        let down = now.iter().zip(before).filter(|(now, before)| **now > *before).count();
        assert_eq!(heard, down, "in step {tick}");
        (before, all) = (now, all + down);
    }
    assert!(all > 35, "{all}");
}

#[test]
fn every_rung_is_heard() {
    for roll in [0.0, 0.1] {
        let mut scene = Scene::new(only(&["step on wood"]));
        let mast = BodyDesc {
            kind: BodyKind::Kinematic,
            layer: Layer::Hull,
            mass: 1e5,
            ..fixed(block(3.0, 0.5, 3.0), at(0.0, -0.5, 0.0))
        };
        let deck = scene.add(&mast, "wood");
        // Its lowest rung is on the deck, whose top is half a metre above its middle.
        let ladder = LadderDesc { bottom: DVec3::Y * 0.5, top: DVec3::Y * 8.5, facing: DVec3::Z, width: 0.6 };
        scene.world.add_ladder(deck, &ladder).unwrap();
        let who = scene.person(0.0, 0.0, 0.35);
        let start = scene.world.character(who).unwrap().position;
        let mut heard = Vec::new();
        let mut climb = |scene: &mut Scene, speed: f64, ticks: std::ops::Range<u32>| {
            let (mut sound, ticks_begin) = (Vec::new(), ticks.start);
            for tick in ticks {
                let rotation = DQuat::from_rotation_z(roll * (f64::from(tick) * DT).sin());
                scene.world.move_kinematic(deck, Pose { position: rotation * DVec3::NEG_Y * 0.5, rotation }).unwrap();
                let input = CharacterInput { climb: Some(speed), ..Default::default() };
                scene.world.set_character_input(who, input).unwrap();
                sound.extend(scene.follow(DT, who));
            }
            // Hands and feet are already on a rung, so the next is half a rung away: 0.25 s at 0.6 m/s.
            if ticks_begin == 0 {
                let first = levels(&sound).iter().position(|level| *level > AUDIBLE).unwrap();
                let climbed = scene.world.character(who).unwrap().position.y - start.y;
                println!("the first rung after {first} steps, {climbed:.2} m in all");
                assert!((8..=25).contains(&first), "the first rung after {first} steps");
            }
            heard.push(beginnings(&sound));
            loudest(&sound)
        };
        let climbing = climb(&mut scene, 0.6, 0..480);
        let hangs = climb(&mut scene, 0.0, 480..700);
        let high = scene.world.character(who).unwrap().position.y - start.y;
        println!("{} rungs over {high:.2} m", heard[0]);
        assert!(high > 4.0 && (heard[0] as f64 - high / 0.3).abs() <= 1.5);
        assert!(hangs < AUDIBLE, "they only hold on");
        // From the first half second on, and softer than a step at a stroll.
        let mut stroll = Scene::on(only(&["step on wood"]), "wood");
        let who = stroll.person(0.0, 0.0, 0.0);
        stroll.walk(who, 1.5);
        let softer = db(loudest(&stroll.follow(4.0, who)) / climbing);
        println!("{softer:.1} dB softer than a step");
        assert!((1.0..6.0).contains(&softer));
    }
}

#[test]
fn faster_feet_are_louder() {
    let walk = |speed: f64| {
        let mut scene = Scene::on(clicks(&["step"]), "grass");
        let who = scene.person(0.0, 0.0, 0.0);
        scene.walk(who, speed);
        loudest(&scene.follow(4.0, who))
    };
    let louder = db(walk(3.0) / walk(1.5));
    println!("{louder:.1} dB louder at twice the speed");
    assert!((5.0..7.0).contains(&louder));
}

/// After another moment is loaded, what was before must not make a sound.
#[test]
fn loading_a_save_makes_no_sound_of_its_own() {
    let walk = |ticks: u32| {
        let mut scene = Scene::on(clicks(&["step", "thud"]), "grass");
        let who = scene.person(0.0, 0.0, 0.0);
        scene.add(&loose(block(0.4, 0.4, 0.4), at(3.0, 100.0, 0.0), 40.0), "wood");
        scene.walk(who, 1.5);
        for _ in 0..ticks {
            scene.step(NEAR);
        }
        scene
    };
    let usual = loudest(walk(150).player.recording());
    for later in 180..200 {
        // The same `Foley` goes on with a world that is 2 to 3 s further on.
        let (mut scene, other) = (walk(20), walk(later));
        (scene.world, scene.tick) = (other.world, other.tick);
        let start = scene.player.recording().len();
        scene.hear(0.2, NEAR);
        let heard = loudest(&scene.player.recording()[start..]);
        assert!(heard < 1.2 * usual, "{:.1} dB more than usual", db(heard / usual));
    }
}
