//! A walk over the hills and into the house, from the scene's own files, with no sea, water or hull anywhere.
//! These tests ask what happens, not where: the numbers in the files are free to change.

use eng_core::*;
use eng_physics::*;
use eng_sim::{Sim, SimApi};
use land::*;

fn load() -> Sim {
    let sim = Sim::load(&folder().join("land.scenario.ron")).unwrap();
    assert!(sim.sea().is_none());
    sim
}

/// The top of the floor in the house, and half its size.
fn floor(sim: &Sim) -> (f64, DVec3) {
    let body = &sim.scenario().objects.iter().find(|o| o.name == "floor").unwrap().body;
    let Shape::Box { half } = body.shape else { panic!("the floor isn't a box") };
    (body.pose.position.y + f64::from(half.y), half.as_dvec3())
}

fn called(sim: &Sim, name: &str) -> BodyId {
    sim.bodies()[sim.scenario().objects.iter().position(|o| o.name == name).unwrap()]
}

#[test]
fn someone_walks_over_the_hills_into_the_house() {
    let mut sim = load();
    let [hills, doorstep, inside] = ["hills", "doorstep", "floor"].map(|name| called(&sim, name));
    let walker = sim.characters()[0];
    let (mut airborne, mut stood_on, mut low, mut high) = (0, Vec::new(), f64::MAX, f64::MIN);
    for step in 0..(sim.scenario().duration / DT).round() as u32 {
        sim.step().unwrap();
        let person = sim.physics().character(walker).unwrap();
        // They start 2 cm up and take a few steps to land.
        airborne += u32::from(step > 5 && !person.grounded);
        (low, high) = (low.min(person.position.y), high.max(person.position.y));
        if let Some(ground) = person.ground.filter(|id| stood_on.last() != Some(id)) {
            stood_on.push(ground);
        }
    }
    println!("{:.2} m from lowest to highest, {airborne} steps in the air, stood on {stood_on:?}", high - low);
    assert!(high - low > 1.5, "the hills are flat");
    assert_eq!(airborne, 0, "steps in the air");
    assert_eq!((stood_on[0], stood_on[1]), (hills, doorstep));
    assert_eq!(stood_on.last(), Some(&inside));
    // Then stands still.
    let arrived = sim.physics().character(walker).unwrap().position;
    assert!((arrived.y - floor(&sim).0).abs() < 0.03, "not on the floor: {arrived}");
    for _ in 0..600 {
        sim.step().unwrap();
    }
    let drift = sim.physics().character(walker).unwrap().position.distance(arrived);
    println!("drift in 10 s: {:.3} mm", drift * 1e3);
    assert!(drift < 0.03);
}

#[test]
fn walls_keep_people_out() {
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    // The way they walk, and how far beside the middle of the house. The door is in the middle of the front, which
    // is walked at on both sides of it.
    for (way, beside) in [
        ((1.0, 0.0), 0.0),
        ((-1.0, 0.0), 0.0),
        ((0.0, 1.0), 0.0),
        ((diagonal, diagonal), 0.0),
        ((-diagonal, diagonal), 0.0),
        ((0.0, -1.0), 2.0),
        ((0.0, -1.0), -2.0),
    ] {
        let sim = load();
        let mut world = World::new();
        for object in &sim.scenario().objects {
            let model = object.model.as_ref().and_then(|name| sim.model(name)?.colliders.clone());
            let shape = model.unwrap_or(object.body.shape.clone());
            world.add_body(&BodyDesc { shape, ..object.body.clone() }).unwrap();
        }
        // The ids are given out in order.
        let id = called(&sim, "floor");
        // The walls stand around the floor.
        let house = floor(&sim).1 + 0.25;
        let walk = DVec3::new(way.0, 0.0, way.1) * 1.5;
        let middle = world.body(id).unwrap().pose.position;
        let start = middle - walk * 8.0 + DVec3::new(walk.z, 0.0, -walk.x).normalize() * beside;
        let up = DVec3::Y * 50.0;
        let ground = world.cast_ray(start + up, start - up, &[]).unwrap().point;
        let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: ground + DVec3::Y * 0.05 };
        let id = world.add_character(&desc).unwrap();
        world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
        for _ in 0..900 {
            world.step().unwrap();
            let p = world.character(id).unwrap().position - middle;
            let out = p.x.abs() > house.x || p.z.abs() > house.z;
            assert!(out, "came in through a wall, walking {way:?}, {beside} m beside, at {p}");
        }
        let gone = world.character(id).unwrap().position - ground;
        assert!(gone.length() > 3.0, "never got to the wall: {gone}");
    }
}
