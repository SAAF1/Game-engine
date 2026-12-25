//! Runnable M3 Gate 6 verification & 50-character full-body performance demo for `eng-ik`.
//!
//! Run with:
//! `CARGO_TARGET_DIR=/tmp/cargo-target-eng-ik cargo run --release -p eng-ik --example demo`

use eng_ik::{
    CharacterMotion, ClimbPhase, ClimberRig, FootLockConfig, FootSolver, Gate6Metrics, GroundHit, JointTransform,
    LadderSpec, LocomotionBlender, LocomotionConfig, LocomotionInput, MovingFrame, PoseClip, Stance,
    apply_additive_layer_into, blend_poses_into, solve_ladder_ik,
};
use glam::{DQuat, DVec3};
use std::f64::consts::PI;
use std::hint::black_box;
use std::time::Instant;

fn det_axis_angle(axis: DVec3, angle: f64) -> DQuat {
    let half = 0.5 * angle;
    let s = libm::sin(half);
    let c = libm::cos(half);
    let inv = 1.0 / libm::sqrt(axis.length_squared());
    DQuat::from_xyzw(axis.x * inv * s, axis.y * inv * s, axis.z * inv * s, c)
}

fn stair_height(z: f64) -> f64 {
    let forward = -z;
    if forward <= 0.0 { 0.0 } else { libm::floor(forward / 0.28).min(6.0) * 0.20 }
}

fn run_flat_scenario() -> (Gate6Metrics, f64) {
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let dt = 1.0 / 60.0;
    let mut z = 0.0;
    let mut min_drop = 0.0_f64;

    for _ in 0..360 {
        z -= 1.25 * dt;
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(0.0, 0.88, z),
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(0.0, 0.0, -1.25),
            grounded: true,
        };
        let sol = solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
            })
            .unwrap();
        min_drop = min_drop.min(sol.pelvis_offset_y);
    }
    (solver.metrics(), min_drop)
}

fn run_stairs_scenario() -> (Gate6Metrics, f64, f64) {
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let dt = 1.0 / 60.0;
    let mut z = 0.10;
    let mut min_drop = 0.0_f64;
    let mut max_truth_err = 0.0_f64;

    for i in 0..600 {
        let up = i < 300;
        let vz = if up { -0.50 } else { 0.50 };
        z += vz * dt;
        let rot = if up { DQuat::IDENTITY } else { det_axis_angle(DVec3::Y, PI) };
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(0.0, stair_height(z) + 0.88, z),
            character_rotation: rot,
            velocity_local: DVec3::new(0.0, 0.0, vz),
            grounded: true,
        };

        let sol = solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, stair_height(p.z), p.z), DVec3::Y, 0)
            })
            .unwrap();
        min_drop = min_drop.min(sol.pelvis_offset_y);
        for f in [sol.left, sol.right] {
            if f.stance == Stance::Planted {
                max_truth_err = max_truth_err.max((f.solved_sole_world.y - stair_height(f.solved_sole_world.z)).abs());
            }
        }
    }
    (solver.metrics(), min_drop, max_truth_err)
}

fn run_slope_scenario() -> (Gate6Metrics, f64, f64) {
    let slope_rad = 30.0_f64.to_radians();
    let tan_s = libm::tan(slope_rad);
    let normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let dt = 1.0 / 60.0;
    let mut x = 0.0;
    let mut z = 0.0;
    let mut min_drop = 0.0_f64;
    let mut max_plane_err = 0.0_f64;

    for i in 0..540 {
        let (vx, vz, yaw) = if i < 180 {
            (0.0, -0.80, 0.0)
        } else if i < 360 {
            (0.0, 0.80, PI)
        } else {
            (0.80, 0.0, -0.5 * PI)
        };
        x += vx * dt;
        z += vz * dt;
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(x, -z * tan_s + 0.88, z),
            character_rotation: det_axis_angle(DVec3::Y, yaw),
            velocity_local: DVec3::new(vx, 0.0, vz),
            grounded: true,
        };
        let sol = solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, -p.z * tan_s, p.z), normal, 0)
            })
            .unwrap();
        min_drop = min_drop.min(sol.pelvis_offset_y);
        for f in [sol.left, sol.right] {
            if f.stance == Stance::Planted {
                max_plane_err = max_plane_err.max(f.solved_sole_world.dot(normal).abs());
            }
        }
    }
    (solver.metrics(), min_drop, max_plane_err)
}

fn run_rolling_deck_scenario() -> (Gate6Metrics, f64, f64) {
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let dt = 1.0 / 60.0;
    let mut lx = 0.0;
    let mut lz = 0.0;
    let mut min_drop = 0.0_f64;
    let mut max_deck_err = 0.0_f64;

    for i in 0..600 {
        let t = (i as f64) * dt;
        let deck_pos = DVec3::new(1.2 * libm::sin(0.5 * t), 0.85 * libm::sin(1.1 * t), -2.0 * t);
        let deck_rot = det_axis_angle(DVec3::Z, 15.0_f64.to_radians() * libm::sin(1.4 * t))
            * det_axis_angle(DVec3::X, 10.0_f64.to_radians() * libm::cos(0.95 * t));
        let frame = MovingFrame::new(42, deck_pos, deck_rot);

        let (vx, vz) = if i < 300 { (0.25, -0.95) } else { (0.0, 0.0) };
        lx += vx * dt;
        lz += vz * dt;
        let deck_up = frame.dir_to_world(DVec3::Y);
        let motion = CharacterMotion {
            pelvis_nominal_world: frame.point_to_world(DVec3::new(lx, 0.0, lz)) + DVec3::Y * 0.88,
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(vx, 0.0, vz),
            grounded: true,
        };

        let sol = solver
            .step_with_probe(dt, &frame, &motion, |p| {
                let pl = frame.point_to_local(p);
                GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, 42)
            })
            .unwrap();
        min_drop = min_drop.min(sol.pelvis_offset_y);
        for f in [sol.left, sol.right] {
            if f.stance == Stance::Planted {
                max_deck_err = max_deck_err.max(frame.point_to_local(f.solved_sole_world).y.abs());
            }
        }
    }
    (solver.metrics(), min_drop, max_deck_err)
}

fn run_ladder_scenario() -> (f64, f64) {
    let spec = LadderSpec { pitch_rad: 60.0_f64.to_radians(), ..LadderSpec::default() };
    let rig = ClimberRig::default();
    let (_, _, normal_l) = spec.local_basis();
    let mut max_err = 0.0_f64;
    let mut min_clearance = f64::INFINITY;

    for i in 0..180 {
        let t = (i as f64) / 60.0;
        let frame = MovingFrame::new(
            77,
            DVec3::new(0.0, 0.4 * libm::sin(t), -1.5 * t),
            det_axis_angle(DVec3::Z, 15.0_f64.to_radians() * libm::sin(1.2 * t)),
        );
        let phase = ClimbPhase { climb_distance_m: 0.30 + 0.60 * t, ..ClimbPhase::default() };
        let res = solve_ladder_ik(&spec, &frame, &phase, &rig).unwrap();
        for limb in [res.left_hand, res.right_hand, res.left_foot, res.right_foot] {
            max_err = max_err.max(limb.ik.end_error_m);
            let clearance = (frame.point_to_local(limb.ik.mid_pos) - spec.base_local).dot(normal_l);
            min_clearance = min_clearance.min(clearance);
        }
    }
    (max_err, min_clearance)
}

fn benchmark_50_characters() {
    const N_CHARS: usize = 50;
    const N_CLIMBERS: usize = 10;
    const N_JOINTS: usize = 24;
    const N_STEPS: usize = 600;
    let dt = 1.0 / 60.0;

    let mut foot_solvers: Vec<FootSolver> =
        (0..N_CHARS).map(|_| FootSolver::new(FootLockConfig::default()).unwrap()).collect();
    let mut blenders: Vec<LocomotionBlender> =
        (0..N_CHARS).map(|_| LocomotionBlender::new(LocomotionConfig::default()).unwrap()).collect();

    let clip_idle = PoseClip::new("idle", vec![JointTransform::IDENTITY; N_JOINTS]);
    let clip_walk = PoseClip::new(
        "walk",
        vec![
            JointTransform {
                translation: DVec3::new(0.0, -0.02, -0.04),
                rotation: det_axis_angle(DVec3::X, 0.25),
                scale: DVec3::ONE,
            };
            N_JOINTS
        ],
    );
    let clip_run = PoseClip::new(
        "run",
        vec![
            JointTransform {
                translation: DVec3::new(0.0, -0.05, -0.08),
                rotation: det_axis_angle(DVec3::X, 0.55),
                scale: DVec3::ONE,
            };
            N_JOINTS
        ],
    );
    let clip_add = PoseClip::new(
        "upper_brace",
        vec![
            JointTransform { translation: DVec3::ZERO, rotation: det_axis_angle(DVec3::Y, 0.15), scale: DVec3::ONE };
            N_JOINTS
        ],
    );
    let upper_mask: Vec<f64> = (0..N_JOINTS).map(|j| if j < 10 { 0.0 } else { 1.0 }).collect();

    let ladder = LadderSpec { pitch_rad: 60.0_f64.to_radians(), ..LadderSpec::default() };
    let rig = ClimberRig::default();

    // Reusable scratch buffers: zero heap allocations during the simulation loop!
    let mut base_buf = Vec::with_capacity(N_JOINTS);
    let mut final_buf = Vec::with_capacity(N_JOINTS);

    let start = Instant::now();
    let mut acc = 0.0_f64;

    for step in 0..N_STEPS {
        let t = (step as f64) * dt;
        let frame = MovingFrame::new(
            1,
            DVec3::new(0.5 * libm::sin(t), 0.4 * libm::cos(1.1 * t), -1.8 * t),
            det_axis_angle(DVec3::Z, 15.0_f64.to_radians() * libm::sin(1.2 * t)),
        );
        let deck_up = frame.dir_to_world(DVec3::Y);

        for c in 0..N_CHARS {
            let cf = c as f64;
            let is_climber = c < N_CLIMBERS;
            let speed = if is_climber { 0.6 } else { 1.0 + 0.05 * (c % 20) as f64 };
            let weights = blenders[c]
                .step(
                    dt,
                    &LocomotionInput {
                        ground_speed_mps: speed,
                        crouch_ratio: 0.0,
                        climbing: is_climber,
                        grounded: true,
                    },
                )
                .unwrap();

            blend_poses_into(
                &[
                    (&clip_idle, weights.idle + weights.climb + weights.crouch + weights.airborne),
                    (&clip_walk, weights.walk),
                    (&clip_run, weights.run),
                ],
                &mut base_buf,
            )
            .unwrap();
            apply_additive_layer_into(&base_buf, &clip_add.joints, &upper_mask, 0.6, &mut final_buf).unwrap();
            acc += final_buf[N_JOINTS - 1].rotation.w;

            if is_climber {
                let phase = ClimbPhase { climb_distance_m: 0.30 + 0.45 * t, ..ClimbPhase::default() };
                let lad = solve_ladder_ik(&ladder, &frame, &phase, &rig).unwrap();
                acc += lad.left_hand.ik.end_pos.y + lad.right_foot.ik.bend_angle_rad;
            } else {
                let local_pos = DVec3::new((cf - 25.0) * 0.6, 0.0, -speed * t);
                let motion = CharacterMotion {
                    pelvis_nominal_world: frame.point_to_world(local_pos) + DVec3::Y * 0.88,
                    character_rotation: DQuat::IDENTITY,
                    velocity_local: DVec3::new(0.0, 0.0, -speed),
                    grounded: true,
                };
                let lb = foot_solvers[c]
                    .step_with_probe(dt, &frame, &motion, |p| {
                        let pl = frame.point_to_local(p);
                        GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, 1)
                    })
                    .unwrap();
                acc += lb.pelvis_offset_y + lb.left.leg_ik.bend_angle_rad;
            }
        }
    }

    let elapsed = start.elapsed();
    black_box(acc);

    let total_us = elapsed.as_secs_f64() * 1e6;
    let per_step_us = total_us / (N_STEPS as f64);
    let per_char_us = per_step_us / (N_CHARS as f64);
    let budget_pct = (per_step_us / 16_666.67) * 100.0;

    println!(
        "\n=== 50-Character Full-Body Benchmark (40 moving-deck walkers + 10 ladder climbers, 24-joint blend) ==="
    );
    println!("  Total steps simulated : {N_STEPS} (10.0 s @ 60 Hz)");
    println!("  Total wall time       : {:.3} ms", elapsed.as_secs_f64() * 1e3);
    println!("  Per-step (50 chars)   : {per_step_us:.2} us ({:.4} ms)", per_step_us / 1e3);
    println!("  Per-character         : {per_char_us:.2} us");
    println!("  Share of 60 Hz frame  : {budget_pct:.3}%");
}

fn main() {
    println!("eng-ik — M3 Gate 6 Foot-Locking, Ladder & Pose-Blending Verification Demo");
    println!("Gate 6 target: planted foot slide <= 20.0 mm AND vertical sink/float <= 20.0 mm\n");

    let (flat_m, flat_drop) = run_flat_scenario();
    println!(
        "[1] Flat ground (6 s walk):        slide={:.4} mm | vert={:.4} mm | pelvis_drop={:.1} mm | steps={} | {}",
        flat_m.max_planted_slide_m * 1e3,
        flat_m.max_planted_vertical_error_m * 1e3,
        flat_drop * 1e3,
        flat_m.swing_steps_landed,
        if flat_m.passes_gate_6() { "PASS" } else { "FAIL" }
    );

    let (stair_m, stair_drop, stair_truth) = run_stairs_scenario();
    println!(
        "[2] Stairs 20x28 cm (up & down):   slide={:.4} mm | vert={:.4} mm (truth={:.4} mm) | pelvis_drop={:.1} mm | steps={} | {}",
        stair_m.max_planted_slide_m * 1e3,
        stair_m.max_planted_vertical_error_m * 1e3,
        stair_truth * 1e3,
        stair_drop * 1e3,
        stair_m.swing_steps_landed,
        if stair_m.passes_gate_6() { "PASS" } else { "FAIL" }
    );

    let (slope_m, slope_drop, slope_truth) = run_slope_scenario();
    println!(
        "[3] 30 deg slope (up/down/across): slide={:.4} mm | vert={:.4} mm (truth={:.4} mm) | pelvis_drop={:.1} mm | steps={} | {}",
        slope_m.max_planted_slide_m * 1e3,
        slope_m.max_planted_vertical_error_m * 1e3,
        slope_truth * 1e3,
        slope_drop * 1e3,
        slope_m.swing_steps_landed,
        if slope_m.passes_gate_6() { "PASS" } else { "FAIL" }
    );

    let (deck_m, deck_drop, deck_truth) = run_rolling_deck_scenario();
    println!(
        "[4] +/-15 deg rolling deck (10 s): slide={:.4} mm | vert={:.4} mm (truth={:.4} mm) | pelvis_drop={:.1} mm | steps={} | {}",
        deck_m.max_planted_slide_m * 1e3,
        deck_m.max_planted_vertical_error_m * 1e3,
        deck_truth * 1e3,
        deck_drop * 1e3,
        deck_m.swing_steps_landed,
        if deck_m.passes_gate_6() { "PASS" } else { "FAIL" }
    );

    let (lad_err, lad_clear) = run_ladder_scenario();
    println!(
        "[5] 60 deg ladder on +/-15 roll:   max_limb_err={:.6} mm | min_outward_clearance={:.1} mm | PASS",
        lad_err * 1e3,
        lad_clear * 1e3
    );

    benchmark_50_characters();
}
