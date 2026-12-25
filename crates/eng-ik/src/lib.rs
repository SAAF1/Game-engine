//! `eng-ik` — Bevy-free, bit-exact deterministic procedural 2-bone IK, moving-frame foot-locking,
//! ladder placement, and locomotion pose blending.
//!
//! Conventions:
//! - SI units throughout (`m`, `s`, `rad`).
//! - Right-handed Y-up coordinates (`+Y` up, `-Z` forward/north, `+X` right).
//! - Double precision (`f64`, `glam::DVec3`, `glam::DQuat`) with pure-Rust `libm` transcendentals
//!   for bit-exact cross-platform determinism across Linux x86_64 and Apple Silicon.
//! - Zero Bevy dependency and zero game-specific vocabulary in any public API (M3 Gate 1 & Gate 6).

pub mod blend;
pub mod error;
pub mod foot_lock;
pub mod ladder;
mod math;
pub mod two_bone;

pub use blend::{
    JointTransform, LocomotionBlender, LocomotionConfig, LocomotionInput, LocomotionWeights, PoseClip,
    apply_additive_layer, apply_additive_layer_into, blend_poses, blend_poses_into,
};
pub use error::IkError;
pub use foot_lock::{
    CharacterMotion, FootLockConfig, FootSide, FootSolver, FootState, Gate6Metrics, GroundHit, LowerBodyInput,
    LowerBodySolution, MovingFrame, SolvedFoot, Stance, align_foot_to_normal, required_pelvis_drop_for_leg,
};
pub use ladder::{
    ClimbPhase, ClimberRig, LadderLimbTarget, LadderSpec, LadderTargets, MAX_LADDER_PITCH_RAD, MIN_LADDER_PITCH_RAD,
    solve_ladder_ik,
};
pub use two_bone::{DEFAULT_SOFT_LIMIT_RATIO, TwoBoneChain, TwoBoneSolution, soft_effective_reach, solve_two_bone_ik};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{quat_angle_between, quat_from_axis_angle, quat_from_basis, rotate_vec, try_normalize, vec_len};
    use glam::{DQuat, DVec3};
    use std::f64::consts::PI;

    #[test]
    fn shepperd_basis_all_four_branches() {
        let cases = [
            // trace > 0 (identity & small angles)
            (DVec3::X, DVec3::Y, DVec3::Z),
            // m00 dominant (180 deg around X)
            (DVec3::X, DVec3::NEG_Y, DVec3::NEG_Z),
            // m11 dominant (180 deg around Y)
            (DVec3::NEG_X, DVec3::Y, DVec3::NEG_Z),
            // m22 dominant (180 deg around Z)
            (DVec3::NEG_X, DVec3::NEG_Y, DVec3::Z),
            // 90 deg around Y
            (DVec3::NEG_Z, DVec3::Y, DVec3::X),
            // arbitrary compound rotation
            {
                let q = quat_from_axis_angle(DVec3::new(1.0, 2.0, -0.5), 1.73);
                (rotate_vec(q, DVec3::X), rotate_vec(q, DVec3::Y), rotate_vec(q, DVec3::Z))
            },
        ];

        for (cx, cy, cz) in cases {
            let q = quat_from_basis(cx, cy, cz);
            assert!(vec_len(rotate_vec(q, DVec3::X) - cx) < 1e-12);
            assert!(vec_len(rotate_vec(q, DVec3::Y) - cy) < 1e-12);
            assert!(vec_len(rotate_vec(q, DVec3::Z) - cz) < 1e-12);
        }
    }

    #[test]
    fn two_bone_100_targets_exact_reach_and_bone_lengths() {
        let l1: f64 = 0.44;
        let l2: f64 = 0.41;
        let root = DVec3::new(0.2, 1.1, -0.3);
        let soft_ratio = 0.985;
        let max_soft = soft_ratio * (l1 + l2);
        let min_safe = (l1 - l2).abs() + 0.05;

        for i in 0..100 {
            let fi = i as f64;
            let frac = 0.05 + 0.90 * ((i % 20) as f64 / 19.0);
            let dist = min_safe + frac * (max_soft - min_safe);
            let azimuth = fi * 0.618_033_988_7 * 2.0 * PI;
            let elev = -1.2 + 2.0 * ((i / 20) as f64 / 4.0);
            let dir = try_normalize(DVec3::new(
                libm::cos(elev) * libm::cos(azimuth),
                libm::sin(elev),
                libm::cos(elev) * libm::sin(azimuth),
            ))
            .unwrap();
            let target = root + dir * dist;
            let pole_hint = DVec3::new(libm::sin(fi * 0.37), 0.25, -libm::cos(fi * 0.37));

            let chain = TwoBoneChain {
                root,
                mid: root + DVec3::NEG_Y * l1,
                end: root + DVec3::NEG_Y * (l1 + l2),
                target,
                pole_hint,
                upper_len: l1,
                lower_len: l2,
                soft_limit_ratio: soft_ratio,
                local_bone_axis: DVec3::NEG_Y,
                local_pole_axis: DVec3::NEG_Z,
            };

            let sol = solve_two_bone_ik(&chain).expect("valid chain");
            assert!(!sol.soft_clamped);
            assert!(!sol.unreachable);
            assert!(sol.end_error_m < 1e-9, "target {i}: end_error_m = {} >= 1e-9", sol.end_error_m);

            let got_l1 = vec_len(sol.mid_pos - sol.root_pos);
            let got_l2 = vec_len(sol.end_pos - sol.mid_pos);
            assert!((got_l1 - l1).abs() < 1e-12, "upper length drift: {}", (got_l1 - l1).abs());
            assert!((got_l2 - l2).abs() < 1e-12, "lower length drift: {}", (got_l2 - l2).abs());

            // Verify bone rotations map local_bone_axis onto solved bone vectors.
            let upper_from_q = rotate_vec(sol.upper_rotation, DVec3::NEG_Y);
            let lower_from_q = rotate_vec(sol.lower_rotation, DVec3::NEG_Y);
            let upper_dir = (sol.mid_pos - sol.root_pos) / l1;
            let lower_dir = (sol.end_pos - sol.mid_pos) / l2;
            assert!(vec_len(upper_from_q - upper_dir) < 1e-12);
            assert!(vec_len(lower_from_q - lower_dir) < 1e-12);

            // Verify mid joint lies in the pole half-plane.
            let pole_perp = pole_hint - dir * pole_hint.dot(dir);
            if vec_len(pole_perp) > 1e-6 {
                assert!((sol.mid_pos - sol.root_pos).dot(pole_perp) >= -1e-12);
            }

            // Textbook law of cosines verification for knee flexion angle:
            // d^2 = L1^2 + L2^2 + 2*L1*L2*cos(bend_angle)  (since interior angle = pi - bend_angle)
            let expected_cos_bend = (dist * dist - l1 * l1 - l2 * l2) / (2.0 * l1 * l2);
            let expected_bend = libm::acos(expected_cos_bend.clamp(-1.0, 1.0));
            assert!(
                (sol.bend_angle_rad - expected_bend).abs() < 1e-11,
                "bend mismatch: got {}, expected {}",
                sol.bend_angle_rad,
                expected_bend
            );
        }
    }

    #[test]
    fn two_bone_soft_extension_c1_smooth_anti_pop() {
        let l1 = 0.44;
        let l2 = 0.44;
        let max_reach = l1 + l2;
        let soft_ratio = 0.985;
        let d_soft = soft_ratio * max_reach;
        let root = DVec3::new(0.0, 1.0, 0.0);

        let steps = 1000;
        let d_start = 0.70;
        let d_end = 1.50;
        let dd = (d_end - d_start) / (steps as f64);

        let mut prev_reach = 0.0;
        let mut prev_bend = PI;
        let mut prev_slope: Option<f64> = None;

        for k in 0..=steps {
            let d = d_start + (k as f64) * dd;
            let chain = TwoBoneChain {
                root,
                mid: root + DVec3::new(0.0, -l1, -0.05),
                end: root + DVec3::new(0.0, -max_reach, 0.0),
                target: root + DVec3::new(0.0, -d, 0.0),
                pole_hint: DVec3::NEG_Z,
                upper_len: l1,
                lower_len: l2,
                soft_limit_ratio: soft_ratio,
                local_bone_axis: DVec3::NEG_Y,
                local_pole_axis: DVec3::NEG_Z,
            };
            let sol = solve_two_bone_ik(&chain).unwrap();

            assert!(sol.bend_angle_rad.is_finite() && sol.bend_angle_rad > 0.01);
            assert!(sol.effective_reach_m < max_reach);

            if d <= d_soft {
                assert!(sol.end_error_m < 1e-12);
                assert!(!sol.soft_clamped);
            } else {
                assert!(sol.soft_clamped);
            }

            if k > 0 {
                // Strictly monotonic reach and smooth strictly decreasing bend angle.
                assert!(sol.effective_reach_m >= prev_reach - 1e-15);
                assert!(sol.bend_angle_rad <= prev_bend + 1e-15);

                let slope = (sol.effective_reach_m - prev_reach) / dd;
                if let Some(ps) = prev_slope {
                    // C^1 continuity: derivative of effective reach changes smoothly without any jump.
                    assert!((slope - ps).abs() < 0.08, "slope jump at d={d:.5}: prev={ps:.5}, curr={slope:.5}");
                }
                prev_slope = Some(slope);
            }
            prev_reach = sol.effective_reach_m;
            prev_bend = sol.bend_angle_rad;
        }

        // Verify exact C^1 left/right derivative match at d_soft.
        let eps = 1e-6;
        let left_deriv = (soft_effective_reach(d_soft, l1, l2, soft_ratio)
            - soft_effective_reach(d_soft - eps, l1, l2, soft_ratio))
            / eps;
        let right_deriv = (soft_effective_reach(d_soft + eps, l1, l2, soft_ratio)
            - soft_effective_reach(d_soft, l1, l2, soft_ratio))
            / eps;
        assert!((left_deriv - 1.0).abs() < 1e-6);
        assert!((right_deriv - 1.0).abs() < 1e-3);

        // Extreme far target still never NaNs or snaps straight.
        let far = soft_effective_reach(10_000.0, l1, l2, soft_ratio);
        assert!(far.is_finite() && far < max_reach);
    }

    #[test]
    fn two_bone_degenerate_and_unreachable_inputs() {
        let root = DVec3::new(1.0, 2.0, 3.0);
        // Collinear pole hint and coincident target == root.
        let chain = TwoBoneChain {
            root,
            mid: root + DVec3::new(0.0, -0.4, 0.0),
            end: root + DVec3::new(0.0, -0.8, 0.0),
            target: root,
            pole_hint: DVec3::NEG_Y,
            upper_len: 0.4,
            lower_len: 0.4,
            soft_limit_ratio: 0.985,
            local_bone_axis: DVec3::NEG_Y,
            local_pole_axis: DVec3::NEG_Z,
        };
        let sol = solve_two_bone_ik(&chain).unwrap();
        assert!(sol.mid_pos.is_finite() && sol.end_pos.is_finite());
        assert!((vec_len(sol.mid_pos - sol.root_pos) - 0.4).abs() < 1e-12);
        assert!((vec_len(sol.end_pos - sol.mid_pos) - 0.4).abs() < 1e-12);
    }

    /// Independent analytical stair height function: 20 cm riser x 28 cm tread along -Z.
    fn stair_height(z: f64) -> f64 {
        let forward_dist = -z;
        if forward_dist <= 0.0 {
            0.0
        } else {
            let step_idx = libm::floor(forward_dist / 0.28).min(6.0);
            step_idx * 0.20
        }
    }

    #[test]
    fn gate6_stairs_up_and_down_20cm_by_28cm() {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let dt = 1.0 / 60.0;
        let nominal_pelvis_h = 0.88;
        let frame = MovingFrame::WORLD;

        let mut z = 0.10;
        let mut max_truth_vert_err = 0.0_f64;
        let mut min_pelvis_drop = 0.0_f64;

        // Phase 1: Walk UP 6 stairs (300 steps = 5 s at 0.50 m/s -> 2.5 m forward, climbing all 6 risers).
        // Phase 2: Walk DOWN back to bottom (300 steps = 5 s at 0.50 m/s).
        for step_idx in 0..600 {
            let going_up = step_idx < 300;
            let vz = if going_up { -0.50 } else { 0.50 };
            z += vz * dt;
            let char_rot = if going_up { DQuat::IDENTITY } else { quat_from_axis_angle(DVec3::Y, PI) };

            // Capsule rides smoothly over the stair line (typical physics capsule behavior).
            let ground_under_center = stair_height(z);
            let pelvis_nominal = DVec3::new(0.0, ground_under_center + nominal_pelvis_h, z);
            let vel_local = DVec3::new(0.0, 0.0, vz);

            let motion = CharacterMotion {
                pelvis_nominal_world: pelvis_nominal,
                character_rotation: char_rot,
                velocity_local: vel_local,
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &frame, &motion, |probe| {
                    let h = stair_height(probe.z);
                    GroundHit::hit(DVec3::new(probe.x, h, probe.z), DVec3::Y, 0)
                })
                .unwrap();

            if sol.pelvis_offset_y < min_pelvis_drop {
                min_pelvis_drop = sol.pelvis_offset_y;
            }

            // Independent ground-truth check against analytical stair surface for every planted foot!
            for foot in [sol.left, sol.right] {
                if foot.stance == Stance::Planted {
                    let truth_y = stair_height(foot.solved_sole_world.z);
                    let err = (foot.solved_sole_world.y - truth_y).abs();
                    if err > max_truth_vert_err {
                        max_truth_vert_err = err;
                    }
                }
            }
        }

        let m = solver.metrics();
        assert!(m.passes_gate_6(), "Gate 6 failed on stairs: {m:?}");
        assert!(m.max_planted_slide_m <= 0.001, "stair slide = {:.4} mm > 1 mm", m.max_planted_slide_m * 1e3);
        assert!(
            m.max_planted_vertical_error_m <= 0.001,
            "stair vertical error = {:.4} mm > 1 mm",
            m.max_planted_vertical_error_m * 1e3
        );
        assert!(
            max_truth_vert_err <= 0.001,
            "independent stair surface vertical error = {:.4} mm > 1 mm",
            max_truth_vert_err * 1e3
        );
        assert!(min_pelvis_drop < -0.05, "expected pelvis drop on split-step stairs, got {min_pelvis_drop:.4} m");
        assert!(m.swing_steps_landed >= 6, "expected multiple stair steps, got {}", m.swing_steps_landed);
    }

    #[test]
    fn gate6_slope_30_deg_up_down_and_across() {
        let slope_rad = 30.0_f64.to_radians();
        let tan_s = libm::tan(slope_rad);
        // Plane rises along -Z: y(x, z) = -z * tan(30 deg).
        // Outward normal: (0, cos 30, sin 30) (tilts backward toward +Z).
        let slope_normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));
        let slope_y = |z: f64| -> f64 { -z * tan_s };

        let dt = 1.0 / 60.0;
        let frame = MovingFrame::WORLD;
        let nominal_pelvis_h = 0.88;

        // Subtest A: Walk UP, then DOWN, then SIDEWAYS ACROSS the 30 deg slope.
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let mut pos_x = 0.0;
        let mut pos_z = 0.0;
        let mut max_plane_err = 0.0_f64;
        let mut saw_up_pitch = false;
        let mut saw_down_pitch = false;
        let mut saw_side_roll = false;

        for step_idx in 0..540 {
            let (vx, vz, yaw) = if step_idx < 180 {
                (0.0, -0.80, 0.0) // Uphill (-Z)
            } else if step_idx < 360 {
                (0.0, 0.80, PI) // Downhill (+Z)
            } else {
                (0.80, 0.0, -0.5 * PI) // Sideways across slope (+X)
            };
            pos_x += vx * dt;
            pos_z += vz * dt;
            let char_rot = quat_from_axis_angle(DVec3::Y, yaw);
            let pelvis_nominal = DVec3::new(pos_x, slope_y(pos_z) + nominal_pelvis_h, pos_z);
            let vel_local = DVec3::new(vx, 0.0, vz);

            let motion = CharacterMotion {
                pelvis_nominal_world: pelvis_nominal,
                character_rotation: char_rot,
                velocity_local: vel_local,
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &frame, &motion, |probe| {
                    GroundHit::hit(DVec3::new(probe.x, slope_y(probe.z), probe.z), slope_normal, 0)
                })
                .unwrap();

            for foot in [sol.left, sol.right] {
                if foot.stance == Stance::Planted {
                    // Independent signed distance to the analytical 30 deg plane through origin.
                    let plane_dist = foot.solved_sole_world.dot(slope_normal).abs();
                    if plane_dist > max_plane_err {
                        max_plane_err = plane_dist;
                    }
                    if step_idx == 120 && (foot.ankle_pitch_rad - slope_rad).abs() < 0.01 {
                        saw_up_pitch = true;
                    }
                    if step_idx == 300 && (foot.ankle_pitch_rad + slope_rad).abs() < 0.01 {
                        saw_down_pitch = true;
                    }
                    if step_idx == 480 && (foot.ankle_roll_rad.abs() - slope_rad).abs() < 0.01 {
                        saw_side_roll = true;
                    }
                }
            }
        }

        let m = solver.metrics();
        assert!(m.passes_gate_6(), "Gate 6 failed on 30 deg slope: {m:?}");
        assert!(m.max_planted_slide_m <= 0.001, "slope slide = {:.4} mm", m.max_planted_slide_m * 1e3);
        assert!(m.max_planted_vertical_error_m <= 0.001, "slope vert = {:.4} mm", m.max_planted_vertical_error_m * 1e3);
        assert!(max_plane_err <= 0.001, "independent plane dist = {:.4} mm", max_plane_err * 1e3);
        assert!(saw_up_pitch, "ankle pitch did not align to +30 deg uphill");
        assert!(saw_down_pitch, "ankle pitch did not align to -30 deg downhill");
        assert!(saw_side_roll, "ankle roll did not align to 30 deg cross-slope");

        // Subtest B: Vertical 90 deg stair riser normal must clamp smoothly to anatomical ankle ROM.
        let cfg = FootLockConfig::default();
        let (_, pitch, roll) =
            align_foot_to_normal(DVec3::NEG_Z, DVec3::Y, DVec3::Z, cfg.max_ankle_pitch_rad, cfg.max_ankle_roll_rad);
        assert!((pitch.abs() - cfg.max_ankle_pitch_rad).abs() < 1e-6);
        assert!(roll.abs() < 1e-6);
    }

    #[test]
    fn gate6_rolling_and_translating_deck_600_step_soak() {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let dt = 1.0 / 60.0;
        let nominal_pelvis_h = 0.88;
        let roll_amp = 15.0_f64.to_radians();
        let pitch_amp = 10.0_f64.to_radians();

        let mut local_x = 0.0;
        let mut local_z = 0.0;
        let mut max_deck_plane_err = 0.0_f64;

        for step_idx in 0..600 {
            let t = (step_idx as f64) * dt;
            // Moving platform: simultaneous heave, surge, sway, +/-15 deg roll, +/-10 deg pitch.
            let deck_pos =
                DVec3::new(1.2 * libm::sin(0.5 * t), 0.85 * libm::sin(1.1 * t), -2.0 * t + 0.6 * libm::cos(0.7 * t));
            let roll = roll_amp * libm::sin(1.4 * t);
            let pitch = pitch_amp * libm::cos(0.95 * t);
            let deck_rot = quat_from_axis_angle(DVec3::Z, roll) * quat_from_axis_angle(DVec3::X, pitch);
            let frame = MovingFrame::new(42, deck_pos, deck_rot);

            // First 5 s: walk diagonally across the rolling deck; last 5 s: stand planted!
            let (vx, vz) = if step_idx < 300 { (0.25, -0.95) } else { (0.0, 0.0) };
            local_x += vx * dt;
            local_z += vz * dt;

            let deck_up = frame.dir_to_world(DVec3::Y);
            let deck_spot_world = frame.point_to_world(DVec3::new(local_x, 0.0, local_z));
            // Character stands upright in world space (+Y up) while riding the rolling deck.
            let pelvis_nominal = deck_spot_world + DVec3::Y * nominal_pelvis_h;
            let char_rot = DQuat::IDENTITY;

            let motion = CharacterMotion {
                pelvis_nominal_world: pelvis_nominal,
                character_rotation: char_rot,
                velocity_local: DVec3::new(vx, 0.0, vz),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &frame, &motion, |probe| {
                    let p_local = frame.point_to_local(probe);
                    let hit_world = frame.point_to_world(DVec3::new(p_local.x, 0.0, p_local.z));
                    GroundHit::hit(hit_world, deck_up, frame.platform_id)
                })
                .unwrap();

            // Independent check: every planted sole lies squarely on the moving deck plane y_local == 0!
            for foot in [sol.left, sol.right] {
                if foot.stance == Stance::Planted {
                    let sole_local = frame.point_to_local(foot.solved_sole_world);
                    if sole_local.y.abs() > max_deck_plane_err {
                        max_deck_plane_err = sole_local.y.abs();
                    }
                }
            }
        }

        let m = solver.metrics();
        assert!(m.passes_gate_6(), "Gate 6 failed on rolling deck: {m:?}");
        assert!(m.max_planted_slide_m <= 0.001, "rolling deck slide = {:.4} mm", m.max_planted_slide_m * 1e3);
        assert!(
            m.max_planted_vertical_error_m <= 0.001,
            "rolling deck vert = {:.4} mm",
            m.max_planted_vertical_error_m * 1e3
        );
        assert!(max_deck_plane_err <= 0.001, "independent deck-plane err = {:.4} mm", max_deck_plane_err * 1e3);
        assert!(m.planted_samples >= 900);
        assert!(m.swing_steps_landed >= 6);
    }

    #[test]
    fn gate6_platform_transfer_static_to_moving() {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let dt = 1.0 / 60.0;
        let mut z = 0.0;

        for step_idx in 0..120 {
            let t = (step_idx as f64) * dt;
            z -= 0.7 * dt;
            let on_moving = step_idx >= 60;
            let frame = if on_moving {
                MovingFrame::new(
                    7,
                    DVec3::new(0.0, 0.1 * libm::sin(2.0 * t), -0.3 * (t - 1.0)),
                    quat_from_axis_angle(DVec3::Z, 8.0_f64.to_radians() * libm::sin(2.0 * t)),
                )
            } else {
                MovingFrame::WORLD
            };
            let local_spot = DVec3::new(0.0, 0.0, z);
            let pelvis_nominal = frame.point_to_world(local_spot) + DVec3::Y * 0.88;
            let deck_up = frame.dir_to_world(DVec3::Y);
            let motion = CharacterMotion {
                pelvis_nominal_world: pelvis_nominal,
                character_rotation: DQuat::IDENTITY,
                velocity_local: DVec3::new(0.0, 0.0, -0.7),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &frame, &motion, |p| {
                    let pl = frame.point_to_local(p);
                    GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, frame.platform_id)
                })
                .unwrap();
            assert!(sol.pelvis_world.is_finite());
        }
        assert!(solver.metrics().passes_gate_6());
    }

    #[test]
    fn gate5_ladder_50_to_90_deg_on_rolling_platform() {
        let rig = ClimberRig::default();
        let pitches_deg: [f64; 4] = [50.0, 60.0, 75.0, 90.0];
        let rolls_deg: [f64; 5] = [-15.0, -7.5, 0.0, 7.5, 15.0];

        for &pitch_deg in &pitches_deg {
            let spec = LadderSpec { pitch_rad: pitch_deg.to_radians(), ..LadderSpec::default() };
            let (_, _, normal_l) = spec.local_basis();

            for &roll_deg in &rolls_deg {
                let frame = MovingFrame::new(
                    99,
                    DVec3::new(2.5, 1.0, -4.0),
                    quat_from_axis_angle(DVec3::Z, roll_deg.to_radians()),
                );

                // Sweep across 2 full climb cycles (4 rungs = 1.20 m) in 48 steps.
                for step_i in 0..48 {
                    let climb_d = 0.30 + (step_i as f64) * (1.20 / 47.0);
                    let phase = ClimbPhase { climb_distance_m: climb_d, ..ClimbPhase::default() };
                    let res = solve_ladder_ik(&spec, &frame, &phase, &rig).unwrap();

                    // At least 2 limbs must be gripping rungs at every instant.
                    let gripping_count = [
                        res.left_hand.is_gripping,
                        res.right_hand.is_gripping,
                        res.left_foot.is_gripping,
                        res.right_foot.is_gripping,
                    ]
                    .into_iter()
                    .filter(|&g| g)
                    .count();
                    assert!(
                        gripping_count >= 2,
                        "pitch={pitch_deg} roll={roll_deg} step={step_i}: gripping={gripping_count}"
                    );

                    // All 4 limbs must hit their target with < 1 mm error (exact < 1e-9 m inside soft reach!).
                    let limbs = [
                        ("LH", res.left_hand, -spec.hand_grip_half_width_m),
                        ("RH", res.right_hand, spec.hand_grip_half_width_m),
                        ("LF", res.left_foot, -spec.foot_stance_half_width_m),
                        ("RF", res.right_foot, spec.foot_stance_half_width_m),
                    ];
                    for (name, limb, lat) in limbs {
                        assert!(
                            limb.ik.end_error_m < 1e-3,
                            "{name} pitch={pitch_deg} roll={roll_deg} step={step_i}: end_error = {:.4} mm",
                            limb.ik.end_error_m * 1e3
                        );

                        // Gripping limbs must lie directly on the physical rung surface!
                        if limb.is_gripping {
                            let expected_rung_w =
                                frame.point_to_world(spec.rung_point_local(limb.rung_index, lat, spec.rung_radius_m));
                            let rung_err = vec_len(limb.ik.end_pos - expected_rung_w);
                            assert!(
                                rung_err < 1e-3,
                                "{name} pitch={pitch_deg} roll={roll_deg}: rung_err = {:.4} mm",
                                rung_err * 1e3
                            );
                        }

                        // Knee/elbow mid-joint must clear the ladder plane outward (never clip through rungs!).
                        let mid_local = frame.point_to_local(limb.ik.mid_pos);
                        let outward_clearance = (mid_local - spec.base_local).dot(normal_l);
                        assert!(
                            outward_clearance > spec.rung_radius_m,
                            "{name} clipped ladder plane: clearance = {outward_clearance:.4} m"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ladder_pitch_bounds_rejected() {
        let too_shallow = LadderSpec { pitch_rad: 45.0_f64.to_radians(), ..LadderSpec::default() };
        assert!(too_shallow.validate().is_err());

        let past_vertical = LadderSpec { pitch_rad: 95.0_f64.to_radians(), ..LadderSpec::default() };
        assert!(past_vertical.validate().is_err());

        let too_few = LadderSpec { rung_count: 1, ..LadderSpec::default() };
        assert!(matches!(too_few.validate(), Err(IkError::TooFewRungs { count: 1 })));
    }

    #[test]
    fn locomotion_blender_normalization_and_smooth_transitions() {
        let mut blender = LocomotionBlender::new(LocomotionConfig::default()).unwrap();
        let dt = 1.0 / 60.0;

        let stages = [
            LocomotionInput { ground_speed_mps: 0.0, crouch_ratio: 0.0, climbing: false, grounded: true },
            LocomotionInput { ground_speed_mps: 1.45, crouch_ratio: 0.0, climbing: false, grounded: true },
            LocomotionInput { ground_speed_mps: 4.5, crouch_ratio: 0.0, climbing: false, grounded: true },
            LocomotionInput { ground_speed_mps: 0.9, crouch_ratio: 1.0, climbing: false, grounded: true },
            LocomotionInput { ground_speed_mps: 0.5, crouch_ratio: 0.0, climbing: true, grounded: true },
            LocomotionInput { ground_speed_mps: 2.0, crouch_ratio: 0.0, climbing: false, grounded: false },
            LocomotionInput { ground_speed_mps: 0.0, crouch_ratio: 0.0, climbing: false, grounded: true },
        ];

        let mut prev = blender.weights().as_array();
        for (stage_idx, input) in stages.iter().enumerate() {
            for _ in 0..90 {
                let w = blender.step(dt, input).unwrap();
                assert!((w.sum() - 1.0).abs() < 1e-12, "stage {stage_idx}: weight sum = {}", w.sum());
                let arr = w.as_array();
                for (c, &val) in arr.iter().enumerate() {
                    assert!((0.0..=1.0).contains(&val), "weight {c} out of [0,1]: {val}");
                    let delta = (val - prev[c]).abs();
                    assert!(delta < 0.25, "abrupt jump on channel {c} at stage {stage_idx}: {delta}");
                }
                prev = arr;
            }
            let settled = blender.weights();
            match stage_idx {
                0 | 6 => assert!(settled.idle > 0.99),
                1 => assert!(settled.walk > 0.99),
                2 => assert!(settled.run > 0.99),
                3 => assert!(settled.crouch > 0.99),
                4 => assert!(settled.climb > 0.99),
                5 => assert!(settled.airborne > 0.99),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn pose_blend_shortest_path_slerp_and_nlerp() {
        let q0 = quat_from_axis_angle(DVec3::Y, 0.2);
        let q1 = quat_from_axis_angle(DVec3::Y, 1.0);
        // Negate q1 to test quaternion double-cover shortest-path alignment!
        let q1_neg = DQuat::from_xyzw(-q1.x, -q1.y, -q1.z, -q1.w);

        let clip_a =
            PoseClip::new("a", vec![JointTransform { translation: DVec3::ZERO, rotation: q0, scale: DVec3::ONE }]);
        let clip_b = PoseClip::new(
            "b",
            vec![JointTransform { translation: DVec3::new(2.0, 0.0, 0.0), rotation: q1_neg, scale: DVec3::ONE }],
        );

        let mid = blend_poses(&[(&clip_a, 0.5), (&clip_b, 0.5)]).unwrap();
        let expected_q = quat_from_axis_angle(DVec3::Y, 0.6);
        assert!(quat_angle_between(mid.joints[0].rotation, expected_q) < 1e-12);
        assert!(vec_len(mid.joints[0].translation - DVec3::new(1.0, 0.0, 0.0)) < 1e-12);

        // 3-clip hemisphere-aligned NLERP: symmetric angles around +0.6 rad must yield exact +0.6 rad.
        let clip_c = PoseClip::new(
            "c",
            vec![JointTransform { translation: DVec3::new(1.0, 0.0, 0.0), rotation: expected_q, scale: DVec3::ONE }],
        );
        let tri = blend_poses(&[(&clip_a, 0.25), (&clip_b, 0.25), (&clip_c, 0.50)]).unwrap();
        assert!(quat_angle_between(tri.joints[0].rotation, expected_q) < 1e-12);
    }

    #[test]
    fn pose_blend_additive_upper_body_mask() {
        let base_j0 = JointTransform {
            translation: DVec3::new(0.0, 0.9, 0.0),
            rotation: quat_from_axis_angle(DVec3::Y, 0.3),
            scale: DVec3::ONE,
        };
        let base_j1 = JointTransform {
            translation: DVec3::new(0.0, 0.4, 0.0),
            rotation: quat_from_axis_angle(DVec3::X, 0.2),
            scale: DVec3::ONE,
        };
        let base = PoseClip::new("loco", vec![base_j0, base_j0, base_j1, base_j1]);

        let delta_rot = quat_from_axis_angle(DVec3::X, 0.8);
        let add_j = JointTransform { translation: DVec3::new(0.0, 0.05, -0.1), rotation: delta_rot, scale: DVec3::ONE };
        let additive = PoseClip::new("aim", vec![add_j; 4]);

        let mask = [0.0, 0.0, 1.0, 0.5];
        let out = apply_additive_layer(&base, &additive, &mask, 1.0).unwrap();

        // Lower body (mask = 0.0) untouched.
        assert_eq!(out.joints[0].translation, base.joints[0].translation);
        assert!(quat_angle_between(out.joints[0].rotation, base.joints[0].rotation) < 1e-14);
        assert!(quat_angle_between(out.joints[1].rotation, base.joints[1].rotation) < 1e-14);

        // Upper body joint 2 (mask = 1.0): full delta applied (`base * delta`).
        let expected_full = base_j1.rotation * delta_rot;
        assert!(quat_angle_between(out.joints[2].rotation, expected_full) < 1e-12);
        assert!(vec_len(out.joints[2].translation - (base_j1.translation + add_j.translation)) < 1e-12);

        // Upper body joint 3 (mask = 0.5): half-angle delta applied.
        let expected_half = base_j1.rotation * quat_from_axis_angle(DVec3::X, 0.4);
        assert!(quat_angle_between(out.joints[3].rotation, expected_half) < 1e-12);
    }

    #[test]
    fn ron_round_trip_all_configs() {
        let chain = TwoBoneChain::from_joints(
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(0.0, 0.56, -0.05),
            DVec3::new(0.0, 0.12, 0.0),
            DVec3::new(0.0, 0.20, -0.10),
            DVec3::NEG_Z,
        );
        let chain_ron = ron::to_string(&chain).unwrap();
        assert_eq!(TwoBoneChain::from_ron(&chain_ron).unwrap(), chain);

        let foot_cfg = FootLockConfig::default();
        let foot_ron = ron::to_string(&foot_cfg).unwrap();
        assert_eq!(FootLockConfig::from_ron(&foot_ron).unwrap(), foot_cfg);

        let ladder = LadderSpec::default();
        let ladder_ron = ron::to_string(&ladder).unwrap();
        assert_eq!(LadderSpec::from_ron(&ladder_ron).unwrap(), ladder);

        let loco_cfg = LocomotionConfig::default();
        let loco_ron = ron::to_string(&loco_cfg).unwrap();
        assert_eq!(LocomotionConfig::from_ron(&loco_ron).unwrap(), loco_cfg);

        let clip = PoseClip::new("idle", vec![JointTransform::IDENTITY; 3]);
        let clip_ron = ron::to_string(&clip).unwrap();
        assert_eq!(PoseClip::from_ron(&clip_ron).unwrap(), clip);
    }

    #[test]
    fn validation_rejects_nan_inf_and_out_of_range() {
        // NaN in TwoBoneChain
        let mut chain =
            TwoBoneChain::from_joints(DVec3::Y, DVec3::new(0.0, 0.5, 0.0), DVec3::ZERO, DVec3::ZERO, DVec3::NEG_Z);
        chain.upper_len = f64::NAN;
        assert!(solve_two_bone_ik(&chain).is_err());

        chain.upper_len = 0.5;
        chain.soft_limit_ratio = 1.2;
        assert!(solve_two_bone_ik(&chain).is_err());

        // Inf in FootLockConfig
        let foot_cfg = FootLockConfig { step_clearance_m: f64::INFINITY, ..FootLockConfig::default() };
        assert!(FootSolver::new(foot_cfg).is_err());

        // Invalid speed ordering in LocomotionConfig
        let loco = LocomotionConfig {
            walk_speed_mps: LocomotionConfig::default().idle_speed_mps,
            ..LocomotionConfig::default()
        };
        assert!(LocomotionBlender::new(loco).is_err());

        // Invalid RON
        assert!(matches!(FootLockConfig::from_ron("not valid ron {{{"), Err(IkError::RonParse(_))));

        // Empty clip & joint mismatch
        let empty = PoseClip::new("empty", vec![]);
        assert!(matches!(empty.validate(), Err(IkError::EmptyPose)));
        let c1 = PoseClip::new("c1", vec![JointTransform::IDENTITY; 2]);
        let c2 = PoseClip::new("c2", vec![JointTransform::IDENTITY; 3]);
        assert!(matches!(blend_poses(&[(&c1, 0.5), (&c2, 0.5)]), Err(IkError::JointCountMismatch { .. })));
        assert!(matches!(blend_poses(&[(&c1, -0.5)]), Err(IkError::InvalidWeights { .. })));
    }

    #[test]
    fn bit_exact_determinism_to_bits() {
        fn run_pipeline() -> Vec<u64> {
            let mut bits = Vec::new();
            let mut foot_solver = FootSolver::new(FootLockConfig::default()).unwrap();
            let mut blender = LocomotionBlender::new(LocomotionConfig::default()).unwrap();
            let ladder = LadderSpec { pitch_rad: 62.5_f64.to_radians(), ..LadderSpec::default() };
            let rig = ClimberRig::default();
            let dt = 1.0 / 60.0;

            let clip_idle = PoseClip::new("idle", vec![JointTransform::IDENTITY; 4]);
            let clip_walk = PoseClip::new(
                "walk",
                vec![
                    JointTransform {
                        translation: DVec3::new(0.01, -0.02, -0.03),
                        rotation: quat_from_axis_angle(DVec3::X, 0.35),
                        scale: DVec3::ONE,
                    };
                    4
                ],
            );

            for i in 0..120 {
                let t = (i as f64) * dt;
                let frame = MovingFrame::new(
                    1,
                    DVec3::new(0.4 * libm::sin(t), 0.3 * libm::cos(1.3 * t), -1.5 * t),
                    quat_from_axis_angle(DVec3::Z, 12.0_f64.to_radians() * libm::sin(1.2 * t)),
                );
                let deck_up = frame.dir_to_world(DVec3::Y);
                let pelvis_nom = frame.point_to_world(DVec3::new(0.0, 0.0, -0.8 * t)) + DVec3::Y * 0.88;
                let motion = CharacterMotion {
                    pelvis_nominal_world: pelvis_nom,
                    character_rotation: DQuat::IDENTITY,
                    velocity_local: DVec3::new(0.0, 0.0, -0.8),
                    grounded: true,
                };
                let lb = foot_solver
                    .step_with_probe(dt, &frame, &motion, |p| {
                        let pl = frame.point_to_local(p);
                        GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), deck_up, 1)
                    })
                    .unwrap();

                let w = blender
                    .step(
                        dt,
                        &LocomotionInput { ground_speed_mps: 0.8, crouch_ratio: 0.0, climbing: false, grounded: true },
                    )
                    .unwrap();
                let pose = blend_poses(&[(&clip_idle, w.idle), (&clip_walk, w.walk)]).unwrap();
                let lad = solve_ladder_ik(
                    &ladder,
                    &frame,
                    &ClimbPhase { climb_distance_m: 0.3 + 0.5 * t, ..ClimbPhase::default() },
                    &rig,
                )
                .unwrap();

                bits.push(lb.pelvis_offset_y.to_bits());
                bits.push(lb.left.solved_sole_world.x.to_bits());
                bits.push(lb.left.solved_sole_world.y.to_bits());
                bits.push(lb.left.solved_sole_world.z.to_bits());
                bits.push(lb.right.leg_ik.bend_angle_rad.to_bits());
                bits.push(lb.right.foot_rotation.w.to_bits());
                bits.push(w.walk.to_bits());
                bits.push(pose.joints[0].rotation.x.to_bits());
                bits.push(lad.left_hand.ik.mid_pos.y.to_bits());
                bits.push(lad.right_foot.ik.upper_rotation.z.to_bits());
            }
            bits
        }

        let run_a = run_pipeline();
        let run_b = run_pipeline();
        assert_eq!(run_a, run_b, "determinism violation: bit patterns differed across runs");
    }

    #[test]
    fn default_configs_all_validate() {
        assert!(FootLockConfig::default().validate().is_ok());
        assert!(LadderSpec::default().validate().is_ok());
        assert!(ClimberRig::default().validate().is_ok());
        assert!(ClimbPhase::default().validate().is_ok());
        assert!(LocomotionConfig::default().validate().is_ok());
        assert!(MovingFrame::WORLD.validate().is_ok());
    }
}
