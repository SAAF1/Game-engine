//! Times wind and weather queries for one simulation step.

use eng_core::*;
use eng_env::*;
use std::{hint::black_box, time::Instant};

fn main() {
    let environment = Environment::new(Climate::preset("storm").unwrap(), 1).unwrap();
    let places: Vec<DVec3> =
        (0..1000).map(|i| DVec3::new((i % 40) as f64 * 1.7, 0.5 + (i % 23) as f64, i as f64 * 0.3)).collect();
    // Most of the time one pattern of gusts is alive. For 120 s in every 600 two are, which costs about twice as much.
    for (name, start) in [("usual", 0.0), ("worst", 500.0)] {
        time(&format!("{name}: at()"), 1, |n| {
            black_box(environment.at(start + n as f64 * DT / 10.0));
        });
        for size in [0.0, 10.0] {
            time(&format!("{name}: wind(), {size} m wide"), places.len(), |n| {
                let moment = environment.at(start + n as f64 * DT / 10.0);
                for &p in &places {
                    black_box(moment.wind(p, 0.0, size));
                }
            });
        }
        time(&format!("{name}: weather()"), places.len(), |n| {
            let moment = environment.at(start + n as f64 * DT / 10.0);
            for &p in &places {
                black_box(moment.weather(p, 0.0));
            }
        });
    }
}

/// Prints the median, which other programs on the machine disturb least.
fn time(name: &str, queries: usize, mut work: impl FnMut(usize)) {
    const RUNS: usize = 2_000;
    let mut nanos: Vec<f64> = (0..RUNS)
        .map(|n| {
            let started = Instant::now();
            work(n);
            started.elapsed().as_secs_f64() * 1e9 / queries as f64
        })
        .collect();
    nanos.sort_by(f64::total_cmp);
    let per_step = 1000.0 * nanos[RUNS / 2] / (DT * 1e9) * 100.0;
    println!("{name}: median {:.0} ns each (1000 of them: {per_step:.1}% of a step)", nanos[RUNS / 2]);
}
