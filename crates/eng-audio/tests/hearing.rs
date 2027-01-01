//! `Hearing` follows what comes, goes, is put away or gets another body, and keeps nothing of what has gone.
//! Written from the plan (docs/specs/SOUND-AND-CONTROLS.md, step 4) before the code.

use eng_audio::{Bank, Ears, Event, Hearing, Kind, Listener, Now, Sounds};
use eng_core::*;
use eng_env::Climate;
use eng_physics::Shape;
use eng_sim::{Answer, Event as Order, Name, NewBody, Sim, SimApi};
use std::path::Path;

const PLAIN: &str = include_str!("../banks/plain.sounds.ron");

/// A floor 120 m wide with its top at 0, a crate that lies on it and someone who stands on it. All is at rest.
const SCENE: &str = r#"#![enable(implicit_some)]
(seed: 1, duration: 600.0, events: [], cameras: [], shots: [],
    objects: [
        (name: "floor", float: None, model: None, body: (kind: Static, layer: World, mass: 0.0,
            shape: Box(half: (60.0, 1.0, 60.0)), pose: (position: (0.0, -1.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
            motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
            center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false)),
        (name: "box", float: None, model: None, body: (kind: Dynamic, layer: Prop, mass: 20.0,
            shape: Box(half: (0.4, 0.4, 0.4)), pose: (position: (10.0, 0.4, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
            motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
            center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false)),
    ],
    characters: [(name: "walker", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 0.05, 2.0)))],
)"#;

const MIDDLE: Listener = Listener { position: DVec3::new(0.0, 1.7, 5.0), rotation: DQuat::IDENTITY };
/// Average levels. Nothing at all is below the first, and whatever counts as heard is above the second.
const SILENT: f64 = 1e-6;
const HEARD: f64 = 1e-3;

fn bank() -> Bank {
    Bank::from_ron(PLAIN).unwrap()
}

/// The floor is of stone.
fn sounds(bank: Bank, others: &[(&str, &str)]) -> Sounds {
    let all = [("floor", "stone")].iter().chain(others);
    Sounds { bank, surfaces: all.map(|(name, of)| (name.to_string(), of.to_string())).collect(), weather: None }
}

fn climate(wind: f64, rain: f64) -> Climate {
    let text = format!(
        "(surface: Land(roughness_m: 0.03), timeline: [(hour: 0.0, wind_speed_10m: {wind:?}, wind_heading_deg: 60.0,
        cloud_cover: 1.0, rain_mm_h: {rain:?}, clear_visibility_m: 20000.0, temperature_c: 11.0, humidity: 0.8)])"
    );
    Climate::from_ron(&text).unwrap()
}

/// Each test has a file of its own, for they run side by side.
fn load(test: &str) -> Sim {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hearing-{test}.scenario.ron"));
    std::fs::write(&path, SCENE).unwrap();
    Sim::load(&path).unwrap()
}

fn crate_at(sim: &Sim, text: &str, position: DVec3) -> Order {
    let mut object = sim.scenario().objects[1].clone();
    (object.name, object.body.pose.position) = (text.into(), position);
    Order::Add { at: sim.time(), object: object.into(), joints: vec![] }
}

fn person_at(sim: &Sim, text: &str, position: DVec3) -> Order {
    let mut person = sim.scenario().characters[0].clone();
    (person.name, person.value.position) = (text.into(), position);
    Order::AddPerson { at: sim.time(), person: person.into() }
}

fn away(sim: &Sim, text: &str) -> Order {
    Order::Away { at: sim.time(), object: text.into(), holder: None, place: None }
}

/// 8 m up and at rest.
fn back(sim: &Sim, text: &str) -> Order {
    let place = Some(Pose { position: DVec3::new(4.0, 8.0, 0.0), ..Pose::IDENTITY });
    Order::Back { at: sim.time(), object: text.into(), place, motion: Some(Motion::default()) }
}

/// It gets smaller and heavier.
fn change(sim: &Sim, text: &str) -> Order {
    let (shape, center_of_mass, float) = (Shape::Box { half: Vec3::splat(0.3) }, None, None);
    let (lost_ladders, lost_joints, pieces) = (vec![], vec![], vec![]);
    let to = NewBody { shape, mass: 30.0, center_of_mass, float, lost_ladders, lost_joints, pieces };
    Order::Change { at: sim.time(), object: text.into(), to: to.into() }
}

fn vanish(sim: &Sim, text: &str) -> Order {
    Order::Vanish { at: sim.time(), object: text.into(), drop: false }
}

fn level(sound: &[f32]) -> f64 {
    (sound.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sound.len() as f64).sqrt()
}

fn has(hit: &[String; 2], material: &str) -> bool {
    hit.iter().any(|one| one == material)
}

struct Scene {
    sim: Sim,
    hearing: Hearing,
    /// Time goes on, but nobody listens.
    deaf: bool,
}

impl Scene {
    fn new(test: &str, sounds: Sounds) -> Self {
        let sim = load(test);
        let hearing = Hearing::record(sounds, sim.scenario()).unwrap();
        Self { sim, hearing, deaf: false }
    }

    /// Takes the step in which all this happens. Nobody has listened to it yet.
    fn order(&mut self, orders: Vec<Order>) -> Vec<Answer> {
        orders.into_iter().for_each(|order| self.sim.order(order).unwrap());
        self.sim.step().unwrap();
        let answers = self.sim.answers().to_vec();
        let done = |answer: &Answer| matches!(answer, Answer::Done | Answer::Added(_) | Answer::Changed(_));
        assert!(answers.iter().all(done), "{answers:?}");
        answers
    }

    fn listen(&mut self) -> Vec<Event> {
        if self.deaf {
            return vec![];
        }
        self.hearing.step(&Now::of(&self.sim, Ears::Place(MIDDLE))).unwrap()
    }

    /// What met in each hit of the next steps.
    fn hits(&mut self, steps: usize) -> Vec<[String; 2]> {
        let mut hits = Vec::new();
        for _ in 0..steps {
            self.sim.step().unwrap();
            for event in self.listen() {
                if let Kind::Impact { materials, .. } = event.kind {
                    hits.push(materials);
                }
            }
        }
        hits
    }

    fn add(&mut self, text: &str, position: DVec3, material: Option<&str>) {
        let answers = self.order(vec![crate_at(&self.sim, text, position)]);
        let [Answer::Added(name)] = answers[..] else { panic!("{answers:?}") };
        material.into_iter().for_each(|material| self.hearing.made_of(name, material).unwrap());
        self.listen();
    }
}

#[test]
fn what_comes_in_play_sounds_as_declared_or_else_ordinary() {
    for (material, audible, heard) in [
        (Some("metal"), "metal-on-stone", true),
        (Some("metal"), "thud", false),
        (None, "thud", true),
        (None, "metal-on-stone", false),
    ] {
        // Only one sound is loud enough to hear.
        let mut bank = bank();
        for (_, sound) in bank.sounds.iter_mut().filter(|(name, _)| *name != audible) {
            sound.loudness_db = -80.0;
        }
        let mut scene = Scene::new("declared", sounds(bank, &[]));
        scene.add("new", DVec3::new(3.0, 4.0, 2.0), material);
        let hits = scene.hits(120);
        assert!(!hits.is_empty(), "{material:?}: it never lands");
        let fits = |hit| has(hit, "stone") && has(hit, "metal") == material.is_some();
        assert!(hits.iter().all(fits), "{material:?}: {hits:?}");
        let level = level(scene.hearing.player().recording());
        assert!(if heard { level > HEARD } else { level < SILENT }, "{material:?}, only {audible}: {level}");
    }
}

#[test]
fn metal_stays_metal_with_another_body_and_after_it_was_away() {
    // `c`: it gets another body. `a`: it is put away. `b`: it is back, 8 m up. The box is the scenario's own.
    for (text, acts) in [("new", "c"), ("new", "ab"), ("new", "cab"), ("box", "ab"), ("box", "abc")] {
        for deaf in [false, true] {
            let mut scene = Scene::new("stays", sounds(bank(), &[("box", "metal")]));
            if text == "new" {
                scene.add(text, DVec3::new(4.0, 12.0, 0.0), Some("metal"));
            }
            scene.hits(5);
            scene.deaf = deaf;
            for act in acts.chars() {
                let order = match act {
                    'a' => away(&scene.sim, text),
                    'b' => back(&scene.sim, text),
                    _ => change(&scene.sim, text),
                };
                scene.order(vec![order]);
                scene.listen();
                // With the one before more than the 16 that the frame remembers.
                scene.hits(18);
            }
            scene.deaf = false;
            let hits = scene.hits(120);
            assert!(!hits.is_empty(), "{text}, {acts}, deaf: {deaf}: nobody hears it land");
            let metal = hits.iter().all(|hit| has(hit, "metal") && has(hit, "stone"));
            assert!(metal, "{text}, {acts}, deaf: {deaf}: {hits:?}");
        }
    }
}

#[test]
fn the_last_word_on_a_material_counts_at_once() {
    let mut scene = Scene::new("last-word", sounds(bank(), &[("box", "wood")]));
    scene.add("new", DVec3::new(4.0, 12.0, 0.0), Some("wood"));
    scene.add("other", DVec3::new(10.0, 12.0, 0.0), None);
    scene.hits(5);
    // `new` still falls and `other` will land on the box. All keep their bodies.
    let born = *scene.sim.frame().names.iter().find(|name| name.is_born()).unwrap();
    for name in [born, Name::made("box")] {
        scene.hearing.made_of(name, "metal").unwrap();
    }
    let hits = scene.hits(120);
    assert!(!hits.iter().any(|hit| has(hit, "wood")), "{hits:?}");
    assert!(hits.iter().any(|hit| has(hit, "metal") && has(hit, "stone")), "nobody hears it land: {hits:?}");
    assert!(hits.iter().any(|hit| has(hit, "metal") && has(hit, "")), "nobody hears the box hit: {hits:?}");
}

#[test]
fn a_name_that_no_object_has_is_refused() {
    let mut scene = Scene::new("nobody", sounds(bank(), &[]));
    let (wrong, before) = (Name::made("bxo"), scene.hearing.remembers());
    let problem = scene.hearing.made_of(wrong, "metal").expect_err("it takes a wrong name").to_string();
    assert!(problem.contains(&wrong.to_string()), "{problem}");
    assert_eq!(scene.hearing.remembers(), before);
}

#[test]
fn a_new_thing_with_an_old_name_starts_afresh() {
    for deaf in [false, true] {
        let mut scene = Scene::new("afresh", sounds(bank(), &[]));
        let place = DVec3::new(4.0, 12.0, 0.0);
        scene.add("new", place, Some("metal"));
        scene.hits(5);
        scene.deaf = deaf;
        scene.order(vec![vanish(&scene.sim, "new"), crate_at(&scene.sim, "new", place)]);
        scene.listen();
        scene.hits(20);
        scene.deaf = false;
        let hits = scene.hits(120);
        assert!(!hits.is_empty(), "deaf: {deaf}: nobody hears it land");
        assert!(!hits.iter().any(|hit| has(hit, "metal")), "deaf: {deaf}: {hits:?}");
    }
}

#[test]
fn a_thousand_that_came_and_went_leave_nothing() {
    const EACH: usize = 500;
    let mut scene = Scene::new("thousand", sounds(bank(), &[("box", "wood")]));
    scene.hits(120);
    let before = scene.hearing.remembers();
    // The second time they are put away first, and go while nobody listens.
    for deaf in [false, true] {
        let text = |i: usize| format!("new {i}");
        let place = |i: usize| DVec3::new((i % 50) as f64 - 55.0, 0.5, (i / 50) as f64 - 50.0);
        let mut come: Vec<_> = (0..EACH).map(|i| crate_at(&scene.sim, &text(i), place(i))).collect();
        come.push(person_at(&scene.sim, "guest", DVec3::new(20.0, 0.05, 20.0)));
        for answer in &scene.order(come)[..EACH] {
            let Answer::Added(name) = answer else { panic!("{answer:?}") };
            scene.hearing.made_of(*name, "metal").unwrap();
        }
        scene.listen();
        assert!(!scene.hits(20).is_empty(), "nobody hears them land");
        let now = scene.hearing.remembers();
        assert!(now >= before + EACH, "{now} entries with {EACH} more things, {before} before");
        scene.deaf = deaf;
        if deaf {
            scene.order((0..EACH).map(|i| away(&scene.sim, &text(i))).collect());
            scene.hits(5);
        }
        let all = (0..EACH).map(text).chain(["guest".into()]);
        scene.order(all.map(|text| vanish(&scene.sim, &text)).collect());
        scene.listen();
        scene.hits(20);
        scene.deaf = false;
        scene.hits(120);
        assert_eq!(scene.hearing.remembers(), before, "deaf: {deaf}");
    }
}

#[test]
fn a_wrong_name_is_an_error_that_says_it() {
    let sim = load("names");
    let problem = |surfaces| {
        let hearing = Hearing::record(sounds(bank(), surfaces), sim.scenario());
        let Err(problem) = hearing else { panic!("it takes {surfaces:?}") };
        problem.to_string()
    };
    assert!(problem(&[("tree", "wood")]).contains("tree"));
    assert!(problem(&[("box", "mettal")]).contains("mettal"));
    let mut scene = Scene::new("names", sounds(bank(), &[]));
    let answers = scene.order(vec![crate_at(&scene.sim, "new", DVec3::new(4.0, 3.0, 0.0))]);
    let [Answer::Added(new)] = answers[..] else { panic!("{answers:?}") };
    for name in [new, Name::made("box")] {
        assert!(scene.hearing.made_of(name, "mettal").unwrap_err().to_string().contains("mettal"));
    }
}

#[test]
fn a_folder_has_a_bank_and_maybe_materials_and_weather() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hearing-folder");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let write = |file: &str, text: &str| std::fs::write(folder.join(file), text).unwrap();
    assert!(Sounds::load(&folder).is_err(), "there is no bank");
    write("some.sounds.ron", PLAIN);
    let least = Sounds::load(&folder).unwrap();
    assert!(least.bank.sounds.contains_key("thud") && least.surfaces.is_empty() && least.weather.is_none());
    write("some.surfaces.ron", r#"{ "floor": "stone" }"#);
    write("some.weather.ron", &ron::to_string(&climate(12.0, 0.0)).unwrap());
    let all = Sounds::load(&folder).unwrap();
    assert_eq!(all.surfaces, sounds(bank(), &[]).surfaces);
    assert_eq!(all.weather, Some(climate(12.0, 0.0)));
}

/// How loud two seconds are in which nothing is hit. Person 0 stands, and person 1 falls from 100 m.
fn air(weather: Option<&Climate>, ears: impl Fn(&Sim) -> Ears) -> f64 {
    let mut scene = Scene::new("air", Sounds { weather: weather.cloned(), ..sounds(bank(), &[]) });
    scene.order(vec![person_at(&scene.sim, "diver", DVec3::new(20.0, 100.0, 20.0))]);
    for _ in 0..120 {
        scene.sim.step().unwrap();
        let events = scene.hearing.step(&Now::of(&scene.sim, ears(&scene.sim))).unwrap();
        assert!(events.is_empty(), "{events:?}");
    }
    level(scene.hearing.player().recording())
}

#[test]
fn only_weather_or_ones_own_way_through_the_air_is_heard_at_rest() {
    let person = |n: usize| move |sim: &Sim| Ears::Person { who: sim.characters()[n], rotation: DQuat::IDENTITY };
    // At 30 m/s.
    let flying = |sim: &Sim| Ears::Place(Listener { position: DVec3::new(30.0 * sim.time(), 1.7, 5.0), ..MIDDLE });
    for still in [None, Some(&climate(0.0, 0.0))] {
        let [stands, flies, falls] = [air(still, person(0)), air(still, flying), air(still, person(1))];
        assert!(stands < SILENT, "standing in still air: {stands}");
        assert!(flies < SILENT, "a place has no speed of its own: {flies}");
        assert!(falls > HEARD, "falling through still air: {falls}");
    }
    for (what, weather) in [("wind", climate(12.0, 0.0)), ("rain", climate(0.0, 20.0))] {
        let [stands, place] = [air(Some(&weather), person(0)), air(Some(&weather), |_| Ears::Place(MIDDLE))];
        assert!(stands > HEARD && place > HEARD, "{what}: {stands} for a person, {place} at a place");
    }
}
