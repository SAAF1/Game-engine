//! Times a step of a sail, and prints how true the net is with fewer and more rounds.

use eng_cloth::{Around, Floor, LineKind, Net, Pole, Rope, Sheet};
use eng_core::{DT, DVec3};
use std::time::Instant;

const SIZE: [f64; 2] = [10.0, 8.0];

fn main() {
    let mast = [Pole { from: DVec3::new(5.0, -10.0, 0.6), to: DVec3::new(5.0, 5.0, 0.6), radius: 0.2 }];
    for (name, poles, sails) in [("1 sail", &[][..], 1), ("1 sail against a mast", &mast, 1), ("12 sails", &[], 12)] {
        time(name, poles, sails);
    }
    // 10 m of cloth between ties so far apart, and the exact depths, worked out as in `tests/expected.rs`.
    for (apart, arc, chain) in [(8.0, 2.539, 2.654), (9.9, 0.6103, 0.6115)] {
        for rounds in [4, 8, 16] {
            let full = depth(apart, Around { rounds, pressure: 70.0, gravity: DVec3::ZERO, ..Default::default() });
            let hanging = depth(apart, Around { rounds, ..Default::default() });
            let error = |deep: f64, exact: f64| 100.0 * (deep / exact - 1.0);
            let (arc, chain) = (error(full, arc), error(hanging, chain));
            println!("ties {apart} m apart, {rounds:2} rounds: arc {arc:+.2} %, hanging chain {chain:+.2} %");
        }
    }
    ropes();
    fills();
    for size in [[1.0, 0.6], [2.0, 1.2], [3.0, 2.0]] {
        for speed in [1.0, 3.0, 6.0, 10.0, 15.0, 25.0] {
            beats(size, speed);
        }
    }
}

/// 20 ropes of 16 points torn from a tie 3 m up, over flat ground and in still air.
fn ropes() {
    let text = include_str!("../../../assets/lines/hemp-rope.line.ron");
    let line = LineKind::read(text).expect("a good file").line(1000.0, 1.5);
    let up = |i: usize| DVec3::new(4.6 * i as f64 / 15.0, 3.0, 0.0);
    let mut ropes = vec![Rope::new(&line, 4.6, 16, up).expect("a good rope"); 20];
    for rope in &mut ropes {
        rope.hold(0, up(0));
        rope.spring_back(15, 65.3);
    }
    let still = |_| DVec3::ZERO;
    let ground = |p: DVec3| Some(Floor { place: p * DVec3::new(1.0, 0.0, 1.0), up: DVec3::Y, speed: DVec3::ZERO });
    let around = Around { air: Some(&still), floor: Some(&ground), ..Default::default() };
    let mut step = || {
        let started = Instant::now();
        ropes.iter_mut().for_each(|rope| rope.step(&around));
        (started.elapsed().as_secs_f64() * 1e3, ropes.iter().all(Rope::resting))
    };
    let mut moving: Vec<f64> =
        (0..3600).map(|_| step()).take_while(|(_, resting)| !resting).map(|(ms, _)| ms).collect();
    let rest = moving.len() as f64 * DT;
    let mut resting: Vec<f64> = (0..600).map(|_| step().0).collect();
    moving.sort_by(f64::total_cmp);
    resting.sort_by(f64::total_cmp);
    let (moves, rests) = (moving[moving.len() / 2], resting[300]);
    println!("20 torn ropes: {moves:.3} ms a step, at rest after {rest:.1} s, then {rests:.4} ms");
}

/// How much longer the most stretched thread is than in the flat sheet, in %.
fn stretch(net: &Net, size: [f64; 2]) -> f64 {
    let places = net.places();
    let across = (0..places.len()).filter(|i| i % 19 < 18).map(|i| (i, i + 1, size[0] / 18.0));
    let down = (0..14 * 19).map(|i| (i, i + 19, size[1] / 14.0));
    across.chain(down).map(|(a, b, long)| 100.0 * (places[a].distance(places[b]) / long - 1.0)).fold(0.0, f64::max)
}

/// A slack sail fills in a wind of 10 m/s, as in `tests/expected.rs`.
fn fills() {
    let mut net = Net::new(&Sheet::canvas([19, 15], SIZE), |a, d| {
        DVec3::new(SIZE[0] * a as f64 / 18.0, -0.9 * SIZE[1] * d as f64 / 14.0, 0.0)
    })
    .expect("a good cloth");
    for i in (0..19).chain([14 * 19, 14 * 19 + 18]) {
        net.hold(i, net.places()[i]);
    }
    let wind = |_| DVec3::Z * 10.0;
    let mut worst = |steps: usize| {
        let step = |_| {
            net.step(&Around { air: Some(&wind), ..Default::default() });
            stretch(&net, SIZE)
        };
        (0..steps).map(step).fold(0.0, f64::max)
    };
    let (jerk, full) = (worst(600), worst(600));
    println!("a sail in 10 m/s: worst stretch {jerk:.2} % while it fills, {full:.2} % after 10 s");
}

/// A flag that starts 15 degrees out of the wind. The beat is counted from 5 s on, for 40 s.
fn beats(size: [f64; 2], speed: f64) {
    let (sin, cos) = 15f64.to_radians().sin_cos();
    let mut net = Net::new(&Sheet::canvas([19, 15], size), |a, d| {
        let x = size[0] * a as f64 / 18.0;
        DVec3::new(x * cos, -size[1] * d as f64 / 14.0, x * sin)
    })
    .expect("a good cloth");
    for i in (0..15).map(|d| d * 19) {
        net.hold(i, net.places()[i]);
    }
    let wind = |_| DVec3::X * speed;
    let (mut worst, mut ends) = (0.0f64, Vec::new());
    for step in 0..2700 {
        net.step(&Around { air: Some(&wind), ..Default::default() });
        worst = worst.max(stretch(&net, size));
        if step >= 300 {
            ends.push(net.places()[7 * 19 + 18].z);
        }
    }
    let count = ends.len() as f64;
    let mean = ends.iter().sum::<f64>() / count;
    let wide = (ends.iter().map(|z| (z - mean) * (z - mean)).sum::<f64>() / count).sqrt();
    // Near the middle it counts for neither side.
    let sides: Vec<bool> = ends.iter().map(|z| z - mean).filter(|z| z.abs() > 0.3 * wide).map(|z| z > 0.0).collect();
    let turns = sides.windows(2).filter(|two| two[0] != two[1]).count();
    let beat = turns as f64 / 2.0 / 40.0 * size[0] / speed;
    println!("a flag of {} m in {speed:2} m/s: beat x length / speed {beat:.2}, worst stretch {worst:.1} %", size[0]);
}

/// Sails in a wind of 10 m/s that swings to and fro. Prints the median, which other programs disturb least.
fn time(name: &str, poles: &[Pole], sails: usize) {
    let sheet = Sheet::canvas([19, 15], SIZE);
    let mut net =
        Net::new(&sheet, |a, d| DVec3::new(a as f64 / 1.8, -0.9 * 8.0 * d as f64 / 14.0, 0.0)).expect("a good cloth");
    for i in (0..19).chain([14 * 19, 14 * 19 + 18]) {
        net.hold(i, net.places()[i]);
    }
    let mut nets = vec![net; sails];
    let mut millis: Vec<f64> = (0..1200)
        .map(|step| {
            let wind = |_| DVec3::new(4.0 * (step as f64 / 40.0).sin(), 0.0, 9.0);
            let started = Instant::now();
            for net in &mut nets {
                net.step(&Around { air: Some(&wind), poles, ..Default::default() });
            }
            started.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    millis.sort_by(f64::total_cmp);
    println!("{name}: {:.3} ms a step, the slowest of a hundred {:.3}", millis[600], millis[1188]);
}

/// How deep a cloth hangs in the middle once it has come to rest.
fn depth(apart: f64, around: Around) -> f64 {
    let still = |_| DVec3::ZERO;
    let sheet = Sheet::canvas([19, 15], SIZE);
    let mut net =
        Net::new(&sheet, |a, d| DVec3::new(apart * a as f64 / 18.0, 0.0, 8.0 * d as f64 / 14.0)).expect("a good cloth");
    for i in (0..15).flat_map(|d| [d * 19, d * 19 + 18]) {
        net.hold(i, net.places()[i]);
    }
    let mut deep = 0.0;
    for step in 0..1800 {
        net.step(&Around { air: Some(&still), ..around });
        // The mean of the last 5 s, so that the last bit of swinging doesn't count.
        if step >= 1500 {
            deep -= net.places()[7 * 19 + 9].y / 300.0;
        }
    }
    deep
}
