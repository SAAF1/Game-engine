//! The drawn body glides over the stairs of the real test ship, down through her hatch and up again.

use eng_core::*;
use eng_input::{Command, PlayerId};
use eng_physics::PhysicsApi;
use eng_sim::*;
use std::path::Path;

/// The ship of `benchmark.scenario.ron` in this sea, with nothing on her but one person, who has a player.
fn on_board(sea: &str, start: DVec3) -> Sim {
    let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").canonicalize().unwrap();
    let mut scene = Scenario::load(&scenarios.join("benchmark.scenario.ron")).unwrap();
    scene.sea = Some(scenarios.join(sea));
    scene.objects.truncate(1);
    scene.objects[0].model = Some(scenarios.join("../assets/cooked/test_ship/test_ship").to_str().unwrap().into());
    let person = &mut scene.characters[0];
    (person.name, person.model, person.value.position) = ("ann".into(), None, start);
    let path = std::env::temp_dir().join(format!(
        "lifts-{}-{:?}.scenario.ron",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    sim.set_players(&["ann".into()]).unwrap();
    sim
}

/// The most that feet and body move beyond a walk within a step, as seen from the ship, and the most the body is off
/// the feet, metres.
fn jerks(sea: &str, start: DVec3, ahead: f64) -> [f64; 3] {
    let mut sim = on_board(sea, start);
    let mut lifts = Lifts::default();
    let ([mut feet, mut body, mut most], mut last) = ([0.0f64; 3], None::<(DVec3, DVec3)>);
    for step in 0..900 {
        // First they land, and stand for a while.
        let walk = if step < 200 { [0.0; 2] } else { [0.0, ahead] };
        sim.command(&[Command { walk, ..Command::idle(step, PlayerId(0)) }]).unwrap();
        sim.step().unwrap();
        let mut frame = sim.frame().clone();
        lifts.record(&mut frame);
        let (ship, at, lift) = (frame.objects[0].value, frame.characters[0].value.position, frame.lifts[0]);
        let (low, high) = (ship.point_to_local(at), ship.point_to_local(at + lift));
        if let Some((l, h)) = last.filter(|_| step > 60) {
            assert!(step > 199 || lift == DVec3::ZERO, "step {step}: {lift} while standing");
            [feet, body, most] = [feet.max(low.distance(l)), body.max(high.distance(h)), most.max(lift.length())];
        }
        last = Some((low, high));
        if (low.z - start.z).abs() > 4.0 {
            return [feet, body, most];
        }
    }
    panic!("only got to {last:?}");
}

#[test]
fn bodies_glide_over_stairs() {
    let (deck, below) = (DVec3::new(0.0, 1.9, -4.2), DVec3::new(0.0, -0.4, 0.3));
    for sea in ["calm.sea.ron", "m1.sea.ron"] {
        for (way, start, ahead) in [("down", deck, -1.0), ("up", below, 1.0)] {
            let [feet, body, most] = jerks(sea, start, ahead);
            println!("{sea}, {way}: feet {feet:.3} m in a step, body {body:.3} m and at most {most:.3} m off them");
            // A walk alone is 0.023 m in a step.
            assert!(feet > 0.1 && body < 0.065 && most < 0.3);
        }
    }
}

/// Coming down from a jump is no stair, and neither is a ladder.
#[test]
fn a_jump_is_not_softened() {
    let mut sim = on_board("calm.sea.ron", DVec3::new(0.0, 1.9, -4.2));
    let (mut lifts, mut flew) = (Lifts::default(), 0);
    for step in 0..600 {
        let jump = step >= 200 && step % 80 == 0;
        sim.command(&[Command { jump, walk: [0.0, 0.3], ..Command::idle(step, PlayerId(0)) }]).unwrap();
        sim.step().unwrap();
        let mut frame = sim.frame().clone();
        lifts.record(&mut frame);
        assert!(step < 60 || frame.lifts[0].length() < 0.002, "{} in step {step}", frame.lifts[0]);
        flew += u32::from(!sim.physics().character(sim.characters()[0]).unwrap().grounded);
    }
    assert!(flew > 100, "{flew}");
}
