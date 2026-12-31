//! What the tests of orders share.
#![allow(dead_code, reason = "not every test needs all of it")]

use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

pub fn scenario(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name)
}

/// The field of `land.scenario.ron`, 120 m wide with its top at 0. Its walker has nothing to do.
pub fn field() -> Sim {
    sim("field", |_| {})
}

pub fn sim(name: &str, change: impl Fn(&mut Scenario)) -> Sim {
    sim_at(name, change).0
}

/// With its scenario file.
pub fn sim_at(name: &str, change: impl Fn(&mut Scenario)) -> (Sim, PathBuf) {
    let mut scene = Scenario::load(&scenario("land.scenario.ron")).unwrap();
    scene.events.clear();
    change(&mut scene);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("orders-{name}.scenario.ron"));
    // Tests run side by side, so each needs a name of its own, but any may write the field.
    let own = path.with_extension(format!("{}-{:?}", std::process::id(), std::thread::current().id()));
    std::fs::write(&own, ron::to_string(&scene).unwrap()).unwrap();
    std::fs::rename(&own, &path).unwrap();
    (Sim::load(&path).unwrap(), path)
}

pub fn thing(sim: &Sim, name: &str, position: DVec3) -> Object {
    let mut object = Object { name: name.into(), ..sim.scenario().objects[1].clone() };
    object.body.pose.position = position;
    object
}

pub fn person(sim: &Sim, name: &str, position: DVec3) -> Person {
    let person = sim.scenario().characters[0].clone();
    Person { name: name.into(), value: CharacterDesc { position, ..person.value }, ..person }
}

pub fn add(sim: &Sim, object: Object) -> Event {
    Event::Add { at: sim.time(), object: object.into(), joints: vec![] }
}

pub fn add_person(sim: &Sim, person: Person) -> Event {
    Event::AddPerson { at: sim.time(), person: person.into() }
}

pub fn vanish(sim: &Sim, name: &str) -> Event {
    Event::Vanish { at: sim.time(), object: name.into(), drop: false }
}

pub fn launch(sim: &Sim, from: &str, offset: DVec3, speed: f64) -> Event {
    let (at, from, direction) = (sim.time(), from.into(), DVec3::NEG_Y);
    Event::Launch { at, from, offset, direction, speed, radius: 0.1, mass: 5.0 }
}

/// Orders all of it for the coming step, takes it, and returns the answers.
pub fn order(sim: &mut Sim, events: Vec<Event>) -> Vec<Answer> {
    events.into_iter().for_each(|event| sim.order(event).unwrap());
    sim.step().unwrap();
    sim.answers().to_vec()
}

pub fn steps(sim: &mut Sim, count: usize) {
    (0..count).for_each(|_| sim.step().unwrap());
}

pub fn names(sim: &Sim) -> Vec<&str> {
    sim.frame().objects.iter().map(|object| &*object.name).collect()
}
