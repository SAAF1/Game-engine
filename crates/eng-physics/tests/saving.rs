//! Gate 3 for physics: a world that is saved and loaded, also by another process, goes on as if
//! nothing had happened.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::process::Command;

const HALF: u32 = 1800;

/// A world whose inputs depend on nothing but the step.
struct Scene {
    world: World,
    ship: bool,
    tick: u32,
}

impl Scene {
    fn new(ship: bool) -> Self {
        let mut world = World::new();
        let (kind, layer, mass) =
            if ship { (BodyKind::Dynamic, Layer::Hull, 200_000.0) } else { (BodyKind::Static, Layer::World, 0.0) };
        let v = DVec3::new;
        let ground = boxes(
            kind,
            layer,
            &[
                (v(-6.0, -1.0, -10.0), v(6.0, 0.0, 10.0)),
                (v(-6.0, 0.0, -10.0), v(-5.8, 1.5, 10.0)),
                (v(5.8, 0.0, -10.0), v(6.0, 1.5, 10.0)),
                (v(-6.0, 0.0, -10.0), v(6.0, 1.5, -9.8)),
                (v(-6.0, 0.0, 9.8), v(6.0, 1.5, 10.0)),
                (v(-2.0, 0.0, -6.2), v(2.0, 3.0, -6.0)),
                (v(-2.0, 2.85, -8.0), v(2.0, 3.0, -6.0)),
            ],
        );
        let ground = world.add_body(&BodyDesc { mass, ..ground }).unwrap();
        let ladder = LadderDesc { bottom: v(0.0, 0.0, -5.95), top: v(0.0, 3.0, -5.95), facing: DVec3::Z, width: 0.6 };
        world.add_ladder(ground, &ladder).unwrap();
        // Some places get used again, so the numbers of the bodies aren't in order.
        let spare: Vec<_> =
            (0..4).map(|i| world.add_body(&crate_at(v(4.0, 0.4 + f64::from(i), 8.0))).unwrap()).collect();
        for i in 0..15 {
            world.add_body(&crate_at(v(f64::from(i / 5) * 1.5 - 1.0, 0.41 + 0.81 * f64::from(i % 5), 2.0))).unwrap();
        }
        world.remove_body(spare[2]).unwrap();
        world.remove_body(spare[0]).unwrap();
        for (x, z) in [(0.0, -5.4), (3.0, 3.0), (-4.0, 6.0), (2.5, -3.0), (-3.0, 0.0)] {
            let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: v(x, 0.0, z) };
            world.add_character(&desc).unwrap();
        }
        Self { world, ship, tick: 0 }
    }

    /// In the order they were added.
    fn people(&self) -> Vec<CharacterId> {
        (0..2000).map(CharacterId).filter(|id| self.world.character(*id).is_ok()).collect()
    }

    fn bodies(&self) -> Vec<BodyId> {
        (0..2000).map(BodyId).filter(|id| self.world.body(*id).is_ok()).collect()
    }

    fn step(&mut self) {
        let time = f64::from(self.tick) * DT;
        if self.ship {
            // Afloat on four springs, in waves.
            let hull = BodyId(1);
            for (x, z) in [(-5.0, -9.0), (5.0, -9.0), (-5.0, 9.0), (5.0, 9.0)] {
                let state = self.world.body(hull).unwrap();
                let point = state.pose.point_to_world(DVec3::new(x, -0.5, z));
                let sea = 0.5 * (time * 0.8 + x * 0.1 + z * 0.15).sin();
                let speed = state.motion.at(point, state.center_of_mass).y;
                let force =
                    DVec3::Y * (200_000.0 * GRAVITY / 4.0 + 250_000.0 * (sea - 0.5 - point.y) - 60_000.0 * speed);
                self.world.add_force(hull, ForceAt { force, point }).unwrap();
            }
        }
        for (i, id) in self.people().into_iter().enumerate() {
            let mut dice = Dice::new(u64::from(self.tick / 45) * 10 + i as u64);
            let heading = dice.between(0.0, std::f64::consts::TAU);
            let walk = DVec3::new(heading.cos(), 0.0, heading.sin()) * if dice.chance(0.7) { 1.4 } else { 0.0 };
            let input = if i == 0 {
                // Up and down the ladder, with a rest half way. On it at the time of the save.
                let speed = [0.5, 0.5, 0.0, 0.5, 0.5, -0.5, -0.5][(self.tick as usize / 150 + 4) % 7];
                CharacterInput { climb: Some(speed), ..Default::default() }
            } else {
                let height = (i == 1).then_some(1.2);
                CharacterInput { walk, height, jump: dice.chance(0.2) && self.tick.is_multiple_of(45), climb: None }
            };
            self.world.set_character_input(id, input).unwrap();
        }
        // A ball through the stack now and then, and a crate that goes and one that comes.
        if self.tick % 700 == 200 {
            self.world.add_body(&ball(DVec3::new(-4.0, 2.0, 2.0), DVec3::X * 60.0)).unwrap();
            let last = self.bodies()[4];
            self.world.remove_body(last).unwrap();
        }
        self.world.step().unwrap();
        self.tick += 1;
    }

    fn run(&mut self, steps: u32) {
        (0..steps).for_each(|_| self.step());
    }

    /// Everything that can be read out, exactly.
    fn all(&self) -> String {
        let bodies: Vec<_> = self.bodies().into_iter().map(|id| (id, self.world.body(id).unwrap())).collect();
        let people: Vec<_> = self.people().into_iter().map(|id| (id, self.world.character(id).unwrap())).collect();
        format!("{bodies:?} {people:?} {:?}", self.world.contacts())
    }

    fn load(text: &str, ship: bool, tick: u32) -> (Self, bool) {
        let Loaded { world, exact } = World::load(text, &|_| None).unwrap();
        (Self { world, ship, tick }, exact)
    }
}

fn crate_at(position: DVec3) -> BodyDesc {
    let pose = Pose { position, rotation: DQuat::IDENTITY };
    body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0)
}

/// Furthest apart and biggest difference in speed.
fn apart(a: &Scene, b: &Scene) -> [(f64, f64); 2] {
    let bodies = a.bodies().into_iter().skip(1).map(|id| {
        let (a, b) = (a.world.body(id).unwrap(), b.world.body(id).unwrap());
        (a.pose.position.distance(b.pose.position), a.motion.linear.distance(b.motion.linear))
    });
    let people = a.people().into_iter().map(|id| {
        let (a, b) = (a.world.character(id).unwrap(), b.world.character(id).unwrap());
        (a.position.distance(b.position), a.velocity.distance(b.velocity))
    });
    let most = |(x, y): (f64, f64), (a, b): (f64, f64)| (x.max(a), y.max(b));
    [bodies.fold((0.0, 0.0), most), people.fold((0.0, 0.0), most)]
}

#[test]
fn a_loaded_world_goes_on_like_the_one_that_was_saved() {
    for ship in [true, false] {
        let mut scene = Scene::new(ship);
        scene.run(HALF);
        assert!(scene.people().iter().any(|id| scene.world.character(*id).unwrap().ladder.is_some()));
        // Changes that no step has seen yet.
        let gone = scene.bodies()[6];
        scene.world.remove_body(gone).unwrap();
        scene.world.add_body(&crate_at(DVec3::new(0.0, 3.0, 5.0))).unwrap();
        let text = scene.world.save().unwrap();
        let (mut other, exact) = Scene::load(&text, ship, HALF);
        let [(place, speed), (people, pace)] = apart(&scene, &other);
        assert!(place.max(speed).max(people).max(pace) < 1e-6, "ship {ship}: it isn't the same right after loading");
        assert!(exact && scene.all() == other.all(), "ship {ship}: it isn't exactly the same right after loading");
        if exact {
            assert!(other.world.save().unwrap() == text, "ship {ship}: saving it again gives another file");
        }
        let name = if ship { "ship" } else { "land" };
        for second in 1..=30 {
            scene.run(60);
            other.run(60);
            let [(crates, speed), (people, pace)] = apart(&scene, &other);
            if [1, 10, 30].contains(&second) {
                println!(
                    "{name}, {second} s after loading: loose things {crates:.6} m and {speed:.6} m/s apart, people {people:.6} m and {pace:.6} m/s"
                );
            }
            assert!(!exact || scene.all() == other.all(), "{name}: not the same after {second} s");
        }
    }
}

/// Also what no step has seen yet, and the places in Jolt that are free again.
#[test]
fn many_that_come_and_go_together_are_saved_too() {
    let mut scene = Scene::new(false);
    let row = |z: f64| -> Vec<_> {
        (0..100).map(|i| crate_at(DVec3::new(f64::from(i % 10) - 5.0, 2.0 + f64::from(i / 10), z))).collect()
    };
    let mut before = Vec::new();
    for round in 0..4 {
        let came: Vec<_> =
            scene.world.add_bodies(&row(7.0 - f64::from(round))).into_iter().map(Result::unwrap).collect();
        // Not in the order in which they came.
        before.reverse();
        scene.world.remove_bodies(&before).unwrap();
        before = came.into_iter().filter(|id| id.0 % 3 != 0).collect();
        if round < 3 {
            (0..40).for_each(|_| scene.world.step().unwrap());
        }
    }
    let (mut other, exact) = Scene::load(&scene.world.save().unwrap(), false, scene.tick);
    assert!(exact);
    for step in 0..300 {
        assert!(scene.all() == other.all(), "not the same after {step} steps");
        if step % 100 == 50 {
            for scene in [&mut scene, &mut other] {
                assert!(scene.world.add_bodies(&row(0.0)).iter().all(Result::is_ok));
            }
        }
        scene.world.step().unwrap();
        other.world.step().unwrap();
    }
}

/// Run by the next test, in a process of its own.
#[test]
#[ignore = "only a helper"]
fn go_on_in_a_new_process() {
    let Ok(file) = std::env::var("ENG_PHYSICS_SAVE") else { return };
    let ship = file.ends_with("ship.save");
    let (mut scene, _) = Scene::load(&std::fs::read_to_string(&file).unwrap(), ship, HALF);
    scene.run(HALF);
    std::fs::write(format!("{file}.end"), scene.all()).unwrap();
}

/// Gate 3 for physics.
#[test]
fn gate_3_a_new_process_ends_exactly_the_same() {
    let mut different = Vec::new();
    for name in ["ship", "land"] {
        let mut scene = Scene::new(name == "ship");
        scene.run(HALF);
        let file = std::env::temp_dir().join(format!("eng-physics-{}-{name}.save", std::process::id()));
        std::fs::write(&file, scene.world.save().unwrap()).unwrap();
        scene.run(HALF);
        let mut other = Command::new(std::env::current_exe().unwrap());
        other.args(["go_on_in_a_new_process", "--ignored", "--exact"]).env("ENG_PHYSICS_SAVE", &file);
        assert!(other.output().unwrap().status.success());
        let end = file.with_extension("save.end");
        let found = std::fs::read_to_string(&end).unwrap();
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_file(&end).unwrap();
        let same = found == scene.all();
        println!("{name}: 60 s without a break and 30 s + save + new process + 30 s end the same: {same}");
        if !same {
            different.push(name);
        }
    }
    assert!(different.is_empty(), "not the same after 60 s: {different:?}");
}

/// Every moment can be saved, whatever touches what just then.
#[test]
fn saves_are_exact_at_any_moment() {
    for ship in [true, false] {
        let mut scene = Scene::new(ship);
        for _ in 0..120 {
            scene.run(17);
            let (mut other, exact) = Scene::load(&scene.world.save().unwrap(), ship, scene.tick);
            assert!(exact, "ship {ship}: not exact at step {}", scene.tick);
            other.run(3);
            scene.run(3);
            assert!(scene.all() == other.all(), "ship {ship}: not the same after step {}", scene.tick);
        }
    }
}

/// Another version of Jolt, or another kind of processor, can't use what this one remembers of the last step.
#[test]
fn a_save_from_elsewhere_goes_on_nearly_the_same() {
    let mut scene = Scene::new(false);
    scene.run(HALF);
    let text = scene.world.save().unwrap();
    assert!(text.contains("made_by: \"oxijolt"));
    let made_by = &text[text.find("made_by").unwrap()..];
    println!("{}", made_by.lines().next().unwrap());
    assert_eq!(made_by.lines().next().unwrap().contains(" by "), cfg!(target_arch = "x86_64"));
    let text = mend(&text.replacen("made_by: \"oxijolt", "made_by: \"another oxijolt", 1));
    let (mut other, exact) = Scene::load(&text, false, HALF);
    assert!(!exact);
    scene.run(60);
    other.run(60);
    let [(place, _), (people, _)] = apart(&scene, &other);
    assert!(place.max(people) < 0.1, "{place} m and {people} m apart after a second");
}

/// Someone who is refused leaves no trace that would spoil a save.
#[test]
fn saves_after_refused_people() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let fine = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
    for i in 0..5 {
        assert!(world.add_character(&CharacterDesc { height: 0.600_000_000_01, ..fine }).is_err());
        assert!(world.add_character(&CharacterDesc { mass: 0.0, ..fine }).is_err());
        world.add_character(&CharacterDesc { position: DVec3::X * f64::from(i), ..fine }).unwrap();
        world.add_body(&crate_at(DVec3::new(f64::from(i), 0.4, 3.0))).unwrap();
        world.step().unwrap();
        assert!(World::load(&world.save().unwrap(), &|_| None).unwrap().exact);
    }
}

/// Jolt counts how often it used each place for a body, up to 256.
#[test]
fn places_that_were_used_many_times() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    for i in 0..700 {
        let id = world.add_body(&crate_at(DVec3::Y)).unwrap();
        let other = world.add_body(&crate_at(DVec3::X * 3.0)).unwrap();
        if i % 300 != 0 {
            world.remove_body(id).unwrap();
        }
        if i % 7 != 0 || i < 600 {
            world.remove_body(other).unwrap();
        }
    }
    let Loaded { mut world, .. } = World::load(&world.save().unwrap(), &|_| None).unwrap();
    world.step().unwrap();
    World::load(&world.save().unwrap(), &|_| None).unwrap();
}

/// The checksum of a changed file, put right again.
fn mend(text: &str) -> String {
    let (head, body) = text.split_once('\n').unwrap();
    let sum = body.bytes().fold(0xcbf2_9ce4_8422_2325u64, |sum, b| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{} {sum:016x}\n{body}", head.rsplit_once(' ').unwrap().0)
}

#[test]
fn bad_files_are_refused() {
    let mut scene = Scene::new(false);
    scene.run(300);
    let text = scene.world.save().unwrap();
    let refused = |text: &str, why: &str| {
        let error = World::load(text, &|_| None).err().unwrap_or_else(|| panic!("loaded one with {why}")).to_string();
        assert!(error.contains(why), "{error}, not {why}");
    };
    refused("", "isn't a save");
    refused("hello\nworld", "isn't a save");
    refused(&text[..text.len() / 2], "damaged");
    refused(&text.replacen("20.0", "21.0", 1), "damaged");
    refused(&text.replacen("save 2 ", "save 4 ", 1), "version 4");
    refused(&mend(&text.replacen("mass: 20.0", "mass: NaN", 1)), "NaN");
    refused(&mend(&text.replacen("mass: 20.0", "mass: -20.0", 1)), "mass");
    refused(&mend(&text.replacen("next_id: ", "next_id: 1, was: ", 1)), "was");
    // A contact with the eighth part of a floor that has seven once crashed the process. Part 0 is f8 there.
    let jolt = text.find("made_by").unwrap();
    let part = jolt + text[jolt..].find("8000f8ffffff").unwrap();
    let eighth = format!("{}8000f7ffffff{}", &text[..part], &text[part + 12..]);
    let Loaded { mut world, exact } = World::load(&mend(&eighth), &|_| None).unwrap();
    assert!(!exact);
    (0..5).for_each(|_| world.step().unwrap());
    // Any change that gets past the checksum either still makes sense or is refused, and never crashes.
    let mut dice = Dice::new(1);
    let mut loaded = 0;
    for _ in 0..400 {
        let mut bytes = text.clone().into_bytes();
        let start = text.find('\n').unwrap() + 1;
        for _ in 0..3 {
            let at = start + dice.between(0.0, (bytes.len() - start) as f64) as usize;
            if bytes[at].is_ascii_digit() {
                bytes[at] = b'0' + dice.between(0.0, 10.0) as u8;
            }
        }
        if let Ok(Loaded { mut world, .. }) = World::load(&mend(&String::from_utf8(bytes).unwrap()), &|_| None) {
            loaded += 1;
            // It may go wrong later, but only with an error.
            (0..5).for_each(|_| drop(world.step()));
        }
    }
    println!("{loaded} of 400 changed files still loaded");
}

#[test]
fn the_size_and_time_of_a_save() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    for i in 0..100 {
        let place = DVec3::new(f64::from(i % 10) * 1.2, 0.41 + 0.81 * f64::from(i / 50), f64::from(i / 10 % 5) * 1.2);
        world.add_body(&crate_at(place)).unwrap();
    }
    for i in 0..10 {
        let position = DVec3::new(f64::from(i), 0.0, -3.0);
        world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
    }
    (0..120).for_each(|_| world.step().unwrap());
    let start = std::time::Instant::now();
    let text = world.save().unwrap();
    let saved = start.elapsed();
    World::load(&text, &|_| None).unwrap();
    println!(
        "100 crates and 10 people: {} kB, saved in {:.1} ms and loaded in {:.1} ms",
        text.len() / 1000,
        saved.as_secs_f64() * 1e3,
        (start.elapsed() - saved).as_secs_f64() * 1e3
    );
}

fn hills(side: u32) -> HeightGround {
    let height = |i: u32| (3.0 * (f64::from(i % side) * 0.13).sin() * (f64::from(i / side) * 0.11).cos()) as f32;
    HeightGround { columns: side, rows: side, spacing: 1.0, heights: (0..side * side).map(height).collect() }
}

/// People and crates on a height map, one crate asleep and one rolling down.
#[test]
fn worlds_with_hills_are_saved_too() {
    for (side, building) in [(101u32, false), (1001, false), (101, true)] {
        let ground = hills(side);
        // With a building the map is one part of several.
        let whole = |ground: &HeightGround, wall: f32| {
            let ground = Shape::Ground(ground.clone());
            let wall = (at(20.0, 0.0, 0.0), cuboid(0.2, wall, 4.0));
            if building { Shape::Compound { parts: vec![(Pose::IDENTITY, ground), wall] } } else { ground }
        };
        let mut world = World::new();
        world.add_body(&body(BodyKind::Static, Layer::World, whole(&ground, 5.0), Pose::IDENTITY, 0.0)).unwrap();
        for i in 0..30 {
            let (x, z) = (f64::from(i % 6) * 3.0 - 8.0, f64::from(i / 6) * 3.0 - 8.0);
            let on = |up: f64| DVec3::new(x, ground.height(x, z).unwrap() + up, z);
            if i % 5 == 0 {
                let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: on(0.2) };
                let id = world.add_character(&desc).unwrap();
                let walk = DVec3::new(f64::from(i) * 0.05, 0.0, 1.0);
                world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
            } else {
                world.add_body(&crate_at(on(0.8))).unwrap();
            }
        }
        (0..300).for_each(|_| world.step().unwrap());
        let start = std::time::Instant::now();
        let text = world.save().unwrap();
        let saved = start.elapsed();
        let Loaded { world: other, exact } = World::load(&text, &|_| Some(whole(&ground, 5.0))).unwrap();
        let loaded = start.elapsed() - saved;
        println!("{side} x {side} points: {} kB, saved in {saved:.1?}, loaded in {loaded:.1?}", text.len() / 1000);
        let refused = |ground: &dyn Fn(BodyId) -> Option<Shape>| World::load(&text, ground).err();
        assert!(matches!(refused(&|_| None), Some(PhysicsError::GroundMissing(BodyId(1)))));
        let mut changed = ground.clone();
        changed.heights[5] += 0.001;
        let higher = building.then(|| whole(&ground, 5.1));
        for other in [whole(&changed, 5.0), Shape::Sphere { radius: 1.0 }].into_iter().chain(higher) {
            let error = refused(&|_| Some(other.clone()));
            assert!(matches!(error, Some(PhysicsError::GroundChanged(BodyId(1)))), "{error:?}");
        }
        let (mut a, mut b) = (Scene { world, ship: false, tick: 0 }, Scene { world: other, ship: false, tick: 0 });
        for _ in 0..300 {
            a.world.step().unwrap();
            b.world.step().unwrap();
        }
        assert!(exact && a.all() == b.all(), "not the same on hills");
    }
}

/// The widest and highest ground there can be, with things of several parts on it.
#[test]
fn worlds_with_huge_ground_are_saved_too() {
    let map = |side: u32, peak: f64| {
        // Flat in the middle and at one edge, peaks between.
        let height = |x: f64, _| if x.abs() > 400.0 && x < 900.0 { peak } else { 0.0 };
        Shape::Ground(HeightGround::from_fn(side, 10.0, height))
    };
    let square = |half: f32| {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let vertices = corners.map(|(x, z)| Vec3::new(x * half, 0.0, z * half)).into();
        Shape::Mesh { vertices, triangles: vec![[0, 2, 1], [0, 3, 2]] }
    };
    let cases = [
        ("a map of 1980 m", map(199, 0.0), 0.0),
        ("a map of 1990 m", map(200, 0.0), 0.0),
        ("a map of 1000 m with peaks", map(101, 1000.0), 0.0),
        ("the widest map", map(391, 0.0), 0.0),
        ("the widest map, at its edge", map(391, 0.0), 1900.0),
        ("the widest map with the highest peaks", map(391, 1900.0), 1900.0),
        ("a square of 3 km", square(1500.0), 0.0),
        ("a square of 3 km, near its corner", square(1500.0), 1400.0),
    ];
    for (name, ground, from) in cases {
        let mut world = World::new();
        world.add_body(&body(BodyKind::Static, Layer::World, ground.clone(), Pose::IDENTITY, 0.0)).unwrap();
        let parts = [-0.5, 0.5].map(|x| (at(x, 0.0, 0.0), cuboid(0.4, 0.4, 0.4)));
        for (i, x) in (0..3u8).zip([0.0, 2.0, 0.5]) {
            let place = at(from + x, 0.5 + if i == 2 { 0.9 } else { 0.0 }, from);
            let cart = Shape::Compound { parts: parts.to_vec() };
            world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cart, place, 50.0)).unwrap();
        }
        for _ in 0..15 {
            world.step().unwrap();
        }
        assert!(world.contacts().len() >= 3, "{name}: nothing touches");
        let text = world.save().unwrap();
        let loaded = World::load(&text, &|_| Some(ground.clone())).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (mut a, mut b) =
            (Scene { world, ship: false, tick: 0 }, Scene { world: loaded.world, ship: false, tick: 0 });
        for _ in 0..120 {
            a.world.step().unwrap();
            b.world.step().unwrap();
        }
        assert!(loaded.exact && a.all() == b.all(), "{name}: not the same");
    }
}

/// Jolt cuts speeds to its limits, but rounding may leave them a hair above. Such a world must load as well.
#[test]
fn things_at_the_speed_limit_are_saved_too() {
    let mut refused = Vec::new();
    let mut inexact = Vec::new();
    let mut dice = Dice::new(7);
    for case in 0..400 {
        let mut world = World::new();
        let mut direction = || {
            let mut one = || dice.between(-1.0, 1.0);
            DVec3::new(one(), one(), one()).normalize()
        };
        let mut desc = crate_at(DVec3::Y * 1000.0);
        desc.motion = Motion { linear: direction() * 499.9, angular: direction() * 47.0 };
        desc.continuous = case % 2 == 0;
        world.add_body(&desc).unwrap();
        for _ in 0..20 {
            let force = ForceAt { force: direction() * 1e6, point: world.body(BodyId(1)).unwrap().center_of_mass };
            world.add_force(BodyId(1), force).unwrap();
            world.step().unwrap();
            match World::load(&world.save().unwrap(), &|_| None) {
                Ok(loaded) if loaded.exact => {}
                Ok(_) => inexact.push(case),
                Err(error) => refused.push(error.to_string()),
            }
        }
    }
    refused.truncate(3);
    assert!(refused.is_empty() && inexact.is_empty(), "{refused:?} {} inexact", inexact.len());
}

/// A broadside into a pen: balls that glance off at full speed, crates that fly, people who bend and stretch slowly, and
/// things that are put somewhere else. Each step must load, exactly, and go on the same.
fn wild(case: u64) {
    let mut dice = Dice::new(case);
    let v = DVec3::new;
    let mut world = World::new();
    let floor = boxes(
        if case.is_multiple_of(2) { BodyKind::Kinematic } else { BodyKind::Static },
        Layer::Hull,
        &[
            (v(-6.0, -1.0, -6.0), v(0.0, 0.0, 6.0)),
            (v(0.0, -1.0, -6.0), v(6.0, 0.0, 6.0)),
            (v(6.0, -1.0, -6.0), v(6.4, 2.0, 6.0)),
            (v(-6.4, -1.0, -6.0), v(-6.0, 2.0, 6.0)),
        ],
    );
    let floor = world.add_body(&floor).unwrap();
    let mut loose: Vec<_> = (0..8)
        .map(|_| world.add_body(&crate_at(v(dice.between(-5.0, 5.0), 0.5, dice.between(-5.0, 5.0)))).unwrap())
        .collect();
    let people: Vec<_> = (0..2)
        .map(|i| {
            let desc =
                CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: v(f64::from(i) * 2.0, 0.0, 0.0) };
            world.add_character(&desc).unwrap()
        })
        .collect();
    for step in 0..150 {
        let change = |world: &mut World, dice: &mut Dice, loose: &mut Vec<BodyId>| {
            world.move_kinematic(floor, rocking(f64::from(step) * DT, 15.0)).ok();
            for (i, id) in people.iter().enumerate() {
                let height = 1.3 + 0.5 * (f64::from(step) * 0.03 + i as f64).sin();
                let walk = v(dice.between(-1.4, 1.4), 0.0, dice.between(-1.4, 1.4)) * f64::from(u8::from(i == 0));
                let input = CharacterInput { walk, height: Some(height), ..Default::default() };
                world.set_character_input(*id, input).unwrap();
            }
            if dice.chance(0.3) {
                let to = v(dice.between(-0.3, 0.3), dice.between(-0.6, 0.1), 1.0).normalize();
                let from = v(dice.between(-5.0, 5.0), dice.between(0.3, 2.0), -7.0);
                loose.push(world.add_body(&ball(from, to * dice.between(100.0, 499.0))).unwrap());
            }
            if dice.chance(0.1) {
                let at = dice.between(0.0, loose.len() as f64) as usize;
                let place = v(dice.between(-60.0, 60.0), dice.between(0.5, 30.0), dice.between(-5.0, 5.0));
                world.set_pose(loose[at], Pose { position: place, rotation: DQuat::IDENTITY }).unwrap();
            }
            if dice.chance(0.1) && loose.len() > 5 {
                let at = dice.between(0.0, loose.len() as f64) as usize;
                world.remove_body(loose.swap_remove(at)).unwrap();
            }
        };
        change(&mut world, &mut dice, &mut loose);
        let text = world.save().unwrap();
        let Loaded { world: mut other, exact } =
            World::load(&text, &|_| None).unwrap_or_else(|error| panic!("case {case}, step {step}: {error}"));
        assert!(exact, "case {case}, step {step}: not exact");
        assert!(other.save().unwrap() == text, "case {case}, step {step}: saved again it differs");
        world.step().unwrap();
        other.step().unwrap();
        let (a, b) = (world.save().unwrap(), other.save().unwrap());
        assert!(a == b, "case {case}, step {step}: goes on differently");
    }
}

#[test]
fn every_step_of_a_wild_scene_loads_exactly() {
    many(12, wild);
    // These notice when the list of contacts to throw away after slow bending is missing.
    [42, 47].into_iter().for_each(wild);
}

#[test]
#[ignore = "long: run with --ignored"]
fn every_step_of_many_wild_scenes_loads_exactly() {
    many(300, wild);
}

/// Places for bodies that were used hundreds of times take no time worth waiting for.
#[test]
fn loading_after_many_volleys() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    for i in 0..200 {
        world.add_body(&crate_at(DVec3::new(f64::from(i % 20) * 1.2, 0.41, f64::from(i / 20) * 1.2))).unwrap();
    }
    for _ in 0..250 {
        let shot = |i: i32| ball(DVec3::new(f64::from(i), 50.0, 0.0), DVec3::ZERO);
        let balls: Vec<_> = (0..1000).map(|i| world.add_body(&shot(i)).unwrap()).collect();
        world.step().unwrap();
        balls.into_iter().for_each(|id| drop(world.remove_body(id).unwrap()));
    }
    let text = world.save().unwrap();
    let start = std::time::Instant::now();
    assert!(World::load(&text, &|_| None).unwrap().exact);
    println!("after 250 volleys of 1,000 balls: loaded in {:.0?}", start.elapsed());
}

/// Where a named value starts and ends in the text of a save, without the comma behind it.
fn field(text: &str, name: &str) -> (usize, usize) {
    let from = text.find(&format!("{name}: ")).unwrap_or_else(|| panic!("no {name} in the save"));
    let mut deep = 0;
    let end = text[from..].find(|c| {
        deep += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
        deep < 0 || (deep == 0 && c == ',')
    });
    (from, from + end.unwrap())
}

#[test]
fn a_save_from_before_people_had_feet_goes_on() {
    let mut walker = World::new();
    walker.add_body(&floor()).unwrap();
    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
    let who = walker.add_character(&desc).unwrap();
    walker.set_character_input(who, CharacterInput { walk: DVec3::X, ..Default::default() }).unwrap();
    (0..60).for_each(|_| walker.step().unwrap());
    let mut text = walker.save().unwrap();
    for name in ["steps", "feet", "gait"] {
        let (from, to) = field(&text, name);
        text.replace_range(from..to + usize::from(text[to..].starts_with(',')), "");
    }
    let mut old = World::load(&mend(&text), &|_| None).unwrap().world;
    assert!(old.character(who).unwrap().stride.feet.is_empty());
    (0..120).for_each(|_| [&mut walker, &mut old].into_iter().for_each(|world| world.step().unwrap()));
    let (was, is) = (walker.character(who).unwrap(), old.character(who).unwrap());
    assert_eq!(was.position, is.position, "feet don't change where people go");
    assert!(is.stride.feet.len() == 2 && is.stride.steps > 1.0, "{:?}", is.stride);
}

#[test]
fn silly_numbers_are_refused() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    world.add_body(&crate_at(DVec3::Y * 0.4)).unwrap();
    (0..5).for_each(|_| world.step().unwrap());
    let text = world.save().unwrap();
    for (from, to) in [
        ("next_id: 2", "next_id: 18446744073709551615"),
        ("mass: 20.0", "mass: 1e999"),
        ("mass: 20.0", "mass: 1e300"),
        ("friction: 0.8", "friction: -1.0"),
    ] {
        assert!(text.contains(from), "no {from} in the save");
        assert!(World::load(&mend(&text.replacen(from, to, 1)), &|_| None).is_err(), "loaded one with {to}");
    }
    let mut walker = World::new();
    walker.add_body(&floor()).unwrap();
    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
    let who = walker.add_character(&desc).unwrap();
    walker.set_character_input(who, CharacterInput { walk: DVec3::X, ..Default::default() }).unwrap();
    (0..60).for_each(|_| walker.step().unwrap());
    let (text, stride) = (walker.save().unwrap(), walker.character(who).unwrap().stride);
    let loaded = World::load(&text, &|_| None).unwrap().world;
    assert_eq!(loaded.character(who).unwrap().stride, stride);
    let distance = format!("distance: {:?}", stride.distance);
    assert!(stride.walking && text.contains(&distance), "no {distance} in the save");
    for to in ["distance: 1e999", "distance: -1.0"] {
        assert!(World::load(&mend(&text.replacen(&distance, to, 1)), &|_| None).is_err(), "loaded {to}");
    }
    let lifted = (0..60).find_map(|_| {
        walker.step().unwrap();
        walker.save().ok().filter(|text| text.contains("done: "))
    });
    let text = lifted.expect("a foot is in the air now and then");
    let (from, to) = field(&text, "done");
    assert!(World::load(&mend(&[&text[..from], "done: 7.0", &text[to..]].concat()), &|_| None).is_err());
    // What couldn't be read back isn't let in.
    let nest = |shape| Shape::Compound { parts: vec![(Pose::IDENTITY, shape)] };
    let deep = |levels: u32| (0..levels).fold(cuboid(0.5, 0.5, 0.5), |shape, _| nest(shape));
    let of = |shape| body(BodyKind::Dynamic, Layer::Prop, shape, at(0.0, 5.0, 0.0), 20.0);
    assert!(matches!(world.add_body(&of(deep(9))), Err(PhysicsError::Invalid(_))));
    world.add_body(&of(deep(8))).unwrap();
    assert!(World::load(&world.save().unwrap(), &|_| None).unwrap().exact);
}

/// Someone climbs from the ground over a ladder onto a deck, and in one step both or one of them is taken away, just
/// before a save. `uses` is how often the place in Jolt was used before.
fn pulled_away(stop: u32, what: [bool; 2], uses: u32, refill: bool) {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let v = DVec3::new;
    let ship = |parts: &[(DVec3, DVec3)]| BodyDesc { mass: 1000.0, ..boxes(BodyKind::Kinematic, Layer::Hull, parts) };
    for _ in 0..uses {
        let id = world.add_body(&crate_at(v(9.0, 9.0, 9.0))).unwrap();
        world.remove_body(id).unwrap();
    }
    let rungs = world.add_body(&ship(&[(v(-0.5, 0.0, 0.0), v(0.5, 2.0, 0.1))])).unwrap();
    let deck = world.add_body(&ship(&[(v(-2.0, 1.8, -4.0), v(2.0, 2.0, 0.0))])).unwrap();
    let ladder = LadderDesc { bottom: v(0.0, 0.0, 0.1), top: v(0.0, 2.0, 0.1), facing: DVec3::Z, width: 0.6 };
    world.add_ladder(rungs, &ladder).unwrap();
    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: v(0.0, 0.0, 0.7) };
    let who = world.add_character(&desc).unwrap();
    let input = CharacterInput { walk: v(0.0, 0.0, -1.0), climb: Some(3.0), ..Default::default() };
    world.set_character_input(who, input).unwrap();
    (0..stop).for_each(|_| world.step().unwrap());
    for id in [rungs, deck].into_iter().zip(what).filter_map(|(id, taken)| taken.then_some(id)) {
        world.remove_body(id).unwrap();
        if refill {
            world.add_body(&crate_at(v(9.0, 9.0, 9.0))).unwrap();
        }
    }
    let name = format!("after {stop} steps, {what:?}, {uses} uses, {refill}");
    let text = world.save().unwrap();
    let Loaded { world: mut other, exact } = World::load(&text, &|_| None).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(exact && other.save().unwrap() == text, "{name}: another world");
    for step in 0..60 {
        world.step().unwrap();
        other.step().unwrap();
        assert!(world.save().unwrap() == other.save().unwrap(), "{name}: different after {step} steps");
    }
}

#[test]
fn ladders_and_decks_that_were_just_removed() {
    for stop in 1..70 {
        for what in [[true, false], [false, true], [true, true]] {
            // The number of uses starts again at 0 after 255.
            for (uses, refill) in [(0, false), (0, true), (254, true), (255, true)] {
                pulled_away(stop, what, uses, refill);
            }
        }
    }
}

/// Rays that meet two bodies at the same distance, on the seams of a tiled floor.
#[test]
fn rays_name_the_same_body_after_loading() {
    let mut world = World::new();
    let mut tiles = Vec::new();
    for i in 0..400 {
        let tile = body(
            BodyKind::Static,
            Layer::World,
            cuboid(0.5, 0.1, 0.5),
            at(f64::from(i % 20), 0.0, f64::from(i / 20)),
            // Nonsense that was always let in.
            f64::INFINITY,
        );
        tiles.push(world.add_body(&tile).unwrap());
        if i % 3 == 0 {
            world.step().unwrap();
        }
    }
    for id in tiles.iter().step_by(7) {
        world.remove_body(*id).unwrap();
    }
    world.step().unwrap();
    let Loaded { world: other, exact } = World::load(&world.save().unwrap(), &|_| None).unwrap();
    assert!(exact);
    let mut seams = 0;
    for (x, z) in (0..80).flat_map(|x| (0..80).map(move |z| (f64::from(x) * 0.25, f64::from(z) * 0.25))) {
        let hit =
            |world: &World| world.cast_ray(DVec3::new(x, 3.0, z), DVec3::new(x, -3.0, z), &[]).map(|hit| hit.body);
        assert_eq!(hit(&world), hit(&other), "at {x}, {z}");
        seams += u32::from(x.fract() == 0.5 || z.fract() == 0.5);
    }
    assert!(seams > 2000);
}

#[test]
fn what_is_too_far_away_is_named() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let lost = world.add_body(&crate_at(DVec3::Y * -9_999_999.9)).unwrap();
    world.set_motion(lost, Motion { linear: DVec3::Y * -400.0, angular: DVec3::ZERO }).unwrap();
    let mut failed = None;
    for step in 0..60 {
        world.step().unwrap();
        match world.save() {
            Ok(text) => assert!(World::load(&text, &|_| None).unwrap().exact, "step {step}"),
            Err(error) => failed = Some(error.to_string()),
        }
    }
    assert!(failed.unwrap().contains("body 2 is too far away"));
    world.remove_body(lost).unwrap();
    World::load(&world.save().unwrap(), &|_| None).unwrap();
}

/// Places and gravity that Jolt kept have to agree with the rest of the file.
#[test]
fn jolts_part_is_checked_too() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    world.add_body(&crate_at(DVec3::new(0.0, 7.0, 0.0))).unwrap();
    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(4.0, 3.0, 0.0) };
    let who = world.add_character(&desc).unwrap();
    world.step().unwrap();
    let text = world.save().unwrap();
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let start = text.find("made_by").unwrap();
    // 1 byte of what is in it, the last step's length, and x of gravity.
    let gravity = start + text[start..].find(&hex(&[15])).unwrap() + 2 * (1 + 4 + 4);
    let up = hex(&30.0f32.to_le_bytes());
    let changed = format!("{}{up}{}", &text[..gravity], &text[gravity + 8..]);
    assert!(World::load(&mend(&changed), &|_| None).is_err(), "gravity");
    let y = world.body(BodyId(2)).unwrap().center_of_mass.y;
    assert!(text.contains(&hex(&y.to_le_bytes())));
    for silly in [1e300, 1e6, -20.0] {
        let changed = text.replacen(&hex(&y.to_le_bytes()), &hex(&f64::to_le_bytes(silly)), 1);
        assert!(World::load(&mend(&changed), &|_| None).is_err(), "{silly}");
        // The last time is in what Jolt keeps for the person, after their own solid body.
        let feet = hex(&world.character(who).unwrap().position.y.to_le_bytes());
        let at = text.rfind(&feet).unwrap();
        assert!(at > text.rfind("renewed").unwrap(), "not in the person's part");
        let changed = format!("{}{}{}", &text[..at], hex(&f64::to_le_bytes(silly)), &text[at + 16..]);
        assert!(World::load(&mend(&changed), &|_| None).is_err(), "a person at {silly}");
    }
}

/// Where a flat and a steep body meet exactly where a climber looks for a floor, the same one counts after loading.
#[test]
fn floors_that_meet_where_a_climber_looks() {
    let v = DVec3::new;
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let mut climbers = Vec::new();
    for i in 0..200 {
        let x = f64::from(i) * 3.0;
        let flat = boxes(BodyKind::Static, Layer::World, &[(v(x - 1.0, 0.0, -2.0), v(x + 1.0, 2.0, 0.0))]);
        // Its upper side goes through the floor where the climber looks for one, 0.2 m in.
        let turn = DQuat::from_rotation_z(1.0);
        // Lower by a bit more each time, down to 0.12 micrometres, so that for some both are equally far as floats.
        let low = f64::from(i) * 0.6e-9;
        let pose = Pose { position: v(x, 2.0 - low, -0.2) - turn * v(0.0, 0.05, 0.0), rotation: turn };
        let steep = body(BodyKind::Static, Layer::World, cuboid(0.3, 0.05, 0.05), pose, 0.0);
        let [first, second] = if i % 2 == 0 { [&flat, &steep] } else { [&steep, &flat] };
        let ids = [world.add_body(first).unwrap(), world.add_body(second).unwrap()];
        let ladder = LadderDesc { bottom: v(x, 0.0, 0.0), top: v(x, 2.0, 0.0), facing: DVec3::Z, width: 0.6 };
        world.add_ladder(ids[(i % 2) as usize], &ladder).unwrap();
        let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: v(x, 0.0, 0.35) };
        let who = world.add_character(&desc).unwrap();
        world.set_character_input(who, CharacterInput { climb: Some(1.0), ..Default::default() }).unwrap();
        climbers.push(who);
        world.step().unwrap();
    }
    for _ in 0..5 {
        world.step().unwrap();
    }
    let Loaded { world: mut other, exact } = World::load(&world.save().unwrap(), &|_| None).unwrap();
    assert!(exact);
    for step in 0..300 {
        world.step().unwrap();
        other.step().unwrap();
        for who in &climbers {
            let (a, b) = (world.character(*who).unwrap().position, other.character(*who).unwrap().position);
            assert_eq!(a, b, "{who:?} after {step} steps");
        }
    }
    let up = climbers.iter().filter(|who| world.character(**who).unwrap().position.y > 1.9).count();
    assert!((20..=180).contains(&up), "{up} of 200 found the floor");
}
