//! Deterministic reproducers and controlled diagnostic experiments for the two open physics faults:
//! 1. `REQ-creep-on-a-calm-ship` — crates creeping across a floating ship in dead calm.
//! 2. `REQ-impulse-of-sideways-hits` — `Contact::impulse` error when a colliding body moves sideways.

use eng_core::{DQuat, DT, DVec3, ForceAt, GRAVITY, Motion, Pose, Vec3};
use eng_ocean::{FlatWater, HullFloat, buoyancy};
use eng_physics::{BodyDesc, BodyKind, Layer, PhysicsApi, Shape, World};
use eng_sim::{Sim, SimApi};
use std::path::Path;

/// Jolt's `Body::AddRotationStep` threshold: `1e-6 rad` per collision substep.
/// With `COLLISION_STEPS = 4` per `DT = 1/60 s`, that corresponds to `0.24 mrad/s`.
pub const JOLT_ROTATION_THRESHOLD_RAD_PER_S: f64 = 1e-6 / (DT / 4.0);

fn cuboid(hx: f32, hy: f32, hz: f32) -> Shape {
    Shape::Box { half: Vec3::new(hx, hy, hz) }
}

fn body_desc(kind: BodyKind, layer: Layer, shape: Shape, pose: Pose, mass: f64) -> BodyDesc {
    BodyDesc {
        kind,
        layer,
        shape,
        pose,
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    }
}

/// Summary of the calm-ship creep experiment on a synthetic 2-deck floating hull.
#[derive(Clone, Debug)]
pub struct CalmShipReport {
    pub upper_drift_mm: f64,
    pub lower_drift_mm: f64,
    pub upper_predicted_mm: f64,
    pub lower_predicted_mm: f64,
    pub final_omega_mrad_s: f64,
    pub final_tilt_deg: f64,
    pub frozen_steps: usize,
    pub total_steps: usize,
    /// Naive cure (Idea 1 in REQ: zero omega before step if < 0.24 mrad/s).
    pub naive_zero_upper_mm: f64,
    pub naive_zero_lower_mm: f64,
    /// Real cure: integrate dropped sub-threshold rotations in f64 so hull reaches true equilibrium (theta->0, omega->0).
    pub cured_upper_drift_mm: f64,
    pub cured_lower_drift_mm: f64,
    pub cured_final_omega_mrad_s: f64,
    pub cured_final_tilt_deg: f64,
}

/// Summary of one point in the angular-velocity cliff sweep around `0.24 mrad/s`.
#[derive(Clone, Debug)]
pub struct CliffPoint {
    pub omega_mrad_s: f64,
    pub actual_turn_mrad: f64,
    pub expected_turn_mrad: f64,
    pub frozen_steps: usize,
    pub upper_drift_x_mm: f64,
    pub lower_drift_x_mm: f64,
    pub predicted_upper_x_mm: f64,
    pub predicted_lower_x_mm: f64,
}

/// Runs the controlled angular-velocity cliff sweep proving Jolt's `0.24 mrad/s` `AddRotationStep` cutoff.
pub fn run_rotation_cliff_sweep() -> Vec<CliffPoint> {
    let rates_mrad_s = [0.05, 0.15, 0.20, 0.23, 0.239, 0.241, 0.25, 0.35, 0.50];
    let steps = 600usize; // 10 seconds
    let mut out = Vec::with_capacity(rates_mrad_s.len());

    for &omega_mrad in &rates_mrad_s {
        let omega = omega_mrad * 1e-3;
        let mut world = World::new();

        // Compound hull with two flat decks: upper at y = +2.0 (above CoM y = 0.0), lower at y = -2.0 (below CoM).
        let hull_shape = Shape::Compound {
            parts: vec![
                (Pose { position: DVec3::new(0.0, 2.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(6.0, 0.1, 6.0)),
                (Pose { position: DVec3::new(0.0, -2.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(6.0, 0.1, 6.0)),
            ],
        };
        let mut hull_desc = body_desc(BodyKind::Dynamic, Layer::Hull, hull_shape, Pose::IDENTITY, 500_000.0);
        hull_desc.center_of_mass = Some(DVec3::ZERO);
        let hull = world.add_body(&hull_desc).unwrap();

        let upper = world
            .add_body(&body_desc(
                BodyKind::Dynamic,
                Layer::Prop,
                cuboid(0.4, 0.4, 0.4),
                Pose { position: DVec3::new(0.0, 2.501, 0.0), rotation: DQuat::IDENTITY },
                20.0,
            ))
            .unwrap();
        let lower = world
            .add_body(&body_desc(
                BodyKind::Dynamic,
                Layer::Prop,
                cuboid(0.4, 0.4, 0.4),
                Pose { position: DVec3::new(0.0, -1.499, 0.0), rotation: DQuat::IDENTITY },
                20.0,
            ))
            .unwrap();

        // Let crates settle for 1 s with gravity cancelled on the hull.
        for _ in 0..60 {
            let com = world.body(hull).unwrap().center_of_mass;
            world.add_force(hull, ForceAt { force: DVec3::Y * 500_000.0 * GRAVITY, point: com }).unwrap();
            world.step().unwrap();
        }
        world.set_motion(hull, Motion { linear: DVec3::ZERO, angular: DVec3::new(0.0, 0.0, omega) }).unwrap();

        let hull0 = world.body(hull).unwrap();
        let upper0_local = hull0.pose.point_to_local(world.body(upper).unwrap().pose.position);
        let lower0_local = hull0.pose.point_to_local(world.body(lower).unwrap().pose.position);
        let upper_dy = world.body(upper).unwrap().center_of_mass.y - hull0.center_of_mass.y;
        let lower_dy = world.body(lower).unwrap().center_of_mass.y - hull0.center_of_mass.y;

        let mut prev_rot = hull0.pose.rotation;
        let mut total_turn = 0.0;
        let mut frozen = 0usize;

        for _ in 0..steps {
            let com = world.body(hull).unwrap().center_of_mass;
            world.add_force(hull, ForceAt { force: DVec3::Y * 500_000.0 * GRAVITY, point: com }).unwrap();
            world.set_motion(hull, Motion { linear: DVec3::ZERO, angular: DVec3::new(0.0, 0.0, omega) }).unwrap();
            world.step().unwrap();
            let rot = world.body(hull).unwrap().pose.rotation;
            let dtheta = rot.angle_between(prev_rot);
            if dtheta == 0.0 {
                frozen += 1;
            }
            total_turn += dtheta;
            prev_rot = rot;
        }

        let hull1 = world.body(hull).unwrap();
        let upper1_local = hull1.pose.point_to_local(world.body(upper).unwrap().pose.position);
        let lower1_local = hull1.pose.point_to_local(world.body(lower).unwrap().pose.position);
        let t_total = steps as f64 * DT;

        out.push(CliffPoint {
            omega_mrad_s: omega_mrad,
            actual_turn_mrad: total_turn * 1e3,
            expected_turn_mrad: omega * t_total * 1e3,
            frozen_steps: frozen,
            upper_drift_x_mm: (upper1_local.x - upper0_local.x) * 1e3,
            lower_drift_x_mm: (lower1_local.x - lower0_local.x) * 1e3,
            predicted_upper_x_mm: -omega * upper_dy * t_total * 1e3,
            predicted_lower_x_mm: -omega * lower_dy * t_total * 1e3,
        });
    }
    out
}

#[derive(Clone, Copy)]
enum CalmCure {
    None,
    /// Naive: zero hull omega before step when below cutoff.
    NaivePreZero,
    /// Integrate dropped sub-threshold rotations in f64 & apply via set_pose when Jolt drops AddRotationStep.
    IntegrateDroppedRotation,
}

/// Runs the calm-water floating 2-deck hull reproducer comparing baseline, naive pre-zeroing,
/// and dropped-rotation integration.
pub fn run_synthetic_calm_ship(initial_tilt_rad: f64, seconds: f64) -> CalmShipReport {
    let run_once = |cure: CalmCure| {
        let mut world = World::new();
        let water = FlatWater { height: 0.0 };
        let mass = 344_700.0;

        let hull_shape = Shape::Compound {
            parts: vec![
                (Pose { position: DVec3::new(0.0, 2.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(4.0, 0.1, 10.0)),
                (Pose { position: DVec3::new(0.0, -2.2, 0.0), rotation: DQuat::IDENTITY }, cuboid(4.0, 0.1, 10.0)),
            ],
        };
        let float = HullFloat {
            columns: HullFloat::box_columns(DVec3::new(-3.8, -3.2, -9.5), DVec3::new(3.8, 1.5, 9.5), 6, 10),
            drag_vertical: 1.5,
            drag_horizontal: 0.4,
        };
        let wl = float.waterline(mass).unwrap();
        let init_pose =
            Pose { position: DVec3::new(0.0, -wl, 0.0), rotation: DQuat::from_rotation_z(initial_tilt_rad) };
        let mut hull_desc = body_desc(BodyKind::Dynamic, Layer::Hull, hull_shape, init_pose, mass);
        hull_desc.center_of_mass = Some(DVec3::new(0.0, -1.2, 0.0));
        let hull = world.add_body(&hull_desc).unwrap();

        let place = |local: DVec3| Pose { position: init_pose.point_to_world(local), rotation: init_pose.rotation };
        let upper = world
            .add_body(&body_desc(
                BodyKind::Dynamic,
                Layer::Prop,
                cuboid(0.4, 0.4, 0.4),
                place(DVec3::new(0.0, 2.52, 0.0)),
                20.0,
            ))
            .unwrap();
        let lower = world
            .add_body(&body_desc(
                BodyKind::Dynamic,
                Layer::Prop,
                cuboid(0.4, 0.4, 0.4),
                place(DVec3::new(0.0, -1.68, 0.0)),
                20.0,
            ))
            .unwrap();

        let mut forces = Vec::new();
        let settle_steps = (10.0 / DT).round() as usize;
        let measure_steps = (seconds / DT).round() as usize;
        let mut residual_rot = DVec3::ZERO;

        let mut step_with_cure = |world: &mut World, t: f64| {
            let state = world.body(hull).unwrap();
            let rot_before = state.pose.rotation;
            buoyancy(&water, &float, mass, &state.pose, state.center_of_mass, &state.motion, t, &mut forces);
            for f in &forces {
                world.add_force(hull, *f).unwrap();
            }
            if matches!(cure, CalmCure::NaivePreZero)
                && state.motion.angular.length() < JOLT_ROTATION_THRESHOLD_RAD_PER_S * 1.05
            {
                world.set_motion(hull, Motion { linear: state.motion.linear, angular: DVec3::ZERO }).unwrap();
            }
            world.step().unwrap();

            if matches!(cure, CalmCure::IntegrateDroppedRotation) {
                let after = world.body(hull).unwrap();
                let dtheta = after.pose.rotation.angle_between(rot_before);
                let omega = after.motion.angular;
                // If Jolt dropped AddRotationStep (dtheta < 1e-7, accounting for acos(1 - eps) ~ 3e-8),
                // integrate the dropped rotation in f64 around CoM and write it back.
                if dtheta < 1e-7 && omega.length() > 0.0 {
                    residual_rot += omega * DT;
                    let dq = DQuat::from_scaled_axis(residual_rot);
                    let old_com = after.center_of_mass;
                    let offset = after.pose.position - old_com;
                    let new_pose =
                        Pose { position: old_com + dq * offset, rotation: (dq * after.pose.rotation).normalize() };
                    world.set_pose(hull, new_pose).unwrap();
                    // Only clear residual if f32 quaternion actually absorbed the step.
                    let updated = world.body(hull).unwrap().pose.rotation;
                    if updated.angle_between(after.pose.rotation) > 1e-8 {
                        residual_rot = DVec3::ZERO;
                    }
                } else {
                    residual_rot = DVec3::ZERO;
                }
            }
        };

        for step in 0..settle_steps {
            step_with_cure(&mut world, step as f64 * DT);
        }

        let hull_start = world.body(hull).unwrap();
        let u0 = hull_start.pose.point_to_local(world.body(upper).unwrap().pose.position);
        let l0 = hull_start.pose.point_to_local(world.body(lower).unwrap().pose.position);
        let mut prev_rot = hull_start.pose.rotation;
        let mut frozen = 0usize;
        let mut pred_upper = DVec3::ZERO;
        let mut pred_lower = DVec3::ZERO;

        for step in 0..measure_steps {
            let t = (settle_steps + step) as f64 * DT;
            step_with_cure(&mut world, t);

            let next = world.body(hull).unwrap();
            let dtheta = next.pose.rotation.angle_between(prev_rot);
            if dtheta == 0.0 && next.motion.angular.length() > 1e-9 {
                frozen += 1;
                let u_pos = world.body(upper).unwrap().center_of_mass;
                let l_pos = world.body(lower).unwrap().center_of_mass;
                let u_v_world = next.motion.angular.cross(u_pos - next.center_of_mass);
                let l_v_world = next.motion.angular.cross(l_pos - next.center_of_mass);
                pred_upper += (next.pose.rotation.inverse() * u_v_world) * DT;
                pred_lower += (next.pose.rotation.inverse() * l_v_world) * DT;
            }
            prev_rot = next.pose.rotation;
        }

        let hull_end = world.body(hull).unwrap();
        let u1 = hull_end.pose.point_to_local(world.body(upper).unwrap().pose.position);
        let l1 = hull_end.pose.point_to_local(world.body(lower).unwrap().pose.position);
        let tilt_deg = (hull_end.pose.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees();
        (
            (u1.x - u0.x) * 1e3,
            (l1.x - l0.x) * 1e3,
            pred_upper.x * 1e3,
            pred_lower.x * 1e3,
            hull_end.motion.angular.length() * 1e3,
            tilt_deg,
            frozen,
            measure_steps,
        )
    };

    let (u_mm, l_mm, pu_mm, pl_mm, omega_mrad, tilt_deg, frozen, total) = run_once(CalmCure::None);
    let (nu_mm, nl_mm, ..) = run_once(CalmCure::NaivePreZero);
    let (cu_mm, cl_mm, _, _, c_omega, c_tilt, _, _) = run_once(CalmCure::IntegrateDroppedRotation);
    CalmShipReport {
        upper_drift_mm: u_mm,
        lower_drift_mm: l_mm,
        upper_predicted_mm: pu_mm,
        lower_predicted_mm: pl_mm,
        final_omega_mrad_s: omega_mrad,
        final_tilt_deg: tilt_deg,
        frozen_steps: frozen,
        total_steps: total,
        naive_zero_upper_mm: nu_mm,
        naive_zero_lower_mm: nl_mm,
        cured_upper_drift_mm: cu_mm,
        cured_lower_drift_mm: cl_mm,
        cured_final_omega_mrad_s: c_omega,
        cured_final_tilt_deg: c_tilt,
    }
}

/// Runs the cooked `test_ship` in dead calm water via `eng-sim` and prints upper & lower deck creep.
pub fn run_test_ship_calm_repro(repo_root: &Path) -> Result<(), String> {
    let abs_root = std::fs::canonicalize(repo_root).map_err(|e| e.to_string())?;
    let model_path = abs_root.join("assets/cooked/test_ship/test_ship.model.ron");
    if !model_path.exists() {
        return Err(format!("missing {}", model_path.display()));
    }
    let tmp_dir = std::env::temp_dir().join(format!("breaker-calm-ship-{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let sea_path = tmp_dir.join("calm.sea.ron");
    std::fs::write(&sea_path, "(waves: [])\n").map_err(|e| e.to_string())?;

    let model_stem = abs_root.join("assets/cooked/test_ship/test_ship");
    let scenario_text = format!(
        r#"(
    seed: 1,
    duration: 70.0,
    sea: "calm.sea.ron",
    objects: [
        (name: "brig", body: (kind: Dynamic, layer: Hull, shape: FromModel, pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 344700.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: Some("{}")),
        (name: "upper_fore", body: (kind: Dynamic, layer: Prop, shape: Box(half: (0.4, 0.4, 0.4)), pose: (position: (-2.0, 2.05, -6.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 20.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: None),
        (name: "upper_aft", body: (kind: Dynamic, layer: Prop, shape: Box(half: (0.4, 0.4, 0.4)), pose: (position: (2.0, 2.05, 6.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 20.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: None),
        (name: "lower_mid", body: (kind: Dynamic, layer: Prop, shape: Box(half: (0.4, 0.4, 0.4)), pose: (position: (0.0, -0.05, 4.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 20.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: None),
    ],
    characters: [],
    events: [],
    cameras: [],
    shots: [],
)"#,
        model_stem.display()
    );
    let scenario_path = tmp_dir.join("calm_test_ship.scenario.ron");
    std::fs::write(&scenario_path, &scenario_text).map_err(|e| e.to_string())?;

    let mut sim = Sim::load(&scenario_path).map_err(|e| e.to_string())?;
    let ship_id = sim.bodies()[0];
    let crate_ids = [sim.bodies()[1], sim.bodies()[2], sim.bodies()[3]];
    let crate_names = ["upper_fore", "upper_aft", "lower_mid"];

    for _ in 0..600 {
        sim.step().map_err(|e| e.to_string())?;
    }
    let ship0 = sim.physics().body(ship_id).map_err(|e| e.to_string())?;
    let starts: Vec<DVec3> =
        crate_ids.iter().map(|&id| ship0.pose.point_to_local(sim.physics().body(id).unwrap().pose.position)).collect();
    let mut prev_rot = ship0.pose.rotation;
    let mut frozen_steps = 0usize;
    let mut predicted = [DVec3::ZERO; 3];
    let mut omega_max_during_frozen = 0.0f64;

    for _ in 0..3600 {
        sim.step().map_err(|e| e.to_string())?;
        let ship = sim.physics().body(ship_id).unwrap();
        let dtheta = ship.pose.rotation.angle_between(prev_rot);
        if dtheta == 0.0 && ship.motion.angular.length() > 1e-9 {
            frozen_steps += 1;
            omega_max_during_frozen = omega_max_during_frozen.max(ship.motion.angular.length());
            for (idx, &cid) in crate_ids.iter().enumerate() {
                let c = sim.physics().body(cid).unwrap();
                let v_phantom = ship.motion.angular.cross(c.center_of_mass - ship.center_of_mass);
                predicted[idx] += (ship.pose.rotation.inverse() * v_phantom) * DT;
            }
        }
        prev_rot = ship.pose.rotation;
    }

    let ship1 = sim.physics().body(ship_id).unwrap();
    let tilt_deg = (ship1.pose.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees();
    println!("=== Experiment 3: Cooked test_ship in dead calm (t = 10s..70s, 3600 steps) ===");
    println!(
        "  ship CoM_y = {:.3} m, final tilt = {:.4} deg, final |omega| = {:.4} mrad/s (vec = [{:.4}, {:.4}, {:.4}] mrad/s)",
        ship1.center_of_mass.y,
        tilt_deg,
        ship1.motion.angular.length() * 1e3,
        ship1.motion.angular.x * 1e3,
        ship1.motion.angular.y * 1e3,
        ship1.motion.angular.z * 1e3,
    );
    println!(
        "  frozen rotation steps (dtheta == 0 while |omega| > 0): {frozen_steps}/3600 (max frozen |omega| = {:.4} mrad/s, theoretical cliff = {:.4} mrad/s)",
        omega_max_during_frozen * 1e3,
        JOLT_ROTATION_THRESHOLD_RAD_PER_S * 1e3
    );
    for (idx, &cid) in crate_ids.iter().enumerate() {
        let end = ship1.pose.point_to_local(sim.physics().body(cid).unwrap().pose.position);
        let d = (end - starts[idx]) * 1e3;
        let p = predicted[idx] * 1e3;
        let dy = sim.physics().body(cid).unwrap().center_of_mass.y - ship1.center_of_mass.y;
        println!(
            "  {:<10} (dy={:+.2}m): actual = ({:+.2}, {:+.2}, {:+.2}) mm | predicted = ({:+.2}, {:+.2}, {:+.2}) mm",
            crate_names[idx], dy, d.x, d.y, d.z, p.x, p.y, p.z
        );
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(())
}

/// Prints the full diagnostic suite for `REQ-creep-on-a-calm-ship`.
pub fn diagnose_calm_ship(repo_root: &Path) {
    println!("==================================================================");
    println!("DIAGNOSIS: REQ-creep-on-a-calm-ship");
    println!("==================================================================");
    println!(
        "Theoretical Jolt AddRotationStep cutoff: 1e-6 rad / (DT/4) = {:.4} mrad/s\n",
        JOLT_ROTATION_THRESHOLD_RAD_PER_S * 1e3
    );

    println!("--- Experiment 1: Direct angular-velocity cliff sweep (10 s coast, dy = +/-2.5 m) ---");
    println!(
        "{:>10} | {:>10} | {:>10} | {:>7} | {:>12} | {:>12} | {:>12} | {:>12}",
        "omega", "actual_th", "expect_th", "frozen", "upper_x_mm", "pred_u_mm", "lower_x_mm", "pred_l_mm"
    );
    for p in run_rotation_cliff_sweep() {
        println!(
            "{:>7.3} mr | {:>7.3} mr | {:>7.3} mr | {:>4}/600 | {:>+10.2} mm | {:>+10.2} mm | {:>+10.2} mm | {:>+10.2} mm",
            p.omega_mrad_s,
            p.actual_turn_mrad,
            p.expected_turn_mrad,
            p.frozen_steps,
            p.upper_drift_x_mm,
            p.predicted_upper_x_mm,
            p.lower_drift_x_mm,
            p.predicted_lower_x_mm,
        );
    }

    println!("\n--- Experiment 2: Synthetic floating 2-deck hull in dead calm (60 s after 10 s settle) ---");
    let synth = run_synthetic_calm_ship(0.02, 60.0);
    println!(
        "  Baseline:        upper = {:+.2} mm (pred {:+.2} mm), lower = {:+.2} mm (pred {:+.2} mm) | final |w|={:.4} mrad/s, tilt={:.4} deg, frozen={}/{}",
        synth.upper_drift_mm,
        synth.upper_predicted_mm,
        synth.lower_drift_mm,
        synth.lower_predicted_mm,
        synth.final_omega_mrad_s,
        synth.final_tilt_deg,
        synth.frozen_steps,
        synth.total_steps
    );
    println!(
        "  Naive pre-zero:  upper = {:+.2} mm, lower = {:+.2} mm (STILL creeps because buoyancy torque recreates sub-threshold omega inside Jolt's step!)",
        synth.naive_zero_upper_mm, synth.naive_zero_lower_mm
    );
    println!(
        "  Dropped-rot fix: upper = {:+.3} mm, lower = {:+.3} mm | final |w|={:.6} mrad/s, tilt={:.6} deg",
        synth.cured_upper_drift_mm,
        synth.cured_lower_drift_mm,
        synth.cured_final_omega_mrad_s,
        synth.cured_final_tilt_deg
    );

    println!();
    if let Err(e) = run_test_ship_calm_repro(repo_root) {
        println!("(Skipped cooked test_ship run: {e})");
    }
}

/// One bounce measurement for `REQ-impulse-of-sideways-hits`.
#[derive(Clone, Debug)]
pub struct SidewaysBounce {
    pub bounce: usize,
    pub vx: f64,
    pub vy_before: f64,
    pub vy_after: f64,
    pub omega_z_before: f64,
    pub true_impulse: f64,
    pub reported_impulse: f64,
    pub reported_err_pct: f64,
    pub post_center_err_pct: f64,
    pub toi_center_err_pct: f64,
    pub phantom_dx_mm: f64,
}

/// Pre- and post-step kinematic state of one body for TOI interpolation.
#[derive(Clone, Copy, Debug)]
pub struct BodyStep {
    pub c_before: DVec3,
    pub c_after: DVec3,
    pub v_before: DVec3,
    pub v_after: DVec3,
    pub dynamic: bool,
}

impl BodyStep {
    pub const STATIC_ZERO: Self = Self {
        c_before: DVec3::ZERO,
        c_after: DVec3::ZERO,
        v_before: DVec3::ZERO,
        v_after: DVec3::ZERO,
        dynamic: false,
    };
}

/// General two-body kinematic TOI estimator (`t_hit in [0, DT]`) from pre- and post-step CoM & linear velocity.
pub fn estimate_toi(a: BodyStep, b: BodyStep, normal: DVec3) -> f64 {
    let g_half = DVec3::Y * (0.5 * GRAVITY * DT);
    let v1_avg = if a.dynamic { a.v_before - g_half } else { a.v_before };
    let v2_avg = if b.dynamic { b.v_before - g_half } else { b.v_before };
    let disp_rel_n = ((a.c_after - a.c_before) - (b.c_after - b.c_before)).dot(normal);
    let vn_before = (v1_avg - v2_avg).dot(normal);
    let vn_after = (a.v_after - b.v_after).dot(normal);
    let denom = vn_before - vn_after;
    if denom.abs() > 1e-6 { ((disp_rel_n - vn_after * DT) / denom).clamp(0.0, DT) } else { 0.5 * DT }
}

/// Reproduces `REQ-impulse-of-sideways-hits` and compares candidate impulse formulas.
pub fn run_sideways_ball_experiment(vx: f64, friction: f32, restitution: f32, height: f64) -> Vec<SidewaysBounce> {
    let mut world = World::new();
    let floor = body_desc(
        BodyKind::Static,
        Layer::World,
        cuboid(500.0, 1.0, 500.0),
        Pose { position: DVec3::new(0.0, -1.0, 0.0), rotation: DQuat::IDENTITY },
        0.0,
    );
    world.add_body(&floor).unwrap();

    let radius = 0.2_f64;
    let mass = 10.0_f64;
    let inertia_sphere = 0.4 * mass * radius * radius;
    let mut desc = body_desc(
        BodyKind::Dynamic,
        Layer::Prop,
        Shape::Sphere { radius: radius as f32 },
        Pose { position: DVec3::new(0.0, height, 0.0), rotation: DQuat::IDENTITY },
        mass,
    );
    desc.motion.linear.x = vx;
    desc.friction = friction;
    desc.restitution = restitution;
    let ball = world.add_body(&desc).unwrap();

    let mut out = Vec::new();
    let mut bounces = 0usize;
    for _ in 0..360 {
        let before = world.body(ball).unwrap();
        world.step().unwrap();
        let after = world.body(ball).unwrap();
        if before.motion.linear.y < -1.5 && after.motion.linear.y > 0.0 {
            bounces += 1;
            let Some(hit) = world.contacts().iter().find(|c| c.started && (c.a == ball || c.b == ball)) else {
                continue;
            };
            let j_true = mass * (after.motion.linear.y - before.motion.linear.y + GRAVITY * DT);

            let normal = if hit.normal.y >= 0.0 { hit.normal } else { -hit.normal };
            let point = hit.point;
            let v_pre_grav = before.motion.linear - DVec3::Y * GRAVITY * DT;
            let omega_pre = before.motion.angular;

            // Candidate B: post-step center
            let lever_post = (point - after.center_of_mass).cross(normal);
            let give_post = 1.0 / mass + lever_post.length_squared() / inertia_sphere;
            let closing_post = -(v_pre_grav + omega_pre.cross(point - after.center_of_mass)).dot(normal);
            let bounce_e = if closing_post > 1.0 { f64::from(restitution) } else { 0.0 };
            let j_post = closing_post.max(0.0) * (1.0 + bounce_e) / give_post;

            // Candidate C: kinematic TOI-interpolated center & velocity
            let t_hit = estimate_toi(
                BodyStep {
                    c_before: before.center_of_mass,
                    c_after: after.center_of_mass,
                    v_before: before.motion.linear,
                    v_after: after.motion.linear,
                    dynamic: true,
                },
                BodyStep::STATIC_ZERO,
                normal,
            );
            let center_toi =
                before.center_of_mass + before.motion.linear * t_hit - DVec3::Y * (0.5 * GRAVITY * t_hit * t_hit);
            let v_toi = before.motion.linear - DVec3::Y * GRAVITY * t_hit;
            let lever_toi = (point - center_toi).cross(normal);
            let give_toi = 1.0 / mass + lever_toi.length_squared() / inertia_sphere;
            let closing_toi = -(v_toi + omega_pre.cross(point - center_toi)).dot(normal);
            let bounce_toi = if closing_toi > 1.0 { f64::from(restitution) } else { 0.0 };
            let j_toi = closing_toi.max(0.0) * (1.0 + bounce_toi) / give_toi;

            out.push(SidewaysBounce {
                bounce: bounces,
                vx: before.motion.linear.x,
                vy_before: before.motion.linear.y,
                vy_after: after.motion.linear.y,
                omega_z_before: omega_pre.z,
                true_impulse: j_true,
                reported_impulse: hit.impulse,
                reported_err_pct: 100.0 * (hit.impulse - j_true) / j_true,
                post_center_err_pct: 100.0 * (j_post - j_true) / j_true,
                toi_center_err_pct: 100.0 * (j_toi - j_true) / j_true,
                phantom_dx_mm: (point.x - before.center_of_mass.x) * 1e3,
            });
        }
    }
    out
}

/// Tests the exact same TOI-center formula on `an_off_centre_hit_is_softer` (stationary and moving sideways).
pub fn run_off_centre_plank_experiment(vx: f64) -> (f64, f64, f64, f64) {
    let mut world = World::new();
    let post = body_desc(
        BodyKind::Static,
        Layer::World,
        cuboid(0.1, 0.5, 0.5),
        Pose { position: DVec3::new(0.95 + vx * 0.06, -0.5, 0.0), rotation: DQuat::IDENTITY },
        0.0,
    );
    world.add_body(&post).unwrap();
    let mut desc = body_desc(
        BodyKind::Dynamic,
        Layer::Prop,
        cuboid(1.0, 0.1, 0.1),
        Pose { position: DVec3::new(0.0, 0.3, 0.0), rotation: DQuat::IDENTITY },
        12.0,
    );
    desc.motion.linear = DVec3::new(vx, -3.0, 0.0);
    let plank = world.add_body(&desc).unwrap();
    let mass = 12.0;
    let inertia_z = mass * (4.0 + 0.04) / 12.0;

    for _ in 0..30 {
        let before = world.body(plank).unwrap();
        world.step().unwrap();
        let after = world.body(plank).unwrap();
        if let Some(hit) = world.contacts().iter().find(|c| c.started) {
            let normal = if hit.normal.y >= 0.0 { hit.normal } else { -hit.normal };
            let t_hit = estimate_toi(
                BodyStep {
                    c_before: before.center_of_mass,
                    c_after: after.center_of_mass,
                    v_before: before.motion.linear,
                    v_after: after.motion.linear,
                    dynamic: true,
                },
                BodyStep::STATIC_ZERO,
                normal,
            );
            let center_toi =
                before.center_of_mass + before.motion.linear * t_hit - DVec3::Y * (0.5 * GRAVITY * t_hit * t_hit);
            let v_toi = before.motion.linear - DVec3::Y * GRAVITY * t_hit;
            let lever_toi = (hit.point - center_toi).cross(normal);
            let give_toi = 1.0 / mass + lever_toi.length_squared() / inertia_z;
            let closing_toi = -(v_toi + before.motion.angular.cross(hit.point - center_toi)).dot(normal);
            let j_toi = closing_toi.max(0.0) / give_toi;
            let j_true = mass * (after.motion.linear.y - before.motion.linear.y + GRAVITY * DT);
            let x_true = hit.point.x - center_toi.x;
            let j_analytic = (-v_toi.y) / (1.0 / mass + x_true * x_true / inertia_z);
            return (j_analytic, j_true, hit.impulse, j_toi);
        }
    }
    (0.0, 0.0, 0.0, 0.0)
}

/// Prints the full diagnostic suite for `REQ-impulse-of-sideways-hits`.
pub fn diagnose_sideways_hits() {
    println!("==================================================================");
    println!("DIAGNOSIS: REQ-impulse-of-sideways-hits");
    println!("==================================================================");
    for (label, vx, fric, height, rest) in [
        ("vx=0.0 m/s, h=5.0, e=0.9, fric=0.8 (baseline)", 0.0, 0.8, 5.0, 0.9),
        ("vx=4.0 m/s, h=1.3, e=0.95, fric=0.0 (every_bounce_is_a_new_hit case)", 4.0, 0.0, 1.3, 0.95),
        ("vx=4.0 m/s, h=2.0, e=0.80, fric=0.0 (every_bounce_is_a_new_hit case)", 4.0, 0.0, 2.0, 0.80),
        ("vx=4.0 m/s, h=9.0, e=0.70, fric=0.8 (with spin)", 4.0, 0.8, 9.0, 0.70),
        ("vx=8.0 m/s, h=5.0, e=0.90, fric=0.0 (fast pure translation)", 8.0, 0.0, 5.0, 0.90),
        ("vx=8.0 m/s, h=5.0, e=0.90, fric=0.8 (fast translation + spin)", 8.0, 0.8, 5.0, 0.90),
    ] {
        println!("\n--- {label} ---");
        println!(
            "{:>3} | {:>6} | {:>7} | {:>8} | {:>8} | {:>8} | {:>9} | {:>9} | {:>6}",
            "#", "dx_mm", "w_z", "J_true", "J_cur", "cur_err", "post_err", "TOI_err", "vx"
        );
        for b in run_sideways_ball_experiment(vx, fric, rest, height).into_iter().take(5) {
            println!(
                "{:>3} | {:>+6.1} | {:>+7.2} | {:>8.2} | {:>8.2} | {:>+7.2}% | {:>+8.2}% | {:>+8.2}% | {:>6.2}",
                b.bounce,
                b.phantom_dx_mm,
                b.omega_z_before,
                b.true_impulse,
                b.reported_impulse,
                b.reported_err_pct,
                b.post_center_err_pct,
                b.toi_center_err_pct,
                b.vx,
            );
        }
    }

    println!("\n--- Off-centre plank check (`an_off_centre_hit_is_softer`) ---");
    for vx in [0.0, 4.0] {
        let (j_ana, j_true, j_cur, j_toi) = run_off_centre_plank_experiment(vx);
        println!(
            "  vx={vx:.1} m/s: analytic={j_ana:.2} Ns, true_dp={j_true:.2} Ns, current={j_cur:.2} Ns ({:+.2}%), TOI={j_toi:.2} Ns ({:+.2}%)",
            100.0 * (j_cur - j_ana) / j_ana.max(1e-9),
            100.0 * (j_toi - j_ana) / j_ana.max(1e-9),
        );
    }
}
