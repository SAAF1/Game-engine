//! `eng-ik` — Bevy-free, bit-exact deterministic procedural 2-bone IK, moving-frame foot-locking,
//! ladder placement, and locomotion pose blending (SI units, right-handed Y-up, `f64` + `libm`).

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
    CharacterMotion, FootLockConfig, FootSolver, Gate6Metrics, GroundHit, LowerBodySolution, MovingFrame, SolvedFoot,
    Stance, align_foot_to_normal, required_pelvis_drop_for_leg,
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
        let q_arb = quat_from_axis_angle(DVec3::new(1.0, 2.0, -0.5), 1.73);
        let cases = [
            (DVec3::X, DVec3::Y, DVec3::Z),
            (DVec3::X, DVec3::NEG_Y, DVec3::NEG_Z),
            (DVec3::NEG_X, DVec3::Y, DVec3::NEG_Z),
            (DVec3::NEG_X, DVec3::NEG_Y, DVec3::Z),
            (DVec3::NEG_Z, DVec3::Y, DVec3::X),
            (rotate_vec(q_arb, DVec3::X), rotate_vec(q_arb, DVec3::Y), rotate_vec(q_arb, DVec3::Z)),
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
        let (l1, l2, soft_ratio) = (0.44_f64, 0.41_f64, 0.985_f64);
        let root = DVec3::new(0.2, 1.1, -0.3);
        let (max_soft, min_safe) = (soft_ratio * (l1 + l2), (l1 - l2).abs() + 0.05);

        for i in 0..100 {
            let fi = i as f64;
            let dist = min_safe + (0.05 + 0.90 * ((i % 20) as f64 / 19.0)) * (max_soft - min_safe);
            let az = fi * 0.618_033_988_7 * 2.0 * PI;
            let el = -1.2 + 2.0 * ((i / 20) as f64 / 4.0);
            let dir =
                try_normalize(DVec3::new(libm::cos(el) * libm::cos(az), libm::sin(el), libm::cos(el) * libm::sin(az)))
                    .unwrap();
            let pole_hint = DVec3::new(libm::sin(fi * 0.37), 0.25, -libm::cos(fi * 0.37));
            let chain = TwoBoneChain {
                root,
                mid: root + DVec3::NEG_Y * l1,
                end: root + DVec3::NEG_Y * (l1 + l2),
                target: root + dir * dist,
                pole_hint,
                upper_len: l1,
                lower_len: l2,
                soft_limit_ratio: soft_ratio,
                local_bone_axis: DVec3::NEG_Y,
                local_pole_axis: DVec3::NEG_Z,
            };
            let sol = solve_two_bone_ik(&chain).expect("valid chain");
            assert!(!sol.soft_clamped && !sol.unreachable);
            assert!(sol.end_error_m < 1e-9, "target {i}: end_error_m = {}", sol.end_error_m);
            assert!((vec_len(sol.mid_pos - sol.root_pos) - l1).abs() < 1e-12);
            assert!((vec_len(sol.end_pos - sol.mid_pos) - l2).abs() < 1e-12);
            assert!(vec_len(rotate_vec(sol.upper_rotation, DVec3::NEG_Y) - (sol.mid_pos - sol.root_pos) / l1) < 1e-12);
            assert!(vec_len(rotate_vec(sol.lower_rotation, DVec3::NEG_Y) - (sol.end_pos - sol.mid_pos) / l2) < 1e-12);
            let pole_perp = pole_hint - dir * pole_hint.dot(dir);
            if vec_len(pole_perp) > 1e-6 {
                assert!((sol.mid_pos - sol.root_pos).dot(pole_perp) >= -1e-12);
            }
            let expected_bend = libm::acos(((dist * dist - l1 * l1 - l2 * l2) / (2.0 * l1 * l2)).clamp(-1.0, 1.0));
            assert!((sol.bend_angle_rad - expected_bend).abs() < 1e-11);
        }
    }

    #[test]
    fn two_bone_soft_extension_c1_smooth_anti_pop() {
        let (l1, l2, soft_ratio) = (0.44, 0.44, 0.985);
        let (max_reach, d_soft, root) = (l1 + l2, soft_ratio * (l1 + l2), DVec3::new(0.0, 1.0, 0.0));
        let (steps, d_start, d_end) = (1000, 0.70, 1.50);
        let dd = (d_end - d_start) / (steps as f64);
        let (mut prev_reach, mut prev_bend, mut prev_slope): (f64, f64, Option<f64>) = (0.0, PI, None);

        for k in 0..=steps {
            let d = d_start + (k as f64) * dd;
            let sol = solve_two_bone_ik(&TwoBoneChain {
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
            })
            .unwrap();
            assert!(sol.bend_angle_rad.is_finite() && sol.bend_angle_rad > 0.01 && sol.effective_reach_m < max_reach);
            if d <= d_soft {
                assert!(sol.end_error_m < 1e-12 && !sol.soft_clamped);
            } else {
                assert!(sol.soft_clamped);
            }
            if k > 0 {
                assert!(sol.effective_reach_m >= prev_reach - 1e-15 && sol.bend_angle_rad <= prev_bend + 1e-15);
                let slope = (sol.effective_reach_m - prev_reach) / dd;
                if let Some(ps) = prev_slope {
                    assert!((slope - ps).abs() < 0.08);
                }
                prev_slope = Some(slope);
            }
            prev_reach = sol.effective_reach_m;
            prev_bend = sol.bend_angle_rad;
        }
        let eps = 1e-6;
        let ld = (soft_effective_reach(d_soft, l1, l2, soft_ratio)
            - soft_effective_reach(d_soft - eps, l1, l2, soft_ratio))
            / eps;
        let rd = (soft_effective_reach(d_soft + eps, l1, l2, soft_ratio)
            - soft_effective_reach(d_soft, l1, l2, soft_ratio))
            / eps;
        assert!((ld - 1.0).abs() < 1e-6 && (rd - 1.0).abs() < 1e-3);
        let far = soft_effective_reach(10_000.0, l1, l2, soft_ratio);
        assert!(far.is_finite() && far < max_reach);
    }

    #[test]
    fn two_bone_degenerate_and_unreachable_inputs() {
        let root = DVec3::new(1.0, 2.0, 3.0);
        let sol = solve_two_bone_ik(&TwoBoneChain {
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
        })
        .unwrap();
        assert!(sol.mid_pos.is_finite() && sol.end_pos.is_finite());
        assert!((vec_len(sol.mid_pos - sol.root_pos) - 0.4).abs() < 1e-12);
        assert!((vec_len(sol.end_pos - sol.mid_pos) - 0.4).abs() < 1e-12);
    }

    fn stair_height(z: f64) -> f64 {
        if -z <= 0.0 { 0.0 } else { libm::floor(-z / 0.28).min(6.0) * 0.20 }
    }

    #[test]
    fn gate6_stairs_up_and_down_20cm_by_28cm() {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let (dt, mut z, mut max_truth, mut min_drop) = (1.0 / 60.0, 0.10, 0.0_f64, 0.0_f64);
        for step_idx in 0..600 {
            let up = step_idx < 300;
            let vz = if up { -0.50 } else { 0.50 };
            z += vz * dt;
            let motion = CharacterMotion {
                pelvis_nominal_world: DVec3::new(0.0, stair_height(z) + 0.88, z),
                character_rotation: if up { DQuat::IDENTITY } else { quat_from_axis_angle(DVec3::Y, PI) },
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
                    max_truth = max_truth.max((f.solved_sole_world.y - stair_height(f.solved_sole_world.z)).abs());
                }
            }
        }
        let m = solver.metrics();
        assert!(m.passes_gate_6() && m.max_planted_slide_m <= 0.001 && m.max_planted_vertical_error_m <= 0.001);
        assert!(max_truth <= 0.001 && min_drop < -0.05 && m.swing_steps_landed >= 6);
    }

    #[test]
    fn gate6_slope_30_deg_up_down_and_across() {
        let slope_rad = 30.0_f64.to_radians();
        let (tan_s, slope_n) = (libm::tan(slope_rad), DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad)));
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let (dt, mut x, mut z, mut max_err) = (1.0 / 60.0, 0.0, 0.0, 0.0_f64);
        let (mut saw_up, mut saw_dn, mut saw_side) = (false, false, false);

        for step_idx in 0..540 {
            let (vx, vz, yaw) = if step_idx < 180 {
                (0.0, -0.80, 0.0)
            } else if step_idx < 360 {
                (0.0, 0.80, PI)
            } else {
                (0.80, 0.0, -0.5 * PI)
            };
            x += vx * dt;
            z += vz * dt;
            let motion = CharacterMotion {
                pelvis_nominal_world: DVec3::new(x, -z * tan_s + 0.88, z),
                character_rotation: quat_from_axis_angle(DVec3::Y, yaw),
                velocity_local: DVec3::new(vx, 0.0, vz),
                grounded: true,
            };
            let sol = solver
                .step_with_probe(dt, &MovingFrame::WORLD, &motion, |p| {
                    GroundHit::hit(DVec3::new(p.x, -p.z * tan_s, p.z), slope_n, 0)
                })
                .unwrap();
            for f in [sol.left, sol.right] {
                if f.stance == Stance::Planted {
                    max_err = max_err.max(f.solved_sole_world.dot(slope_n).abs());
                    if step_idx == 120 && (f.ankle_pitch_rad - slope_rad).abs() < 0.01 {
                        saw_up = true;
                    }
                    if step_idx == 300 && (f.ankle_pitch_rad + slope_rad).abs() < 0.01 {
                        saw_dn = true;
                    }
                    if step_idx == 480 && (f.ankle_roll_rad.abs() - slope_rad).abs() < 0.01 {
                        saw_side = true;
                    }
                }
            }
        }
        let m = solver.metrics();
        assert!(
            m.passes_gate_6()
                && m.max_planted_slide_m <= 0.001
                && m.max_planted_vertical_error_m <= 0.001
                && max_err <= 0.001
        );
        assert!(saw_up && saw_dn && saw_side);
        let cfg = FootLockConfig::default();
        let (_, pitch, roll) =
            align_foot_to_normal(DVec3::NEG_Z, DVec3::Y, DVec3::Z, cfg.max_ankle_pitch_rad, cfg.max_ankle_roll_rad);
        assert!((pitch.abs() - cfg.max_ankle_pitch_rad).abs() < 1e-6 && roll.abs() < 1e-6);
    }

    #[test]
    fn gate6_rolling_and_translating_deck_600_step_soak() {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let (dt, mut lx, mut lz, mut max_err) = (1.0 / 60.0, 0.0, 0.0, 0.0_f64);
        for step_idx in 0..600 {
            let t = (step_idx as f64) * dt;
            let frame = MovingFrame::new(
                42,
                DVec3::new(1.2 * libm::sin(0.5 * t), 0.85 * libm::sin(1.1 * t), -2.0 * t + 0.6 * libm::cos(0.7 * t)),
                quat_from_axis_angle(DVec3::Z, 15.0_f64.to_radians() * libm::sin(1.4 * t))
                    * quat_from_axis_angle(DVec3::X, 10.0_f64.to_radians() * libm::cos(0.95 * t)),
            );
            let (vx, vz) = if step_idx < 300 { (0.25, -0.95) } else { (0.0, 0.0) };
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
            for f in [sol.left, sol.right] {
                if f.stance == Stance::Planted {
                    max_err = max_err.max(frame.point_to_local(f.solved_sole_world).y.abs());
                }
            }
        }
        let m = solver.metrics();
        assert!(m.passes_gate_6() && m.max_planted_slide_m <= 0.001 && m.max_planted_vertical_error_m <= 0.001);
        assert!(max_err <= 0.001 && m.planted_samples >= 900 && m.swing_steps_landed >= 6);
    }

    #[test]
    fn gate6_platform_transfer_static_to_moving() {
        let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
        let (dt, mut z) = (1.0 / 60.0, 0.0);
        for step_idx in 0..120 {
            let t = (step_idx as f64) * dt;
            z -= 0.7 * dt;
            let frame = if step_idx >= 60 {
                MovingFrame::new(
                    7,
                    DVec3::new(0.0, 0.1 * libm::sin(2.0 * t), -0.3 * (t - 1.0)),
                    quat_from_axis_angle(DVec3::Z, 8.0_f64.to_radians() * libm::sin(2.0 * t)),
                )
            } else {
                MovingFrame::WORLD
            };
            let deck_up = frame.dir_to_world(DVec3::Y);
            let motion = CharacterMotion {
                pelvis_nominal_world: frame.point_to_world(DVec3::new(0.0, 0.0, z)) + DVec3::Y * 0.88,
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
        for &pitch_deg in &[50.0_f64, 60.0, 75.0, 90.0] {
            let spec = LadderSpec { pitch_rad: pitch_deg.to_radians(), ..LadderSpec::default() };
            let (_, _, normal_l) = spec.local_basis();
            for &roll_deg in &[-15.0_f64, -7.5, 0.0, 7.5, 15.0] {
                let frame = MovingFrame::new(
                    99,
                    DVec3::new(2.5, 1.0, -4.0),
                    quat_from_axis_angle(DVec3::Z, roll_deg.to_radians()),
                );
                for step_i in 0..48 {
                    let phase = ClimbPhase {
                        climb_distance_m: 0.30 + (step_i as f64) * (1.20 / 47.0),
                        ..ClimbPhase::default()
                    };
                    let res = solve_ladder_ik(&spec, &frame, &phase, &rig).unwrap();
                    let limbs = [
                        (res.left_hand, -spec.hand_grip_half_width_m),
                        (res.right_hand, spec.hand_grip_half_width_m),
                        (res.left_foot, -spec.foot_stance_half_width_m),
                        (res.right_foot, spec.foot_stance_half_width_m),
                    ];
                    assert!(limbs.iter().filter(|(l, _)| l.is_gripping).count() >= 2);
                    for (limb, lat) in limbs {
                        assert!(limb.ik.end_error_m < 1e-3);
                        if limb.is_gripping {
                            let exp =
                                frame.point_to_world(spec.rung_point_local(limb.rung_index, lat, spec.rung_radius_m));
                            assert!(vec_len(limb.ik.end_pos - exp) < 1e-3);
                        }
                        assert!(
                            (frame.point_to_local(limb.ik.mid_pos) - spec.base_local).dot(normal_l)
                                > spec.rung_radius_m
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ladder_pitch_bounds_rejected() {
        assert!(LadderSpec { pitch_rad: 45.0_f64.to_radians(), ..LadderSpec::default() }.validate().is_err());
        assert!(LadderSpec { pitch_rad: 95.0_f64.to_radians(), ..LadderSpec::default() }.validate().is_err());
        assert!(matches!(
            LadderSpec { rung_count: 1, ..LadderSpec::default() }.validate(),
            Err(IkError::TooFewRungs { count: 1 })
        ));
    }

    #[test]
    fn locomotion_blender_normalization_and_smooth_transitions() {
        let mut blender = LocomotionBlender::new(LocomotionConfig::default()).unwrap();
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
        for (idx, input) in stages.iter().enumerate() {
            for _ in 0..90 {
                let w = blender.step(1.0 / 60.0, input).unwrap();
                assert!((w.sum() - 1.0).abs() < 1e-12);
                let arr = w.as_array();
                for c in 0..6 {
                    assert!((0.0..=1.0).contains(&arr[c]) && (arr[c] - prev[c]).abs() < 0.25);
                }
                prev = arr;
            }
            let s = blender.weights();
            assert!([s.idle, s.walk, s.run, s.crouch, s.climb, s.airborne, s.idle][idx] > 0.99);
        }
    }

    #[test]
    fn pose_blend_shortest_path_slerp_and_nlerp() {
        let q0 = quat_from_axis_angle(DVec3::Y, 0.2);
        let q1 = quat_from_axis_angle(DVec3::Y, 1.0);
        let q1_neg = DQuat::from_xyzw(-q1.x, -q1.y, -q1.z, -q1.w);
        let expected_q = quat_from_axis_angle(DVec3::Y, 0.6);
        let clip_a =
            PoseClip::new("a", vec![JointTransform { translation: DVec3::ZERO, rotation: q0, scale: DVec3::ONE }]);
        let clip_b = PoseClip::new(
            "b",
            vec![JointTransform { translation: DVec3::new(2.0, 0.0, 0.0), rotation: q1_neg, scale: DVec3::ONE }],
        );
        let clip_c = PoseClip::new(
            "c",
            vec![JointTransform { translation: DVec3::new(1.0, 0.0, 0.0), rotation: expected_q, scale: DVec3::ONE }],
        );

        let mid = blend_poses(&[(&clip_a, 0.5), (&clip_b, 0.5)]).unwrap();
        assert!(quat_angle_between(mid.joints[0].rotation, expected_q) < 1e-12);
        assert!(vec_len(mid.joints[0].translation - DVec3::new(1.0, 0.0, 0.0)) < 1e-12);
        let tri = blend_poses(&[(&clip_a, 0.25), (&clip_b, 0.25), (&clip_c, 0.50)]).unwrap();
        assert!(quat_angle_between(tri.joints[0].rotation, expected_q) < 1e-12);
    }

    #[test]
    fn pose_blend_additive_upper_body_mask() {
        let j0 = JointTransform {
            translation: DVec3::new(0.0, 0.9, 0.0),
            rotation: quat_from_axis_angle(DVec3::Y, 0.3),
            scale: DVec3::ONE,
        };
        let j1 = JointTransform {
            translation: DVec3::new(0.0, 0.4, 0.0),
            rotation: quat_from_axis_angle(DVec3::X, 0.2),
            scale: DVec3::ONE,
        };
        let base = PoseClip::new("loco", vec![j0, j0, j1, j1]);
        let delta = quat_from_axis_angle(DVec3::X, 0.8);
        let add_j = JointTransform { translation: DVec3::new(0.0, 0.05, -0.1), rotation: delta, scale: DVec3::ONE };
        let out =
            apply_additive_layer(&base, &PoseClip::new("aim", vec![add_j; 4]), &[0.0, 0.0, 1.0, 0.5], 1.0).unwrap();

        assert_eq!(out.joints[0].translation, base.joints[0].translation);
        assert!(quat_angle_between(out.joints[0].rotation, base.joints[0].rotation) < 1e-14);
        assert!(quat_angle_between(out.joints[1].rotation, base.joints[1].rotation) < 1e-14);
        assert!(quat_angle_between(out.joints[2].rotation, j1.rotation * delta) < 1e-12);
        assert!(vec_len(out.joints[2].translation - (j1.translation + add_j.translation)) < 1e-12);
        assert!(quat_angle_between(out.joints[3].rotation, j1.rotation * quat_from_axis_angle(DVec3::X, 0.4)) < 1e-12);
    }

    #[test]
    fn ron_round_trip_all_configs() {
        let chain = TwoBoneChain::from_joints(
            DVec3::Y,
            DVec3::new(0.0, 0.56, -0.05),
            DVec3::new(0.0, 0.12, 0.0),
            DVec3::new(0.0, 0.20, -0.10),
            DVec3::NEG_Z,
        );
        assert_eq!(TwoBoneChain::from_ron(&ron::to_string(&chain).unwrap()).unwrap(), chain);
        assert_eq!(
            FootLockConfig::from_ron(&ron::to_string(&FootLockConfig::default()).unwrap()).unwrap(),
            FootLockConfig::default()
        );
        assert_eq!(
            LadderSpec::from_ron(&ron::to_string(&LadderSpec::default()).unwrap()).unwrap(),
            LadderSpec::default()
        );
        assert_eq!(
            LocomotionConfig::from_ron(&ron::to_string(&LocomotionConfig::default()).unwrap()).unwrap(),
            LocomotionConfig::default()
        );
        let clip = PoseClip::new("idle", vec![JointTransform::IDENTITY; 3]);
        assert_eq!(PoseClip::from_ron(&ron::to_string(&clip).unwrap()).unwrap(), clip);
    }

    #[test]
    fn validation_rejects_nan_inf_and_out_of_range() {
        let mut chain =
            TwoBoneChain::from_joints(DVec3::Y, DVec3::new(0.0, 0.5, 0.0), DVec3::ZERO, DVec3::ZERO, DVec3::NEG_Z);
        chain.upper_len = f64::NAN;
        assert!(solve_two_bone_ik(&chain).is_err());
        chain.upper_len = 0.5;
        chain.soft_limit_ratio = 1.2;
        assert!(solve_two_bone_ik(&chain).is_err());
        assert!(
            FootSolver::new(FootLockConfig { step_clearance_m: f64::INFINITY, ..FootLockConfig::default() }).is_err()
        );
        assert!(
            LocomotionBlender::new(LocomotionConfig {
                walk_speed_mps: LocomotionConfig::default().idle_speed_mps,
                ..LocomotionConfig::default()
            })
            .is_err()
        );
        assert!(matches!(FootLockConfig::from_ron("not valid ron {{{"), Err(IkError::RonParse(_))));
        assert!(matches!(PoseClip::new("empty", vec![]).validate(), Err(IkError::EmptyPose)));
        let (c1, c2) = (
            PoseClip::new("c1", vec![JointTransform::IDENTITY; 2]),
            PoseClip::new("c2", vec![JointTransform::IDENTITY; 3]),
        );
        assert!(matches!(blend_poses(&[(&c1, 0.5), (&c2, 0.5)]), Err(IkError::JointCountMismatch { .. })));
        assert!(matches!(blend_poses(&[(&c1, -0.5)]), Err(IkError::InvalidWeights { .. })));
    }

    #[test]
    fn bit_exact_determinism_to_bits() {
        fn run() -> Vec<u64> {
            let mut bits = Vec::new();
            let mut solver = FootSolver::new(FootLockConfig::default()).unwrap();
            let mut blender = LocomotionBlender::new(LocomotionConfig::default()).unwrap();
            let ladder = LadderSpec { pitch_rad: 62.5_f64.to_radians(), ..LadderSpec::default() };
            let (rig, dt) = (ClimberRig::default(), 1.0 / 60.0);
            let clip_idle = PoseClip::new("idle", vec![JointTransform::IDENTITY; 4]);
            let clip_walk = PoseClip::new(
                "walk",
                vec![
                    JointTransform {
                        translation: DVec3::new(0.01, -0.02, -0.03),
                        rotation: quat_from_axis_angle(DVec3::X, 0.35),
                        scale: DVec3::ONE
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
                let motion = CharacterMotion {
                    pelvis_nominal_world: frame.point_to_world(DVec3::new(0.0, 0.0, -0.8 * t)) + DVec3::Y * 0.88,
                    character_rotation: DQuat::IDENTITY,
                    velocity_local: DVec3::new(0.0, 0.0, -0.8),
                    grounded: true,
                };
                let lb = solver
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
                bits.extend([
                    lb.pelvis_offset_y.to_bits(),
                    lb.left.solved_sole_world.x.to_bits(),
                    lb.left.solved_sole_world.y.to_bits(),
                    lb.left.solved_sole_world.z.to_bits(),
                    lb.right.leg_ik.bend_angle_rad.to_bits(),
                    lb.right.foot_rotation.w.to_bits(),
                    w.walk.to_bits(),
                    pose.joints[0].rotation.x.to_bits(),
                    lad.left_hand.ik.mid_pos.y.to_bits(),
                    lad.right_foot.ik.upper_rotation.z.to_bits(),
                ]);
            }
            bits
        }
        assert_eq!(run(), run());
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
