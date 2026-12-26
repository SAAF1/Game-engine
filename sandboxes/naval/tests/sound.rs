//! What someone on deck hears fits what the ship and the sea do, measured from the recorded sound. Each sound is heard
//! alone, as loud as the scene's own files make it, so every test fails when its sound can't be heard.

use eng_audio::*;
use eng_core::*;
use eng_ocean::{GerstnerOcean, WaterSurface};
use eng_physics::PhysicsApi;
use eng_sim::SimApi;
use naval::sound::*;

/// The softest sound that counts as one, as the average level of a simulation step, dB below full.
const AUDIBLE: f64 = -70.0;

struct Heard {
    /// Of each step, dB.
    levels: Vec<f64>,
    /// Her speed through the water in each step.
    speeds: Vec<f64>,
}

impl Heard {
    /// Average level between two times.
    fn between(&self, from: f64, to: f64) -> f64 {
        let part = &self.levels[(from / DT) as usize..(to / DT) as usize];
        10.0 * (part.iter().map(|db| 10f64.powf(db / 10.0)).sum::<f64>() / part.len() as f64).log10()
    }
}

/// Only these sounds and flows, and the wind past the ears if asked for.
fn hear(scene: &std::path::Path, names: &[&str], wind: bool) -> Heard {
    let mut bank = Bank::load(&scene.join("sail.sounds.ron")).unwrap();
    for (name, sound) in &mut bank.sounds {
        sound.loudness_db = if names.contains(&name.as_str()) { sound.loudness_db } else { -80.0 };
    }
    for (name, flow) in &mut bank.flows {
        flow.loudness_db = if names.contains(&name.as_str()) { flow.loudness_db } else { -80.0 };
        flow.most_db = if names.contains(&name.as_str()) { flow.most_db } else { 0.0 };
    }
    if !wind {
        bank.weather.wind_db = -100.0;
    }
    let mut voyage = Voyage::with(scene, bank).unwrap();
    let water = GerstnerOcean::new(voyage.sim.sea().unwrap().clone()).unwrap();
    let mut speeds = Vec::new();
    for _ in 0..voyage.steps() {
        voyage.step(&water, DQuat::IDENTITY).unwrap();
        let hull = voyage.sim.physics().body(voyage.sim.bodies()[0]).unwrap();
        let at = hull.pose.position;
        speeds.push((hull.motion.linear - water.sample(at.x, at.z, voyage.sim.frame().time).velocity).length());
    }
    assert_eq!(voyage.player.dropped(), 0);
    let level =
        |s: &[f32]| 10.0 * (s.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / s.len() as f64).max(1e-14).log10();
    Heard { levels: voyage.player.recording().chunks(1600).map(level).collect(), speeds }
}

/// The scene's files in a new folder, with one change.
fn changed(name: &str, file: &str, from: &str, to: &str) -> std::path::PathBuf {
    let copy = std::env::temp_dir().join(format!("naval-sound-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(folder()).unwrap() {
        let path = entry.unwrap().path();
        // The files name others in the repository.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../").replace('\\', "/");
        let text = std::fs::read_to_string(&path).unwrap().replace("../../../", &root);
        std::fs::write(copy.join(path.file_name().unwrap()), text).unwrap();
    }
    let text = std::fs::read_to_string(copy.join(file)).unwrap();
    assert!(text.contains(from), "{file} has no {from}");
    std::fs::write(copy.join(file), text.replacen(from, to, 1)).unwrap();
    copy
}

#[test]
fn the_bow_falls_quiet_as_she_slows() {
    let bow = hear(&folder(), &["bow wave"], false);
    let first = bow.speeds[60];
    let half = bow.speeds.iter().position(|speed| *speed < first / 2.0).expect("she never slows") as f64 * DT;
    let (fast, slow) = (bow.between(0.5, 1.5), bow.between(half - 0.5, half + 0.5));
    println!("{first:.1} m/s {fast:.1} dB, half of that after {half:.1} s {slow:.1} dB");
    assert!(fast > AUDIBLE + 20.0 && slow > AUDIBLE);
    // 15 dB by the bank's 2.5th power of the speed. The waves move the water, too.
    assert!((10.0..20.0).contains(&(fast - slow)));
}

#[test]
fn water_laps_along_her_sides_when_she_drifts() {
    let wash = hear(&folder(), &["wash"], false);
    let end = wash.levels.len() as f64 * DT;
    let (fast, drifting) = (wash.between(0.5, 1.5), wash.between(end - 3.0, end));
    println!("{fast:.1} dB under way, {drifting:.1} dB adrift");
    assert!(drifting > AUDIBLE && fast > drifting + 10.0);
}

#[test]
fn the_wind_is_in_the_rigging_and_over_the_sea() {
    for name in ["rigging", "open sea"] {
        let heard = hear(&folder(), &[name], false);
        let end = heard.levels.len() as f64 * DT;
        for from in 1..(end as u32 - 2) {
            let level = heard.between(from.into(), f64::from(from) + 2.0);
            assert!((AUDIBLE + 10.0..-20.0).contains(&level), "{name}: {level:.1} dB after {from} s");
        }
    }
}

#[test]
fn waves_slap_her_now_and_then() {
    let slaps = hear(&folder(), &["slap"], false);
    let begins = |i: &usize| slaps.levels[*i] > AUDIBLE && slaps.levels[*i] > slaps.levels[*i - 1] + 6.0;
    let times: Vec<_> = (1..slaps.levels.len()).filter(begins).map(|i| (i as f64 * DT * 10.0).round() / 10.0).collect();
    println!("slaps after {times:?} s");
    assert!((3..=40).contains(&times.len()));
}

#[test]
fn footsteps_are_heard_through_it_all() {
    let (feet, rest) =
        (hear(&folder(), &["step on wood"], false), hear(&folder(), &["wash", "rigging", "open sea"], true));
    let begins = |i: &usize| feet.levels[*i] > AUDIBLE && feet.levels[*i] > feet.levels[*i - 1] + 6.0;
    let steps: Vec<usize> = (60..feet.levels.len()).filter(begins).collect();
    assert!(steps.len() > 10, "{}", steps.len());
    let loud = steps.iter().filter(|i| feet.levels[**i..**i + 3].iter().any(|v| *v > rest.levels[**i])).count();
    println!("{loud} of {} footsteps are louder than everything else", steps.len());
    assert!(loud * 2 > steps.len());
}

/// Below, planks are between the ears and the water.
#[test]
fn it_is_quieter_below_deck() {
    let below = changed("below", "sail.scenario.ron", "position: (0.8, 1.75, -9.5)", "position: (0.0, -0.4, 4.0)");
    let open = changed("open", "sail.scenario.ron", "position: (0.8, 1.75, -9.5)", "position: (0.0, 1.75, 4.0)");
    for name in ["bow wave", "rigging", "open sea"] {
        let [low, high] = [&below, &open].map(|folder| hear(folder, &[name], false).between(0.5, 3.0));
        println!("{name}: {high:.1} dB on deck, {low:.1} below");
        assert!(low < high - 4.0);
    }
    for folder in [below, open] {
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn the_wind_is_the_one_that_raises_the_waves() {
    let voyage = Voyage::load(&folder()).unwrap();
    let (speed, heading_deg) = wind_of(voyage.sim.sea().unwrap());
    println!("{speed:.2} m/s towards {heading_deg:.0} degrees");
    // By hand: 4 x sqrt((0.4^2 + 0.24^2 + 0.12^2) / 2) is 1.36 m, and sqrt(1.36 x 9.81 / 0.21) is 7.98 m/s.
    assert!((speed - 7.98).abs() < 0.02 && (107.0..204.0).contains(&heading_deg));
}

#[test]
fn wrong_names_are_found_while_loading() {
    for (i, (from, to, says)) in [
        ("sound: \"wash\"", "sound: \"wasch\"", "`wasch`"),
        ("sound: \"slap\"", "sound: \"slab\"", "`slab`"),
        ("sound: \"canvas\"", "sound: \"canvass\"", "`canvass`"),
        ("sound: \"mast creak\"", "sound: \"mast creek\"", "`mast creek`"),
        ("object: \"brig\"", "object: \"brick\"", "`brick`"),
    ]
    .into_iter()
    .enumerate()
    {
        let copy = changed(&format!("names-{i}"), "ship.around.ron", from, to);
        let problem = Voyage::load(&copy).err().map(|e| e.to_string()).unwrap_or_default();
        std::fs::remove_dir_all(copy).unwrap();
        assert!(problem.contains(says), "{to}: {problem}");
    }
}

impl Heard {
    /// How many sounds there are, counted as the times it gets loud after a quarter of a second of quiet.
    fn sounds(&self) -> usize {
        let loud = |i: usize| self.levels[i] > AUDIBLE;
        (15..self.levels.len()).filter(|i| loud(*i) && (i - 15..*i).all(|before| !loud(before))).count()
    }
}

/// The more the sea moves her, the more she creaks, and canvas follows the wind that raises it.
#[test]
fn she_creaks_as_she_rolls_and_canvas_flaps_in_the_wind() {
    const SEA: &str = "m1_gentle.sea.ron";
    let calm = changed("calm", "sail.scenario.ron", SEA, "calm.sea.ron");
    let rough = changed("rough", "sail.scenario.ron", SEA, "m1.sea.ron");
    for name in ["hull creak", "mast creak", "canvas"] {
        let [still, gentle, wild] = [&calm, &folder(), &rough].map(|scene| hear(scene, &[name], false));
        // At first she still rocks from her start.
        let end = still.levels.len() as f64 * DT;
        let [a, b, c] = [&still, &gentle, &wild].map(|heard| heard.between(14.0, end));
        println!("{name}: calm {a:.0} dB, gentle {b:.0} dB and {} sounds, rough {c:.0} dB", gentle.sounds());
        assert!(a < b - 30.0, "something moves in a calm");
        assert!(b > AUDIBLE + 10.0 && gentle.sounds() >= 4, "hardly anybody hears it");
        assert!(c > b + 3.0, "a rough sea is no louder");
    }
    let heavy = changed("heavy", "ship.around.ron", "from_mps: 4.0", "from_mps: 40.0");
    assert_eq!(hear(&heavy, &["canvas"], false).sounds(), 0, "canvas this heavy hangs still");
    for folder in [calm, rough, heavy] {
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    for (i, (from, to)) in
        [("every_deg: 9.0", "every_deg: 0.0"), ("length_m: 2.5", "length_m: -1.0")].into_iter().enumerate()
    {
        let copy = changed(&format!("numbers-{i}"), "ship.around.ron", from, to);
        let problem = Voyage::load(&copy).err().map(|e| e.to_string()).unwrap_or_default();
        std::fs::remove_dir_all(copy).unwrap();
        assert!(problem.contains("above 0"), "{to}: {problem}");
    }
}
