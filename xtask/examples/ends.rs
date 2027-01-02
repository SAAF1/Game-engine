//! Plays scenarios and writes down how they end, for `cargo xtask same`. An older version is built with this same file
//! if it has none of its own, so use only what both versions know.
//!
//! `ends play <folder> <seconds> <scenario>...` also leaves a recording and a physics save of each in the folder.
//! `ends again <folder> <seconds> <scenario>...` plays such recordings and goes on from such saves.

use eng_core::DT;
use eng_input::{Command, Look, PlayerId, Recording};
use eng_physics::{Loaded, PhysicsError, Shape, World};
use eng_sim::{Blown, Frame, Recorder, Resumed, Sim, SimApi, replay};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How long people are steered in a recording, and how long a loaded world goes on, steps.
const STEERED: u64 = 1200;
const AFTER_LOADING: u64 = 120;

type Facts = Vec<(&'static str, String)>;
type Failure = Box<dyn std::error::Error>;

fn main() {
    let mut words = std::env::args().skip(1);
    let mut word = || words.next().expect("a mode, a folder, seconds and scenarios");
    let (mode, folder) = (word(), PathBuf::from(word()));
    let most: f64 = word().parse().expect("seconds");
    let scenarios = Mutex::new(words.collect::<Vec<_>>().into_iter());
    let work = || {
        let next = || scenarios.lock().expect("no other thread stopped").next();
        while let Some(path) = next() {
            let kept = folder.join(path.replace(['/', '\\', ':'], "_"));
            let path = Path::new(&path);
            let started = std::time::Instant::now();
            let (facts, failed) = match mode.as_str() {
                "play" => (play(path, &kept, most), "failed"),
                _ => (again(path, &kept), "failed to go on"),
            };
            let facts = facts.unwrap_or_else(|e| vec![(failed, e.to_string().replace('\n', " "))]);
            // One call for each scenario, so that threads don't mix their lines.
            let lines = facts.iter().map(|(what, value)| format!("{}\t{what}\t{value}\n", path.display()));
            print!("{}", lines.collect::<String>());
            // Shows that it goes on, and which one is slow.
            if started.elapsed().as_secs() >= 10 {
                eprintln!("{:6.1} s: {mode} {}", started.elapsed().as_secs_f64(), path.display());
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| (0..threads).for_each(|_| drop(scope.spawn(work))));
}

/// Scenes of the naval gates may have forces of their own.
fn load(path: &Path) -> Result<Sim, Failure> {
    let name = path.file_name().and_then(|name| name.to_str()?.strip_suffix(".scenario.ron"));
    let gate = name.filter(|_| path.parent().is_some_and(|p| p.ends_with("sandboxes/naval/scenarios")));
    Ok(gate.and_then(naval::find).map_or_else(|| Sim::load(path), |gate| gate.load())?)
}

fn play(path: &Path, kept: &Path, most: f64) -> Result<Facts, Failure> {
    let mut sim = load(path)?;
    let steps = (sim.scenario().duration.min(most) / DT).round().max(1.0) as u64;
    let mut recorder = Recorder::new(&sim);
    let mut rest: BTreeMap<_, DefaultHasher> = BTreeMap::new();
    for _ in 0..steps {
        sim.step()?;
        recorder.observe(&sim)?;
        hash_rest(&sim, &mut rest);
    }
    let report = recorder.report(&sim)?;
    let save = sim.physics().save()?;
    std::fs::write(kept.with_extension("save"), &save)?;
    // Not with loose water in it: that can't be saved yet. `again` says so if it misses this.
    match sim.save() {
        Ok(whole) => std::fs::write(kept.with_extension("whole"), whole)?,
        Err(_) => drop(std::fs::remove_file(kept.with_extension("whole"))),
    }
    let mut facts = vec![
        ("scenario", sim.scenario_hash()),
        ("steps", steps.to_string()),
        ("fingerprint", report.fingerprint.clone()),
        ("report", hash(&serde_json::to_string(&report)?)),
        ("physics", hash(&save)),
    ];
    facts.extend(rest.into_iter().map(|(what, hash)| (what, format!("{:016x}", hash.finish()))));
    if let Some(recording) = steered(load(path)?, steps.min(STEERED))? {
        facts.push(("steered", recording.fingerprint().unwrap_or_default().to_owned()));
        std::fs::write(kept.with_extension("recording"), recording.to_ron()?)?;
    }
    Ok(facts)
}

fn whole(kept: &Path) -> Option<String> {
    std::fs::read_to_string(kept.with_extension("whole")).ok()
}

fn again(path: &Path, kept: &Path) -> Result<Facts, Failure> {
    let mut sim = load(path)?;
    let shape = |id| -> Option<Shape> {
        let object = &sim.scenario().objects[sim.bodies().iter().position(|body| *body == id)?];
        match &object.body.shape {
            Shape::FromModel => sim.model(&object.name)?.colliders.clone(),
            shape => Some(shape.clone()),
        }
    };
    use eng_physics::PhysicsApi;
    let mut facts = match (World::load(&std::fs::read_to_string(kept.with_extension("save"))?, &shape), whole(kept)) {
        (Ok(Loaded { mut world, exact }), _) => {
            (0..AFTER_LOADING).try_for_each(|_| world.step())?;
            vec![("exact", exact.to_string()), ("goes on", hash(&world.save()?))]
        }
        // What broke has other shapes than the scenario gives it. Only the save of the whole run knows them.
        (Err(PhysicsError::GroundChanged(_)), Some(save)) => {
            let Resumed { mut sim, exact } = Sim::resume(path, &save)?;
            (0..AFTER_LOADING).try_for_each(|_| sim.step())?;
            vec![("exact", exact.to_string()), ("goes on", hash(&sim.physics().save()?))]
        }
        (Err(error), _) => return Err(error.into()),
    };
    let recording = kept.with_extension("recording");
    if recording.is_file() {
        // Without its fingerprint, for another end isn't the same as not playing. `cargo xtask same` compares them.
        let mut recording = Recording::from_ron(&std::fs::read_to_string(recording)?)?;
        recording.set_fingerprint(None);
        let (report, _) = replay(&mut sim, &recording)?;
        facts.push(("replay", report.fingerprint));
    }
    Ok(facts)
}

/// The first two people walk, look around, jump, crouch and take hold of any ladder they meet.
fn steered(mut sim: Sim, steps: u64) -> Result<Option<Recording>, Failure> {
    let names: Vec<_> = sim.scenario().characters.iter().take(2).map(|c| c.name.clone()).collect();
    if names.is_empty() {
        return Ok(None);
    }
    sim.set_players(&names)?;
    let mut recording = Recording::new(DT, "steered", sim.scenario_hash(), names.clone())?;
    let mut recorder = Recorder::new(&sim);
    for step in 0..steps {
        let commands: Vec<_> = (0..names.len() as u32)
            .map(|player| {
                let now = step + 97 * u64::from(player);
                Command {
                    walk: if now % 400 < 300 { [0.25, 0.75] } else { [0.0; 2] },
                    look: Look { yaw: (now / 60) as f64 * 0.4, pitch: 0.1 },
                    jump: now % 250 == 249,
                    height: (now % 600 > 500).then_some(1.1),
                    climb: (now % 500 < 200).then_some(1.0),
                    ..Command::idle(step, PlayerId(player))
                }
            })
            .collect();
        commands.iter().try_for_each(|command| recording.record(command))?;
        sim.command(&commands)?;
        sim.step()?;
        recorder.observe(&sim)?;
    }
    recording.end(steps)?;
    recording.set_fingerprint(Some(recorder.report(&sim)?.fingerprint));
    Ok(Some(recording))
}

/// What the fingerprint of a report leaves out.
fn hash_rest(sim: &Sim, to: &mut BTreeMap<&'static str, DefaultHasher>) {
    let Frame { time, objects, characters, strides, projectiles, impacts, splashes, blown, lost, gone, .. } =
        sim.frame();
    let mut add = |what, value: &dyn Fn(&mut DefaultHasher)| value(to.entry(what).or_default());
    add("names and turns", &|to| {
        time.to_bits().hash(to);
        for named in objects.iter().chain(characters) {
            (named.name.as_str(), named.value.rotation.w.to_bits()).hash(to);
        }
    });
    add("strides", &|to| strides.iter().for_each(|s| (s.walking, s.distance.to_bits()).hash(to)));
    if !strides.is_empty() {
        add("steps", &|to| strides.iter().for_each(|s| s.steps.to_bits().hash(to)));
    }
    add("balls", &|to| {
        projectiles.iter().for_each(|ball| (ball.id, ball.radius.to_bits()).hash(to));
        // How each one starts. What it met is in the impacts and, with what it should have met, in the report.
        for shot in sim.flights().iter().filter(|shot| shot.tick + 1 == sim.tick()) {
            format!("{} {:?} {:?}", shot.from, shot.start, shot.velocity).hash(to);
        }
    });
    add("impacts", &|to| format!("{impacts:?}").hash(to));
    add("splashes", &|to| format!("{splashes:?}").hash(to));
    add("lost and gone", &|to| format!("{lost:?} {gone:?}").hash(to));
    add("smoke", &|to| {
        for Blown { time, place, direction, velocity, from, smoke } in blown {
            format!("{:?}", (time, place, direction, velocity, from.1, smoke)).hash(to);
        }
    });
    add("loose water", &|to| {
        for water in sim.flying() {
            (water.id, water.amount, water.air.to_bits(), water.landed).hash(to);
            water.place.to_array().iter().chain(&water.speed.to_array()).for_each(|x| x.to_bits().hash(to));
        }
        for object in objects {
            let Some(tank) = sim.loose(&object.name) else { continue };
            tank.check().hash(to);
            format!("{:?} {:?}", sim.came(&object.name), sim.rises(&object.name)).hash(to);
        }
    });
}

fn hash(text: &str) -> String {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
