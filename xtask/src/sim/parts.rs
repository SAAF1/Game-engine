//! `cargo xtask sim --parts`: where the time of a step goes, in four fixed scenes. See `docs/specs/BATTLE-SPEED.md`.

#[cfg(test)]
mod tests;

use crate::{Outcome, cargo, run as start};
use eng_core::{DT, Vec3};
use eng_ocean::pieces::Put;
use eng_physics::{CharacterInput, PhysicsApi};
use eng_sim::bigger::Bigger;
use eng_sim::{Event, Part, Scenario, Sim, SimApi};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 25 seconds, of which the last five are timed: whoever can has come to rest by then.
const STEPS: u64 = 1500;
const FROM: u64 = 1200;
/// The parts may miss the step by this share of it.
const MISSES: f64 = 0.05;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const BATTLE: &str = "scenarios/battle_four_ships.scenario.ron";
/// The newest ship that is in the repository. What she looks like isn't.
const SHIP: &str = "tools/mac-speed-test/newer/detailed_ship/detailed_ship.model.ron";
/// A `.glb` file with nothing in it, as the simulation reads none, but larger ships need one.
const NOTHING: &[u8] = b"glTF\x02\0\0\0\x18\0\0\0\x04\0\0\0JSON{}  ";
/// As large as a ship of the line.
const STRETCH: f64 = 1.78;
const PEOPLE_EACH: usize = 800;
/// Pieces of water poured into each ship.
const POURED: u32 = 16_900;
/// How fast people walk who have to stay awake, m/s. In 25 seconds nobody gets far.
const STROLL: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// Four large ships in a storm with 800 people on each. Nearly all of them rest.
    Battle,
    /// The same, and everybody walks slowly.
    Awake,
    /// The four ships with nobody aboard and much water in them.
    Flooded,
    /// 1,000 people walk past a wall of blocks that is pushed over. No sea.
    Land,
}

impl Scene {
    pub const ALL: [Self; 4] = [Self::Battle, Self::Awake, Self::Flooded, Self::Land];

    fn name(self) -> &'static str {
        match self {
            Self::Battle => "the battle",
            Self::Awake => "the battle, everyone awake",
            Self::Flooded => "four flooded ships",
            Self::Land => "on land, beside a wall that falls",
        }
    }

    /// Writes the scene's files into `folder` and loads them.
    pub fn load(self, folder: &Path) -> Result<Sim, String> {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let file = folder.join("scene.scenario.ron");
        if self == Self::Land {
            write(&file, land())?;
            return load(&file);
        }
        let root = Path::new(ROOT);
        let ship = folder.join("ship/detailed_ship");
        std::fs::create_dir_all(folder.join("ship")).map_err(|e| e.to_string())?;
        std::fs::copy(root.join(SHIP), ship.with_extension("model.ron")).map_err(|e| format!("{SHIP}: {e}"))?;
        write(&ship.with_extension("glb"), NOTHING)?;
        let mut battle = Scenario::load(&root.join(BATTLE)).map_err(|e| e.to_string())?;
        battle.sea = battle.sea.map(|sea| root.join("scenarios").join(sea));
        for object in battle.objects.iter_mut().filter(|object| object.push.is_some()) {
            object.model = Some(ship.display().to_string());
        }
        // Only pictures need these, and they aren't in the repository.
        battle.characters.iter_mut().for_each(|person| person.model = None);
        let mut people_each = PEOPLE_EACH;
        if self == Self::Flooded {
            battle.characters.clear();
            battle.events.clear();
            people_each = 0;
        }
        save(&file, &battle)?;
        let file = Bigger { own_models: true, stretch: STRETCH, people_each }.write(&file)?;
        if self == Self::Awake {
            let mut battle = Scenario::load(&file).map_err(|e| e.to_string())?;
            let input = CharacterInput { walk: eng_core::DVec3::X * STROLL, ..CharacterInput::default() };
            let walk = |character: &String| Event::Walk { at: 0.0, character: character.clone(), input };
            battle.events = battle.characters.iter().map(|person| walk(&person.name)).collect();
            save(&file, &battle)?;
        }
        let mut sim = load(&file)?;
        if self == Self::Flooded {
            battle.objects.iter().try_for_each(|ship| flood(&mut sim, &ship.name))?;
        }
        Ok(sim)
    }
}

fn load(file: &Path) -> Result<Sim, String> {
    Sim::load(file).map_err(|e| e.to_string())
}

fn write(file: &Path, what: impl AsRef<[u8]>) -> Outcome {
    std::fs::write(file, what).map_err(|e| format!("{}: {e}", file.display()))
}

fn save(file: &Path, scene: &Scenario) -> Outcome {
    write(file, ron::to_string(scene).map_err(|e| e.to_string())?)
}

/// Pours water into the hold until all of it is there.
fn flood(sim: &mut Sim, ship: &str) -> Outcome {
    let piece = sim.loose(ship).ok_or_else(|| format!("`{ship}` can't hold water"))?.settings().piece;
    let mut missing = POURED * piece;
    let by = STRETCH as f32;
    while missing > 0 {
        let (place, half) = (Vec3::new(0.0, 0.0, 0.0) * by, Vec3::new(1.5, 1.0, 6.0) * by);
        match sim.pour(ship, &Put { place, half, speed: Vec3::ZERO, amount: missing, air: 0.0, over: 0.0 }) {
            0 => return Err(format!("no room for {missing} ml more in `{ship}`")),
            came => missing -= came,
        }
    }
    Ok(())
}

/// A wall of 48 blocks, a plate behind it that tips over at 20 seconds and takes it along, and people who walk past in
/// ten rows.
fn land() -> String {
    let mut text = "#![enable(implicit_some)]\n// Made by xtask/src/sim/parts.rs.\n(\n    seed: 1,\n    duration: 60.0,\n    objects: [\n".to_owned();
    let mut add = |name: &str, kind: &str, layer: &str, half: [f64; 3], at: [f64; 3], mass: f64| {
        let ([a, b, c], [x, y, z]) = (half, at);
        let _ = writeln!(
            text,
            "        (name: \"{name}\", body: (kind: {kind}, layer: {layer}, shape: Box(half: ({a}, {b}, {c})), pose: \
             (position: ({x}, {y}, {z}), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: \
             (0.0, 0.0, 0.0)), mass: {mass:?}, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: \
             false), float: None, model: None),"
        );
    };
    add("ground", "Static", "World", [100.0, 1.0, 100.0], [0.0, -1.0, 0.0], 1.0);
    add("plate", "Kinematic", "World", [0.1, 1.5, 4.5], [-0.3, 1.55, 0.0], 1.0);
    for row in 0..6 {
        for i in 0..8 {
            let at = [0.0, 0.25 + 0.5 * f64::from(row), f64::from(i) - 3.5];
            add(&format!("wall {}", row * 8 + i + 1), "Dynamic", "Prop", [0.15, 0.25, 0.5], at, 300.0);
        }
    }
    text += "    ],\n    characters: [\n";
    let names: Vec<_> = (1..=1000).map(|n| format!("walker {n}")).collect();
    for (n, name) in names.iter().enumerate() {
        let (x, z) = (4.5 + (n % 10) as f64, (n / 10) as f64 - 62.0);
        let _ = writeln!(
            text,
            "        (name: \"{name}\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: ({x:?}, 0.05, {z:?}))),"
        );
    }
    text += "    ],\n    events: [\n";
    for name in &names {
        let _ = writeln!(
            text,
            "        Walk(at: 0.0, character: \"{name}\", input: (walk: (0.0, 0.0, 1.0), jump: false)),"
        );
    }
    text += "        Turn(at: 20.0, objects: [\"plate\"], about: (-0.2, 0.0, 0.0), axis: (0.0, 0.0, 1.0), degrees: -60.0, \
             takes: 1.5),\n    ],\n    cameras: [],\n    shots: [],\n)\n";
    text
}

/// Means for each step that was timed.
#[derive(Clone, Debug)]
pub struct Measured {
    /// From outside, around the whole step.
    pub step_ms: f64,
    /// Empty without the stopwatch, and `asked` is 0.
    pub parts: Vec<(Part, f64)>,
    pub people: usize,
    /// How many of them don't rest.
    pub awake: f64,
    /// Pieces of loose water, by what holds them.
    pub pieces: Vec<(String, f64)>,
    /// Questions to the sea.
    pub asked: f64,
    /// Of how everything is at the end.
    pub fingerprint: u64,
}

impl Measured {
    /// By what share of the step its parts miss it.
    fn misses(&self) -> f64 {
        (self.parts.iter().map(|(_, ms)| ms).sum::<f64>() - self.step_ms).abs() / self.step_ms
    }
}

/// Plays `steps` steps and takes the mean of those from number `from` on. Without `watch` no part is timed.
pub fn measure(sim: &mut Sim, steps: u64, from: u64, watch: bool) -> Result<Measured, String> {
    if from >= steps {
        return Err(format!("nothing to time from step {from} on, with {steps} steps"));
    }
    if watch {
        sim.time_parts();
    }
    let ms = |time: Duration| time.as_secs_f64() * 1000.0 / (steps - from) as f64;
    let each = 1.0 / (steps - from) as f64;
    let names = sim.scenario().objects.iter().map(|object| object.name.clone());
    let pieces = names.filter(|name| sim.loose(name).is_some()).map(|name| (name, 0.0)).collect();
    let people = sim.characters().len();
    let (step_ms, parts) = (0.0, Vec::new());
    let mut sum = Measured { step_ms, parts, people, awake: 0.0, pieces, asked: 0.0, fingerprint: 0 };
    if watch {
        sum.parts = Part::ALL.map(|part| (part, 0.0)).to_vec();
    }
    for step in 0..steps {
        let started = Instant::now();
        sim.step().map_err(|e| e.to_string())?;
        let took = started.elapsed();
        if step < from {
            continue;
        }
        sum.step_ms += ms(took);
        if let Some(parts) = sim.parts() {
            sum.parts.iter_mut().for_each(|(part, sum)| *sum += ms(parts.took(*part)));
            sum.asked += parts.asked as f64 * each;
        }
        let awake = sim.characters().iter().filter(|who| sim.physics().character(**who).is_ok_and(|who| !who.resting));
        sum.awake += awake.count() as f64 * each;
        for (name, sum) in &mut sum.pieces {
            *sum += sim.loose(name).map_or(0, |tank| tank.pieces().len()) as f64 * each;
        }
    }
    sum.fingerprint = sim.fingerprint().map_err(|e| e.to_string())?;
    Ok(sum)
}

fn says(part: Part) -> &'static str {
    match part {
        Part::Orders => "orders, pushes and expected hits",
        Part::Hulls => "sea pushing on the hulls",
        Part::Look => "physics: people looking around",
        Part::Solid => "physics: solid things (Jolt)",
        Part::People => "physics: people moving",
        Part::Loose => "loose water",
        Part::Frame => "facings and the list for the picture",
        Part::Splashes => "who falls into the sea or stands in it",
    }
}

fn report(name: &str, measured: &Measured) -> String {
    let Measured { step_ms, parts, people, awake, pieces, asked, fingerprint } = measured;
    let mut text = format!("{name}\n");
    for (part, ms) in parts {
        let _ = writeln!(text, "  {:<40}{ms:>8.2} ms", says(*part));
    }
    let _ = writeln!(text, "  {:<40}{step_ms:>8.2} ms, missed by {:.1} %", "whole step", 100.0 * measured.misses());
    let _ = writeln!(text, "  awake: {awake:.0} of {people} people");
    let of: Vec<_> = pieces.iter().map(|(name, count)| format!("{name} {count:.0}")).collect();
    let all = pieces.iter().fold(0.0, |all, (_, count)| all + count);
    let of = if of.is_empty() { String::new() } else { format!(" ({})", of.join(", ")) };
    let _ = writeln!(text, "  pieces of water: {all:.0}{of}");
    let _ = writeln!(text, "  questions to the sea: {asked:.0}");
    let _ = writeln!(text, "  fingerprint: {fingerprint:016x}");
    text
}

/// Of the four scenes, or of this one.
pub fn run(scenario: Option<PathBuf>) -> Outcome {
    let scenario = scenario.map(std::path::absolute).transpose().map_err(|e| e.to_string())?;
    if cfg!(debug_assertions) {
        println!("building with optimisation, for times mean nothing without it");
        let mut command = cargo(&["run", "--quiet", "--release", "--package", "xtask", "--", "sim", "--parts"]);
        return start(command.args(scenario));
    }
    // With the name of a folder of its own, because a scene is played twice at once: one would read what the other is still
    // writing.
    type Load = Box<dyn Fn(&str) -> Result<Sim, String> + Send + Sync>;
    // Not `out/parts`: `cargo xtask check --joined` reads all that lies there.
    let out = Path::new(ROOT).join("out/step-parts");
    let scenes: Vec<(String, Load)> = match scenario {
        Some(file) => vec![(file.display().to_string(), Box::new(move |_| load(&file)))],
        None => (Scene::ALL.into_iter())
            .map(|scene| {
                let folder = std::path::absolute(out.join(format!("{scene:?}"))).map_err(|e| e.to_string())?;
                Ok((scene.name().to_owned(), Box::new(move |own: &str| scene.load(&folder.join(own))) as Load))
            })
            .collect::<Result<_, String>>()?,
    };
    let count = |sim: &Sim| {
        let steps = STEPS.min((sim.scenario().duration / DT).round() as u64).max(1);
        (steps, FROM.min(steps - 1))
    };
    let played = |load: &Load| {
        let mut sim = load("timed")?;
        sim.time_parts();
        (0..count(&sim).1).try_for_each(|_| sim.step()).map_err(|e| e.to_string())?;
        Ok::<_, String>(sim)
    };
    let plain = |load: &Load| {
        let mut sim = load("plain")?;
        let (steps, from) = count(&sim);
        Ok::<_, String>(measure(&mut sim, steps, from, false)?.fingerprint)
    };
    // Nobody times these, so all at once: the way to where the timing begins, and the same runs without the stopwatch.
    let runs: Vec<_> = std::thread::scope(|scope| {
        let spawn = |(_, load)| (scope.spawn(move || played(load)), scope.spawn(move || plain(load)));
        let runs: Vec<_> = scenes.iter().map(|(name, load)| spawn((name, load))).collect();
        let stopped = "a simulation thread panicked";
        runs.into_iter().map(|(sim, plain)| (sim.join().expect(stopped), plain.join().expect(stopped))).collect()
    });
    // One after the other, or they would take the cores from each other.
    let mut ends = Vec::new();
    for ((name, _), (sim, plain)) in scenes.iter().zip(runs) {
        let mut sim = sim?;
        let (steps, from) = count(&sim);
        let measured = measure(&mut sim, steps - from, 0, true)?;
        println!("{}", report(name, &measured));
        ends.push((name, measured, plain?));
    }
    let mut problems = Vec::new();
    for (name, timed, plain) in ends {
        if plain != timed.fingerprint {
            problems.push(format!("{name}: ends with {plain:016x} without the stopwatch"));
        }
        if timed.misses() > MISSES {
            problems.push(format!("{name}: the parts miss the step by {:.1} %", 100.0 * timed.misses()));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n  "));
    }
    println!("Every scene ends the same without the stopwatch, and the parts add up to the step.");
    Ok(())
}
