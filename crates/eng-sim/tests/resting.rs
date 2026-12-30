//! Physics doesn't know the sea, so the simulation wakes people who rest when water comes.

use eng_core::*;
use eng_ocean::{GerstnerOcean, SeaState, WaterSurface};
use eng_physics::*;
use eng_sim::*;
use std::path::Path;

#[test]
fn water_wakes_them_and_keeps_them_awake() {
    let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut scene = Scenario::load(&scenarios.join("land.scenario.ron")).unwrap();
    let base = std::env::temp_dir().join(format!("resting-{}", std::process::id()));
    let sea = base.with_extension("sea.ron");
    // Rises and falls by 1 m in 8 s, everywhere alike.
    let wave = "(amplitude: 1.0, wavelength: 99.8, heading_deg: 0.0, steepness: 0.0, phase: 0.0)";
    let text = format!("(waves: [{wave}])");
    std::fs::write(&sea, &text).unwrap();
    let ocean = GerstnerOcean::new(SeaState::from_ron(&text).unwrap()).unwrap();
    scene.sea = Some(sea.file_name().unwrap().to_str().unwrap().into());
    scene.events.clear();
    let block = scene.objects[0].clone();
    let walker = scene.characters[0].clone();
    (scene.objects, scene.characters) = (Vec::new(), Vec::new());
    // Always under water, now and then, and never.
    for (i, top) in [-1.5, 0.3, 1.5].into_iter().enumerate() {
        let x = 10.0 * i as f64;
        let mut object = block.clone();
        object.name = format!("block {i}");
        object.body.shape = Shape::Box { half: Vec3::new(1.0, 0.5, 1.0) };
        object.body.pose.position = DVec3::new(x, top - 0.5, 0.0);
        scene.objects.push(object);
        let value = CharacterDesc { position: DVec3::new(x, top, 0.0), ..walker.value };
        scene.characters.push(Person { name: format!("person {i}"), value, ..walker.clone() });
    }
    let path = base.with_extension("scenario.ron");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let mut rested = [0; 3];
    for step in 0..1200 {
        sim.step().unwrap();
        for (i, count) in rested.iter_mut().enumerate() {
            let person = sim.physics().character(sim.characters()[i]).unwrap();
            let at = person.position;
            let water = ocean.sample(at.x, at.z, sim.tick() as f64 * DT).height - at.y;
            assert!(!person.resting || water < 0.6, "person {i} rests in {water:.2} m of water at step {step}");
            *count += u32::from(person.resting);
        }
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(sea).unwrap();
    assert!(rested[0] == 0 && (300..1000).contains(&rested[1]) && rested[2] > 1100, "{rested:?}");
}
