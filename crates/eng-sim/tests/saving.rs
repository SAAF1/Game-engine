//! Gate 3 of `docs/specs/SPEC-M3-any-game.md`: 60 s without a break, and 30 s + save + new process + 30 s, end the same.

mod common;
use common::*;
use eng_core::*;
use eng_input::*;
use eng_ocean::*;
use eng_physics::*;
use eng_sim::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

const HALF: u64 = 1800;

/// A game: a simulation, and for the first scene two players with keys and a queue in between.
struct Game {
    sim: Sim,
    keys: Option<Mapper>,
    queue: Option<CommandQueue>,
}

const KEYS: Device = Device::KeyboardMouse(0);

fn mapper() -> Mapper {
    let text = r#"(version: 1, bindings: [(
        player: 0, device: KeyboardMouse(0), jump: ["Space"],
        walk_ahead: (positive: ["KeyW"]), walk_right: (positive: ["KeyD"]),
        height: Some((buttons: ["KeyC"], crouched: 1.1, toggle: true)),
        climb: Some((binding: (positive: ["KeyW"]), speed: 1.0, let_go: ["KeyX"])),
        actions: {"use": (positive: ["KeyE"], pulse: true)},
    )])"#;
    Mapper::new(Mapping::from_ron(text).unwrap())
}

impl Game {
    fn new(path: &Path, players: bool) -> Self {
        let mut sim = Sim::load(path).unwrap();
        if !players {
            return Self { sim, keys: None, queue: None };
        }
        sim.set_players(&names()).unwrap();
        Self { sim, keys: Some(mapper()), queue: Some(CommandQueue::new([PlayerId(0), PlayerId(1)], 0, 8)) }
    }

    fn step(&mut self) {
        let step = self.sim.tick();
        if let (Some(keys), Some(queue)) = (&mut self.keys, &mut self.queue) {
            // ann has a keyboard. She climbs, crouches, looks around and holds keys down for long. ben is a script
            // from far away: his commands come early, and some never.
            let held = |name: &str, on: bool| on.then(|| name.to_owned());
            let buttons = [
                held("KeyW", step % 900 < 420),
                held("KeyD", step % 700 > 600),
                held("KeyC", step % 1000 > 700),
                held("Space", step % 333 > 300),
                held("KeyE", step % 50 > 20),
                held("KeyX", step % 1300 == 250),
            ];
            let look_delta = [f64::from(u8::from(step > 900)) * 3.7, (step as f64 * 0.01).sin()];
            let input =
                DeviceInput { buttons: buttons.into_iter().flatten().collect(), look_delta, ..Default::default() };
            for command in keys.sample(step, &BTreeMap::from([(KEYS, input)])) {
                queue.push(command).unwrap();
            }
            let [_, ben] = script(step + 5);
            if step % 7 != 3 {
                queue.push(ben).unwrap();
            }
            self.sim.command(&queue.take_step()).unwrap();
            queue.drain_anomalies();
        }
        self.sim.step().unwrap();
    }

    fn run(&mut self, steps: u64) {
        (0..steps).for_each(|_| self.step());
    }

    fn save(&self) -> String {
        let keys = self.keys.as_ref().map(|keys| keys.state().clone());
        self.sim.save(&Controls { keys, queue: self.queue.clone() }).unwrap()
    }

    fn load(path: &Path, text: &str) -> Self {
        let Resumed { sim, controls, exact } = Sim::resume(path, text).unwrap();
        assert!(exact);
        let keys = controls.keys.map(|state| {
            let mut keys = mapper();
            keys.restore(state).unwrap();
            keys
        });
        Self { sim, keys, queue: controls.queue }
    }
}

fn scenario(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name)
}

/// Two players on land and on something that turns, and a ship with a crew, crates and shots.
fn scenes(name: &str) -> [(PathBuf, bool); 2] {
    [(scene(name), true), (scenario("m1.scenario.ron"), false)]
}

/// The end of a run: everything in it, and the fingerprint of all that came since `start`.
fn go_on(mut game: Game, steps: u64) -> (String, String) {
    let mut recorder = Recorder::new(&game.sim);
    for _ in 0..steps {
        game.step();
        recorder.observe(&game.sim).unwrap();
    }
    (recorder.report(&game.sim).unwrap().fingerprint, game.save())
}

/// The other half of the next test: goes on with a save in a process of its own.
#[test]
#[ignore = "only a helper"]
fn go_on_in_a_new_process() {
    let Ok(folder) = std::env::var("SAVE_FOLDER").map(PathBuf::from) else { return };
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let (fingerprint, end) = go_on(Game::load(Path::new(&read("scenario")), &read("half")), HALF);
    std::fs::write(folder.join("fingerprint"), fingerprint).unwrap();
    std::fs::write(folder.join("end"), end).unwrap();
}

#[test]
fn gate_3_a_new_process_ends_exactly_the_same() {
    for (i, (path, players)) in scenes("gate-3").into_iter().enumerate() {
        let folder = std::env::temp_dir().join(format!("game-save-{}-{i}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut game = Game::new(&path, players);
        game.run(HALF);
        let start = std::time::Instant::now();
        let half = game.save();
        let saved = start.elapsed();
        Game::load(&path, &half);
        let (loaded, size) = (start.elapsed() - saved, half.len() / 1000);
        println!("{}: {size} kB, saved in {saved:.1?}, loaded in {loaded:.1?}", path.file_name().unwrap().display());
        std::fs::write(folder.join("half"), half).unwrap();
        std::fs::write(folder.join("scenario"), path.to_str().unwrap()).unwrap();
        let (fingerprint, end) = go_on(game, HALF);
        let status = Process::new(std::env::current_exe().unwrap())
            .args(["--exact", "go_on_in_a_new_process", "--ignored"])
            .env("SAVE_FOLDER", &folder)
            .output()
            .unwrap();
        assert!(status.status.success(), "{}", String::from_utf8_lossy(&status.stdout));
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(read("fingerprint"), fingerprint, "{}", path.display());
        assert!(read("end") == end, "{}: another end", path.display());
        std::fs::remove_dir_all(folder).unwrap();
        if players {
            std::fs::remove_file(path).unwrap();
        }
    }
}

/// Whether a run that is saved and loaded now goes on like the one that wasn't, for so many steps. `game` goes on too.
fn compare(path: &Path, game: &mut Game, steps: u64) {
    let (tick, text) = (game.sim.tick(), game.save());
    let mut other = Game::load(path, &text);
    assert!(other.save() == text, "saved again at step {tick} it differs");
    let seen = |game: &Game| {
        let Frame { time, objects, characters, strides, projectiles, .. } = game.sim.frame();
        format!("{time} {objects:?} {characters:?} {strides:?} {projectiles:?}")
    };
    assert_eq!(seen(game), seen(&other), "step {tick}");
    // Neither is news a second time.
    assert!(other.sim.frame().lost.is_empty() && other.sim.frame().impacts.is_empty(), "step {tick}");
    for step in 1..=steps {
        game.step();
        other.step();
        assert_eq!(format!("{:?}", game.sim.frame()), format!("{:?}", other.sim.frame()), "{step} steps after {tick}");
    }
    assert!(other.save() == game.save(), "saved at step {tick}, and {steps} steps later it differs");
}

/// Also in the middle of a jump, a climb, a fall or a key that is held down.
#[test]
fn any_moment_can_be_saved() {
    for (path, players) in scenes("moments") {
        let mut game = Game::new(&path, players);
        for _ in 0..60 {
            game.run(3);
            compare(&path, &mut game, 40);
        }
        if players {
            assert_eq!(game.sim.frame().objects.iter().filter(|o| o.value.position.y < -52.0).count(), 1);
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn every_step_of_a_broadside_can_be_saved() {
    let path = scenario("m1.scenario.ron");
    let mut game = Game::new(&path, false);
    game.run(895);
    (0..130).for_each(|_| compare(&path, &mut game, 1));
    assert_eq!(game.sim.flights().iter().filter(|flight| flight.hit.is_some()).count(), 5);
    let text = game.save();
    for (from, to) in [("radius: 0.08", "radius: inf"), ("tick: 9", "tick: 99999")] {
        assert!(text.contains(from), "no {from}");
        let error = Sim::resume(&path, &mend(&text.replacen(from, to, 1))).err().unwrap().to_string();
        assert!(error.contains("a shot makes no sense"), "{to}: {error}");
    }
}

#[test]
fn a_scene_on_hills_can_be_saved() {
    let path = scene("hills");
    let mut hills = Scenario::load(&path).unwrap();
    let ground = HeightGround::from_fn(121, 1.0, |x, z| 0.3 * (x * 0.2).sin() * (z * 0.2).cos());
    let field = &mut hills.objects[0].body;
    (field.shape, field.pose) = (Shape::Ground(ground), Pose::IDENTITY);
    std::fs::write(&path, ron::to_string(&hills).unwrap()).unwrap();
    let mut game = Game::new(&path, true);
    game.run(300);
    assert!(game.save().len() < 40_000, "the map is in the save: {}", game.save().len());
    compare(&path, &mut game, 300);
    std::fs::remove_file(path).unwrap();
}

/// The checksum of a changed file, put right again. The physics part has its own.
fn mend(text: &str) -> String {
    let (_, body) = text.split_once('\n').unwrap();
    let sum = body.bytes().fold(0xcbf2_9ce4_8422_2325u64, |sum, b| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("eng-sim save 1 {sum:016x}\n{body}")
}

#[test]
fn bad_saves_are_refused() {
    let path = scene("bad");
    let mut game = Game::new(&path, true);
    game.run(400);
    let text = game.save();
    let refused = |text: &str, why: &str| {
        let error = Sim::resume(&path, text).err().unwrap_or_else(|| panic!("loaded one with {why}")).to_string();
        assert!(error.contains(why), "{error}, not {why}");
    };
    refused("", "isn't a save");
    refused("eng-physics save 1 00\n", "isn't a save");
    refused(&text[..text.len() / 2], "damaged");
    refused(&text.replacen("save 1 ", "save 2 ", 1), "version 2");
    refused(&mend(text.split("--- physics").next().unwrap()), "no physics");
    let change = |from: &str, to: &str| {
        assert!(text.contains(from), "no {from} in {}", &text[..4000]);
        mend(&text.replacen(from, to, 1))
    };
    refused(&change("tick: 400", "tick: 401"), "queue waits");
    refused(&change("tick: 400", "tick: 4000000000000000"), "too many steps");
    refused(&change("who: 1", "who: 9"), "has nobody");
    refused(&change("who: 1", "who: 2"), "has nobody");
    refused(&change("lost_objects: [", "lost_objects: [77,"), "nobody lost");
    refused(&change("facings: [", "facings: [(way:(0.0,0.0,-1.0),wanted:None,on:None),"), "other things");
    refused(&change("way: (", "way: (7"), "can't load");
    let at = text.find("bodies: [").unwrap();
    let first = &text[at..at + text[at..].find(',').unwrap() + 1];
    refused(&change(first, &first.replace('1', "2")), "same body");
    refused(&change(first, &first.replace('1', "99")), "missing");
    let list = |name: &str| {
        let at = text.find(name).unwrap() + name.len();
        &text[at..at + text[at..].find(']').unwrap()]
    };
    let people = list("characters: [").trim_end_matches([',', ' ', '\n']);
    let last = people.rsplit(',').next().unwrap().trim();
    let instead = |id: &str| {
        let changed = people.strip_suffix(last).unwrap();
        change(&format!("characters: [{people}"), &format!("characters: [{changed}{id}"))
    };
    refused(&instead("(99)"), "a person is missing");
    refused(&instead(people.split(',').next().unwrap().trim()), "two people are the same");
    refused(&change("walk: (0.0, 0.0, 0.0)", "walk: (inf, 0.0, 0.0)"), "walks nowhere");
    refused(&change("way: (", "way: (0.0, 1.0, 0.0), wanted: None, on: None), (way: ("), "can't load");
    refused(&change("step: 399", "step: 402"), "isn't from here");
    // The game of another scene, and a changed one.
    assert!(Sim::resume(&scenario("land.scenario.ron"), &text).err().unwrap().to_string().contains("has changed"));
    // Keys and queue that belong to another step.
    let queue = Some(CommandQueue::new([PlayerId(0)], 7, 8));
    assert!(game.sim.save(&Controls { queue, keys: None }).is_err());

    // Any change that gets past the checksums makes sense or is refused, and never panics.
    let (_, body) = text.split_once('\n').unwrap();
    let end = body.find("--- physics").unwrap();
    let mut dice = 1u64;
    let mut roll = |most: usize| {
        dice = dice.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (dice >> 33) as usize % most
    };
    let mut loaded = 0;
    for _ in 0..1500 {
        let mut bytes = body.as_bytes().to_vec();
        for _ in 0..1 + roll(3) {
            let at = roll(end);
            if bytes[at].is_ascii_digit() {
                bytes[at] = b'0' + roll(10) as u8;
            }
        }
        let changed = format!("\n{}", String::from_utf8(bytes).unwrap());
        if let Ok(Resumed { mut sim, .. }) = Sim::resume(&path, &mend(&changed)) {
            loaded += 1;
            (0..5).for_each(|_| drop(sim.step()));
        }
    }
    println!("{loaded} of 1500 changed files still loaded");
    assert!(loaded > 100);
    std::fs::remove_file(path).unwrap();
}

/// Whoever leapt off a ladder with the climbing key down doesn't take hold of it again, also after loading.
#[test]
fn a_leap_can_be_saved() {
    let path = scene("leap-save");
    let mut sim = Sim::load(&path).unwrap();
    sim.set_players(&names()).unwrap();
    let go = |sim: &mut Sim| {
        let step = sim.tick();
        let command =
            Command { walk: [0.0, 1.0], climb: Some(1.0), jump: step == 120, ..Command::idle(step, PlayerId(0)) };
        sim.command(&[command]).unwrap();
        sim.step().unwrap();
        sim.physics().character(sim.characters()[1]).unwrap().ladder.is_some()
    };
    assert!((0..120).map(|_| go(&mut sim)).last().unwrap(), "not on the ladder");
    go(&mut sim);
    let mut sim = Sim::resume(&path, &sim.save(&Controls::default()).unwrap()).unwrap().sim;
    assert!((0..100).all(|_| !go(&mut sim)), "took hold again");
    std::fs::remove_file(path).unwrap();
}

/// A ship pushed around by other water than she was saved in is another game.
#[test]
fn another_ocean_or_buoyancy_is_noticed() {
    let path = scenario("raft.scenario.ron");
    let ocean = |sea: SeaState| Ok(Box::new(GerstnerOcean::new(sea)?) as Box<dyn WaterSurface>);
    let weaker: Buoyancy = |water, hull, mass, pose, center, motion, t, out| {
        eng_ocean::buoyancy(water, hull, mass, pose, center, motion, t, out);
        out.iter_mut().for_each(|push| push.force *= 0.8);
    };
    let mut sim = Sim::with(&path, World::default(), ocean, weaker).unwrap();
    (0..300).for_each(|_| sim.step().unwrap());
    let text = sim.save(&Controls::default()).unwrap();
    let error = Sim::resume(&path, &text).err().unwrap().to_string();
    assert!(error.contains("another ocean or buoyancy"), "{error}");
    let mut other = Sim::resume_with(&path, &text, ocean, weaker).unwrap().sim;
    for _ in 0..300 {
        sim.step().unwrap();
        other.step().unwrap();
    }
    assert!(sim.save(&Controls::default()).unwrap() == other.save(&Controls::default()).unwrap());
    let flat = |_: SeaState| Ok(Box::new(FlatWater::default()) as Box<dyn WaterSurface>);
    assert!(Sim::resume_with(&path, &text, flat, weaker).is_err());
}

/// Whatever fell out of the world stays near enough to be saved, however long the game goes on.
#[test]
fn what_fell_out_of_the_world_never_blocks_a_save() {
    let path = scene("fallen");
    let mut game = Game::new(&path, false);
    let mut lowest = 0.0f64;
    let mut lost = Vec::new();
    for _ in 0..60 * 60 {
        game.sim.step().unwrap();
        lost.extend(game.sim.frame().lost.clone());
        lowest = game.sim.frame().objects.iter().map(|o| o.value.position.y).fold(lowest, f64::min);
    }
    assert!((-1100.0..-900.0).contains(&lowest), "{lowest}");
    assert_eq!(lost, [Lost::Object("lost".into()), Lost::Character("fallen".into())]);
    compare(&path, &mut game, 200);
    std::fs::remove_file(path).unwrap();
}
