//! How the first object of a scenario rides the sea, in a line for every 20 s:
//! `cargo run --release -p eng-sim --example rides -- scenarios/breeze.scenario.ron 180`

use eng_core::*;
use eng_physics::PhysicsApi as _;
use eng_sim::*;

const LINE: f64 = 20.0;

/// Smallest, mean and largest, and the seconds from one swing to the next.
fn of(part: &[[f64; 5]], k: usize) -> String {
    let all = || part.iter().map(|row| row[k]);
    let mean = all().sum::<f64>() / part.len() as f64;
    let crossings = part.windows(2).filter(|two| (two[0][k] - mean) * (two[1][k] - mean) < 0.0).count();
    let swing = 2.0 * part.len() as f64 * DT / crossings.max(1) as f64;
    let (low, high) = (all().fold(f64::MAX, f64::min), all().fold(f64::MIN, f64::max));
    format!("{low:6.1} {mean:6.1} {high:6.1} ({swing:4.1} s)")
}

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [scenario, seconds] = &given[..] else { panic!("give a scenario and how many seconds") };
    let mut sim = Sim::load(std::path::Path::new(scenario)).unwrap();
    let steps = (seconds.parse::<f64>().unwrap() / DT) as usize;
    let id = sim.bodies()[0];
    let mut rows = Vec::new();
    for _ in 0..steps {
        sim.step().unwrap();
        let body = sim.physics().body(id).unwrap();
        let ahead = body.pose.rotation * DVec3::NEG_Z;
        let right = body.pose.rotation * DVec3::X;
        let flat = ahead.with_y(0.0).normalize();
        let way = body.motion.linear;
        let (along, across) = (way.dot(flat), way.dot(flat.cross(DVec3::Y)));
        let slide = across.atan2(along).to_degrees();
        // Up to 180, so that a ship that has turned over doesn't look upright.
        let heel = right.y.atan2((body.pose.rotation * DVec3::Y).y).to_degrees();
        rows.push([ahead.y.asin().to_degrees(), heel, body.pose.position.y, along, slide]);
    }
    println!("smallest, mean, largest, and the time of a swing");
    for (i, part) in rows.chunks((LINE / DT) as usize).enumerate() {
        println!(
            "{:4} s: pitch {} | heel {} | height {} | ahead m/s {} | slides aside, degrees {}",
            i as f64 * LINE,
            of(part, 0),
            of(part, 1),
            of(part, 2),
            of(part, 3),
            of(part, 4)
        );
    }
}
