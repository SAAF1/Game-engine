//! Mandatory verification gates for `eng-anim`.

use eng_anim::{
    AnimConfig, AnimController, BodyInput, BodyPose, FIXED_DT, Gate6Metrics, GroundHit, Joint, Movement, MovementSet,
    MovingFrame, PhaseDriver, Stance, interpolate_poses,
    math::{quat_angle_between, quat_from_axis_angle, rotate_vec, vec_len},
    measure_pose_jump,
};
use glam::{DQuat, DVec3};
use std::f64::consts::PI;
use std::path::Path;

fn stair_height(z: f64) -> f64 {
    let forward = -z;
    if forward <= 0.0 { 0.0 } else { libm::floor(forward / 0.28).min(6.0) * 0.20 }
}

fn stair_hit(p: DVec3) -> GroundHit {
    GroundHit::hit(DVec3::new(p.x, stair_height(p.z), p.z), DVec3::Y, 0)
}

/// Independent planted foot slide and vertical error check directly on `BodyPose` sole joints.
struct IndependentFootChecker {
    anchors: [Option<(u64, DVec3, DVec3)>; 2],
    prev_local: [Option<DVec3>; 2],
    max_slide_m: f64,
    max_vert_m: f64,
    samples: u64,
}

impl IndependentFootChecker {
    fn new() -> Self {
        Self { anchors: [None, None], prev_local: [None, None], max_slide_m: 0.0, max_vert_m: 0.0, samples: 0 }
    }

    fn observe(&mut self, frame: &MovingFrame, pose: &BodyPose, surface_normal_local: DVec3) {
        let feet = [
            (pose.left_stance, pose.joint(Joint::LeftFoot).position),
            (pose.right_stance, pose.joint(Joint::RightFoot).position),
        ];
        for (i, (stance, sole_w)) in feet.into_iter().enumerate() {
            if stance == Stance::Planted {
                let p_l = frame.point_to_local(sole_w);
                match self.anchors[i] {
                    Some((pid, anchor_l, n)) if pid == frame.platform_id => {
                        let d = p_l - anchor_l;
                        let vert = libm::fabs(d.dot(n));
                        let slide_anchor = vec_len(d - n * d.dot(n));
                        let slide_prev = self.prev_local[i].map_or(0.0, |prev| {
                            let ds = p_l - prev;
                            vec_len(ds - n * ds.dot(n))
                        });
                        self.max_slide_m = self.max_slide_m.max(slide_anchor).max(slide_prev);
                        self.max_vert_m = self.max_vert_m.max(vert);
                        self.samples += 1;
                    }
                    _ => {
                        self.anchors[i] = Some((frame.platform_id, p_l, surface_normal_local));
                    }
                }
                self.prev_local[i] = Some(p_l);
            } else {
                self.anchors[i] = None;
                self.prev_local[i] = None;
            }
        }
    }
}

fn body_bits(ctrl: &AnimController) -> Vec<u64> {
    let mut bits = Vec::new();
    for m in Movement::ALL {
        bits.push(ctrl.state.weights[m.index()].to_bits());
        bits.push(ctrl.state.phases[m.index()].to_bits());
    }
    bits.push(ctrl.state.distance_walked_m.to_bits());
    bits.push(ctrl.state.distance_climbed_m.to_bits());
    bits.push(ctrl.state.crouch_scale.to_bits());
    bits.push(ctrl.state.smoothed_turn_rate.to_bits());
    bits.push(ctrl.state.curr_pose.pelvis_offset_y.to_bits());
    for j in Joint::ALL {
        let tf = ctrl.state.curr_pose.joint(j);
        bits.extend([
            tf.position.x.to_bits(),
            tf.position.y.to_bits(),
            tf.position.z.to_bits(),
            tf.rotation.x.to_bits(),
            tf.rotation.y.to_bits(),
            tf.rotation.z.to_bits(),
            tf.rotation.w.to_bits(),
        ]);
    }
    bits
}

#[test]
fn gate1_walk_and_run_phase_follows_distance_not_time() {
    let movements = MovementSet::builtin().unwrap();
    assert_eq!(movements.get(Movement::Walk).driver, PhaseDriver::Distance);
    assert_eq!(movements.get(Movement::Run).driver, PhaseDriver::Distance);
    assert_eq!(movements.get(Movement::CrouchWalk).driver, PhaseDriver::Distance);
    assert_eq!(movements.get(Movement::Climb).driver, PhaseDriver::ClimbDistance);

    let target_distance_m = 4.2;
    let walk_stride = movements.get(Movement::Walk).stride_m;
    let run_stride = movements.get(Movement::Run).stride_m;

    let run_speed_trial = |speed: f64| -> (f64, f64, f64) {
        let mut ctrl = AnimController::builtin().unwrap();
        let steps = (target_distance_m / (speed * FIXED_DT)).round() as usize;
        let actual_dist = (steps as f64) * speed * FIXED_DT;
        let mut z = 0.0;
        let mut walk_phase_total = 0.0;
        let mut run_phase_total = 0.0;
        let mut prev_w = 0.0;
        let mut prev_r = 0.0;
        for _ in 0..steps {
            z -= speed * FIXED_DT;
            let input = BodyInput {
                position: DVec3::new(0.0, 0.0, z),
                relative_velocity: DVec3::new(0.0, 0.0, -speed),
                ..BodyInput::standing_idle()
            };
            let out = ctrl
                .step_with_probe(FIXED_DT, &MovingFrame::WORLD, &input, |p| {
                    GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
                })
                .unwrap();
            let dw = (out.phases[Movement::Walk.index()] - prev_w).rem_euclid(1.0);
            let dr = (out.phases[Movement::Run.index()] - prev_r).rem_euclid(1.0);
            walk_phase_total += dw;
            run_phase_total += dr;
            prev_w = out.phases[Movement::Walk.index()];
            prev_r = out.phases[Movement::Run.index()];
        }
        (walk_phase_total, run_phase_total, actual_dist)
    };

    let (w_slow, r_slow, d_slow) = run_speed_trial(0.6);
    let (w_mid, r_mid, d_mid) = run_speed_trial(1.8);
    let (w_fast, r_fast, d_fast) = run_speed_trial(5.4);

    assert!((w_slow - d_slow / walk_stride).abs() < 1e-9, "walk phase @ 0.6 m/s diverged from distance/stride");
    assert!((w_mid - d_mid / walk_stride).abs() < 1e-9, "walk phase @ 1.8 m/s diverged from distance/stride");
    assert!((w_fast - d_fast / walk_stride).abs() < 1e-9, "walk phase @ 5.4 m/s diverged from distance/stride");
    assert!((r_slow - d_slow / run_stride).abs() < 1e-9, "run phase @ 0.6 m/s diverged from distance/stride");
    assert!((r_mid - d_mid / run_stride).abs() < 1e-9, "run phase @ 1.8 m/s diverged from distance/stride");
    assert!((r_fast - d_fast / run_stride).abs() < 1e-9, "run phase @ 5.4 m/s diverged from distance/stride");

    // Stationary idle must NOT advance distance-driven walk/run phase even after 5 seconds.
    let mut idle_ctrl = AnimController::builtin().unwrap();
    for _ in 0..300 {
        let out = idle_ctrl
            .step_with_probe(FIXED_DT, &MovingFrame::WORLD, &BodyInput::standing_idle(), |p| {
                GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
            })
            .unwrap();
        assert_eq!(out.phases[Movement::Walk.index()], 0.0);
        assert_eq!(out.phases[Movement::Run.index()], 0.0);
        assert_eq!(out.distance_walked_m, 0.0);
    }
}

#[test]
fn gate1_flat_ground_speeds_0_3_to_6_0_mps_foot_slide() {
    let speeds = [0.3_f64, 0.5, 0.8, 1.2, 2.0, 3.0, 4.5, 6.0];
    let mut global_max_slide = 0.0_f64;
    let mut global_max_vert = 0.0_f64;

    for speed in speeds {
        let mut ctrl = AnimController::builtin().unwrap();
        let mut checker = IndependentFootChecker::new();
        let mut z = 0.0;
        let mut flight_frames = 0usize;
        for _ in 0..240 {
            z -= speed * FIXED_DT;
            let input = BodyInput {
                position: DVec3::new(0.0, 0.0, z),
                relative_velocity: DVec3::new(0.0, 0.0, -speed),
                ..BodyInput::standing_idle()
            };
            let out = ctrl
                .step_with_probe(FIXED_DT, &MovingFrame::WORLD, &input, |p| {
                    GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
                })
                .unwrap();
            checker.observe(&MovingFrame::WORLD, &out.pose, DVec3::Y);
            if out.pose.left_stance != Stance::Planted && out.pose.right_stance != Stance::Planted {
                flight_frames += 1;
            }
        }
        let m = ctrl.state.foot_solver.metrics();
        global_max_slide = global_max_slide.max(m.max_planted_slide_m).max(checker.max_slide_m);
        global_max_vert = global_max_vert.max(m.max_planted_vertical_error_m).max(checker.max_vert_m);
        println!(
            "flat {speed:.1} m/s: slide={:.4} mm, indep_slide={:.4} mm, vert={:.4} mm, landed={}, flight={}, active={}",
            m.max_planted_slide_m * 1e3,
            checker.max_slide_m * 1e3,
            m.max_planted_vertical_error_m * 1e3,
            m.swing_steps_landed,
            flight_frames,
            ctrl.state.active.name()
        );
        assert!(m.passes_gate_6(), "speed {speed} failed Gate 6: {m:?}");
        assert!(checker.samples > 0);
        assert!(checker.max_slide_m <= Gate6Metrics::GATE_6_LIMIT_M);
        assert!(checker.max_vert_m <= Gate6Metrics::GATE_6_LIMIT_M);
        if speed >= 1.2 {
            assert!(m.swing_steps_landed >= 4, "expected real steps at {speed} m/s, got {}", m.swing_steps_landed);
        }
        if speed <= 2.0 {
            assert_eq!(flight_frames, 0, "walking at {speed} m/s must not have a flight phase");
        } else if speed >= 4.5 {
            assert!(flight_frames > 0, "running at {speed} m/s should exhibit a flight phase");
        }
    }
    println!(
        "GATE1 flat 0.3..6.0 summary: max_slide={:.4} mm, max_vert={:.4} mm",
        global_max_slide * 1e3,
        global_max_vert * 1e3
    );
}

#[test]
fn gate2_stairs_foot_slide() {
    for speed in [0.5_f64, 0.85, 1.4] {
        let mut ctrl = AnimController::builtin().unwrap();
        let mut checker = IndependentFootChecker::new();
        let mut z = 0.14;
        let half_steps = (2.2 / (speed * FIXED_DT)) as usize;
        for step_idx in 0..(2 * half_steps) {
            let up = step_idx < half_steps;
            let vz = if up { -speed } else { speed };
            z += vz * FIXED_DT;
            let rot = if up { DQuat::IDENTITY } else { quat_from_axis_angle(DVec3::Y, PI) };
            let input = BodyInput {
                position: DVec3::new(0.0, stair_height(z), z),
                rotation: rot,
                relative_velocity: DVec3::new(0.0, 0.0, vz),
                ..BodyInput::standing_idle()
            };
            let out = ctrl.step_with_probe(FIXED_DT, &MovingFrame::WORLD, &input, stair_hit).unwrap();
            checker.observe(&MovingFrame::WORLD, &out.pose, DVec3::Y);
        }
        let m = ctrl.state.foot_solver.metrics();
        println!(
            "stairs {speed:.2} m/s: slide={:.4} mm, indep={:.4} mm, vert={:.4} mm, landed={}",
            m.max_planted_slide_m * 1e3,
            checker.max_slide_m * 1e3,
            m.max_planted_vertical_error_m * 1e3,
            m.swing_steps_landed
        );
        assert!(m.passes_gate_6(), "stairs {speed} failed Gate 6: {m:?}");
        assert!(checker.max_slide_m <= Gate6Metrics::GATE_6_LIMIT_M);
        assert!(checker.max_vert_m <= Gate6Metrics::GATE_6_LIMIT_M);
        assert!(m.swing_steps_landed >= 4);
    }
}

#[test]
fn gate2_slope_30_deg_walk_and_run_foot_slide() {
    let slope_rad = 30.0_f64.to_radians();
    let tan_s = libm::tan(slope_rad);
    let normal = DVec3::new(0.0, libm::cos(slope_rad), libm::sin(slope_rad));
    let slope_y = |z: f64| -z * tan_s;

    for (label, dir, yaw, max_speed) in [
        ("walk_up", -1.0_f64, 0.0, 1.2),
        ("walk_down", 1.0_f64, PI, 1.2),
        ("run_up", -1.0_f64, 0.0, 6.0),
        ("run_down", 1.0_f64, PI, 6.0),
    ] {
        let mut ctrl = AnimController::builtin().unwrap();
        let mut checker = IndependentFootChecker::new();
        let mut z = 0.0;
        let rot = quat_from_axis_angle(DVec3::Y, yaw);
        for step in 0..240 {
            let t = (step as f64) * FIXED_DT;
            let speed = if max_speed > 2.0 && t < 1.0 { 1.2 + (max_speed - 1.2) * t } else { max_speed };
            let vz = dir * speed;
            z += vz * FIXED_DT;
            let input = BodyInput {
                position: DVec3::new(0.0, slope_y(z), z),
                rotation: rot,
                relative_velocity: DVec3::new(0.0, 0.0, vz),
                ..BodyInput::standing_idle()
            };
            let out = ctrl
                .step_with_probe(FIXED_DT, &MovingFrame::WORLD, &input, |p| {
                    GroundHit::hit(DVec3::new(p.x, slope_y(p.z), p.z), normal, 0)
                })
                .unwrap();
            checker.observe(&MovingFrame::WORLD, &out.pose, normal);
        }
        let m = ctrl.state.foot_solver.metrics();
        println!(
            "slope 30deg {label}: slide={:.4} mm, indep={:.4} mm, vert={:.4} mm, landed={}",
            m.max_planted_slide_m * 1e3,
            checker.max_slide_m * 1e3,
            m.max_planted_vertical_error_m * 1e3,
            m.swing_steps_landed
        );
        assert!(m.passes_gate_6(), "slope {label} failed Gate 6: {m:?}");
        assert!(checker.max_slide_m <= Gate6Metrics::GATE_6_LIMIT_M);
        assert!(checker.max_vert_m <= Gate6Metrics::GATE_6_LIMIT_M);
        assert!(m.swing_steps_landed >= 4);
    }
}

#[test]
fn gate2_rolling_platform_15_deg_8s_period_foot_slide() {
    let max_roll = 15.0_f64.to_radians();
    let omega = 2.0 * PI / 8.0;

    for (label, speed, turn_rate, height) in [
        ("idle", 0.0_f64, 0.0_f64, 1.8_f64),
        ("turn_in_place", 0.0, 0.8, 1.8),
        ("walk_1.2", 1.2, 0.0, 1.8),
        ("crouch_walk_0.8", 0.8, 0.0, 1.5),
        ("run_6.0", 6.0, 0.0, 1.8),
    ] {
        let mut ctrl = AnimController::builtin().unwrap();
        let mut checker = IndependentFootChecker::new();
        let mut local_z = 0.0;
        let mut yaw = 0.0;
        // Simulate 1.5 full roll periods (12 s = 720 steps at 60 Hz).
        for step in 0..720 {
            let t = (step as f64) * FIXED_DT;
            let roll = max_roll * libm::sin(omega * t);
            let frame = MovingFrame::new(
                7,
                DVec3::new(0.25 * libm::sin(0.5 * t), 0.15 * libm::cos(0.7 * t), -0.4 * t),
                quat_from_axis_angle(DVec3::Z, roll),
            );
            local_z -= speed * FIXED_DT;
            yaw += turn_rate * FIXED_DT;
            let pos_w = frame.point_to_world(DVec3::new(0.0, 0.0, local_z));
            let rot_w = quat_from_axis_angle(DVec3::Y, yaw);
            let up_platform = frame.dir_to_world(DVec3::Y);
            let input = BodyInput {
                position: pos_w,
                rotation: rot_w,
                relative_velocity: DVec3::new(0.0, 0.0, -speed),
                turn_rate_rad_s: turn_rate,
                height,
                full_height: 1.8,
                grounded: true,
                ladder: None,
                ground: Some(7),
            };
            let out = ctrl
                .step_with_probe(FIXED_DT, &frame, &input, |p| {
                    let pl = frame.point_to_local(p);
                    GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), up_platform, 7)
                })
                .unwrap();
            checker.observe(&frame, &out.pose, DVec3::Y);
        }
        let m = ctrl.state.foot_solver.metrics();
        println!(
            "rolling 15deg/8s {label}: slide={:.4} mm, indep={:.4} mm, vert={:.4} mm, landed={}",
            m.max_planted_slide_m * 1e3,
            checker.max_slide_m * 1e3,
            m.max_planted_vertical_error_m * 1e3,
            m.swing_steps_landed
        );
        assert!(m.passes_gate_6(), "rolling {label} failed Gate 6: {m:?}");
        assert!(checker.max_slide_m <= Gate6Metrics::GATE_6_LIMIT_M);
        assert!(checker.max_vert_m <= Gate6Metrics::GATE_6_LIMIT_M);
    }
}

fn input_for_movement(m: Movement, z: &mut f64, y: &mut f64) -> BodyInput {
    match m {
        Movement::Idle => BodyInput { position: DVec3::new(0.0, *y, *z), ..BodyInput::standing_idle() },
        Movement::Walk => {
            *z -= 1.2 * FIXED_DT;
            BodyInput {
                position: DVec3::new(0.0, *y, *z),
                relative_velocity: DVec3::new(0.0, 0.0, -1.2),
                ..BodyInput::standing_idle()
            }
        }
        Movement::Run => {
            *z -= 4.5 * FIXED_DT;
            BodyInput {
                position: DVec3::new(0.0, *y, *z),
                relative_velocity: DVec3::new(0.0, 0.0, -4.5),
                ..BodyInput::standing_idle()
            }
        }
        Movement::Crouch => BodyInput { position: DVec3::new(0.0, *y, *z), height: 1.5, ..BodyInput::standing_idle() },
        Movement::CrouchWalk => {
            *z -= 0.8 * FIXED_DT;
            BodyInput {
                position: DVec3::new(0.0, *y, *z),
                relative_velocity: DVec3::new(0.0, 0.0, -0.8),
                height: 1.5,
                ..BodyInput::standing_idle()
            }
        }
        Movement::Climb => {
            *y += 0.7 * FIXED_DT;
            BodyInput {
                position: DVec3::new(0.0, *y, *z),
                relative_velocity: DVec3::new(0.0, 0.7, 0.0),
                grounded: false,
                ladder: Some(3),
                ground: Some(3),
                ..BodyInput::standing_idle()
            }
        }
        Movement::Fall => {
            *y -= 2.0 * FIXED_DT;
            BodyInput {
                position: DVec3::new(0.0, *y, *z),
                relative_velocity: DVec3::new(0.0, -2.0, 0.0),
                grounded: false,
                ladder: None,
                ground: None,
                ..BodyInput::standing_idle()
            }
        }
        Movement::Land => BodyInput { position: DVec3::new(0.0, *y, *z), ..BodyInput::standing_idle() },
    }
}

#[test]
fn gate3_transition_matrix_8x8_no_jumps() {
    let mut worst_local_m = 0.0_f64;
    let mut worst_local_pair = (Movement::Idle, Movement::Idle, Joint::Pelvis);
    let mut worst_rot_rad = 0.0_f64;
    let mut worst_rot_pair = (Movement::Idle, Movement::Idle, Joint::Pelvis);
    let mut worst_first_step_local_m = 0.0_f64;
    let mut worst_first_step_rot_rad = 0.0_f64;

    println!("\n8x8 Transition Matrix (max body-local translation mm / max rot deg across transition):");
    for from in Movement::ALL {
        let mut row = format!("{:>11}:", from.name());
        for to in Movement::ALL {
            let mut ctrl = AnimController::builtin().unwrap();
            let mut z = 0.0;
            let mut y = 0.0;

            // Reach steady `from` movement (for Land, come from Fall first).
            if from == Movement::Land {
                for _ in 0..30 {
                    let inp = input_for_movement(Movement::Fall, &mut z, &mut y);
                    let g_y = y;
                    ctrl.step_with_probe(FIXED_DT, &MovingFrame::WORLD, &inp, |p| {
                        GroundHit::hit(DVec3::new(p.x, g_y, p.z), DVec3::Y, 0)
                    })
                    .unwrap();
                }
                for _ in 0..6 {
                    let inp = input_for_movement(Movement::Land, &mut z, &mut y);
                    let g_y = y;
                    ctrl.step_with_probe(FIXED_DT, &MovingFrame::WORLD, &inp, |p| {
                        GroundHit::hit(DVec3::new(p.x, g_y, p.z), DVec3::Y, 0)
                    })
                    .unwrap();
                }
            } else {
                for _ in 0..45 {
                    let inp = input_for_movement(from, &mut z, &mut y);
                    let g_y = y;
                    ctrl.step_with_probe(FIXED_DT, &MovingFrame::WORLD, &inp, |p| {
                        GroundHit::hit(DVec3::new(p.x, g_y, p.z), DVec3::Y, 0)
                    })
                    .unwrap();
                }
            }

            // Prepare `to` transition cleanly (keep ground height aligned to body feet on landing/climb exit).
            if to == Movement::Land && from != Movement::Fall {
                // Briefly step into airborne then ground to trigger Land cleanly.
                let inp_air = input_for_movement(Movement::Fall, &mut z, &mut y);
                let g_y = y;
                ctrl.step_with_probe(FIXED_DT, &MovingFrame::WORLD, &inp_air, |p| {
                    GroundHit::hit(DVec3::new(p.x, g_y, p.z), DVec3::Y, 0)
                })
                .unwrap();
            }

            let mut prev_local = ctrl.state.curr_pose.to_local(DVec3::new(0.0, y, z), DQuat::IDENTITY);
            let mut pair_max_t = 0.0_f64;
            let mut pair_max_r = 0.0_f64;
            let mut pair_t_joint = Joint::Pelvis;
            let mut pair_r_joint = Joint::Pelvis;

            for step in 0..24 {
                let inp = input_for_movement(to, &mut z, &mut y);
                let g_y = y;
                let out = ctrl
                    .step_with_probe(FIXED_DT, &MovingFrame::WORLD, &inp, |p| {
                        GroundHit::hit(DVec3::new(p.x, g_y, p.z), DVec3::Y, 0)
                    })
                    .unwrap();
                let cur_local = out.pose.to_local(inp.position, inp.rotation);
                let jump = measure_pose_jump(&prev_local, &cur_local);
                if step == 0 {
                    worst_first_step_local_m = worst_first_step_local_m.max(jump.max_translation_m);
                    worst_first_step_rot_rad = worst_first_step_rot_rad.max(jump.max_rotation_rad);
                }
                if jump.max_translation_m > pair_max_t {
                    pair_max_t = jump.max_translation_m;
                    pair_t_joint = jump.max_translation_joint;
                }
                if jump.max_rotation_rad > pair_max_r {
                    pair_max_r = jump.max_rotation_rad;
                    pair_r_joint = jump.max_rotation_joint;
                }
                prev_local = cur_local;
            }

            if pair_max_t > worst_local_m {
                worst_local_m = pair_max_t;
                worst_local_pair = (from, to, pair_t_joint);
            }
            if pair_max_r > worst_rot_rad {
                worst_rot_rad = pair_max_r;
                worst_rot_pair = (from, to, pair_r_joint);
            }
            row.push_str(&format!(" {:4.1}/{:4.1}", pair_max_t * 1e3, pair_max_r.to_degrees()));
        }
        println!("{row}");
    }

    println!(
        "8x8 worst local step: {:.2} mm ({} -> {}, {}) | worst rot step: {:.2} deg ({} -> {}, {}) | worst first-step: {:.2} mm / {:.2} deg",
        worst_local_m * 1e3,
        worst_local_pair.0.name(),
        worst_local_pair.1.name(),
        worst_local_pair.2.name(),
        worst_rot_rad.to_degrees(),
        worst_rot_pair.0.name(),
        worst_rot_pair.1.name(),
        worst_rot_pair.2.name(),
        worst_first_step_local_m * 1e3,
        worst_first_step_rot_rad.to_degrees()
    );

    // Every pair must transition smoothly with zero single-step snap (note: steady 4.5 m/s running swing feet move ~136 mm/step = 8.2 m/s).
    assert!(
        worst_local_m <= 0.165,
        "transition jump too large: {:.2} mm on {} -> {} ({})",
        worst_local_m * 1e3,
        worst_local_pair.0.name(),
        worst_local_pair.1.name(),
        worst_local_pair.2.name()
    );
    assert!(
        worst_rot_rad <= 0.35,
        "transition rotation jump too large: {:.2} deg on {} -> {} ({})",
        worst_rot_rad.to_degrees(),
        worst_rot_pair.0.name(),
        worst_rot_pair.1.name(),
        worst_rot_pair.2.name()
    );
}

#[test]
fn gate4_bit_exact_determinism_and_save_load() {
    fn step_scenario(ctrl: &mut AnimController, start: usize, end: usize) -> Vec<u64> {
        let mut bits = Vec::new();
        for i in start..end {
            let t = (i as f64) * FIXED_DT;
            let roll = 15.0_f64.to_radians() * libm::sin(2.0 * PI * t / 8.0);
            let frame = MovingFrame::new(
                42,
                DVec3::new(0.2 * libm::sin(t), 0.1 * libm::cos(1.1 * t), -0.8 * t),
                quat_from_axis_angle(DVec3::Z, roll),
            );
            let (speed, height, grounded, ladder) = if i < 30 {
                (1.2, 1.8, true, None)
            } else if i < 55 {
                (4.2, 1.8, true, None)
            } else if i < 75 {
                (0.9, 1.5, true, None)
            } else if i < 95 {
                (0.6, 1.8, false, Some(9))
            } else if i < 105 {
                (0.0, 1.8, false, None)
            } else {
                (1.0, 1.8, true, None)
            };
            let local_z = -0.02 * (i as f64) * speed;
            let pos = frame.point_to_world(DVec3::new(0.0, if ladder.is_some() { 0.4 } else { 0.0 }, local_z));
            let up_p = frame.dir_to_world(DVec3::Y);
            let input = BodyInput {
                position: pos,
                rotation: quat_from_axis_angle(DVec3::Y, 0.1 * libm::sin(t)),
                relative_velocity: if ladder.is_some() {
                    DVec3::new(0.0, speed, 0.0)
                } else {
                    DVec3::new(0.0, 0.0, -speed)
                },
                turn_rate_rad_s: 0.1 * libm::cos(t),
                height,
                full_height: 1.8,
                grounded,
                ladder,
                ground: Some(42),
            };
            ctrl.step_with_probe(FIXED_DT, &frame, &input, |p| {
                let pl = frame.point_to_local(p);
                GroundHit::hit(frame.point_to_world(DVec3::new(pl.x, 0.0, pl.z)), up_p, 42)
            })
            .unwrap();
            bits.extend(body_bits(ctrl));
        }
        bits
    }

    // Run 1 vs Run 2: bit-identical.
    let mut a = AnimController::builtin().unwrap();
    let mut b = AnimController::builtin().unwrap();
    let bits_a = step_scenario(&mut a, 0, 120);
    let bits_b = step_scenario(&mut b, 0, 120);
    assert_eq!(bits_a, bits_b, "two identical 60 Hz runs must produce identical bits");

    // 60 steps -> save RON -> fresh controller -> load RON -> 60 steps == 120 unbroken steps to exact bits.
    let mut c = AnimController::builtin().unwrap();
    let mut bits_split = step_scenario(&mut c, 0, 60);
    let saved = c.save_state_ron().unwrap();
    let mut d = AnimController::builtin().unwrap();
    d.load_state_ron(&saved).unwrap();
    assert_eq!(body_bits(&c), body_bits(&d), "loaded state must match saved state to exact bits");
    bits_split.extend(step_scenario(&mut d, 60, 120));
    assert_eq!(bits_a, bits_split, "60 + save + load + 60 must match unbroken 120 steps to exact bits");
}

#[test]
fn gate4_substep_interpolation_blends_cleanly() {
    let mut ctrl = AnimController::builtin().unwrap();
    let mut z = 0.0;
    for _ in 0..40 {
        z -= 3.5 * FIXED_DT;
        let inp = BodyInput {
            position: DVec3::new(0.0, 0.0, z),
            relative_velocity: DVec3::new(0.0, 0.0, -3.5),
            ..BodyInput::standing_idle()
        };
        ctrl.step_with_probe(FIXED_DT, &MovingFrame::WORLD, &inp, |p| {
            GroundHit::hit(DVec3::new(p.x, 0.0, p.z), DVec3::Y, 0)
        })
        .unwrap();
    }

    let p0 = ctrl.sample_interpolated(0.0).unwrap();
    let p25 = ctrl.sample_interpolated(0.25).unwrap();
    let p50 = ctrl.sample_interpolated(0.5).unwrap();
    let p75 = ctrl.sample_interpolated(0.75).unwrap();
    let p1 = ctrl.sample_interpolated(1.0).unwrap();

    assert_eq!(p0, ctrl.state.prev_pose);
    assert_eq!(p1, ctrl.state.curr_pose);
    for j in Joint::ALL {
        let mid_expected = p0.joint(j).position * 0.5 + p1.joint(j).position * 0.5;
        assert!(vec_len(p50.joint(j).position - mid_expected) < 1e-12);
        let d01 = vec_len(p1.joint(j).position - p0.joint(j).position);
        let d02 = vec_len(p25.joint(j).position - p0.joint(j).position);
        let d05 = vec_len(p50.joint(j).position - p0.joint(j).position);
        let d07 = vec_len(p75.joint(j).position - p0.joint(j).position);
        assert!(d02 <= d05 + 1e-12 && d05 <= d07 + 1e-12 && d07 <= d01 + 1e-12);
        let r01 = quat_angle_between(p0.joint(j).rotation, p1.joint(j).rotation);
        let r05 = quat_angle_between(p0.joint(j).rotation, p50.joint(j).rotation);
        assert!((r05 - 0.5 * r01).abs() < 1e-10);
    }

    // Explicit free-function check with 90 deg rotation around Y.
    let mut a = BodyPose::identity();
    let mut b = BodyPose::identity();
    a.joints[0].rotation = DQuat::IDENTITY;
    b.joints[0].rotation = quat_from_axis_angle(DVec3::Y, PI * 0.5);
    let mid = interpolate_poses(&a, &b, 0.5).unwrap();
    let expected_fwd = rotate_vec(quat_from_axis_angle(DVec3::Y, PI * 0.25), DVec3::NEG_Z);
    let got_fwd = rotate_vec(mid.joints[0].rotation, DVec3::NEG_Z);
    assert!(vec_len(got_fwd - expected_fwd) < 1e-12);
}

#[test]
fn data_files_load_from_disk_and_match_builtin() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/movements");
    let loaded = MovementSet::load_from_dir(&dir).unwrap();
    assert_eq!(loaded, MovementSet::builtin().unwrap());
    let cfg_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/config.ron");
    let cfg_text = std::fs::read_to_string(cfg_path).unwrap();
    assert_eq!(AnimConfig::from_ron(&cfg_text).unwrap(), AnimConfig::builtin().unwrap());
}
