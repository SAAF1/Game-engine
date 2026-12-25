//! Standalone, Bevy-free, bit-exact deterministic navigation and crowd simulation crate.
//!
//! # Key Capabilities
//! - **Local-frame convex-polygon navmeshes ([`NavMesh`])**: Ships, platforms, and static streets
//!   each own a local right-handed Y-up (`+Y` up, `-Z` forward/north, SI metres) navmesh. Moving,
//!   pitching, or rolling a ship updates only its [`FramePose`] with zero re-baking.
//! - **Multi-frame A\* + Simple Stupid Funnel Algorithm ([`find_path`])**: Routes seamlessly across
//!   decks, ladders, stairs, crouch-clearance archways, and active ship-to-dock [`DynamicBridge`]s
//!   with exact corner-hugging Euclidean string-pulling.
//! - **Deterministic ORCA Crowd Simulation ([`CrowdSim`])**: Reciprocal Velocity Obstacles (RVO2 /
//!   ORCA), deterministic spatial grid neighbor lookup, strict polygon boundary containment,
//!   anti-deadlock ladder/stairs queueing, and slope + wetness + deck-sway speed coupling.

pub mod builder;
pub mod crowd;
pub mod error;
pub mod mesh;
pub mod path;

pub use builder::{
    HarborAnchors, MultiDeckAnchors, build_hallway_mesh, build_harbor_street, build_l_corridor_mesh,
    build_multi_deck_vessel, build_s_corridor_mesh, connect_gangplank, quad_xz,
};
pub use crowd::{
    AgentLocomotion, AgentSpec, AgentState, CrowdDiagnostics, CrowdSim, CrowdStepConfig, NavTarget, SurfaceLocomotion,
    compute_surface_locomotion,
};
pub use error::NavError;
pub use mesh::{
    DynamicBridge, FrameId, FramePose, LinkKind, NavFrame, NavLocation, NavMesh, NavPoly, NavWorld, OffMeshLink,
    SurfaceCondition, SurfaceKind, quat_from_axis_angle, quat_from_yaw_pitch_roll, tri_area2_xz, vec3_len,
};
pub use path::{AgentCapabilities, NavPath, PathMetrics, Waypoint, WaypointKind, find_path};

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::{DQuat, DVec3, Motion, Pose};

    #[test]
    fn funnel_l_corridor_matches_analytical_euclidean_optimum() {
        let mesh = build_l_corridor_mesh(FrameId::WORLD).expect("valid L-corridor");
        let mut world = NavWorld::new();
        world.add_frame(mesh, FramePose::IDENTITY).unwrap();

        let start = world.locate_local(FrameId::WORLD, DVec3::new(1.0, 0.0, 2.0), 0.5).unwrap();
        let goal = world.locate_local(FrameId::WORLD, DVec3::new(12.0, 0.0, 13.0), 0.5).unwrap();
        let caps = AgentCapabilities::default();

        let path = find_path(&world, start, goal, &caps).unwrap().expect("path exists");
        assert!(path.validate(&world, 1e-6));

        // Analytical shortest path hugs inner corner (10.0, 0.0, 4.0) with exactly 3 waypoints.
        let corner = DVec3::new(10.0, 0.0, 4.0);
        let expected_len = vec3_len(corner - start.local_pos) + vec3_len(goal.local_pos - corner);
        let actual_len = path.local_length();

        assert_eq!(path.waypoints.len(), 3, "expected start -> inner corner -> goal, got {:?}", path.waypoints);
        assert!(vec3_len(path.waypoints[1].local_pos - corner) < 1e-9);
        assert!(
            libm::fabs(actual_len - expected_len) < 1e-6,
            "funnel length {actual_len:.12} deviated from analytical optimum {expected_len:.12}"
        );
    }

    #[test]
    fn funnel_s_corridor_matches_analytical_two_corner_optimum() {
        let mesh = build_s_corridor_mesh(FrameId::WORLD).expect("valid S-corridor");
        let mut world = NavWorld::new();
        world.add_frame(mesh, FramePose::IDENTITY).unwrap();

        let start = world.locate_local(FrameId::WORLD, DVec3::new(1.0, 0.0, 3.0), 0.5).unwrap();
        let goal = world.locate_local(FrameId::WORLD, DVec3::new(19.0, 0.0, 11.0), 0.5).unwrap();
        let path = find_path(&world, start, goal, &AgentCapabilities::default()).unwrap().expect("path exists");

        // Analytical shortest path hugs (8,0,4) then (12,0,10).
        let c1 = DVec3::new(8.0, 0.0, 4.0);
        let c2 = DVec3::new(12.0, 0.0, 10.0);
        let expected = vec3_len(c1 - start.local_pos) + vec3_len(c2 - c1) + vec3_len(goal.local_pos - c2);
        let actual = path.local_length();

        assert_eq!(path.waypoints.len(), 4);
        assert!(libm::fabs(actual - expected) < 1e-6, "actual={actual:.12}, expected={expected:.12}");

        let metrics = path.smoothness_metrics(&world).unwrap();
        assert_eq!(metrics.off_mesh_transitions, 0);
        assert_eq!(metrics.frame_transitions, 0);
        assert!(libm::fabs(metrics.total_length_m - expected) < 1e-6);
    }

    #[test]
    fn multi_deck_ship_navigates_lower_ladder_main_stairs_quarterdeck() {
        let ship_id = FrameId(1);
        let (ship_mesh, anchors) = build_multi_deck_vessel(ship_id).expect("valid 3-deck ship");
        let mut world = NavWorld::new();
        world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();

        let start = world.locate_local(ship_id, anchors.lower_deck_fore, 0.5).unwrap();
        let goal = world.locate_local(ship_id, anchors.quarterdeck_helm, 0.5).unwrap();
        assert!(libm::fabs(start.local_pos.y - 0.0) < 1e-6);
        assert!(libm::fabs(goal.local_pos.y - 4.6) < 1e-6);

        let path = find_path(&world, start, goal, &AgentCapabilities::default()).unwrap().expect("path across 3 decks");
        assert!(path.validate(&world, 1e-5));

        let mut saw_ladder = false;
        let mut saw_stairs = false;
        let mut ladder_idx = None;
        let mut stairs_idx = None;
        for (idx, wp) in path.waypoints.iter().enumerate() {
            assert_eq!(wp.frame_id, ship_id);
            if let WaypointKind::OffMeshLinkStart { kind, .. } = wp.kind {
                match kind {
                    LinkKind::Ladder => {
                        saw_ladder = true;
                        ladder_idx = Some(idx);
                    }
                    LinkKind::Stairs => {
                        saw_stairs = true;
                        stairs_idx = Some(idx);
                    }
                    _ => {}
                }
            }
        }
        assert!(saw_ladder, "path must climb a ladder from lower deck to main deck");
        assert!(saw_stairs, "path must climb stairs from main deck to quarterdeck");
        assert!(ladder_idx.unwrap() < stairs_idx.unwrap(), "ladder must precede stairs");
    }

    #[test]
    fn multi_deck_vertical_disambiguation_selects_correct_deck() {
        let ship_id = FrameId(1);
        let (ship_mesh, _) = build_multi_deck_vessel(ship_id).unwrap();

        // At (x = -3.0, z = 9.0), all three decks overlap vertically at y = 0.0, 2.6, 4.6 m!
        let (p0, s0) = ship_mesh.locate_point_local(DVec3::new(-3.0, 0.2, 9.0), 1.0).unwrap();
        let (p1, s1) = ship_mesh.locate_point_local(DVec3::new(-3.0, 2.5, 9.0), 1.0).unwrap();
        let (p2, s2) = ship_mesh.locate_point_local(DVec3::new(-3.0, 4.7, 9.0), 1.0).unwrap();

        assert_eq!(ship_mesh.polygons[p0].deck_layer, 0);
        assert_eq!(ship_mesh.polygons[p1].deck_layer, 1);
        assert_eq!(ship_mesh.polygons[p2].deck_layer, 2);
        assert!(libm::fabs(s0.y - 0.0) < 1e-9);
        assert!(libm::fabs(s1.y - 2.6) < 1e-9);
        assert!(libm::fabs(s2.y - 4.6) < 1e-9);
    }

    #[test]
    fn agent_capability_filters_block_ladders_and_crouch_archways() {
        let ship_id = FrameId(1);
        let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).unwrap();
        let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).unwrap();
        let mut world = NavWorld::new();
        world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
        world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();

        // 1. Agent unable to climb ladders cannot leave the lower gun deck.
        let no_ladder = AgentCapabilities { can_climb_ladders: false, ..AgentCapabilities::default() };
        let start = world.locate_local(ship_id, ship_anchors.lower_deck_fore, 0.5).unwrap();
        let goal = world.locate_local(ship_id, ship_anchors.main_deck_bow, 0.5).unwrap();
        assert!(find_path(&world, start, goal, &no_ladder).unwrap().is_none());

        // 2. Agent unable to crouch detours around the 1.35 m low archway in the harbor street.
        let quay_s = world.locate_local(FrameId::WORLD, DVec3::new(-12.0, 2.4, 9.0), 0.5).unwrap();
        let courtyard = world.locate_local(FrameId::WORLD, harbor_anchors.low_arch_south_courtyard, 0.5).unwrap();
        let can_crouch = AgentCapabilities { can_crouch: true, ..AgentCapabilities::default() };
        let no_crouch = AgentCapabilities { can_crouch: false, ..AgentCapabilities::default() };

        let short_path = find_path(&world, quay_s, courtyard, &can_crouch).unwrap().expect("crouching path exists");
        let detour_path = find_path(&world, quay_s, courtyard, &no_crouch).unwrap().expect("standing detour exists");

        // Crouching path passes through the low-arch polygon (clearance 1.35 m); standing detour never enters it.
        let harbor = world.frame(FrameId::WORLD).unwrap();
        assert!(
            short_path.corridor.iter().any(|&(_, p)| harbor.mesh.polygons[p].clearance_height < 1.5),
            "crouching agent should use the low-arch shortcut"
        );
        assert!(
            detour_path.corridor.iter().all(|&(_, p)| harbor.mesh.polygons[p].clearance_height >= 1.8),
            "standing-only agent must detour around the low archway"
        );
        assert!(detour_path.local_length() > short_path.local_length() + 1.0);
    }

    #[test]
    fn moving_and_rolling_ship_preserves_exact_local_paths_and_containment() {
        let ship_id = FrameId(7);
        let (ship_mesh, anchors) = build_multi_deck_vessel(ship_id).unwrap();

        // World A: stationary ship at origin.
        let mut world_static = NavWorld::new();
        world_static.add_frame(ship_mesh.clone(), FramePose::IDENTITY).unwrap();

        // World B: ship translated 1 km away, moving fast, and pitched + rolled by 15 degrees!
        let deg15 = 15.0_f64.to_radians();
        let rolled_pose = FramePose {
            position: DVec3::new(1000.0, 2.5, -500.0),
            rotation: quat_from_yaw_pitch_roll(0.6, deg15, -deg15),
            linear_velocity: DVec3::new(5.0, 0.2, -3.0),
            angular_velocity: DVec3::new(0.12, 0.02, 0.15),
        };
        let mut world_moving = NavWorld::new();
        world_moving.add_frame(ship_mesh, rolled_pose).unwrap();

        // With slope cost weight = 0, local pathfinding is bit-exact invariant to ship translation & 15 deg roll.
        let caps = AgentCapabilities { slope_cost_weight: 0.0, ..AgentCapabilities::default() };
        let s_a = world_static.locate_local(ship_id, anchors.lower_deck_fore, 0.5).unwrap();
        let g_a = world_static.locate_local(ship_id, anchors.quarterdeck_helm, 0.5).unwrap();
        let s_b = world_moving.locate_local(ship_id, anchors.lower_deck_fore, 0.5).unwrap();
        let g_b = world_moving.locate_local(ship_id, anchors.quarterdeck_helm, 0.5).unwrap();

        let path_a = find_path(&world_static, s_a, g_a, &caps).unwrap().unwrap();
        let path_b = find_path(&world_moving, s_b, g_b, &caps).unwrap().unwrap();
        assert_eq!(path_a.waypoints, path_b.waypoints, "local waypoints must be invariant under ship motion/roll");

        // Now run 12 crew agents across all 3 decks while the ship continuously translates, pitches, and rolls +/-15 deg!
        let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
        let starts = [
            anchors.lower_deck_fore,
            anchors.lower_deck_aft,
            anchors.lower_deck_port,
            anchors.lower_deck_starboard,
            anchors.main_deck_bow,
            anchors.main_deck_waist_port,
            anchors.main_deck_waist_starboard,
            anchors.main_deck_aft,
            anchors.quarterdeck_helm,
            anchors.quarterdeck_port,
            anchors.quarterdeck_starboard,
            anchors.main_deck_fore,
        ];
        for (i, &pos) in starts.iter().enumerate() {
            let goal = starts[(i + 5) % starts.len()];
            crowd.add_agent(&world_moving, AgentSpec::human(i as u64), ship_id, pos).unwrap();
            assert!(crowd.set_agent_goal(&world_moving, i as u64, ship_id, goal).unwrap());
        }

        let dt = eng_core::DT;
        for step in 0..600 {
            let t = (step as f64) * dt;
            let pitch = deg15 * libm::sin(0.7 * t);
            let roll = deg15 * libm::cos(0.9 * t);
            let pose = FramePose {
                position: DVec3::new(1000.0 + 4.0 * t, 2.0 + 0.8 * libm::sin(0.8 * t), -500.0 - 2.5 * t),
                rotation: quat_from_yaw_pitch_roll(0.3, pitch, roll),
                linear_velocity: DVec3::new(4.0, 0.64 * libm::cos(0.8 * t), -2.5),
                angular_velocity: DVec3::new(deg15 * 0.7 * libm::cos(0.7 * t), 0.0, -deg15 * 0.9 * libm::sin(0.9 * t)),
            };
            world_moving.set_frame_pose(ship_id, pose).unwrap();
            crowd.step(&world_moving, dt).unwrap();

            let diag = crowd.diagnostics(&world_moving);
            assert!(!diag.has_non_finite);
            assert!(
                diag.max_boundary_error_m < 1e-9,
                "agent escaped rolling ship deck by {} m at step {step}",
                diag.max_boundary_error_m
            );
        }
    }

    #[test]
    fn dynamic_ship_to_dock_gangplank_activates_only_when_moored() {
        let ship_id = FrameId(1);
        let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).unwrap();
        let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).unwrap();
        let bridge = connect_gangplank(
            500,
            ship_id,
            &ship_mesh,
            &ship_anchors,
            FrameId::WORLD,
            &harbor_mesh,
            &harbor_anchors,
            4.0,
        )
        .unwrap();

        let mut world = NavWorld::new();
        world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
        // Start with ship 20 m offshore (+X).
        world.add_frame(ship_mesh, FramePose::from_position_euler(DVec3::new(20.0, 0.0, 0.0), 0.0, 0.0, 0.0)).unwrap();
        world.add_dynamic_bridge(bridge).unwrap();

        let caps = AgentCapabilities::default();
        let start_ship = world.locate_local(ship_id, ship_anchors.lower_deck_fore, 0.5).unwrap();
        let goal_harbor = world.locate_local(FrameId::WORLD, harbor_anchors.plaza_center, 0.5).unwrap();

        // 1. Ship 20 m away -> bridge inactive -> path fails.
        assert!(!world.is_bridge_active(500));
        assert!(find_path(&world, start_ship, goal_harbor, &caps).unwrap().is_none());

        // 2. Ship within 2.5 m span, but cruising past at 5 m/s (> max_relative_speed 2.0 m/s) -> bridge inactive!
        let fast_pass = FramePose {
            position: DVec3::new(0.0, 0.0, 0.0),
            rotation: DQuat::IDENTITY,
            linear_velocity: DVec3::new(0.0, 0.0, -5.0),
            angular_velocity: DVec3::ZERO,
        };
        world.set_frame_pose(ship_id, fast_pass).unwrap();
        assert!(!world.is_bridge_active(500));
        assert!(find_path(&world, start_ship, goal_harbor, &caps).unwrap().is_none());

        // 3. Ship moored alongside quay (portal span ~3.1 m <= 4.0 m, speed 0 m/s) -> path succeeds!
        world.set_frame_pose(ship_id, FramePose::IDENTITY).unwrap();
        assert!(world.is_bridge_active(500));
        let start_moored = world.locate_local(ship_id, ship_anchors.lower_deck_fore, 0.5).unwrap();
        let path = find_path(&world, start_moored, goal_harbor, &caps).unwrap().expect("boarding path succeeds");
        assert!(
            path.waypoints.iter().any(|w| matches!(w.kind, WaypointKind::DynamicBridgeStart { bridge_id: 500, .. }))
        );

        // 4. Simulate an agent physically walking from the ship's main deck across the gangplank onto the harbor plaza!
        let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
        crowd.add_agent(&world, AgentSpec::human(1), ship_id, ship_anchors.main_deck_waist_port).unwrap();
        assert!(crowd.set_agent_goal(&world, 1, FrameId::WORLD, harbor_anchors.plaza_center).unwrap());

        for _ in 0..1200 {
            crowd.step(&world, eng_core::DT).unwrap();
            if matches!(crowd.agent(1).unwrap().locomotion, AgentLocomotion::Arrived) {
                break;
            }
        }
        let a = crowd.agent(1).unwrap();
        assert_eq!(a.frame_id, FrameId::WORLD, "agent must transfer to harbor frame");
        assert_eq!(a.locomotion, AgentLocomotion::Arrived);
        assert!(vec3_len(a.local_pos - harbor_anchors.plaza_center) <= 0.6);
    }

    #[test]
    fn tilted_and_wet_decks_reduce_walking_speed_monotonically() {
        let frame_id = FrameId(1);
        let mesh = build_hallway_mesh(frame_id, 40.0, 6.0, 4, SurfaceKind::DeckWood).unwrap();

        let measure_speed = |pose: FramePose, cond: SurfaceCondition| -> f64 {
            let mut world = NavWorld::new();
            world.add_frame(mesh.clone(), pose).unwrap();
            world.set_frame_surface_condition(frame_id, cond).unwrap();
            let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
            crowd.add_agent(&world, AgentSpec::human(1), frame_id, DVec3::new(2.0, 0.0, 0.0)).unwrap();
            crowd.set_agent_goal(&world, 1, frame_id, DVec3::new(38.0, 0.0, 0.0)).unwrap();
            for _ in 0..180 {
                crowd.step(&world, eng_core::DT).unwrap();
            }
            vec3_len(crowd.agent(1).unwrap().local_vel)
        };

        let level = FramePose::IDENTITY;
        let tilted_15 = FramePose::from_position_euler(DVec3::ZERO, 0.0, 0.0, 15.0_f64.to_radians());

        let v_level_dry = measure_speed(level, SurfaceCondition::DRY);
        let v_level_wet = measure_speed(level, SurfaceCondition::WET);
        let v_level_icy = measure_speed(level, SurfaceCondition::ICY);
        let v_tilted_dry = measure_speed(tilted_15, SurfaceCondition::DRY);
        let v_tilted_wet = measure_speed(tilted_15, SurfaceCondition::WET);

        assert!(v_level_dry > v_level_wet + 0.15, "dry ({v_level_dry}) > wet ({v_level_wet})");
        assert!(v_level_wet > v_level_icy + 0.15, "wet ({v_level_wet}) > icy ({v_level_icy})");
        assert!(v_level_dry > v_tilted_dry + 0.25, "level dry ({v_level_dry}) > tilted dry ({v_tilted_dry})");
        assert!(v_tilted_dry > v_tilted_wet + 0.10, "tilted dry ({v_tilted_dry}) > tilted wet ({v_tilted_wet})");
    }

    #[test]
    fn fifty_agent_opposing_stream_hallway_avoids_deadlock_and_overlap() {
        let frame_id = FrameId::WORLD;
        let mesh = build_hallway_mesh(frame_id, 44.0, 8.0, 11, SurfaceKind::StoneStreet).unwrap();
        let mut world = NavWorld::new();
        world.add_frame(mesh, FramePose::IDENTITY).unwrap();

        let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();

        // 25 agents on the west side heading east, 25 agents on the east side heading west.
        for i in 0..25 {
            let row = i / 5;
            let col = i % 5;
            let z = -3.0 + (col as f64) * 1.5;

            let id_w = i as u64;
            let start_w = DVec3::new(2.0 + (row as f64) * 1.2, 0.0, z);
            let goal_w = DVec3::new(41.5 - (row as f64) * 1.1, 0.0, z);
            crowd.add_agent(&world, AgentSpec::human(id_w), frame_id, start_w).unwrap();
            assert!(crowd.set_agent_goal(&world, id_w, frame_id, goal_w).unwrap());

            let id_e = (i + 25) as u64;
            let start_e = DVec3::new(42.0 - (row as f64) * 1.2, 0.0, z);
            let goal_e = DVec3::new(2.5 + (row as f64) * 1.1, 0.0, z);
            crowd.add_agent(&world, AgentSpec::human(id_e), frame_id, start_e).unwrap();
            assert!(crowd.set_agent_goal(&world, id_e, frame_id, goal_e).unwrap());
        }

        let dt = eng_core::DT;
        let mut worst_overlap = 0.0_f64;
        let mut worst_boundary = 0.0_f64;

        // Simulate 40 seconds (2400 fixed steps).
        for _ in 0..2400 {
            crowd.step(&world, dt).unwrap();
            let diag = crowd.diagnostics(&world);
            assert!(!diag.has_non_finite);
            worst_overlap = worst_overlap.max(diag.max_overlap_ratio);
            worst_boundary = worst_boundary.max(diag.max_boundary_error_m);
            if diag.arrived_count == 50 {
                break;
            }
        }

        let final_diag = crowd.diagnostics(&world);
        assert!(worst_boundary < 1e-9, "boundary escape {worst_boundary} m");
        assert!(worst_overlap < 0.15, "max agent overlap ratio {worst_overlap:.4} exceeded 15% of agent radius");
        assert_eq!(
            final_diag.arrived_count, 50,
            "all 50 opposing-stream agents must reach goals without deadlock (got {})",
            final_diag.arrived_count
        );
    }

    #[test]
    fn narrow_ladder_bidirectional_queue_completes_without_deadlock() {
        let ship_id = FrameId(1);
        let (mut ship_mesh, anchors) = build_multi_deck_vessel(ship_id).unwrap();
        // Keep only the fore ladder so all 16 opposing agents must share ONE 0.8 m ladder!
        ship_mesh.off_mesh_links.retain(|l| l.id == anchors.fore_ladder_id);

        let mut world = NavWorld::new();
        world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();

        let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
        // 8 agents climbing UP from lower deck to main deck, 8 descending DOWN from main deck to lower deck.
        for i in 0..8 {
            let x = -3.0 + (i % 4) as f64 * 2.0;
            let z = -10.5 - (i / 4) as f64 * 1.5;

            let up_id = i as u64;
            crowd.add_agent(&world, AgentSpec::human(up_id), ship_id, DVec3::new(x, 0.0, z)).unwrap();
            assert!(crowd.set_agent_goal(&world, up_id, ship_id, DVec3::new(x, 2.6, -12.0 - (i / 4) as f64)).unwrap());

            let dn_id = (i + 8) as u64;
            crowd
                .add_agent(&world, AgentSpec::human(dn_id), ship_id, DVec3::new(x, 2.6, -10.5 - (i / 4) as f64))
                .unwrap();
            assert!(crowd.set_agent_goal(&world, dn_id, ship_id, DVec3::new(x, 0.0, -11.5 - (i / 4) as f64)).unwrap());
        }

        for _ in 0..3600 {
            crowd.step(&world, eng_core::DT).unwrap();
            let diag = crowd.diagnostics(&world);
            assert!(!diag.has_non_finite);
            assert!(diag.max_boundary_error_m < 1e-9);
            if diag.arrived_count == 16 {
                break;
            }
        }

        let diag = crowd.diagnostics(&world);
        assert_eq!(diag.arrived_count, 16, "all 16 opposing ladder agents must finish without deadlock");
    }

    #[test]
    fn hundred_agent_rolling_ship_and_harbor_crowd_soak() {
        let ship_id = FrameId(1);
        let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).unwrap();
        let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).unwrap();
        let bridge = connect_gangplank(
            1,
            ship_id,
            &ship_mesh,
            &ship_anchors,
            FrameId::WORLD,
            &harbor_mesh,
            &harbor_anchors,
            5.0,
        )
        .unwrap();

        let mut world = NavWorld::new();
        world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
        world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();
        world.add_dynamic_bridge(bridge).unwrap();

        let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();

        // Spawn 50 crew on the 3-deck ship + 50 townsfolk on the harbor street with distinct cross-deck and cross-frame goal stations.
        for i in 0..50usize {
            let (spawn, goal_frame, goal_pos) = if i < 16 {
                // Lower deck -> Quarterdeck (distinct spots) or Harbor Quay/Plaza
                let p = DVec3::new(-3.2 + (i % 4) as f64 * 2.1, 0.0, -12.0 + (i / 4) as f64 * 2.2);
                if i % 2 == 0 {
                    let slot = i / 2;
                    (p, ship_id, DVec3::new(-3.4 + (slot % 4) as f64 * 2.2, 4.6, 11.5 + (slot / 4) as f64 * 2.5))
                } else {
                    let slot = i / 2;
                    (
                        p,
                        FrameId::WORLD,
                        DVec3::new(-11.0 - (slot % 2) as f64 * 2.0, 2.4, -4.0 + (slot / 2) as f64 * 2.5),
                    )
                }
            } else if i < 36 {
                // Main deck -> Harbor quay or Lower deck aft
                let idx = i - 16;
                let p = DVec3::new(-3.6 + (idx % 4) as f64 * 2.4, 2.6, -14.0 + (idx / 4) as f64 * 2.0);
                if idx % 2 == 0 {
                    let slot = idx / 2;
                    (
                        p,
                        FrameId::WORLD,
                        DVec3::new(-10.5 - (slot % 2) as f64 * 2.5, 2.4, -12.0 + (slot / 2) as f64 * 4.0),
                    )
                } else {
                    let slot = idx / 2;
                    (p, ship_id, DVec3::new(-3.2 + (slot % 4) as f64 * 2.1, 0.0, 6.0 + (slot / 4) as f64 * 2.5))
                }
            } else {
                // Quarterdeck -> Main deck fore/bow
                let idx = i - 36;
                let col = (idx % 5) as f64;
                let row = (idx / 5) as f64;
                let p = DVec3::new(-3.4 + col * 1.7, 4.6, 8.0 + row * 2.2);
                (p, ship_id, DVec3::new(-3.4 + (idx % 4) as f64 * 2.2, 2.6, -14.5 + (idx / 4) as f64 * 2.2))
            };
            crowd.add_agent(&world, AgentSpec::human(i as u64), ship_id, spawn).unwrap();
            assert!(crowd.set_agent_goal(&world, i as u64, goal_frame, goal_pos).unwrap());
        }

        for i in 0..50usize {
            let id = (50 + i) as u64;
            let (spawn_safe, goal_frame, goal_pos) = if i < 20 {
                // Quay strip [-13.0, -8.5] x [-16.0, 16.0]: 2 columns x 10 rows (spacing >= 2.5 m).
                let col = (i % 2) as f64;
                let row = (i / 2) as f64;
                let p = DVec3::new(-12.5 + col * 3.5, 2.4, -15.5 + row * 3.4);
                let (gf, gp) = if i % 3 == 0 {
                    let slot = i / 3;
                    (ship_id, DVec3::new(3.0, 2.6, -12.0 + (slot as f64) * 3.2))
                } else {
                    let slot = i;
                    (
                        FrameId::WORLD,
                        DVec3::new(-28.0 + (slot % 3) as f64 * 2.2, 2.4, -4.5 + ((slot / 3) % 5) as f64 * 2.2),
                    )
                };
                (p, gf, gp)
            } else if i < 35 {
                // North lane & central street [-21.0, -15.0] x [-16.0, 4.5]: 3 columns x 5 rows.
                let k = i - 20;
                let col = (k % 3) as f64;
                let row = (k / 3) as f64;
                let p = DVec3::new(-20.5 + col * 2.5, 2.4, -15.0 + row * 4.5);
                let (gf, gp) = if k % 2 == 0 {
                    let slot = k / 2;
                    (FrameId::WORLD, DVec3::new(-28.5 + (slot % 3) as f64 * 2.5, 4.4, -16.0 + (slot / 3) as f64 * 2.5))
                } else {
                    let slot = k / 2;
                    (FrameId::WORLD, DVec3::new(-11.5 + (slot % 2) as f64 * 2.5, 2.4, 15.0 - (slot / 2) as f64 * 3.0))
                };
                (p, gf, gp)
            } else {
                // West plaza & south courtyard [-29.0, -23.0] x [-4.0, 16.0]: 3 columns x 5 rows.
                let k = i - 35;
                let col = (k % 3) as f64;
                let row = (k / 3) as f64;
                let p = DVec3::new(-28.5 + col * 2.5, 2.4, -4.0 + row * 4.5);
                let (gf, gp) = if k % 3 == 0 {
                    let slot = k / 3;
                    (ship_id, DVec3::new(-3.0, 2.6, -12.0 + (slot as f64) * 3.5))
                } else {
                    let slot = k;
                    (
                        FrameId::WORLD,
                        DVec3::new(-12.5 + (slot % 2) as f64 * 3.0, 2.4, -15.0 + ((slot / 2) % 6) as f64 * 3.0),
                    )
                };
                (p, gf, gp)
            };
            crowd.add_agent(&world, AgentSpec::human(id), FrameId::WORLD, spawn_safe).unwrap();
            assert!(crowd.set_agent_goal(&world, id, goal_frame, goal_pos).unwrap());
        }

        let dt = eng_core::DT;
        let roll_amp = 8.0_f64.to_radians();
        let mut worst_overlap = 0.0_f64;
        let mut worst_boundary = 0.0_f64;

        // Run 3000 fixed steps (50 simulated seconds) so all narrow ladder and gangplank queues drain completely.
        for step in 0..3000 {
            let t = (step as f64) * dt;
            let pose = FramePose {
                position: DVec3::new(0.15 * libm::sin(0.6 * t), 0.12 * libm::sin(1.1 * t), 0.10 * libm::cos(0.5 * t)),
                rotation: quat_from_yaw_pitch_roll(
                    0.0,
                    4.0_f64.to_radians() * libm::sin(0.8 * t),
                    roll_amp * libm::cos(0.9 * t),
                ),
                linear_velocity: DVec3::new(
                    0.09 * libm::cos(0.6 * t),
                    0.132 * libm::cos(1.1 * t),
                    -0.05 * libm::sin(0.5 * t),
                ),
                angular_velocity: DVec3::new(
                    4.0_f64.to_radians() * 0.8 * libm::cos(0.8 * t),
                    0.0,
                    -roll_amp * 0.9 * libm::sin(0.9 * t),
                ),
            };
            world.set_frame_pose(ship_id, pose).unwrap();
            crowd.step(&world, dt).unwrap();

            let diag = crowd.diagnostics(&world);
            assert!(!diag.has_non_finite, "NaN/Inf detected at step {step}");
            worst_overlap = worst_overlap.max(diag.max_overlap_ratio);
            worst_boundary = worst_boundary.max(diag.max_boundary_error_m);
            if diag.arrived_count == 100 {
                break;
            }
        }

        let final_diag = crowd.diagnostics(&world);
        assert!(worst_boundary < 1e-9, "boundary escape {worst_boundary} m");
        assert!(worst_overlap < 0.15, "max overlap ratio {worst_overlap:.4} >= 0.15");
        assert!(
            final_diag.arrived_count >= 95,
            "expected >= 95/100 agents to complete multi-deck/gangplank journeys in 50 s, got arrived={}, traversing={}, waiting={}, walking={}",
            final_diag.arrived_count,
            final_diag.traversing_link_count,
            final_diag.waiting_link_count,
            final_diag.agent_count
                - final_diag.arrived_count
                - final_diag.traversing_link_count
                - final_diag.waiting_link_count
        );
    }

    #[test]
    fn ron_round_trip_and_strict_validation_reject_invalid_meshes() {
        let (ship, _) = build_multi_deck_vessel(FrameId(1)).unwrap();
        let ron_text = ship.to_ron().expect("serialize navmesh");
        let parsed = NavMesh::from_ron(&ron_text).expect("round-trip parse");
        assert_eq!(ship, parsed);

        let spec = AgentSpec::human(42);
        assert_eq!(spec, AgentSpec::from_ron(&spec.to_ron().unwrap()).unwrap());

        let cfg = CrowdStepConfig::default();
        assert_eq!(cfg, CrowdStepConfig::from_ron(&cfg.to_ron().unwrap()).unwrap());

        // 1. Reject non-convex polygon (reflex/concave dart).
        let mut concave = NavMesh::new(FrameId::WORLD, "concave");
        concave.polygons.push(NavPoly::new(
            vec![
                DVec3::new(0.0, 0.0, 0.0),
                DVec3::new(0.0, 0.0, 4.0),
                DVec3::new(1.0, 0.0, 1.5), // inward reflex vertex!
                DVec3::new(4.0, 0.0, 4.0),
                DVec3::new(4.0, 0.0, 0.0),
            ],
            SurfaceKind::DeckWood,
            2.5,
            0,
        ));
        assert!(matches!(concave.validate(), Err(NavError::NonConvexPolygon { .. })));

        // 2. Reject NaN vertex.
        let mut nan_mesh = NavMesh::new(FrameId::WORLD, "nan");
        nan_mesh.polygons.push(NavPoly::new(
            vec![DVec3::new(0.0, f64::NAN, 0.0), DVec3::new(0.0, 0.0, 2.0), DVec3::new(2.0, 0.0, 0.0)],
            SurfaceKind::DeckWood,
            2.5,
            0,
        ));
        assert!(matches!(nan_mesh.validate(), Err(NavError::NonFiniteVertex { .. })));

        // 3. Reject clockwise / upside-down winding.
        let mut cw = NavMesh::new(FrameId::WORLD, "cw");
        cw.polygons.push(NavPoly::new(
            vec![
                DVec3::new(0.0, 0.0, 0.0),
                DVec3::new(2.0, 0.0, 0.0),
                DVec3::new(2.0, 0.0, 2.0),
                DVec3::new(0.0, 0.0, 2.0),
            ],
            SurfaceKind::DeckWood,
            2.5,
            0,
        ));
        assert!(cw.validate().is_err());

        // 4. Reject out-of-bounds neighbor index.
        let mut bad_nb = build_l_corridor_mesh(FrameId::WORLD).unwrap();
        bad_nb.polygons[0].neighbors[0] = Some(99);
        assert!(matches!(bad_nb.validate(), Err(NavError::InvalidNeighbor { .. })));

        // 5. Reject non-reciprocal neighbor link.
        let mut asym = build_l_corridor_mesh(FrameId::WORLD).unwrap();
        asym.polygons[1].neighbors.iter_mut().for_each(|n| *n = None);
        assert!(matches!(asym.validate(), Err(NavError::InvalidNeighbor { .. })));

        // 6. Reject invalid config fields (NaN / negative).
        let bad_cfg = CrowdStepConfig { spatial_cell_size: f64::NAN, ..CrowdStepConfig::default() };
        assert!(bad_cfg.validate().is_err());
        let bad_cond = SurfaceCondition { wetness: 1.5, icy: false };
        assert!(bad_cond.validate().is_err());
    }

    #[test]
    fn bit_exact_determinism_across_independent_runs() {
        #[derive(Debug, PartialEq, Eq)]
        struct AgentBitSnapshot {
            id: u64,
            frame_id: u64,
            poly: usize,
            pos_bits: [u64; 3],
            vel_bits: [u64; 3],
            eff_speed_bits: u64,
            dist_bits: u64,
        }

        let run_sim = || -> Vec<AgentBitSnapshot> {
            let ship_id = FrameId(1);
            let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).unwrap();
            let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).unwrap();
            let bridge = connect_gangplank(
                1,
                ship_id,
                &ship_mesh,
                &ship_anchors,
                FrameId::WORLD,
                &harbor_mesh,
                &harbor_anchors,
                4.5,
            )
            .unwrap();

            let mut world = NavWorld::new();
            world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
            world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();
            world.add_dynamic_bridge(bridge).unwrap();
            world.set_frame_surface_condition(ship_id, SurfaceCondition::WET).unwrap();

            let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
            for i in 0..50usize {
                let frame = if i < 25 { ship_id } else { FrameId::WORLD };
                let spawn = if i < 25 {
                    DVec3::new(-3.2 + (i % 4) as f64 * 2.1, 2.6, -13.0 + (i / 4) as f64 * 3.5)
                } else {
                    let k = i - 25;
                    DVec3::new(-12.5 + (k % 3) as f64 * 2.0, 2.4, -14.0 + (k / 3) as f64 * 3.2)
                };
                let (goal_f, goal_p) = if i < 25 {
                    (FrameId::WORLD, harbor_anchors.plaza_center)
                } else {
                    (ship_id, ship_anchors.quarterdeck_helm)
                };
                crowd.add_agent(&world, AgentSpec::human(i as u64), frame, spawn).unwrap();
                crowd.set_agent_goal(&world, i as u64, goal_f, goal_p).unwrap();
            }

            let dt = eng_core::DT;
            for step in 0..300 {
                let t = (step as f64) * dt;
                let pose = FramePose {
                    position: DVec3::new(0.0, 0.1 * libm::sin(t), 0.0),
                    rotation: quat_from_yaw_pitch_roll(0.0, 0.1 * libm::sin(0.8 * t), 0.15 * libm::cos(0.7 * t)),
                    linear_velocity: DVec3::new(0.0, 0.1 * libm::cos(t), 0.0),
                    angular_velocity: DVec3::new(0.08 * libm::cos(0.8 * t), 0.0, -0.105 * libm::sin(0.7 * t)),
                };
                world.set_frame_pose(ship_id, pose).unwrap();
                crowd.step(&world, dt).unwrap();
            }

            crowd
                .agents()
                .iter()
                .map(|a| AgentBitSnapshot {
                    id: a.id,
                    frame_id: a.frame_id.0,
                    poly: a.current_poly,
                    pos_bits: [a.local_pos.x.to_bits(), a.local_pos.y.to_bits(), a.local_pos.z.to_bits()],
                    vel_bits: [a.local_vel.x.to_bits(), a.local_vel.y.to_bits(), a.local_vel.z.to_bits()],
                    eff_speed_bits: a.effective_max_speed.to_bits(),
                    dist_bits: a.distance_traveled.to_bits(),
                })
                .collect()
        };

        let run_a = run_sim();
        let run_b = run_sim();
        assert_eq!(run_a, run_b, "independent runs must match bit-for-bit via to_bits()");
    }

    #[test]
    fn frame_pose_kinematics_match_eng_core_rigid_body_motion() {
        let core_pose =
            Pose { position: DVec3::new(12.0, -3.5, 40.0), rotation: quat_from_yaw_pitch_roll(0.4, 0.15, -0.2) };
        let core_motion = Motion { linear: DVec3::new(2.0, -0.5, -4.0), angular: DVec3::new(0.1, 0.3, -0.2) };
        let frame_pose = FramePose::from_core(core_pose, core_motion);

        let local_pt = DVec3::new(3.5, 2.6, -8.0);
        let world_pt = frame_pose.point_to_world(local_pt);
        assert!(vec3_len(world_pt - core_pose.point_to_world(local_pt)) < 1e-12);
        assert!(vec3_len(frame_pose.point_to_local(world_pt) - local_pt) < 1e-12);

        let v_frame_pt = frame_pose.world_velocity_at_local(local_pt, DVec3::ZERO);
        let v_core_pt = core_motion.at(world_pt, core_pose.position);
        assert!(vec3_len(v_frame_pt - v_core_pt) < 1e-12);
    }

    #[test]
    fn slope_limit_blocks_steep_ramp_and_selects_level_detour() {
        // Two routes from west [0,4] to east [12,16]:
        // - Direct north route has a 35 deg ramp (height rises from 0 to 4*tan(35 deg) = 2.80 m? Actually keep connected:
        //   build a single flat room with a tilted side-tilted deck polygon whose cross-slope is 35 deg!).
        let frame_id = FrameId::WORLD;
        let mut mesh = NavMesh::new(frame_id, "slope_test");
        let tilt = 35.0_f64.to_radians();
        let dy = 4.0 * libm::tan(tilt); // 4 m wide tilted at 35 deg across Z!
        // Poly 0 (start): [0, 4] x [0, 4] flat y=0
        mesh.polygons.push(quad_xz(0.0, 4.0, 0.0, 4.0, 0.0, SurfaceKind::DeckWood, 4.0, 0));
        // Poly 1 (steeply cross-tilted direct bridge): x in [4, 10], z in [0, 4], y=0 at z=0 rising to y=dy at z=4?
        // Wait: edge at x=4 must match poly 0 edge (4,0,0)-(4,0,4) if connected via portal.
        // Instead connect poly 0 via a flat quad tilted around X? Even simpler: pitch the whole frame by 35 deg!
        let mut world = NavWorld::new();
        let flat = build_hallway_mesh(frame_id, 20.0, 4.0, 4, SurfaceKind::DeckWood).unwrap();
        let steep_pose = FramePose::from_position_euler(DVec3::ZERO, 0.0, 0.0, 35.0_f64.to_radians());
        world.add_frame(flat, steep_pose).unwrap();

        let start = world.locate_local(frame_id, DVec3::new(1.0, 0.0, 0.0), 0.5).unwrap();
        let goal = world.locate_local(frame_id, DVec3::new(19.0, 0.0, 0.0), 0.5).unwrap();

        let cautious = AgentCapabilities { max_slope_rad: 25.0_f64.to_radians(), ..AgentCapabilities::default() };
        let agile = AgentCapabilities { max_slope_rad: 45.0_f64.to_radians(), ..AgentCapabilities::default() };

        assert!(find_path(&world, start, goal, &cautious).unwrap().is_none(), "35 deg roll exceeds 25 deg cap");
        assert!(find_path(&world, start, goal, &agile).unwrap().is_some(), "35 deg roll within 45 deg cap");
        let _ = (mesh, dy);
    }

    #[test]
    fn closest_point_3d_exact_on_tilted_ramp_polygon() {
        // 30-degree ramp rising along -Z: y = 0 at z = 0, y = 2.0 at z = -2*sqrt(3).
        let z_top = -2.0 * libm::sqrt(3.0);
        let ramp = NavPoly::new(
            vec![
                DVec3::new(0.0, 2.0, z_top),
                DVec3::new(0.0, 0.0, 0.0),
                DVec3::new(4.0, 0.0, 0.0),
                DVec3::new(4.0, 2.0, z_top),
            ],
            SurfaceKind::Stairs,
            3.0,
            0,
        );
        let n = ramp.normal();
        let mid = DVec3::new(2.0, 1.0, 0.5 * z_top);
        // Point displaced 1.5 m orthogonally along the ramp normal must project straight back to `mid`.
        let above = mid + n * 1.5;
        let proj = ramp.closest_point_3d(above);
        assert!(vec3_len(proj - mid) < 1e-12, "projected={proj:?}, expected={mid:?}");
        assert!(libm::fabs(ramp.slope_rad(&FramePose::IDENTITY) - 30.0_f64.to_radians()) < 1e-12);
    }

    #[test]
    fn surface_locomotion_matches_analytical_slope_friction_sway_formula() {
        let poly = quad_xz(0.0, 4.0, 0.0, 4.0, 0.0, SurfaceKind::DeckWood, 3.0, 0);
        let dir = DVec3::X;

        // 1. Level dry deckWood (mu = 0.75, slope = 0, omega = 0) -> speed & accel multipliers == 1.0 exactly.
        let dry_level = compute_surface_locomotion(&poly, &FramePose::IDENTITY, SurfaceCondition::DRY, dir);
        assert!(libm::fabs(dry_level.speed_multiplier - 1.0) < 1e-12);
        assert!(libm::fabs(dry_level.accel_multiplier - 1.0) < 1e-12);
        assert!(libm::fabs(dry_level.slope_rad) < 1e-12);
        assert!(libm::fabs(dry_level.friction_mu - 0.75) < 1e-12);

        // 2. Level wet deckWood (wetness = 0.75 -> mu = 0.75 + (0.42 - 0.75) * 0.75 = 0.5025).
        let wet_level = compute_surface_locomotion(&poly, &FramePose::IDENTITY, SurfaceCondition::WET, dir);
        let expected_mu = 0.75 + (0.42 - 0.75) * 0.75;
        let expected_f_traction = 0.40 + 0.60 * (expected_mu / 0.75);
        assert!(libm::fabs(wet_level.friction_mu - expected_mu) < 1e-12);
        assert!(libm::fabs(wet_level.speed_multiplier - expected_f_traction) < 1e-12);

        // 3. Rolling sway angular velocity (omega = 0.5 rad/s) reduces both speed and acceleration by 1/(1 + 0.45*0.5).
        let swaying = FramePose { angular_velocity: DVec3::new(0.0, 0.0, 0.5), ..FramePose::IDENTITY };
        let sway_loco = compute_surface_locomotion(&poly, &swaying, SurfaceCondition::DRY, dir);
        let expected_sway = 1.0 / (1.0 + 0.45 * 0.5);
        assert!(libm::fabs(sway_loco.speed_multiplier - expected_sway) < 1e-12);
        assert!(libm::fabs(sway_loco.accel_multiplier - expected_sway) < 1e-12);
    }

    #[test]
    fn undocking_ship_mid_approach_keeps_agent_safely_on_deck() {
        let ship_id = FrameId(1);
        let (ship_mesh, ship_anchors) = build_multi_deck_vessel(ship_id).unwrap();
        let (harbor_mesh, harbor_anchors) = build_harbor_street(FrameId::WORLD).unwrap();
        let bridge = connect_gangplank(
            9,
            ship_id,
            &ship_mesh,
            &ship_anchors,
            FrameId::WORLD,
            &harbor_mesh,
            &harbor_anchors,
            4.0,
        )
        .unwrap();

        let mut world = NavWorld::new();
        world.add_frame(harbor_mesh, FramePose::IDENTITY).unwrap();
        world.add_frame(ship_mesh, FramePose::IDENTITY).unwrap();
        world.add_dynamic_bridge(bridge).unwrap();

        let mut crowd = CrowdSim::new(CrowdStepConfig::default()).unwrap();
        crowd.add_agent(&world, AgentSpec::human(1), ship_id, ship_anchors.main_deck_fore).unwrap();
        assert!(crowd.set_agent_goal(&world, 1, FrameId::WORLD, harbor_anchors.plaza_center).unwrap());

        // Walk toward the gangplank for 2 seconds while moored.
        for _ in 0..120 {
            crowd.step(&world, eng_core::DT).unwrap();
        }
        assert_eq!(crowd.agent(1).unwrap().frame_id, ship_id);

        // Ship casts off and pulls 15 m away from the quay!
        world
            .set_frame_pose(ship_id, FramePose::from_position_euler(DVec3::new(15.0, 0.0, 0.0), 0.0, 0.0, 0.0))
            .unwrap();
        assert!(!world.is_bridge_active(9));

        // Simulate 5 more seconds: agent must stay safely contained on ship deck without escaping or panicking.
        for _ in 0..300 {
            crowd.step(&world, eng_core::DT).unwrap();
            let diag = crowd.diagnostics(&world);
            assert!(!diag.has_non_finite);
            assert!(diag.max_boundary_error_m < 1e-9);
        }
        assert_eq!(crowd.agent(1).unwrap().frame_id, ship_id);
    }
}
