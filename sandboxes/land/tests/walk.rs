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

fn called(sim: &Sim, name: &str) -> BodyId {
    sim.bodies()[sim.scenario().objects.iter().position(|o| o.name == name).unwrap()]
}

#[test]
fn someone_walks_over_the_hills_into_the_house() {
    let mut sim = load();
    let [hills, doorstep, floor] = ["hills", "doorstep", "floor"].map(|name| called(&sim, name));
    let walker = sim.characters()[0];
    let (mut airborne, mut stood_on) = (0, Vec::new());
    for step in 0..(sim.scenario().duration / DT).round() as u32 {
        sim.step().unwrap();
        let person = sim.physics().character(walker).unwrap();
        // They may start a little above the ground.
        airborne += u32::from(step > 30 && !person.grounded);
        if let Some(ground) = person.ground.filter(|id| stood_on.last() != Some(id)) {
            stood_on.push(ground);
        }
    }
    println!("{airborne} steps in the air, stood on {stood_on:?}");
    assert_eq!(airborne, 0, "steps in the air");
    assert_eq!((stood_on[0], stood_on[1]), (hills, doorstep));
    assert_eq!(stood_on.last(), Some(&floor));
}

#[test]
fn walls_keep_people_out() {
    let (sin, cos) = (std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2);
    // From the sides, the back and the corners. The door is at the front.
    for way in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (sin, cos), (-sin, cos)] {
        let sim = load();
        let mut world = World::new();
        for object in &sim.scenario().objects {
            let model = object.model.as_ref().and_then(|name| sim.model(name)?.colliders.clone());
            let shape = model.unwrap_or(object.body.shape.clone());
            world.add_body(&BodyDesc { shape, ..object.body.clone() }).unwrap();
        }
        // The ids are given out in order.
        let floor = called(&sim, "floor");
        let walk = DVec3::new(way.0, 0.0, way.1) * 1.5;
        let start = world.body(floor).unwrap().pose.position - walk * 8.0;
        let up = DVec3::Y * 50.0;
        let ground = world.cast_ray(start + up, start - up, &[]).unwrap().point;
        let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: ground + DVec3::Y * 0.05 };
        let id = world.add_character(&desc).unwrap();
        world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
        for _ in 0..900 {
            world.step().unwrap();
            assert_ne!(world.character(id).unwrap().ground, Some(floor), "came in through a wall, walking {way:?}");
        }
        let gone = world.character(id).unwrap().position - ground;
        assert!(gone.length() > 3.0, "never got to the wall: {gone}");
    }
}
