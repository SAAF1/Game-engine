//! Loose water in the public test ship, a real hull with rails, a hatch and a hold.

use eng_core::*;
use eng_ocean::pieces::{Form, Put};
use eng_sim::*;
use std::path::Path;

/// In calm water, unless `sea` is another file. `loose` is written as in a scenario, or empty.
fn ship(name: &str, sea: &str, height: f64, loose: &str) -> Sim {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.to_str().unwrap();
    let text = format!(
        "#![enable(implicit_some)]
        (seed: 1, duration: 60.0, sea: \"{root}/scenarios/{sea}\", objects: [(name: \"hull\", body: (kind: Dynamic,
        layer: Hull, shape: FromModel, pose: (position: (0.0, {height:?}, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
        motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 344723.0, center_of_mass: None, friction: 0.8,
        restitution: 0.0, continuous: false), float: None, model: \"{root}/assets/cooked/test_ship/test_ship\", {loose})],
        characters: [], events: [], cameras: [], shots: [])"
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.scenario.ron"));
    std::fs::write(&path, text).unwrap();
    Sim::load(&path).unwrap()
}

fn run(sim: &mut Sim, seconds: f64) {
    (0..(seconds / DT).round() as u32).for_each(|_| sim.step().unwrap());
}

fn pose(sim: &Sim) -> Pose {
    sim.frame().objects[0].value
}

/// Litres in it.
fn aboard(sim: &Sim) -> f64 {
    sim.loose("hull").unwrap().book().has(Form::Pieces) as f64 / 1000.0
}

/// A cubic metre at a time, one above the other.
fn pour(sim: &mut Sim, place: Vec3, cubic_metres: u32) {
    let mut came = 0;
    for n in 0..cubic_metres {
        let place = place + Vec3::Y * n as f32 * 0.25;
        let half = Vec3::new(1.0, 0.125, 2.0);
        came += sim.pour("hull", &Put { place, half, speed: Vec3::ZERO, amount: 1_000_000, air: 0.0, over: 0.0 });
    }
    assert_eq!(came, cubic_metres * 1_000_000);
}

#[test]
fn water_stays_in_the_hold_and_weighs_on_the_hull() {
    let mut dry = ship("dry", "calm.sea.ron", 0.0, "");
    assert!(dry.loose("hull").is_none());
    let mut wet = ship("wet", "calm.sea.ron", 0.0, "loose: ()");
    run(&mut dry, 20.0);
    run(&mut wet, 20.0);
    assert_eq!(aboard(&wet), 0.0);
    assert_eq!(pose(&dry), pose(&wet), "without water nothing may change");
    // Into the hold.
    pour(&mut wet, Vec3::new(0.0, -0.1, 7.5), 5);
    run(&mut dry, 25.0);
    run(&mut wet, 25.0);
    let stays = aboard(&wet) + wet.loose("hull").unwrap().book().has(Form::Wet) as f64 / 1000.0;
    assert!(stays > 4995.0, "{stays} l are left of 5000");
    let float = wet.floats()[0].as_ref().unwrap();
    // As deep as the same weight presses it, which is all about the area at the waterline.
    let area: f64 = float.columns.iter().map(|column| column.area).sum();
    let sinks = pose(&dry).position.y - pose(&wet).position.y;
    println!("sinks {sinks}, {} by area", 5.0 / area);
    assert!((0.7..1.4).contains(&(sinks * area / 5.0)), "{sinks} m under 5 m³ on {area} m²");
}
/// The only ways out are above the rail, 2.4 m over the hull's origin or higher.
#[test]
fn only_what_is_open_lets_water_through() {
    let sim = ship("shut", "calm.sea.ron", 0.0, "loose: ()");
    let tank = sim.loose("hull").unwrap();
    println!("{:?}", tank.cells());
    let lowest = tank.doors().iter().map(|door| tank.middle(door.inside).y).fold(f32::MAX, f32::min);
    println!("{lowest}, {}", tank.doors().len());
    assert!(lowest > 2.4, "an opening at {lowest}");
    let holes = "loose: (holes: [(middle: (4.1, 1.7, 2.0), half: (0.8, 0.15, 0.3))])";
    let sim = ship("holed", "calm.sea.ron", 0.0, holes);
    let tank = sim.loose("hull").unwrap();
    let low = tank.doors().iter().filter(|door| tank.middle(door.inside).y < 2.4);
    let low: Vec<_> = low.map(|door| tank.middle(door.outside)).collect();
    println!("{low:?}");
}

#[test]
fn dbg() {
    let mut wet = ship("dbg", "calm.sea.ron", -3.2, "loose: ()");
    for n in 0..1800 {
        let Ok(()) = wet.step() else { return };
        let tank = wet.loose("hull").unwrap();
        if n < 40 || n % 60 == 0 {
            let up = pose(&wet).rotation * DVec3::Y;
        println!("{n} {} {} {} {}", pose(&wet).position, aboard(&wet), tank.pieces().len(), up);}
    }
}

#[test]
fn dbg2() {
    let mut wet = ship("dbg2", "storm.sea.ron", 0.0, "loose: ()");
    let t = std::time::Instant::now();
    for n in 0..3600 {
        let Ok(()) = wet.step() else { return };
        let tank = wet.loose("hull").unwrap();
        if n % 60 == 0 {
            let up = pose(&wet).rotation * DVec3::Y;
        println!("{n} {} {} {} {}", pose(&wet).position, aboard(&wet), tank.pieces().len(), up);}
    }
    println!("{:?}", t.elapsed());
}
