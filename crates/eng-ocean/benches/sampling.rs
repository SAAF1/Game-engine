//! Times one simulation step's worth of water work for a 60-column hull.

use eng_core::*;
use eng_ocean::*;
use std::{hint::black_box, time::Instant};

fn main() {
    run("m1.sea.ron, 3 waves", include_str!("../../../scenarios/m1.sea.ron"));
    run("m2.sea.ron, 112 waves", include_str!("../../../scenarios/m2.sea.ron"));
}

fn run(name: &str, sea: &str) {
    println!("{name}");
    let ocean = GerstnerOcean::new(SeaState::from_ron(sea).unwrap()).unwrap();
    let columns = HullFloat::box_columns(DVec3::new(-7.0, -9.0, -28.0), DVec3::new(7.0, 0.0, 28.0), 5, 12);
    let mut hull = HullFloat { columns, drag_vertical: 0.8, drag_horizontal: 0.15, slices: None };
    let pose = Pose { position: DVec3::Y * 4.6, rotation: DQuat::from_rotation_z(0.1) };
    let mut out = Vec::new();

    time("600 samples, all over the place", |t| {
        for i in 0..600 {
            black_box(ocean.sample(f64::from(i) * 7.3, f64::from(i % 23) * -31.0, t));
        }
    });
    time("60 samples", |t| {
        for c in &hull.columns {
            black_box(ocean.sample(c.bottom.x, c.bottom.z, t));
        }
    });
    time("buoyancy, 60 columns", |t| {
        buoyancy(&ocean, &hull, 3.5e6, &pose, pose.position, &Motion::default(), t, &mut out);
        black_box(&out);
    });
    hull.slices = Some(Slices { bow: -28.0, stern: 28.0, count: 12 });
    let motion = Motion { linear: DVec3::new(0.3, 0.2, -5.0), angular: DVec3::splat(0.02) };
    let inverse_inertia = DMat3::from_diagonal(DVec3::new(1.0e-9, 1.0e-9, 1.3e-8));
    let body = Afloat { mass: 3.5e6, inverse_inertia, pose, center_of_mass: pose.position, motion };
    time("buoyancy and hull_water, 60 columns in 12 slices", |t| {
        buoyancy(&ocean, &hull, 3.5e6, &pose, pose.position, &motion, t, &mut out);
        hull_water(&ocean, &hull, &body, t, &mut out);
        black_box(&out);
    });
}

/// Prints the median, which other programs on the machine disturb least.
fn time(name: &str, mut work: impl FnMut(f64)) {
    const RUNS: usize = 4_000;
    let mut micros: Vec<f64> = (0..RUNS)
        .map(|i| {
            let started = Instant::now();
            work(i as f64 * DT);
            started.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    micros.sort_by(f64::total_cmp);
    let share = micros[RUNS / 2] / (DT * 1e6) * 100.0;
    println!(
        "{name}: median {:.1} us, p99 {:.1} us ({share:.2}% of a step)",
        micros[RUNS / 2],
        micros[RUNS * 99 / 100]
    );
}
