//! Single-core 100-person crowd benchmark for `eng-anim` (run with `--release`).

use eng_anim::{
    AnimConfig, AnimController, BodyInput, FIXED_DT, GroundHit, MovementSet, MovingFrame, math::quat_from_axis_angle,
};
use glam::DVec3;
use std::f64::consts::PI;
use std::hint::black_box;
use std::time::Instant;

struct Person {
    ctrl: AnimController,
    x: f64,
    speed: f64,
    height: f64,
    grounded: bool,
    ladder: Option<u64>,
    z: f64,
}

fn main() {
    let config = AnimConfig::builtin().expect("builtin config");
    let movements = MovementSet::builtin().expect("builtin movements");
    let mut crowd: Vec<Person> = (0..100)
        .map(|i| {
            let ctrl = AnimController::new(config.clone(), movements.clone()).expect("controller");
            let mode = i % 10;
            let (speed, height, grounded, ladder) = match mode {
                0 | 1 => (0.0, 1.8, true, None),
                2..=4 => (1.2 + 0.15 * (i % 3) as f64, 1.8, true, None),
                5 | 6 => (4.5, 1.8, true, None),
                7 => (0.8, 1.5, true, None),
                8 => (0.6, 1.8, false, Some(3)),
                _ => (0.0, 1.8, false, None),
            };
            Person { ctrl, x: (i as f64) * 0.5, speed, height, grounded, ladder, z: 0.0 }
        })
        .collect();

    let warmup = 60usize;
    let measured = 1000usize;
    let mut samples_us = Vec::with_capacity(measured);
    let omega = 2.0 * PI / 8.0;
    let max_roll = 15.0_f64.to_radians();

    for step in 0..(warmup + measured) {
        let t = (step as f64) * FIXED_DT;
        let frame = MovingFrame::new(
            1,
            DVec3::new(0.2 * libm::sin(0.5 * t), 0.1 * libm::cos(0.8 * t), -0.6 * t),
            quat_from_axis_angle(DVec3::Z, max_roll * libm::sin(omega * t)),
        );
        let up_p = frame.dir_to_world(DVec3::Y);
        let start = Instant::now();
        for p in &mut crowd {
            p.z -= p.speed * FIXED_DT;
            let pos = frame.point_to_world(DVec3::new(p.x, 0.0, p.z));
            let input = BodyInput {
                position: pos,
                rotation: glam::DQuat::IDENTITY,
                relative_velocity: if p.ladder.is_some() {
                    DVec3::new(0.0, p.speed, 0.0)
                } else {
                    DVec3::new(0.0, 0.0, -p.speed)
                },
                turn_rate_rad_s: 0.0,
                height: p.height,
                full_height: 1.8,
                grounded: p.grounded,
                ladder: p.ladder,
                ground: Some(1),
            };
            let out = p
                .ctrl
                .step_with_probe(FIXED_DT, &frame, &input, |probe| {
                    let pl = frame.point_to_local(probe);
                    GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), up_p, 1)
                })
                .expect("step ok");
            black_box(out.pose.joints[0].position.y);
        }
        let elapsed_us = start.elapsed().as_secs_f64() * 1e6;
        if step >= warmup {
            samples_us.push(elapsed_us);
        }
    }

    samples_us.sort_by(f64::total_cmp);
    let mean_us = samples_us.iter().sum::<f64>() / (samples_us.len() as f64);
    let p50_us = samples_us[samples_us.len() / 2];
    let p99_us = samples_us[(samples_us.len() * 99) / 100];
    let max_us = *samples_us.last().unwrap();
    println!(
        "100 people, 1 core (cloud CPU, {measured} steps): mean={mean_us:.2} us ({:.4} ms), p50={p50_us:.2} us, p99={p99_us:.2} us, max={max_us:.2} us | budget=500.00 us (0.5 ms)",
        mean_us / 1e3
    );
    assert!(p50_us <= 500.0, "crowd median {p50_us:.2} us exceeded 500 us budget");
}
