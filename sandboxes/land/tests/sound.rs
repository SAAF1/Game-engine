//! What the walker hears fits what happens, measured from the recorded sound. Each kind of sound is heard alone, as
//! loud as the scene's own files make it, so every test here fails when its sound can't be heard.

use eng_audio::*;
use eng_core::*;
use eng_physics::{BodyId, Contact, PhysicsApi};
use eng_sim::SimApi;
use land::*;

/// The softest sound that counts as one, as the average level of a simulation step.
const AUDIBLE: f64 = 3e-4;

/// What happens in one step: what the walker stands on and how far they walk, and the blows that begin, each with the
/// steps its sound takes to the walker.
struct Step {
    on: Option<BodyId>,
    way: f64,
    hits: Vec<(BodyId, BodyId, f64, usize)>,
}

/// Sound goes 343 m in a second. Nearer than 2 m it comes at once.
fn late(distance: f64) -> usize {
    if distance < 2.0 { 0 } else { (distance / (343.0 * DT)).ceil() as usize }
}

/// The level of each step of the scene with only these sounds and maybe the wind, and what happened.
fn hear(names: &[&str], wind: bool) -> (Vec<f64>, Vec<Step>, Play) {
    let mut sounds = Sounds::load(&folder()).unwrap();
    let bank = &mut sounds.bank;
    for (name, sound) in &mut bank.sounds {
        if !names.contains(&name.as_str()) {
            sound.loudness_db = -80.0;
        }
    }
    if !wind {
        bank.weather.wind_db = -100.0;
    }
    let mut play = Play::with(&folder(), sounds).unwrap();
    let mut happened = Vec::new();
    let mut last = None;
    for _ in 0..play.steps() {
        play.step(DQuat::IDENTITY).unwrap();
        let world = play.sim.physics();
        let me = world.character(play.sim.characters()[0]).unwrap();
        let way = last.map_or(DVec3::ZERO, |last| me.position - last);
        last = Some(me.position);
        let ears = me.position + DVec3::Y * 0.94 * me.height;
        let hit = |c: &Contact| (c.a, c.b, c.impulse, late(c.point.distance(ears)));
        let hits = world.contacts().iter().filter(|c| c.started).map(hit).collect();
        happened.push(Step { on: me.ground, way: way.x.hypot(way.z), hits });
    }
    assert_eq!(play.player().dropped(), 0);
    let level = |s: &[f32]| (s.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / s.len() as f64).sqrt();
    (play.player().recording().chunks(1600).map(level).collect(), happened, play)
}

fn called(play: &Play, name: &str) -> BodyId {
    play.sim.bodies()[play.sim.scenario().objects.iter().position(|o| o.name == name).unwrap()]
}

/// The steps in which a sound begins.
fn beginnings(levels: &[f64]) -> Vec<usize> {
    let begins = |i: usize| levels[i] > AUDIBLE && (i == 0 || levels[i] > 2.0 * levels[i - 1]);
    (0..levels.len()).filter(|i| begins(*i) && !(*i > 0 && begins(*i - 1))).collect()
}

#[test]
fn each_ground_has_its_own_footsteps() {
    for (ground, sound) in [("hills", "step on grass"), ("doorstep", "step on stone"), ("floor", "step on wood")] {
        let (levels, happened, play) = hear(&[sound], false);
        let body = called(&play, ground);
        let feet = beginnings(&levels);
        let walked: f64 = happened.iter().filter(|s| s.on == Some(body)).map(|s| s.way).sum();
        println!("{sound}: {} times in {walked:.1} m", feet.len());
        assert!(!feet.is_empty(), "nobody hears a {sound}");
        // Real people make one to two footsteps per metre.
        assert!((feet.len() as f64 - walked / 0.75).abs() <= 1.5, "{sound}: {} in {walked:.1} m", feet.len());
        assert!(feet.iter().all(|i| happened[*i].on == Some(body)), "a {sound} away from the {ground}");
    }
}

#[test]
fn things_that_fall_are_heard_when_they_land() {
    let impacts = ["wood-on-wood", "wood-on-stone", "stone-on-stone", "thud"];
    let (levels, happened, play) = hear(&impacts, false);
    let heard = beginnings(&levels);
    println!("heard at {:?} s", heard.iter().map(|i| (*i as f64 * DT * 100.0).round() / 100.0).collect::<Vec<_>>());
    for name in ["falling crate", "rock", "crate on the hill"] {
        let thing = called(&play, name);
        let hard = |s: &Step| s.hits.iter().position(|(a, b, blow, _)| [*a, *b].contains(&thing) && *blow > 20.0);
        let blow = |(step, s): (usize, &Step)| Some((step, s.hits[hard(s)?].3));
        let (lands, late) = happened.iter().enumerate().find_map(blow).expect("it falls");
        println!("the {name} lands in step {lands} and is heard {late} later");
        let due = lands + late;
        assert!(heard.iter().any(|i| i.abs_diff(due) <= 1), "nobody hears the {name} land in step {due}");
    }
    // Nothing sounds without a blow, and that no sooner and at most a step later than sound takes.
    for i in &heard {
        let begins = |(step, s): (usize, &Step)| {
            s.hits.iter().any(|(_, _, blow, late)| *blow > 1.0 && [step + late, step + late + 1].contains(i))
        };
        assert!(happened.iter().enumerate().any(begins), "a sound from nowhere, step {i}");
    }
    let (rock, _, _) = hear(&["stone-on-stone"], false);
    assert!(!beginnings(&rock).is_empty(), "the rock and the slab don't sound like stone");
}

#[test]
fn the_wind_is_heard_outside_and_hardly_in_the_house() {
    let (levels, happened, play) = hear(&[], true);
    let average = |levels: &[f64]| levels.iter().sum::<f64>() / levels.len() as f64;
    let ended = happened.last().unwrap();
    assert!(ended.on == Some(called(&play, "floor")) && ended.way < 1e-3, "the walk doesn't end in the house");
    let hills = called(&play, "hills");
    let way_there = happened.iter().position(|step| step.on.is_some_and(|on| on != hills)).unwrap();
    let (outside, inside) = (average(&levels[..way_there]), average(&levels[levels.len() - 60..]));
    println!("wind {outside:.4} outside, {inside:.5} in the house");
    assert!(outside > 2.0 * AUDIBLE && inside < outside / 2.0);
}

#[test]
fn wrong_names_are_found_while_loading() {
    let copy = std::env::temp_dir().join(format!("land-{}", std::process::id()));
    let change = |file: &str, from: &str, to: &str| {
        std::fs::create_dir_all(&copy).unwrap();
        for entry in std::fs::read_dir(folder()).unwrap() {
            let path = entry.unwrap().path();
            std::fs::copy(&path, copy.join(path.file_name().unwrap())).unwrap();
        }
        let text = std::fs::read_to_string(copy.join(file)).unwrap();
        assert!(text.contains(from), "{file} has no {from}");
        std::fs::write(copy.join(file), text.replacen(from, to, 1)).unwrap();
        let problem = Play::load(&copy).err().map(|e| e.to_string());
        std::fs::remove_dir_all(&copy).unwrap();
        problem.unwrap_or_default()
    };
    for (file, from, to, says) in [
        ("land.sounds.ron", "\"wood\": \"step on wood\"", "\"wood\": \"step on wod\"", "`step on wod`"),
        ("land.surfaces.ron", ": \"grass\"", ": \"gras\"", "`gras`"),
        ("land.surfaces.ron", "\"rock\"", "\"rok\"", "`rock`"),
        ("land.surfaces.ron", "{", "{ \"tree\": \"wood\",", "`tree`"),
    ] {
        let problem = change(file, from, to);
        assert!(problem.contains(says), "{file} with {to}: {problem}");
    }
}
