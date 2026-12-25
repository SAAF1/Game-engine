//! A walk over the hills and into the house, from the scene's own files, with no sea, water or hull anywhere.

use eng_core::*;
use eng_physics::PhysicsApi;
use eng_sim::*;
use land::*;

fn load() -> Sim {
    let sim = Sim::load(&folder().join("land.scenario.ron")).unwrap();
    assert!(sim.sea().is_none());
    sim
}

#[test]
fn someone_walks_over_the_hills_into_the_house() {
    let mut sim = load();
    let walker = sim.characters()[0];
    let (mut airborne, mut low, mut high, mut through_the_door) = (0, f64::MAX, f64::MIN, false);
    let steps = (sim.scenario().duration / DT).round() as u32;
    for step in 0..steps {
        sim.step().unwrap();
        let person = sim.physics().character(walker).unwrap();
        let p = person.position;
        // They start 2 cm up.
        airborne += u32::from(step > 10 && !person.grounded);
        (low, high) = (low.min(p.y), high.max(p.y));
        if (p.z - HOUSE.z).abs() < 0.1 {
            through_the_door = true;
            assert!(p.x.abs() < DOOR.0 - 0.25, "scrapes along the door post at {p}");
        }
    }
    let end = sim.physics().character(walker).unwrap().position;
    let goal = PATH[PATH.len() - 1];
    println!("{:.2} m from lowest to highest, {airborne} steps in the air, ends at {end:.2}", high - low);
    assert!(high - low > 1.5, "the hills are flat");
    assert_eq!(airborne, 0, "steps in the air");
    assert!(through_the_door && (end - DVec3::new(goal.0, FLOOR, goal.1)).length() < 0.4, "not in the corner: {end}");
}

#[test]
fn walls_keep_people_out() {
    for (from, to) in
        [((2.0, -9.0), (2.0, 0.0)), ((-9.0, 1.0), (0.0, 0.0)), ((9.0, -1.0), (0.0, 0.0)), ((-2.0, 9.0), (-2.0, 0.0))]
    {
        let mut world = eng_physics::World::new();
        let sim = load();
        let body = &sim.scenario().objects[0].body;
        let shape = sim.model("land").unwrap().colliders.clone().unwrap();
        world.add_body(&eng_physics::BodyDesc { shape, ..body.clone() }).unwrap();
        let position = DVec3::new(from.0, ground().height(from.0, from.1).unwrap() + 0.05, from.1);
        let id = world
            .add_character(&eng_physics::CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position })
            .unwrap();
        let walk = DVec3::new(to.0 - from.0, 0.0, to.1 - from.1).normalize() * SPEED;
        world.set_character_input(id, eng_physics::CharacterInput { walk, ..Default::default() }).unwrap();
        for _ in 0..900 {
            world.step().unwrap();
            let p = world.character(id).unwrap().position;
            assert!(p.x.abs() > HOUSE.x || p.z.abs() > HOUSE.z, "went through a wall at {p}");
        }
    }
}
