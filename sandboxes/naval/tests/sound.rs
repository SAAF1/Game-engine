//! What someone on deck hears fits what the ship and the sea do, measured from the recorded sound. Each sound is heard
//! alone, as loud as the scene's own files make it, so every test fails when its sound can't be heard.

use eng_audio::*;
use eng_core::*;
use eng_ocean::{GerstnerOcean, WaterSample, WaterSurface};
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
    // 15 dB by the bank's 2.5th power of the speed, and some more or less as the waves lift her.
    assert!((8.0..24.0).contains(&(fast - slow)));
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
    let feet = hear(&folder(), &["step on wood"], false);
    let rest = hear(&folder(), &["bow wave", "wash", "slap", "rigging", "open sea"], true);
    let begins = |i: &usize| feet.levels[*i] > AUDIBLE && feet.levels[*i] > feet.levels[*i - 1] + 6.0;
    let steps: Vec<usize> = (60..feet.levels.len()).filter(begins).collect();
    let loud = steps.iter().filter(|i| feet.levels[**i..**i + 3].iter().any(|v| *v > rest.levels[**i])).count();
    println!("{loud} of {} footsteps are louder than everything else", steps.len());
    assert!(steps.len() > 10 && loud * 3 > steps.len() * 2);
}

/// Not a steady hiss: it comes and goes with the waves.
#[test]
fn the_water_rises_and_falls_with_the_waves() {
    for name in ["wash", "open sea"] {
        let heard = hear(&folder(), &[name], false);
        // While she drifts slowly, so that her own speed doesn't change it.
        let each: Vec<f64> = (12..25).map(|second| heard.between(second.into(), f64::from(second) + 1.0)).collect();
        let (low, high) = each.iter().fold((0.0f64, -200.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        println!("{name}: {low:.1} to {high:.1} dB from second to second");
        assert!(high - low > 4.0);
    }
}

/// The sea is around whoever hears it, also far from the ship.
#[test]
fn the_open_sea_is_as_loud_far_from_the_ship() {
    let raft = "characters: [";
    let far = changed(
        "far",
        "sail.scenario.ron",
        raft,
        "characters: [\n(name: \"castaway\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (200.0, 3.0, 0.0))),",
    );
    // Before they have fallen far.
    let [near, away] = [&folder(), &far].map(|scene| hear(scene, &["open sea"], false).between(0.2, 0.7));
    std::fs::remove_dir_all(far).unwrap();
    println!("{near:.1} dB on deck, {away:.1} dB 200 m away");
    assert!((near - away).abs() < 5.0);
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

/// Water that comes at a side slaps it, water that leaves doesn't, and faster water slaps harder.
#[test]
fn slaps_follow_the_water_at_her_sides() {
    let mut voyage = Voyage::load(&folder()).unwrap();
    let water = GerstnerOcean::new(voyage.sim.sea().unwrap().clone()).unwrap();
    let (mut slaps, mut strengths) = (0, Vec::new());
    for _ in 0..voyage.steps() {
        for event in voyage.step(&water, DQuat::IDENTITY).unwrap() {
            let Kind::Named { sound, strength } = &event.kind else { continue };
            if sound != "slap" {
                continue;
            }
            slaps += 1;
            strengths.push(*strength);
            // From the middle of the ship to the place it is outward.
            let hull = voyage.sim.physics().body(voyage.sim.bodies()[0]).unwrap();
            let time = voyage.sim.frame().time;
            let (x, z) = (event.position.x, event.position.z);
            let out = (event.position - hull.pose.position).with_y(0.0);
            let across = hull.pose.rotation * DVec3::X;
            let out = across * across.dot(out).signum();
            let comes =
                (hull.motion.at(event.position, hull.center_of_mass) - water.sample(x, z, time).velocity).dot(out);
            // Her bow leans forward as well, so there this isn't the whole of it.
            let amidships = hull.pose.point_to_local(event.position).z > -10.0;
            assert!(!amidships || comes > 0.15, "the water comes at {comes:.2} m/s");
            assert!((1.0..20.0).contains(strength));
        }
    }
    let (low, high) = strengths.iter().fold((99.0f64, 0.0f64), |(l, h), s| (l.min(*s), h.max(*s)));
    println!("{slaps} slaps from {low:.2} to {high:.2}");
    assert!(slaps >= 4);
}

/// The speeds that drive her sounds are those between her and what rushes past.
#[test]
fn only_what_rushes_past_her_counts() {
    // The same water and wind with her standing, against her way through them.
    let still = changed("still", "sail.scenario.ron", "linear: (0.0, 0.0, -7.0)", "linear: (0.0, 0.0, 0.0)");
    let [under_way, standing] = [&folder(), &still]
        .map(|scene| ["bow wave", "rigging"].map(|name| hear(scene, &[name], false).between(0.3, 2.0)));
    std::fs::remove_dir_all(still).unwrap();
    println!("under way {under_way:.1?} dB, standing {standing:.1?} dB");
    assert!(under_way[0] > standing[0] + 15.0);
    // The wind comes from ahead on one side, so her own way makes it stronger or weaker.
    assert!((under_way[1] - standing[1]).abs() > 3.0);
}

/// Flat water that streams.
struct Stream(DVec3);

impl WaterSurface for Stream {
    fn sample(&self, _: f64, _: f64, _: f64) -> WaterSample {
        WaterSample { height: 0.0, normal: DVec3::Y, velocity: self.0 }
    }
}

/// Water that goes along with her makes no bow wave.
#[test]
fn a_current_counts_as_much_as_her_own_way() {
    let hear = |stream: f64| {
        let mut bank = Bank::load(&folder().join("sail.sounds.ron")).unwrap();
        bank.sounds.values_mut().for_each(|sound| sound.loudness_db = -80.0);
        bank.weather.wind_db = -100.0;
        for (_, flow) in bank.flows.iter_mut().filter(|(name, _)| *name != "bow wave") {
            (flow.loudness_db, flow.most_db) = (-80.0, 0.0);
        }
        let mut voyage = Voyage::with(&folder(), bank).unwrap();
        for _ in 0..60 {
            voyage.step(&Stream(DVec3::Z * stream), DQuat::IDENTITY).unwrap();
        }
        let sound = &voyage.player.recording()[48_000..];
        10.0 * (sound.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sound.len() as f64).log10()
    };
    // She makes about 6 m/s.
    let [along, slower, none] = [-6.5, -3.0, 0.0].map(hear);
    println!("{along:.1} dB with her, {slower:.1} dB half as fast, {none:.1} dB in still water");
    assert!(along < slower - 15.0 && slower < none - 8.0);
}
