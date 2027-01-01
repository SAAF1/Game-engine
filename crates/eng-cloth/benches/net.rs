//! Times a step of a sail, and prints how true the net is with fewer and more rounds.

use eng_cloth::{Around, Net, Pole, Sheet};
use eng_core::DVec3;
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
