//! Hostile verification suite for `eng-ik`.
//!
//! Exercises failure modes beyond the happy-path unit tests:
//! - Running at 5.5 m/s down a 30 deg slope (Gate 6 slide <= 20 mm)
//! - Running flight phase (both feet off ground at 4.0..5.5 m/s, never while walking)
//! - Multi-point 24 cm sole geometry on 20x28 cm stairs (no riser clipping or air overhang)
//! - Timestep halving consistency (dt = 1/120 s vs 1/60 s)
//! - Full 3D rotational invariance (odd 137.3 deg yaw and compound yaw+pitch+roll)
//! - 100 km world-space translation precision
//! - Extreme inputs: near-zero bone lengths, 1000 m/s step, sudden 5 m cliff drop, 45 deg slope,
//!   and a 10,000-step mixed soak.

use eng_ik::{
    CharacterMotion, ClimbPhase, ClimberRig, FootLockConfig, FootSolver, GroundHit, LadderSpec, LocomotionBlender,
    LocomotionConfig, LocomotionInput, MovingFrame, Stance, TwoBoneChain, solve_ladder_ik, solve_two_bone_ik,
};
use glam::{DQuat, DVec3};
use std::f64::consts::PI;

fn axis_angle(axis: DVec3, angle: f64) -> DQuat {
    let inv = 1.0 / libm::sqrt(axis.length_squared());
    let half = 0.5 * angle;
    let s = libm::sin(half);
    let c = libm::cos(half);
    DQuat::from_xyzw(axis.x * inv * s, axis.y * inv * s, axis.z * inv * s, c)
}

fn rot_vec(q: DQuat, v: DVec3) -> DVec3 {
    let qv = DVec3::new(q.x, q.y, q.z);
    let t = 2.0 * qv.cross(v);
    v + q.w * t + qv.cross(t)
}

fn vlen(v: DVec3) -> f64 {
    libm::sqrt(v.length_squared())
}

/// Analytical 20 cm riser x 28 cm tread staircase rising along -Z.
fn stair_height(z: f64) -> f64 {
    let forward = -z;
    if forward <= 0.0 { 0.0 } else { libm::floor(forward / 0.28).min(6.0) * 0.20 }
}

/// 1. Running at 5.5 m/s down (and up) a 30 deg slope must satisfy Gate 6 (<= 20 mm slide and vertical err).
#[test]
fn hostile_running_5_5_mps_down_30_deg_slope_gate6() {
    let slope_rad = 30.0_f64.to_radians();
    let tan_s = libm::tan(slope_rad);
    // Slope rises along -Z, so moving along +Z is downhill, -Z is uphill.
    let slope_normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));
    let slope_y = |z: f64| -> f64 { -z * tan_s };

    let dt = 1.0 / 60.0;
    let max_speed = 5.5;

    for (label, dir_sign, yaw) in [("downhill", 1.0_f64, PI), ("uphill", -1.0_f64, 0.0)] {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let mut z = 0.0;
        let mut max_plane_err = 0.0_f64;
        let mut max_consec_planted_slide = 0.0_f64;
        let mut prev_planted: [Option<DVec3>; 2] = [None, None];
        let char_rot = axis_angle(DVec3::Y, yaw);

        // Ramp from walk (1.2 m/s) up to 5.5 m/s over 1 s, then hold 5.5 m/s for 3 s.
        for step in 0..240 {
            let t = (step as f64) * dt;
            let speed = if t < 1.0 { 1.2 + (max_speed - 1.2) * t } else { max_speed };
            let vz = dir_sign * speed;
            z += vz * dt;
            let motion = CharacterMotion {
                pelvis_nominal_world: DVec3::new(0.0, slope_y(z) + 0.88, z),
                character_rotation: char_rot,
                velocity_local: DVec3::new(0.0, 0.0, vz),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                    GroundHit::hit(DVec3::new(p.x, slope_y(p.z), p.z), slope_normal, 0)
                })
                .unwrap();

            for (i, foot) in [sol.left, sol.right].iter().enumerate() {
                if foot.stance == Stance::Planted {
                    let plane_dist = foot.solved_sole_world.dot(slope_normal).abs();
                    max_plane_err = max_plane_err.max(plane_dist);

                    if let Some(prev) = prev_planted[i] {
                        let delta = foot.solved_sole_world - prev;
                        let tangent = delta - slope_normal * delta.dot(slope_normal);
                        max_consec_planted_slide = max_consec_planted_slide.max(vlen(tangent));
                    }
                    prev_planted[i] = Some(foot.solved_sole_world);
                } else {
                    prev_planted[i] = None;
                }
            }
        }

        let m = solver.metrics();
        assert!(
            m.passes_gate_6(),
            "5.5 m/s {label} 30 deg slope failed Gate 6: slide={:.2} mm, vert={:.2} mm (limit 20 mm)",
            m.max_planted_slide_m * 1e3,
            m.max_planted_vertical_error_m * 1e3
        );
        assert!(
            max_consec_planted_slide <= 0.02,
            "independent {label} planted slide = {:.2} mm > 20 mm",
            max_consec_planted_slide * 1e3
        );
        assert!(max_plane_err <= 0.02, "independent {label} plane error = {:.2} mm > 20 mm", max_plane_err * 1e3);
        assert!(m.swing_steps_landed >= 6, "expected running strides ({label}), got {}", m.swing_steps_landed);
    }
}

/// 2. At running speeds (4.0..5.5 m/s), a runner must exhibit a genuine flight phase (both feet off
/// the ground simultaneously); while walking (1.2 m/s), at least one foot must remain planted.
#[test]
fn hostile_running_has_flight_phase() {
    let dt = 1.0 / 60.0;

    // Running at 4.5 m/s and 5.5 m/s MUST have a recurring aerial/flight phase.
    for speed in [4.5_f64, 5.5_f64] {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let mut z = 0.0;
        let mut flight_frames = 0usize;
        let mut planted_frames = 0usize;

        for _ in 0..240 {
            z -= speed * dt;
            let motion = CharacterMotion {
                pelvis_nominal_world: DVec3::new(0.0, 0.88, z),
                character_rotation: DQuat::IDENTITY,
                velocity_local: DVec3::new(0.0, 0.0, -speed),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                    GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
                })
                .unwrap();

            let left_air = sol.left.stance != Stance::Planted;
            let right_air = sol.right.stance != Stance::Planted;
            if left_air && right_air {
                flight_frames += 1;
            }
            if !left_air || !right_air {
                planted_frames += 1;
            }
        }

        let m = solver.metrics();
        assert!(
            flight_frames >= 10,
            "running at {speed} m/s had only {flight_frames} flight frames (expected recurring flight phase)"
        );
        assert!(planted_frames >= 30, "running at {speed} m/s must still have ground contact phases");
        assert!(
            m.passes_gate_6(),
            "running at {speed} m/s violated Gate 6: slide={:.2} mm, vert={:.2} mm",
            m.max_planted_slide_m * 1e3,
            m.max_planted_vertical_error_m * 1e3
        );
    }

    // Walking at 1.2 m/s MUST NOT enter a flight phase (always at least one foot planted).
    let mut walk_solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let mut z = 0.0;
    let mut walk_flight_frames = 0usize;
    for _ in 0..240 {
        z -= 1.2 * dt;
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(0.0, 0.88, z),
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(0.0, 0.0, -1.2),
            grounded: true,
        };
        let sol = walk_solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
            })
            .unwrap();
        if sol.left.stance != Stance::Planted && sol.right.stance != Stance::Planted {
            walk_flight_frames += 1;
        }
    }
    assert_eq!(walk_flight_frames, 0, "walking at 1.2 m/s should never have both feet off ground");
    assert!(walk_solver.metrics().passes_gate_6());
}

/// 3. A physical 24 cm foot sole (heel -0.12 m to toe +0.12 m) on 20x28 cm stairs must neither
/// clip into the next riser (> 20 mm penetration) nor overhang off a tread edge (> 20 mm float).
#[test]
fn hostile_24cm_sole_on_20x28cm_stairs_no_riser_clipping() {
    let dt = 1.0 / 60.0;
    let sole_sample_offsets: [f64; 5] = [-0.12, -0.06, 0.0, 0.06, 0.12];

    for walk_speed in [0.50_f64, 0.85_f64] {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let mut z = 0.14;
        let mut max_planted_clip_m = 0.0_f64;
        let mut max_planted_overhang_m = 0.0_f64;
        let mut max_swing_clip_m = 0.0_f64;

        let half_steps = (2.5 / (walk_speed * dt)) as usize;
        for step_idx in 0..(2 * half_steps) {
            let going_up = step_idx < half_steps;
            let vz = if going_up { -walk_speed } else { walk_speed };
            z += vz * dt;
            let char_rot = if going_up { DQuat::IDENTITY } else { axis_angle(DVec3::Y, PI) };

            let motion = CharacterMotion {
                pelvis_nominal_world: DVec3::new(0.0, stair_height(z) + 0.88, z),
                character_rotation: char_rot,
                velocity_local: DVec3::new(0.0, 0.0, vz),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                    GroundHit::hit(DVec3::new(p.x, stair_height(p.z), p.z), DVec3::Y, 0)
                })
                .unwrap();

            for foot in [sol.left, sol.right] {
                let foot_fwd = rot_vec(foot.foot_rotation, DVec3::NEG_Z);
                for &off in &sole_sample_offsets {
                    let pt = foot.solved_sole_world + foot_fwd * off;
                    let surface_y = stair_height(pt.z);
                    let penetration = surface_y - pt.y; // > 0 means sole clipped into solid stair/riser
                    let float_gap = pt.y - surface_y; // > 0 means sole floats above lower tread

                    if foot.stance == Stance::Planted {
                        if penetration > max_planted_clip_m {
                            max_planted_clip_m = penetration;
                        }
                        if float_gap > max_planted_overhang_m {
                            max_planted_overhang_m = float_gap;
                        }
                    } else if foot.stance == Stance::Swing && penetration > max_swing_clip_m {
                        max_swing_clip_m = penetration;
                    }
                }
            }
        }

        assert!(solver.metrics().passes_gate_6(), "stairs speed={walk_speed} failed Gate 6: {:?}", solver.metrics());
        assert!(
            max_planted_clip_m <= 0.02,
            "24 cm planted sole clipped into stair riser by {:.1} mm (speed={walk_speed}, limit 20 mm)",
            max_planted_clip_m * 1e3
        );
        assert!(
            max_planted_overhang_m <= 0.02,
            "24 cm planted sole overhung stair nosing by {:.1} mm (speed={walk_speed}, limit 20 mm)",
            max_planted_overhang_m * 1e3
        );
        assert!(
            max_swing_clip_m <= 0.02,
            "24 cm swinging sole clipped into stair riser by {:.1} mm (speed={walk_speed}, limit 20 mm)",
            max_swing_clip_m * 1e3
        );
    }
}

/// 4. Halving dt (1/120 s vs 1/60 s) must yield consistent Gate 6 metrics, step cadence, pelvis
/// drop, and locomotion weights.
#[test]
fn hostile_dt_halving_consistency() {
    fn run_sim(steps_per_sec: usize) -> (eng_ik::Gate6Metrics, f64, eng_ik::LocomotionWeights) {
        let dt = 1.0 / (steps_per_sec as f64);
        let total_steps = 4 * steps_per_sec;
        let slope_rad = 22.0_f64.to_radians();
        let tan_s = libm::tan(slope_rad);
        let slope_normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));

        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let mut blender = LocomotionBlender::new(LocomotionConfig::default()).unwrap();
        let mut z = 0.0;
        let mut min_drop = 0.0_f64;

        for step in 0..total_steps {
            let t = (step as f64) * dt;
            let speed = if t < 2.0 { 1.3 } else { 4.2 };
            z -= speed * dt;
            let motion = CharacterMotion {
                pelvis_nominal_world: DVec3::new(0.0, -z * tan_s + 0.88, z),
                character_rotation: DQuat::IDENTITY,
                velocity_local: DVec3::new(0.0, 0.0, -speed),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                    GroundHit::hit(DVec3::new(p.x, -p.z * tan_s, p.z), slope_normal, 0)
                })
                .unwrap();
            min_drop = min_drop.min(sol.pelvis_offset_y);
            blender
                .step(
                    dt,
                    &LocomotionInput { ground_speed_mps: speed, crouch_ratio: 0.0, climbing: false, grounded: true },
                )
                .unwrap();
        }
        (solver.metrics(), min_drop, blender.weights())
    }

    let (m60, drop60, w60) = run_sim(60);
    let (m120, drop120, w120) = run_sim(120);

    assert!(m60.passes_gate_6(), "dt=1/60 failed Gate 6: {m60:?}");
    assert!(m120.passes_gate_6(), "dt=1/120 failed Gate 6: {m120:?}");

    let step_diff = m60.swing_steps_landed.abs_diff(m120.swing_steps_landed);
    let max_steps = m60.swing_steps_landed.max(m120.swing_steps_landed).max(1);
    assert!(
        (step_diff as f64) / (max_steps as f64) <= 0.25,
        "step count diverged on dt/2: 60Hz={} vs 120Hz={}",
        m60.swing_steps_landed,
        m120.swing_steps_landed
    );
    assert!(
        (drop60 - drop120).abs() < 0.035,
        "pelvis drop diverged on dt/2: 60Hz={:.4} m vs 120Hz={:.4} m",
        drop60,
        drop120
    );
    for (a, b) in w60.as_array().iter().zip(w120.as_array().iter()) {
        assert!((a - b).abs() < 0.01, "locomotion weight diverged on dt/2: {a} vs {b}");
    }
}

/// 5. Rotating the entire scene (slope, stairs, rolling deck, ladder) by an odd yaw (137.3 deg)
/// AND by an arbitrary 3D yaw+pitch+roll rotation must be invariant.
#[test]
fn hostile_rotational_invariance_odd_yaw_and_pitch() {
    let dt = 1.0 / 60.0;
    let q_yaw = axis_angle(DVec3::Y, 137.3_f64.to_radians());
    let q_3d = axis_angle(DVec3::Y, 137.3_f64.to_radians())
        * axis_angle(DVec3::X, 23.7_f64.to_radians())
        * axis_angle(DVec3::Z, -11.4_f64.to_radians());

    // Part A & B: Slope walk rotated by odd yaw AND by full 3D yaw+pitch+roll in world space.
    for (label, q_scene) in [("odd_yaw_137.3", q_yaw), ("full_3d_yaw_pitch_roll", q_3d)] {
        let slope_rad = 25.0_f64.to_radians();
        let tan_s = libm::tan(slope_rad);
        let base_normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));

        let mut base_solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let mut rot_solver = FootSolver::new(FootLockConfig::default()).unwrap();

        let mut z = 0.0;
        let mut max_sole_diff = 0.0_f64;
        let mut max_pelvis_diff = 0.0_f64;

        for _ in 0..180 {
            z -= 1.1 * dt;
            let base_pelvis = DVec3::new(0.0, -z * tan_s + 0.88, z);
            let base_vel = DVec3::new(0.0, 0.0, -1.1);
            let base_motion = CharacterMotion {
                pelvis_nominal_world: base_pelvis,
                character_rotation: DQuat::IDENTITY,
                velocity_local: base_vel,
                grounded: true,
            };
            let base_sol = base_solver
                .step_with_probe(dt, &MovingFrame::WORLD, &base_motion, |p| {
                    GroundHit::hit(DVec3::new(p.x, -p.z * tan_s, p.z), base_normal, 0)
                })
                .unwrap();

            let rot_motion = CharacterMotion {
                pelvis_nominal_world: rot_vec(q_scene, base_pelvis),
                character_rotation: q_scene,
                velocity_local: rot_vec(q_scene, base_vel),
                grounded: true,
            };
            let rot_normal = rot_vec(q_scene, base_normal);
            let rot_sol = rot_solver
                .step_with_probe(dt, &MovingFrame::WORLD, &rot_motion, |p_rot| {
                    let p_unrot = rot_vec(q_scene.conjugate(), p_rot);
                    let hit_unrot = DVec3::new(p_unrot.x, -p_unrot.z * tan_s, p_unrot.z);
                    GroundHit::hit(rot_vec(q_scene, hit_unrot), rot_normal, 0)
                })
                .unwrap();

            max_pelvis_diff = max_pelvis_diff.max((base_sol.pelvis_offset_y - rot_sol.pelvis_offset_y).abs());
            let l_unrot = rot_vec(q_scene.conjugate(), rot_sol.left.solved_sole_world);
            let r_unrot = rot_vec(q_scene.conjugate(), rot_sol.right.solved_sole_world);
            max_sole_diff = max_sole_diff.max(vlen(l_unrot - base_sol.left.solved_sole_world));
            max_sole_diff = max_sole_diff.max(vlen(r_unrot - base_sol.right.solved_sole_world));
        }

        assert!(rot_solver.metrics().passes_gate_6(), "{label}: Gate 6 failed: {:?}", rot_solver.metrics());
        assert!(
            max_sole_diff < 1e-6,
            "{label}: rotational invariance violated for soles: max_diff = {:.6} m",
            max_sole_diff
        );
        assert!(
            max_pelvis_diff < 1e-6,
            "{label}: rotational invariance violated for pelvis drop: max_diff = {:.6} m",
            max_pelvis_diff
        );
    }

    // Part C: Rolling deck & ladder rotated by q_3d.
    let spec = LadderSpec { pitch_rad: 62.0_f64.to_radians(), ..LadderSpec::default() };
    let rig = ClimberRig::default();
    let deck_base = MovingFrame::new(7, DVec3::new(1.0, 0.5, -2.0), axis_angle(DVec3::Z, 12.0_f64.to_radians()));
    let deck_rot = MovingFrame::new(7, rot_vec(q_3d, deck_base.position), q_3d * deck_base.rotation);
    let phase = ClimbPhase { climb_distance_m: 0.77, ..ClimbPhase::default() };
    let lad_base = solve_ladder_ik(&spec, &deck_base, &phase, &rig).unwrap();
    let lad_rot = solve_ladder_ik(&spec, &deck_rot, &phase, &rig).unwrap();

    for (a, b) in [
        (lad_base.left_hand.ik.end_pos, lad_rot.left_hand.ik.end_pos),
        (lad_base.right_hand.ik.mid_pos, lad_rot.right_hand.ik.mid_pos),
        (lad_base.left_foot.ik.end_pos, lad_rot.left_foot.ik.end_pos),
        (lad_base.right_foot.ik.mid_pos, lad_rot.right_foot.ik.mid_pos),
    ] {
        let diff = vlen(rot_vec(q_3d.conjugate(), b) - a);
        assert!(diff < 1e-9, "ladder rotational invariance error = {diff}");
    }
}

/// 6. Translating the entire scene 100 km away must not cause precision collapse.
#[test]
fn hostile_translation_100km_precision() {
    let offset = DVec3::new(100_000.0, 25_000.0, -100_000.0);
    let dt = 1.0 / 60.0;

    // 2-bone IK at 100 km
    let root0 = DVec3::new(0.2, 1.0, -0.3);
    let target0 = root0 + DVec3::new(0.15, -0.72, -0.18);
    let c0 = TwoBoneChain::from_joints(
        root0,
        root0 + DVec3::new(0.0, -0.44, -0.05),
        root0 + DVec3::new(0.0, -0.88, 0.0),
        target0,
        DVec3::NEG_Z,
    );
    let c_far = TwoBoneChain::from_joints(
        root0 + offset,
        root0 + offset + DVec3::new(0.0, -0.44, -0.05),
        root0 + offset + DVec3::new(0.0, -0.88, 0.0),
        target0 + offset,
        DVec3::NEG_Z,
    );
    let s0 = solve_two_bone_ik(&c0).unwrap();
    let s_far = solve_two_bone_ik(&c_far).unwrap();
    assert!(s_far.end_error_m < 1e-8, "2-bone 100km end_error = {}", s_far.end_error_m);
    assert!(vlen((s_far.mid_pos - offset) - s0.mid_pos) < 1e-8);
    assert!(vlen((s_far.end_pos - offset) - s0.end_pos) < 1e-8);

    // FootSolver on rolling deck + stairs at 100 km
    let mut solver0 = FootSolver::new(FootLockConfig::default()).unwrap();
    let mut solver_far = FootSolver::new(FootLockConfig::default()).unwrap();
    let mut z = 0.0;
    let mut max_diff = 0.0_f64;

    for i in 0..180 {
        let t = (i as f64) * dt;
        z -= 0.9 * dt;
        let deck_rot = axis_angle(DVec3::Z, 12.0_f64.to_radians() * libm::sin(1.3 * t));
        let f0 = MovingFrame::new(5, DVec3::new(0.0, 0.3 * libm::sin(t), -1.0 * t), deck_rot);
        let f_far = MovingFrame::new(5, f0.position + offset, deck_rot);
        let deck_up = f0.dir_to_world(DVec3::Y);

        let m0 = CharacterMotion {
            pelvis_nominal_world: f0.point_to_world(DVec3::new(0.0, 0.0, z)) + DVec3::Y * 0.88,
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(0.0, 0.0, -0.9),
            grounded: true,
        };
        let m_far = CharacterMotion { pelvis_nominal_world: m0.pelvis_nominal_world + offset, ..m0 };

        let r0 = solver0
            .step_with_probe(dt, &f0, &m0, |p| {
                let pl = f0.point_to_local(p);
                GroundHit::hit(f0.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, 5)
            })
            .unwrap();
        let r_far = solver_far
            .step_with_probe(dt, &f_far, &m_far, |p| {
                let pl = f_far.point_to_local(p);
                GroundHit::hit(f_far.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, 5)
            })
            .unwrap();

        max_diff = max_diff.max(vlen((r_far.left.solved_sole_world - offset) - r0.left.solved_sole_world));
        max_diff = max_diff.max(vlen((r_far.right.solved_sole_world - offset) - r0.right.solved_sole_world));
    }

    assert!(solver_far.metrics().passes_gate_6());
    assert!(max_diff < 1e-6, "100 km translation precision drift = {max_diff:.9} m");

    // Static world frame at 100 km (all coordinates large directly in MovingFrame::WORLD)
    let mut world_far = FootSolver::new(FootLockConfig::default()).unwrap();
    let mut z_w = 0.0;
    for _ in 0..120 {
        z_w -= 1.0 * dt;
        let m = CharacterMotion {
            pelvis_nominal_world: offset + DVec3::new(0.0, 0.88, z_w),
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(0.0, 0.0, -1.0),
            grounded: true,
        };
        let sol = world_far
            .step_with_probe(dt, &MovingFrame::WORLD, &m, |p| {
                GroundHit::hit(DVec3::new(p.x, offset.y, p.z), DVec3::Y, 0)
            })
            .unwrap();
        assert!(sol.left.solved_sole_world.is_finite());
    }
    assert!(world_far.metrics().passes_gate_6());

    // Ladder at 100 km
    let spec = LadderSpec::default();
    let rig = ClimberRig::default();
    let phase = ClimbPhase::default();
    let l0 = solve_ladder_ik(&spec, &MovingFrame::WORLD, &phase, &rig).unwrap();
    let l_far = solve_ladder_ik(&spec, &MovingFrame::new(0, offset, DQuat::IDENTITY), &phase, &rig).unwrap();
    assert!(vlen((l_far.left_hand.ik.end_pos - offset) - l0.left_hand.ik.end_pos) < 1e-8);
}

/// 7a. Near-zero / subnormal bone lengths must never produce NaN or Inf.
#[test]
fn hostile_near_zero_bone_lengths() {
    for &len in &[1e-200_f64, 1e-100_f64, 1e-15_f64, 1e-9_f64, 1e-4_f64] {
        let chain = TwoBoneChain {
            root: DVec3::new(0.0, 1.0, 0.0),
            mid: DVec3::new(0.0, 1.0 - len, 0.0),
            end: DVec3::new(0.0, 1.0 - 2.0 * len, 0.0),
            target: DVec3::new(0.0, 1.0 - 1.5 * len, -0.2 * len),
            pole_hint: DVec3::NEG_Z,
            upper_len: len,
            lower_len: len,
            soft_limit_ratio: 0.985,
            local_bone_axis: DVec3::NEG_Y,
            local_pole_axis: DVec3::NEG_Z,
        };
        if let Ok(sol) = solve_two_bone_ik(&chain) {
            assert!(
                sol.mid_pos.is_finite()
                    && sol.end_pos.is_finite()
                    && sol.bend_angle_rad.is_finite()
                    && sol.upper_rotation.is_finite()
                    && sol.lower_rotation.is_finite(),
                "near-zero bone len={len:e} produced NaN/Inf: {sol:?}"
            );
        }
    }
}

/// 7b. Supersonic 1000 m/s impulse step must not produce NaN or falsely report a planted foot
/// sliding metres across the floor.
#[test]
fn hostile_1000_mps_step() {
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let dt = 1.0 / 60.0;
    let mut z = 0.0;

    // Establish normal stance first.
    for _ in 0..10 {
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(0.0, 0.88, z),
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::ZERO,
            grounded: true,
        };
        solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
            })
            .unwrap();
    }

    // Sudden 1000 m/s step for 10 frames!
    for _ in 0..10 {
        z -= 1000.0 * dt;
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(0.0, 0.88, z),
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(0.0, 0.0, -1000.0),
            grounded: true,
        };
        let sol = solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
            })
            .unwrap();
        assert!(sol.pelvis_world.is_finite());
        assert!(sol.left.solved_sole_world.is_finite());
        assert!(sol.right.solved_sole_world.is_finite());
    }

    let m = solver.metrics();
    assert!(
        m.passes_gate_6(),
        "1000 m/s step dragged a 'Planted' foot: slide={:.2} mm, vert={:.2} mm",
        m.max_planted_slide_m * 1e3,
        m.max_planted_vertical_error_m * 1e3
    );
}

/// 7c. Sudden 5 m cliff drop: a foot over an unreachable drop must not claim Stance::Planted 5 m
/// below the leg's reach, and must recover cleanly on landing.
#[test]
fn hostile_sudden_cliff_drop() {
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let dt = 1.0 / 60.0;
    let cliff_y = |z: f64| -> f64 { if z > -1.0 { 0.0 } else { -5.0 } };

    let mut z = 0.0;
    // Walk right up to and over the cliff edge while controller still reports grounded=true for a moment.
    for _ in 0..95 {
        z -= 1.0 * dt;
        let pelvis_y = if z > -1.2 { 0.88 } else { -5.0 + 0.88 };
        let grounded = z > -1.05 || z <= -1.2;
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(0.0, pelvis_y, z),
            character_rotation: DQuat::IDENTITY,
            velocity_local: DVec3::new(0.0, 0.0, -1.0),
            grounded,
        };
        let sol = solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, cliff_y(p.z), p.z), DVec3::Y, 0)
            })
            .unwrap();
        assert!(sol.pelvis_world.is_finite());
        assert!(sol.left.solved_sole_world.is_finite());
        assert!(sol.right.solved_sole_world.is_finite());
    }

    let m = solver.metrics();
    assert!(
        m.passes_gate_6(),
        "sudden 5 m cliff drop violated Gate 6: slide={:.2} mm, vert={:.2} mm",
        m.max_planted_slide_m * 1e3,
        m.max_planted_vertical_error_m * 1e3
    );
}

/// 7d. Steep 45 deg slope (up, down, across) must pass Gate 6 and clamp ankle within ROM.
#[test]
fn hostile_steep_45_deg_slope() {
    let slope_rad = 45.0_f64.to_radians();
    let tan_s = libm::tan(slope_rad);
    let slope_normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));
    let cfg = FootLockConfig::default();
    let mut solver = FootSolver::new(cfg.clone()).unwrap();
    let dt = 1.0 / 60.0;

    let mut x = 0.0;
    let mut z = 0.0;
    let mut max_plane_err = 0.0_f64;

    for i in 0..360 {
        let (vx, vz, yaw) = if i < 120 {
            (0.0, -1.0, 0.0)
        } else if i < 240 {
            (0.0, 1.0, PI)
        } else {
            (1.0, 0.0, -0.5 * PI)
        };
        x += vx * dt;
        z += vz * dt;
        let motion = CharacterMotion {
            pelvis_nominal_world: DVec3::new(x, -z * tan_s + 0.88, z),
            character_rotation: axis_angle(DVec3::Y, yaw),
            velocity_local: DVec3::new(vx, 0.0, vz),
            grounded: true,
        };
        let sol = solver
            .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                GroundHit::hit(DVec3::new(p.x, -p.z * tan_s, p.z), slope_normal, 0)
            })
            .unwrap();
        for f in [sol.left, sol.right] {
            assert!(f.ankle_pitch_rad.abs() <= cfg.max_ankle_pitch_rad + 1e-9);
            assert!(f.ankle_roll_rad.abs() <= cfg.max_ankle_roll_rad + 1e-9);
            if f.stance == Stance::Planted {
                max_plane_err = max_plane_err.max(f.solved_sole_world.dot(slope_normal).abs());
            }
        }
    }

    assert!(solver.metrics().passes_gate_6(), "45 deg slope failed Gate 6: {:?}", solver.metrics());
    assert!(max_plane_err <= 0.02, "45 deg slope plane err = {:.2} mm", max_plane_err * 1e3);
}

/// 7e. 10,000-step long soak mixing walking, sprinting, turns, rolling deck, and ladder IK.
#[test]
fn hostile_10000_step_soak() {
    let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
    let mut blender = LocomotionBlender::new(LocomotionConfig::default()).unwrap();
    let ladder = LadderSpec { pitch_rad: 58.0_f64.to_radians(), ..LadderSpec::default() };
    let rig = ClimberRig::default();
    let dt = 1.0 / 60.0;

    let mut lx = 0.0;
    let mut lz = 0.0;

    for i in 0..10_000 {
        let t = (i as f64) * dt;
        let deck_rot = axis_angle(DVec3::Z, 15.0_f64.to_radians() * libm::sin(1.1 * t))
            * axis_angle(DVec3::X, 10.0_f64.to_radians() * libm::cos(0.7 * t));
        let frame =
            MovingFrame::new(77, DVec3::new(2.0 * libm::sin(0.3 * t), 0.7 * libm::cos(0.9 * t), -1.5 * t), deck_rot);
        let deck_up = frame.dir_to_world(DVec3::Y);

        // Alternate idle, walk, run, and turning every ~3 seconds.
        let phase_slot = (i / 180) % 4;
        let (speed, yaw) = match phase_slot {
            0 => (0.0, 0.3 * libm::sin(t)),
            1 => (1.4, 0.5 * t),
            2 => (5.2, 0.2 * libm::sin(0.4 * t)),
            _ => (0.8, -0.4 * t),
        };
        let char_rot = axis_angle(DVec3::Y, yaw);
        let fwd_w = rot_vec(char_rot, DVec3::NEG_Z);
        let fwd_l = frame.dir_to_local(fwd_w);
        let vel_l = DVec3::new(fwd_l.x, 0.0, fwd_l.z);
        let vel_l = if vlen(vel_l) > 1e-6 { vel_l * (speed / vlen(vel_l)) } else { DVec3::ZERO };
        lx += vel_l.x * dt;
        lz += vel_l.z * dt;

        let motion = CharacterMotion {
            pelvis_nominal_world: frame.point_to_world(DVec3::new(lx, 0.0, lz)) + DVec3::Y * 0.88,
            character_rotation: char_rot,
            velocity_local: vel_l,
            grounded: true,
        };
        let sol = solver
            .step_with_probe(dt, &frame, &motion, |p| {
                let pl = frame.point_to_local(p);
                GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, 77)
            })
            .unwrap();

        assert!(sol.pelvis_world.is_finite());
        for q in [sol.left.foot_rotation, sol.right.foot_rotation, sol.left.leg_ik.upper_rotation] {
            let n = libm::sqrt(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w);
            assert!((n - 1.0).abs() < 1e-9, "quaternion norm drift at step {i}: {n}");
        }

        let w = blender
            .step(dt, &LocomotionInput { ground_speed_mps: speed, crouch_ratio: 0.0, climbing: false, grounded: true })
            .unwrap();
        assert!((w.sum() - 1.0).abs() < 1e-12);

        if i % 50 == 0 {
            let climb = solve_ladder_ik(
                &ladder,
                &frame,
                &ClimbPhase { climb_distance_m: 0.3 + 2.5 * libm::fabs(libm::sin(0.2 * t)), ..ClimbPhase::default() },
                &rig,
            )
            .unwrap();
            assert!(climb.left_hand.ik.end_pos.is_finite());
        }
    }

    let m = solver.metrics();
    assert!(
        m.passes_gate_6(),
        "10,000-step soak failed Gate 6: slide={:.2} mm, vert={:.2} mm",
        m.max_planted_slide_m * 1e3,
        m.max_planted_vertical_error_m * 1e3
    );
}
