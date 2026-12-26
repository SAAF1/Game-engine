//! Hostile adversarial test suite for `eng-nav`.
//!
//! Exercises genuine geometric, pathfinding, crowd-avoidance, containment, multi-frame,
//! numerical, validation, and API-hygiene failure modes.

use eng_core::{DT, DVec3};
use eng_nav::{
    AgentCapabilities, AgentLocomotion, AgentSpec, CrowdSim, CrowdStepConfig, DynamicBridge, FrameId, FramePose,
    NavLocation, NavMesh, NavWorld, SurfaceKind, build_hallway_mesh, build_harbor_street, build_multi_deck_vessel,
    connect_gangplank, find_path, quad_xz, quat_from_yaw_pitch_roll, vec3_len,
};

/// Build a loop mesh where the goal polygon `G` is a long 20 m high-cost mud strip `[0, 20] x [0, 4]`
/// (`cost_multiplier = 5.0`), flanked by a clean stone walkway `[0, 20] x [4, 8]` (`cost_multiplier = 1.0`).
/// Start is at `(0.5, 0, 5.0)` and Goal is at `(19.5, 0, 2.0)`:
/// - Entering `G` immediately at `x = 0` gives low entry `g_score` (~1.0), then 19 m of 5x mud -> total cost ~96!
/// - Walking along the stone walkway to `x = 20` and entering `G` next to the goal costs ~20 + 2*5 = 30!
///
/// Naive A* that tracks only `g_score` to enter `G` locks in the far-left portal and rejects the 3x cheaper route.
#[test]
fn hostile_astar_optimal_portal_into_long_goal_polygon() {
    let mut mesh = NavMesh::new(FrameId::WORLD, "long_goal_loop");
    // Row z in [0, 4]:
    mesh.polygons.push(quad_xz(-2.0, 0.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 0: top-left
    let mut goal_mud = quad_xz(0.0, 20.0, 0.0, 4.0, 0.0, SurfaceKind::Dirt, 4.0, 0);
    goal_mud.cost_multiplier = 5.0;
    mesh.polygons.push(goal_mud); // 1: top (long muddy GOAL G)
    mesh.polygons.push(quad_xz(20.0, 22.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 2: top-right
    // Row z in [4, 8] (center [0, 20] is solid obstacle separating left/right connectors):
    mesh.polygons.push(quad_xz(-2.0, 0.0, 4.0, 8.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 3: mid-left
    mesh.polygons.push(quad_xz(20.0, 22.0, 4.0, 8.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 4: mid-right
    // Row z in [8, 12]:
    mesh.polygons.push(quad_xz(-2.0, 0.0, 8.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 5: bot-left
    mesh.polygons.push(quad_xz(0.0, 20.0, 8.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 6: bot (stone walkway)
    mesh.polygons.push(quad_xz(20.0, 22.0, 8.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 7: bot-right

    mesh.auto_link_neighbors(1e-3);
    mesh.validate().unwrap();

    let mut world = NavWorld::new();
    world.add_frame(mesh, FramePose::IDENTITY).unwrap();

    // Start in top-left poly 0 right next to left portal of G:
    // - Direct into G via x=0: ~1 m to portal + 19.5 m * 5.0 mud = ~98.5 cost!
    // - Around stone walkway (0 -> 3 -> 5 -> 6 -> 7 -> 4 -> 2 -> 1 at x=20): ~36 m stone + 0.5 m * 5.0 mud = ~38.5 cost!
    let start = world.locate_local(FrameId::WORLD, DVec3::new(-1.0, 0.0, 2.0), 0.5).unwrap();
    let goal = world.locate_local(FrameId::WORLD, DVec3::new(19.5, 0.0, 2.0), 0.5).unwrap();
    let caps = AgentCapabilities { slope_cost_weight: 0.0, wetness_cost_weight: 0.0, ..Default::default() };

    let path = find_path(&world, start, goal, &caps).unwrap().expect("path must exist");

    assert!(
        path.corridor.contains(&(FrameId::WORLD, 2)),
        "A* entered long muddy goal polygon at far-left portal (cost ~98) instead of walking stone path to right portal poly 2 (cost ~38)! corridor={:?}, cost={:.2}",
        path.corridor,
        path.total_cost
    );
}

/// Two parallel routes between start and goal:
/// - Short route crosses a 20 m high-cost swamp (`cost_multiplier = 20.0`, true cost ~400).
/// - Clean detour crosses 26 m of normal stone (`cost_multiplier = 1.0`, true cost ~26).
///
/// A* MUST charge the cost of the polygon being traversed (`current`), NOT only the destination polygon!
#[test]
fn hostile_astar_charges_traversed_polygon_cost_multiplier() {
    let mut mesh = NavMesh::new(FrameId::WORLD, "swamp_bypass");
    // Start strip: [0, 2] x [0, 4] (poly 0) and [0, 2] x [4, 8] (poly 1)
    mesh.polygons.push(quad_xz(0.0, 2.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 0
    mesh.polygons.push(quad_xz(0.0, 2.0, 4.0, 8.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 1

    // Direct top route: 20 m swamp [2, 22] x [0, 4] with cost_multiplier = 20.0! (poly 2)
    let mut swamp = quad_xz(2.0, 22.0, 0.0, 4.0, 0.0, SurfaceKind::Dirt, 4.0, 0);
    swamp.cost_multiplier = 20.0;
    mesh.polygons.push(swamp); // 2

    // Detour bottom route: [2, 22] x [4, 8] is an obstacle; go further south [0, 2] x [8, 12] -> [2, 22] x [8, 12] -> [22, 24] x [8, 12] -> [22, 24] x [4, 8]
    mesh.polygons.push(quad_xz(0.0, 2.0, 8.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 3
    mesh.polygons.push(quad_xz(2.0, 22.0, 8.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 4
    mesh.polygons.push(quad_xz(22.0, 24.0, 8.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 5
    mesh.polygons.push(quad_xz(22.0, 24.0, 4.0, 8.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 6

    // Goal strip: [22, 24] x [0, 4] (poly 7)
    mesh.polygons.push(quad_xz(22.0, 24.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 7

    mesh.auto_link_neighbors(1e-3);
    mesh.validate().unwrap();

    let mut world = NavWorld::new();
    world.add_frame(mesh, FramePose::IDENTITY).unwrap();

    // Start right beside the swamp portal (x = 1.9) so entering poly 2 has tiny step_dist (0.1 m),
    // exposing any bug that forgets to charge poly 2's cost_multiplier while crossing its 20 m interior!
    let start = world.locate_local(FrameId::WORLD, DVec3::new(1.9, 0.0, 2.0), 0.5).unwrap();
    let goal = world.locate_local(FrameId::WORLD, DVec3::new(23.0, 0.0, 2.0), 0.5).unwrap();
    let caps = AgentCapabilities { slope_cost_weight: 0.0, wetness_cost_weight: 0.0, ..Default::default() };

    let path = find_path(&world, start, goal, &caps).unwrap().expect("path must exist");
    assert!(
        !path.corridor.iter().any(|&(_, p)| p == 2),
        "A* crossed 20x-cost swamp (poly 2) instead of cheap stone bypass! corridor={:?}, cost={}",
        path.corridor,
        path.total_cost
    );
}

/// A long multi-turn serpentine corridor must produce a path whose EVERY straight segment stays
/// strictly inside the navmesh (zero obstacle/wall clipping even with many funnel resets).
#[test]
fn hostile_funnel_long_serpentine_never_cuts_through_walls() {
    let mut mesh = NavMesh::new(FrameId::WORLD, "serpentine");
    // Build 16 back-and-forth hairpin switchbacks (each horizontal arm subdivided into 4 quads -> >100 portals!).
    // Each row r occupies z in [4*r, 4*r + 2], separated by a 2 m solid wall z in [4*r + 2, 4*r + 4],
    // connected at alternating right (x in [20, 22]) and left (x in [-2, 0]) bends.
    let rows = 12usize;
    for r in 0..rows {
        let z0 = (r * 4) as f64;
        let z1 = z0 + 2.0;
        // Left bend cell [-2, 0], 5 arm cells [0..20] (4 m each), right bend cell [20, 22].
        mesh.polygons.push(quad_xz(-2.0, 0.0, z0, z1, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
        for s in 0..5 {
            let x0 = (s * 4) as f64;
            mesh.polygons.push(quad_xz(x0, x0 + 4.0, z0, z1, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
        }
        mesh.polygons.push(quad_xz(20.0, 22.0, z0, z1, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
        if r + 1 < rows {
            if r % 2 == 0 {
                // Connect on the right: [20, 22] x [z1, z1 + 2]
                mesh.polygons.push(quad_xz(20.0, 22.0, z1, z1 + 2.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
            } else {
                // Connect on the left: [-2, 0] x [z1, z1 + 2]
                mesh.polygons.push(quad_xz(-2.0, 0.0, z1, z1 + 2.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
            }
        }
    }
    mesh.auto_link_neighbors(1e-3);
    mesh.validate().unwrap();

    let mut world = NavWorld::new();
    world.add_frame(mesh, FramePose::IDENTITY).unwrap();

    let start = world.locate_local(FrameId::WORLD, DVec3::new(-1.0, 0.0, 1.0), 0.5).unwrap();
    let last_z = ((rows - 1) * 4) as f64 + 1.0;
    let goal = world.locate_local(FrameId::WORLD, DVec3::new(-1.0, 0.0, last_z), 0.5).unwrap();

    let path = find_path(&world, start, goal, &AgentCapabilities::default()).unwrap().expect("serpentine path exists");
    assert!(path.validate(&world, 1e-6));

    // Verify EVERY straight segment between consecutive waypoints stays 100% inside walkable space!
    let frame = world.frame(FrameId::WORLD).unwrap();
    for seg in path.waypoints.windows(2) {
        let a = seg[0].local_pos;
        let b = seg[1].local_pos;
        for k in 0..=20 {
            let t = (k as f64) / 20.0;
            let p = a + (b - a) * t;
            assert!(
                frame.mesh.locate_point_local(p, 1e-3).is_some(),
                "funnel segment {:?} -> {:?} cut through solid obstacle at sample {:?} (t={t})",
                a,
                b,
                p
            );
        }
    }
}

/// NaN, Infinity, and negative tolerances/radii/dt must NEVER silently succeed or return `true`/`Some`.
#[test]
fn hostile_nan_inf_and_negative_inputs_rejected_everywhere() {
    let mesh = build_hallway_mesh(FrameId::WORLD, 10.0, 4.0, 2, SurfaceKind::StoneStreet).unwrap();
    let poly = &mesh.polygons[0];

    // 1. Polygon containment must return false on NaN / Inf (NOT true!).
    assert!(!poly.contains_xz(DVec3::NAN, 1e-6), "contains_xz(NAN) must be false");
    assert!(!poly.contains_xz(DVec3::INFINITY, 1e-6), "contains_xz(INF) must be false");
    assert!(!poly.contains_point(DVec3::NAN, 1.0, 1e-6), "contains_point(NAN) must be false");

    // 2. Negative or NaN search radii/tolerances must return None (NOT square negative into positive!).
    let valid_pt = DVec3::new(2.0, 0.0, 0.0);
    assert!(mesh.locate_point_local(DVec3::NAN, 1.0).is_none(), "locate_point_local(NAN) must be None");
    assert!(mesh.locate_point_local(valid_pt, -1.0).is_none(), "negative vertical_tol must return None");
    assert!(mesh.locate_point_local(valid_pt, f64::NAN).is_none());
    assert!(mesh.nearest_poly_local(valid_pt, -5.0).is_none(), "negative max_dist must return None");
    assert!(mesh.nearest_poly_local(DVec3::NAN, 5.0).is_none(), "nearest_poly_local(NAN) must return None");

    let mut world = NavWorld::new();
    world.add_frame(mesh, FramePose::IDENTITY).unwrap();
    assert!(world.locate_local(FrameId::WORLD, valid_pt, -5.0).is_none(), "world.locate_local(-5) must be None");
    assert!(world.locate_local(FrameId::WORLD, DVec3::NAN, 5.0).is_none());
    assert!(world.locate_world(valid_pt, -5.0).is_none(), "world.locate_world(-5) must be None");
    assert!(world.locate_world(DVec3::NAN, 5.0).is_none());

    // 3. find_path must reject non-finite NavLocation coordinates with Err!
    let bad_loc = NavLocation { frame_id: FrameId::WORLD, poly: 0, local_pos: DVec3::NAN, world_pos: DVec3::NAN };
    let good_loc = world.locate_local(FrameId::WORLD, valid_pt, 0.5).unwrap();
    assert!(find_path(&world, bad_loc, good_loc, &AgentCapabilities::default()).is_err());
    assert!(find_path(&world, good_loc, bad_loc, &AgentCapabilities::default()).is_err());

    // 4. CrowdSim must reject NaN/Inf goal coordinates and non-positive/NaN dt with Err!
    let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
    crowd.add_agent(&world, AgentSpec::human(1), FrameId::WORLD, valid_pt).unwrap();
    assert!(
        crowd.set_agent_goal(&world, 1, FrameId::WORLD, DVec3::NAN).is_err(),
        "set_agent_goal(NAN) must return Err"
    );
    assert!(
        crowd.set_agent_goal(&world, 1, FrameId::WORLD, DVec3::INFINITY).is_err(),
        "set_agent_goal(INF) must return Err"
    );
    for bad_dt in [0.0, -0.016, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(crowd.step(&world, bad_dt).is_err(), "step(dt={bad_dt}) must return Err");
    }
}

/// Hairpin U-corridor with a thin 0.12 m solid wall separating Arm A (`z in [0, 2.0]`) and Arm B
/// (`z in [2.12, 4.12]`), connected 4 polygon hops away at `x in [10, 12]`.
/// Pushing an agent against the `z = 2.0` wall MUST NOT teleport it across the 0.12 m wall into Arm B!
#[test]
fn hostile_agent_cannot_teleport_through_thin_wall_in_u_corridor() {
    let mut mesh = NavMesh::new(FrameId::WORLD, "thin_wall_u");
    // Arm A: [0, 10] x [0.0, 2.0] (poly 0)
    mesh.polygons.push(quad_xz(0.0, 10.0, 0.0, 2.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    // Bend right: [10, 12] x [0.0, 2.0] (poly 1), [10, 12] x [2.0, 2.12] (poly 2), [10, 12] x [2.12, 4.12] (poly 3)
    mesh.polygons.push(quad_xz(10.0, 12.0, 0.0, 2.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.polygons.push(quad_xz(10.0, 12.0, 2.0, 2.12, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.polygons.push(quad_xz(10.0, 12.0, 2.12, 4.12, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    // Arm B: [0, 10] x [2.12, 4.12] (poly 4) — 4 hops from poly 0 around the U-bend!
    mesh.polygons.push(quad_xz(0.0, 10.0, 2.12, 4.12, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.auto_link_neighbors(1e-3);
    mesh.validate().unwrap();

    let mut world = NavWorld::new();
    world.add_frame(mesh, FramePose::IDENTITY).unwrap();

    // Spawn two overlapping agents pressed against the thin z = 2.0 wall at x = 2.0:
    // overlap relaxation pushes agent 1 by > 0.15 m in +Z, landing directly inside Arm B (z > 2.12)!
    let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
    crowd.add_agent(&world, AgentSpec::human(1), FrameId::WORLD, DVec3::new(2.0, 0.0, 1.98)).unwrap();
    crowd.add_agent(&world, AgentSpec::human(2), FrameId::WORLD, DVec3::new(2.0, 0.0, 1.60)).unwrap();

    for step in 0..10 {
        crowd.step(&world, DT).unwrap();
        for a in crowd.agents() {
            if a.local_pos.x < 9.5 {
                assert!(
                    a.local_pos.z <= 2.0 + 1e-6,
                    "agent {} teleported through thin solid wall at step {step}! pos={:?}, poly={}",
                    a.id,
                    a.local_pos,
                    a.current_poly
                );
            }
        }
    }
}

/// Crowd movement and overlap relaxation must NEVER push a standing-only agent (`can_crouch: false`)
/// into a crouch-only polygon (`clearance_height = 1.35 m < standing_height = 1.80 m`).
#[test]
fn hostile_crowd_cannot_push_standing_agent_into_crouch_only_polygon() {
    let (harbor_mesh, _) = build_harbor_street(FrameId::WORLD).unwrap();
    let mut world = NavWorld::new();
    world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();

    let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
    let mut standing_spec = AgentSpec::human(1);
    standing_spec.capabilities.can_crouch = false;
    // Place standing-only agent right at the eastern threshold of the 1.35 m low archway (x = -14.0, z in [6, 12]).
    crowd.add_agent(&world, standing_spec, FrameId::WORLD, DVec3::new(-13.85, 2.4, 9.0)).unwrap();

    // Place a crouching agent immediately east of agent 1, overlapping/pushing it west into the low arch!
    let mut pusher = AgentSpec::human(2);
    pusher.max_speed = 2.5;
    crowd.add_agent(&world, pusher, FrameId::WORLD, DVec3::new(-13.55, 2.4, 9.0)).unwrap();
    crowd.set_agent_goal(&world, 2, FrameId::WORLD, DVec3::new(-25.0, 2.4, 9.0)).unwrap();

    let frame = world.frame(FrameId::WORLD).unwrap();
    for step in 0..120 {
        crowd.step(&world, DT).unwrap();
        let a1 = crowd.agent(1).unwrap();
        let clearance = frame.mesh.polygons[a1.current_poly].clearance_height;
        assert!(
            clearance >= a1.spec.capabilities.standing_height,
            "standing-only agent 1 was pushed into low-clearance poly {} (clearance={clearance} m) at step {step}!",
            a1.current_poly
        );
    }
}

/// Classic adversarial ORCA benchmarks:
/// 1. Perfectly symmetric 8-agent antipodal circle swap with `right_hand_bias = 0.0` (must NOT deadlock!).
/// 2. Tight narrow corridor (width = 1.8 m, two 0.35 m radius agents) head-on pass without deadlock or severe overlap.
#[test]
fn hostile_orca_antipodal_circle_zero_bias_and_narrow_corridor_pass() {
    // Part A: 8 agents on a 6 m circle swapping to exact opposite points with right_hand_bias = 0.0.
    let mut circle_mesh = NavMesh::new(FrameId::WORLD, "arena");
    circle_mesh.polygons.push(quad_xz(-12.0, 12.0, -12.0, 12.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    circle_mesh.validate().unwrap();
    let mut world = NavWorld::new();
    world.add_frame(circle_mesh, FramePose::IDENTITY).unwrap();

    let cfg = CrowdStepConfig { right_hand_bias: 0.0, ..CrowdStepConfig::default() };
    let mut crowd = CrowdSim::new(cfg).unwrap();
    let n = 8usize;
    let r = 6.0_f64;
    for i in 0..n {
        let theta = (i as f64) * std::f64::consts::TAU / (n as f64);
        let start = DVec3::new(r * libm::cos(theta), 0.0, r * libm::sin(theta));
        let goal = DVec3::new(-start.x, 0.0, -start.z);
        crowd.add_agent(&world, AgentSpec::human(i as u64), FrameId::WORLD, start).unwrap();
        assert!(crowd.set_agent_goal(&world, i as u64, FrameId::WORLD, goal).unwrap());
    }

    let mut worst_overlap = 0.0_f64;
    for _ in 0..1200 {
        crowd.step(&world, DT).unwrap();
        let d = crowd.diagnostics(&world);
        assert!(!d.has_non_finite);
        worst_overlap = worst_overlap.max(d.max_overlap_ratio);
        if d.arrived_count == n {
            break;
        }
    }
    let final_d = crowd.diagnostics(&world);
    assert_eq!(
        final_d.arrived_count, n,
        "8-agent antipodal circle with right_hand_bias=0.0 deadlocked ({}/{n} arrived)",
        final_d.arrived_count
    );
    assert!(worst_overlap < 0.20, "circle swap overlap ratio too high: {worst_overlap:.3}");

    // Part B: Narrow 1.8 m corridor head-on pass (two 0.35 m agents = 0.70 m each -> 1.40 m combined diameter).
    let narrow = build_hallway_mesh(FrameId::WORLD, 16.0, 1.8, 4, SurfaceKind::StoneStreet).unwrap();
    let mut narrow_world = NavWorld::new();
    narrow_world.add_frame(narrow, FramePose::IDENTITY).unwrap();
    let mut narrow_crowd = CrowdSim::new(CrowdStepConfig { right_hand_bias: 0.0, ..Default::default() }).unwrap();
    narrow_crowd.add_agent(&narrow_world, AgentSpec::human(1), FrameId::WORLD, DVec3::new(1.5, 0.0, 0.0)).unwrap();
    narrow_crowd.add_agent(&narrow_world, AgentSpec::human(2), FrameId::WORLD, DVec3::new(14.5, 0.0, 0.0)).unwrap();
    assert!(narrow_crowd.set_agent_goal(&narrow_world, 1, FrameId::WORLD, DVec3::new(14.5, 0.0, 0.0)).unwrap());
    assert!(narrow_crowd.set_agent_goal(&narrow_world, 2, FrameId::WORLD, DVec3::new(1.5, 0.0, 0.0)).unwrap());

    let mut narrow_overlap = 0.0_f64;
    for _ in 0..1200 {
        narrow_crowd.step(&narrow_world, DT).unwrap();
        let d = narrow_crowd.diagnostics(&narrow_world);
        assert!(!d.has_non_finite);
        assert!(d.max_boundary_error_m < 1e-9);
        narrow_overlap = narrow_overlap.max(d.max_overlap_ratio);
        if d.arrived_count == 2 {
            break;
        }
    }
    assert_eq!(
        narrow_crowd.diagnostics(&narrow_world).arrived_count,
        2,
        "narrow 1.8 m corridor head-on pass deadlocked"
    );
    assert!(narrow_overlap < 0.20, "narrow corridor overlap ratio too high: {narrow_overlap:.3}");
}

/// Large `dt` traversing > 4 small polygons in one step must smoothly cross the hallway (NOT falsely
/// hit a wall at hop 4!), and horizontal speed must NEVER exceed `spec.max_speed`.
#[test]
fn hostile_large_dt_many_small_polys_and_speed_clamp() {
    // 20 m hallway divided into 40 thin 0.5 m polygons along X.
    let mesh = build_hallway_mesh(FrameId::WORLD, 20.0, 4.0, 40, SurfaceKind::StoneStreet).unwrap();
    let mut world = NavWorld::new();
    world.add_frame(mesh, FramePose::IDENTITY).unwrap();

    let mut crowd = CrowdSim::new(CrowdStepConfig { right_hand_bias: 0.0, ..Default::default() }).unwrap();
    let mut spec = AgentSpec::human(1);
    spec.max_speed = 4.0;
    spec.max_acceleration = 20.0;
    crowd.add_agent(&world, spec.clone(), FrameId::WORLD, DVec3::new(1.0, 0.0, 0.0)).unwrap();
    assert!(crowd.set_agent_goal(&world, 1, FrameId::WORLD, DVec3::new(19.0, 0.0, 0.0)).unwrap());

    // Step 1 with dt = 0.8 s: accelerates straight to 4.0 m/s and should advance 3.2 m (6-7 polygons),
    // NOT be falsely clamped to ~2.0 m (4 hops) by a hardcoded BFS hop cap!
    crowd.step(&world, 0.8).unwrap();
    let a1 = crowd.agent(1).unwrap();
    assert!(
        a1.local_pos.x >= 4.0,
        "agent in open 40-poly hallway was falsely clipped by hop cap at x={:.2} (expected >= 4.0)",
        a1.local_pos.x
    );

    for step in 1..10 {
        crowd.step(&world, 0.8).unwrap();
        let a = crowd.agent(1).unwrap();
        let spd = libm::hypot(a.local_vel.x, a.local_vel.z);
        assert!(
            spd <= spec.max_speed + 1e-6,
            "agent speed {spd:.4} m/s exceeded max_speed {} at step {step}",
            spec.max_speed
        );
        if matches!(a.locomotion, AgentLocomotion::Arrived) {
            break;
        }
    }
    assert_eq!(crowd.agent(1).unwrap().locomotion, AgentLocomotion::Arrived);
}

/// If a moored vessel suddenly casts off 100 m offshore while an agent is mid-crossing (`TraversingBridge`),
/// the agent must NOT fly 100 m over open water onto the far frame!
#[test]
fn hostile_bridge_disconnect_mid_crossing_aborts_safely() {
    let ship_id = FrameId(1);
    let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).unwrap();
    let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).unwrap();
    let bridge =
        connect_gangplank(77, ship_id, &ship_mesh, &ship_anchors, FrameId::WORLD, &harbor_mesh, &harbor_anchors, 4.0)
            .unwrap();

    let mut world = NavWorld::new();
    world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
    world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();
    world.add_dynamic_bridge(bridge).unwrap();

    let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
    crowd.add_agent(&world, AgentSpec::human(1), ship_id, ship_anchors.main_deck_boarding_port).unwrap();
    assert!(crowd.set_agent_goal(&world, 1, FrameId::WORLD, harbor_anchors.plaza_center).unwrap());

    // Advance until agent is actively TraversingBridge with progress ~0.2..0.4.
    let mut started = false;
    for _ in 0..120 {
        crowd.step(&world, DT).unwrap();
        if let AgentLocomotion::TraversingBridge { progress, .. } = crowd.agent(1).unwrap().locomotion
            && progress >= 0.2
        {
            started = true;
            break;
        }
    }
    assert!(started, "agent should have entered TraversingBridge");

    // Vessel violently pulls 100 m offshore while agent is only 20-30% across!
    world.set_frame_pose(ship_id, FramePose::from_position_euler(DVec3::new(100.0, 0.0, 0.0), 0.0, 0.0, 0.0)).unwrap();
    assert!(!world.is_bridge_active(77));

    for step in 0..120 {
        crowd.step(&world, DT).unwrap();
        let d = crowd.diagnostics(&world);
        assert!(!d.has_non_finite, "non-finite state at step {step}");
        assert!(d.max_boundary_error_m < 1e-6, "boundary escape {} m at step {step}", d.max_boundary_error_m);
    }

    let a = crowd.agent(1).unwrap();
    assert_eq!(
        a.frame_id, ship_id,
        "agent teleported 100 m across ocean onto {:?} after bridge broke mid-crossing!",
        a.frame_id
    );
}

/// Validation must reject duplicate off-mesh link IDs, detached off-mesh/bridge endpoints,
/// duplicate dynamic bridge IDs, and negative/NaN auto_link_neighbors tolerance.
#[test]
fn hostile_validation_rejects_duplicate_ids_and_detached_endpoints() {
    // 1. Duplicate OffMeshLink IDs must be rejected by NavMesh::validate.
    let (mut ship, _) = build_multi_deck_vessel(FrameId(1)).unwrap();
    let dup = ship.off_mesh_links[0].clone();
    ship.off_mesh_links.push(dup);
    assert!(ship.validate().is_err(), "duplicate off_mesh_link ID must be rejected");

    // 2. Detached OffMeshLink start_pos (50 m away from start_poly) must be rejected.
    let (mut ship2, _) = build_multi_deck_vessel(FrameId(1)).unwrap();
    ship2.off_mesh_links[0].start_pos = DVec3::new(50.0, 0.0, 50.0);
    assert!(ship2.validate().is_err(), "detached off_mesh_link endpoint must be rejected");

    // 3. Duplicate DynamicBridge ID and detached bridge endpoint must be rejected by NavWorld::add_dynamic_bridge.
    let (ship3, ship_a) = build_multi_deck_vessel(FrameId(1)).unwrap();
    let (harbor, harbor_a) = build_harbor_street(FrameId::WORLD).unwrap();
    let bridge = connect_gangplank(42, FrameId(1), &ship3, &ship_a, FrameId::WORLD, &harbor, &harbor_a, 4.0).unwrap();
    let mut world = NavWorld::new();
    world.add_frame(harbor, FramePose::IDENTITY).unwrap();
    world.add_frame(ship3, FramePose::IDENTITY).unwrap();
    world.add_dynamic_bridge(bridge.clone()).unwrap();
    assert!(world.add_dynamic_bridge(bridge.clone()).is_err(), "duplicate bridge ID must be rejected");

    let mut detached_bridge = DynamicBridge { id: 43, local_pos_a: DVec3::new(99.0, 0.0, 99.0), ..bridge };
    assert!(world.add_dynamic_bridge(detached_bridge.clone()).is_err(), "detached bridge endpoint must be rejected");
    detached_bridge.local_pos_a = DVec3::new(-4.2, 2.6, 0.0);
    detached_bridge.local_pos_b = DVec3::new(-99.0, 2.4, 99.0);
    assert!(world.add_dynamic_bridge(detached_bridge).is_err(), "detached bridge endpoint B must be rejected");

    // 4. Negative tolerance in auto_link_neighbors must NOT link separated polygons!
    let mut sep = NavMesh::new(FrameId::WORLD, "separated");
    sep.polygons.push(quad_xz(0.0, 2.0, 0.0, 2.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    sep.polygons.push(quad_xz(3.0, 5.0, 0.0, 2.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0)); // 1 m gap!
    sep.auto_link_neighbors(-2.0);
    assert!(
        sep.polygons[0].neighbors.iter().all(|n| n.is_none()),
        "auto_link_neighbors(-2.0) linked polygons across a 1 m gap!"
    );
}

/// Extreme coordinates (e.g. `1e10 m`, exceeding `i32::MAX * spatial_cell_size`) and rotated moving
/// frames must keep spatial grid lookups, ORCA avoidance, and local-frame invariance intact.
#[test]
fn hostile_extreme_coordinates_and_moving_frame_invariance() {
    let base_x = 1.0e10_f64;
    let base_z = -1.0e10_f64;
    let mut mesh = NavMesh::new(FrameId(9), "far_deck");
    mesh.polygons.push(quad_xz(base_x, base_x + 16.0, base_z - 3.0, base_z + 3.0, 0.0, SurfaceKind::DeckWood, 4.0, 0));
    mesh.validate().unwrap();

    let pose = FramePose {
        position: DVec3::new(-5.0e7, 120.0, 8.0e7),
        rotation: quat_from_yaw_pitch_roll(1.1, 0.12, -0.15),
        linear_velocity: DVec3::new(8.0, 0.1, -6.0),
        angular_velocity: DVec3::new(0.05, 0.02, -0.04),
    };
    let mut world = NavWorld::new();
    world.add_frame(mesh, pose).unwrap();

    // Small spatial_cell_size = 0.5 makes `base_x / 0.5 = 2e10 >> i32::MAX`!
    let cfg = CrowdStepConfig { spatial_cell_size: 0.5, ..CrowdStepConfig::default() };
    let mut crowd = CrowdSim::new(cfg).unwrap();
    crowd.add_agent(&world, AgentSpec::human(1), FrameId(9), DVec3::new(base_x + 2.0, 0.0, base_z)).unwrap();
    crowd.add_agent(&world, AgentSpec::human(2), FrameId(9), DVec3::new(base_x + 14.0, 0.0, base_z)).unwrap();
    assert!(crowd.set_agent_goal(&world, 1, FrameId(9), DVec3::new(base_x + 14.0, 0.0, base_z)).unwrap());
    assert!(crowd.set_agent_goal(&world, 2, FrameId(9), DVec3::new(base_x + 2.0, 0.0, base_z)).unwrap());

    let mut worst_overlap = 0.0_f64;
    for _ in 0..1200 {
        crowd.step(&world, DT).unwrap();
        let d = crowd.diagnostics(&world);
        assert!(!d.has_non_finite);
        assert!(d.max_boundary_error_m < 1e-6);
        worst_overlap = worst_overlap.max(d.max_overlap_ratio);
        if d.arrived_count == 2 {
            break;
        }
    }
    assert_eq!(crowd.diagnostics(&world).arrived_count, 2);
    assert!(worst_overlap < 0.20, "extreme-coord ORCA overlap ratio {worst_overlap:.3} >= 0.20");
}

/// Disconnected islands (both horizontal and vertically overlapping decks with no ladder) must cleanly
/// report unreachable (`Ok(None)` / `Ok(false)`) without panicking or moving the agent.
#[test]
fn hostile_disconnected_islands_and_vertical_layer_separation() {
    let ship_id = FrameId(1);
    let (mut ship, anchors) = build_multi_deck_vessel(ship_id).unwrap();
    // Sever all off-mesh links so Lower, Main, and Quarterdeck are 3 vertically overlapping disconnected islands!
    ship.off_mesh_links.clear();
    ship.validate().unwrap();

    let mut world = NavWorld::new();
    world.add_frame(ship, FramePose::IDENTITY).unwrap();

    let lower = world.locate_local(ship_id, anchors.lower_deck_fore, 0.5).unwrap();
    let main = world.locate_local(ship_id, anchors.main_deck_fore, 0.5).unwrap();
    assert!(find_path(&world, lower, main, &AgentCapabilities::default()).unwrap().is_none());

    let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
    crowd.add_agent(&world, AgentSpec::human(1), ship_id, anchors.lower_deck_fore).unwrap();
    assert!(!crowd.set_agent_goal(&world, 1, ship_id, anchors.main_deck_fore).unwrap());
    for _ in 0..60 {
        crowd.step(&world, DT).unwrap();
    }
    let a = crowd.agent(1).unwrap();
    assert!(vec3_len(a.local_pos - anchors.lower_deck_fore) < 1e-6);
    assert!(matches!(a.locomotion, AgentLocomotion::Arrived));
}

/// Public API in `crates/eng-nav/src/` must not leak game-specific ship/nautical/pirate words
/// (M3 Gate 1 engine generality check).
#[test]
fn hostile_public_api_has_no_game_specific_words() {
    let forbidden = ["brig", "pirate", "cannon", "broadside", "galleon", "frigate", "sailor", "privateer", "cutlass"];
    let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(&src_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (lineno, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("pub ") && !trimmed.starts_with("pub(crate)") {
                let lower = trimmed.to_ascii_lowercase();
                for word in forbidden {
                    assert!(
                        !lower.contains(word),
                        "game-specific word `{word}` found in public API at {}:{}: {trimmed}",
                        path.display(),
                        lineno + 1
                    );
                }
            }
        }
    }
}
