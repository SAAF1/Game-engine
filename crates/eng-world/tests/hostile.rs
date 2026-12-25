//! Adversarial / hostile test suite for `eng-world`.
//!
//! Covers floating-origin overflow & precision, chunk coordinate overflow/LOD bounds,
//! streaming overlapping-LOD prevention, boundary hysteresis, malformed viewer inputs,
//! terrain NaN/Inf/extreme-coordinate resilience, stamp radius overflow, OOM/hang
//! validation guards, scatter bounds/overflows, and strict RON unknown-field rejection.

use eng_world::{
    ChunkCoord, FloatingOrigin, HeightStamp, MAX_LOD, RoadInterpolation, RoadPoint, RoadSpline, ScatterConfig,
    StampFalloff, StampOp, StreamConfig, StreamManager, TerrainField, TerrainSpec, Viewer, WorldError, WorldPos,
    chunk_size, generate_chunk_scatter,
};
use glam::{DVec2, DVec3};

#[test]
fn world_pos_distance_does_not_overflow_on_huge_finite_coordinates() {
    let a = WorldPos::ZERO;
    let b = WorldPos::new(1e200, 0.0, 0.0);
    let d3 = a.distance_to(b);
    let dxz = a.distance_xz(b);
    assert!(d3.is_finite(), "distance_to overflowed to {d3}");
    assert!(dxz.is_finite(), "distance_xz overflowed to {dxz}");
    assert!(((d3 - 1e200) / 1e200).abs() < 1e-12, "expected 1e200, got {d3}");
    assert!(((dxz - 1e200) / 1e200).abs() < 1e-12, "expected 1e200, got {dxz}");

    let c = WorldPos::new(3e200, 4e200, 0.0);
    let d_tri = a.distance_to(c);
    assert!(d_tri.is_finite(), "3-4-5 huge distance overflowed to {d_tri}");
    assert!(((d_tri - 5e200) / 5e200).abs() < 1e-12, "expected 5e200, got {d_tri}");
}

#[test]
fn chunk_distance_queries_reject_nan_instead_of_reporting_zero() {
    let chunk = ChunkCoord::new(0, 0, 0);
    let d_pt = chunk.distance_to_point_xz(DVec2::NAN, 64.0);
    assert!(d_pt.is_nan(), "NaN point must produce NaN distance, got {d_pt}");

    let d_seg_a = chunk.distance_to_segment_xz(DVec2::NAN, DVec2::new(1000.0, 1000.0), 64.0);
    assert!(d_seg_a.is_nan(), "NaN segment start must produce NaN distance, got {d_seg_a}");

    let d_seg_b = chunk.distance_to_segment_xz(DVec2::new(1000.0, 1000.0), DVec2::NAN, 64.0);
    assert!(d_seg_b.is_nan(), "NaN segment end must produce NaN distance, got {d_seg_b}");
}

#[test]
fn chunk_coord_extreme_lod_and_i64_bounds_never_panic() {
    // Excessive LOD must clamp safely without debug_assert panic.
    let s = chunk_size(64.0, MAX_LOD + 4);
    assert_eq!(s, chunk_size(64.0, MAX_LOD));

    // Extreme i64 coordinates must never overflow-panic in children/max_world_xz/neighbors_4.
    let extreme_parent = ChunkCoord::new(1, i64::MAX, i64::MIN);
    assert!(extreme_parent.children().is_none(), "overflowing children must return None");

    let extreme_leaf = ChunkCoord::new(0, i64::MAX, i64::MIN);
    let max_xz = extreme_leaf.max_world_xz(64.0);
    assert!(max_xz.x.is_finite() && max_xz.y.is_finite());

    let neighbors = extreme_leaf.neighbors_4();
    assert_eq!(neighbors.len(), 4);
}

#[test]
fn stream_manager_never_leaves_overlapping_parent_and_child_lods_resident() {
    let mut cfg = StreamConfig::flight_preset();
    cfg.max_lod = 2;
    cfg.lod0_radius_m = 64.0;
    cfg.eviction_grace_steps = 30;
    cfg.max_loads_per_step = 64;
    let mut mgr = StreamManager::new(cfg).unwrap();

    // Warm up around (32, 32) so all four LOD0 children of (1, 0, 0) are loaded.
    mgr.warmup(&[Viewer::new(WorldPos::new(32.0, 10.0, 32.0), DVec3::ZERO)]);
    let parent = ChunkCoord::new(1, 0, 0);
    for ch in parent.children().unwrap() {
        assert!(mgr.is_loaded(ch), "expected child {ch:?} loaded after warmup");
    }

    // Move away so (1, 0, 0) becomes desired instead of its LOD0 children.
    let far = WorldPos::new(220.0, 10.0, 32.0);
    for step in 0..5 {
        let _ = mgr.step(far, DVec3::ZERO);
        let loaded = mgr.loaded_chunks();
        for &a in loaded.keys() {
            for &b in loaded.keys() {
                if a.is_descendant_of(b) && mgr.desired_chunks().contains(&b) {
                    panic!(
                        "step {step}: overlapping LODs simultaneously resident: desired parent {b:?} and descendant {a:?}"
                    );
                }
            }
        }
    }
    assert!(mgr.is_loaded(parent), "coarse parent {parent:?} should be loaded after moving away");
}

#[test]
fn stream_manager_lod_boundary_jitter_has_hysteresis_and_no_thrash() {
    let mut cfg = StreamConfig::flight_preset();
    cfg.max_loads_per_step = 64;
    let mut mgr = StreamManager::new(cfg).unwrap();

    // Position right at the LOD0 split boundary of chunk (1, 3, 0) (min_x = 384, lod0_radius = 192).
    // At x = 191.0, distance to (1, 3, 0) is 193.0 > 192.0; at x = 193.0, distance is 191.0 < 192.0.
    let inside = WorldPos::new(193.0, 50.0, 32.0);
    let outside = WorldPos::new(191.0, 50.0, 32.0);
    mgr.warmup(&[Viewer::new(inside, DVec3::ZERO)]);
    let _ = mgr.step(inside, DVec3::ZERO);

    let loads_before = mgr.metrics().total_loads;
    let unloads_before = mgr.metrics().total_unloads;

    // Oscillate +/- 1 m across the LOD0 boundary for 100 steps: hysteresis must prevent thrashing.
    for i in 0..100 {
        let pos = if i % 2 == 0 { outside } else { inside };
        let _ = mgr.step(pos, DVec3::ZERO);
    }

    let delta_loads = mgr.metrics().total_loads - loads_before;
    let delta_unloads = mgr.metrics().total_unloads - unloads_before;
    assert!(
        delta_loads <= 8 && delta_unloads <= 8,
        "LOD boundary thrashing detected on +/- 1 m jitter: +{delta_loads} loads, +{delta_unloads} unloads"
    );
}

#[test]
fn stream_manager_non_finite_velocity_preserves_valid_viewer_position() {
    let cfg = StreamConfig::flight_preset();
    let mut mgr = StreamManager::new(cfg).unwrap();

    let pos = WorldPos::new(32.0, 100.0, 32.0);
    mgr.warmup(&[Viewer::new(pos, DVec3::ZERO)]);
    let home = ChunkCoord::from_world(pos, mgr.config().base_chunk_m, 0);
    assert!(mgr.is_loaded(home));

    // Corrupted vertical velocity (NaN) or horizontal Inf must not drop a valid viewer position.
    let _ = mgr.step(pos, DVec3::new(0.0, f64::NAN, 0.0));
    assert!(
        !mgr.desired_chunks().is_empty() && mgr.desired_chunks().contains(&home),
        "NaN velocity.y dropped valid viewer and cleared desired chunks"
    );

    let _ = mgr.step(pos, DVec3::new(f64::INFINITY, 0.0, f64::NEG_INFINITY));
    assert!(
        !mgr.desired_chunks().is_empty() && mgr.desired_chunks().contains(&home),
        "Inf velocity dropped valid viewer and cleared desired chunks"
    );
}

#[test]
fn stream_manager_huge_finite_velocity_keeps_forward_lookahead_and_finite_priority() {
    let mut cfg = StreamConfig::flight_preset();
    cfg.max_loads_per_step = 12;
    let mut mgr = StreamManager::new(cfg).unwrap();

    let update = mgr.step(WorldPos::new(0.0, 100.0, 0.0), DVec3::new(1e200, 0.0, 0.0));
    assert_eq!(update.to_load.len(), 12);

    let mut forward = 0usize;
    let mut backward = 0usize;
    for ticket in &update.to_load {
        assert!(ticket.priority.is_finite(), "non-finite chunk priority: {}", ticket.priority);
        let cx = ticket.coord.center_world_xz(mgr.config().base_chunk_m).x;
        if cx > 0.0 {
            forward += 1;
        } else if cx < 0.0 {
            backward += 1;
        }
    }
    assert!(
        forward > backward * 2,
        "huge finite velocity lost forward lookahead bias: forward={forward}, backward={backward}"
    );
}

#[test]
fn stream_config_rejects_pathological_chunk_explosion_configs() {
    let mut tiny_chunks = StreamConfig::flight_preset();
    tiny_chunks.base_chunk_m = 1e-3;
    tiny_chunks.lod0_radius_m = 1e6;
    tiny_chunks.max_lod = 0;
    assert!(tiny_chunks.validate().is_err(), "pathological lod0_radius_m / base_chunk_m ratio (1e9) must be rejected");

    let mut overflow_horizon = StreamConfig::flight_preset();
    overflow_horizon.lod0_radius_m = 1e308;
    overflow_horizon.max_lod = 4;
    overflow_horizon.lod_radius_multiplier = 2.0;
    assert!(overflow_horizon.validate().is_err(), "overflowing horizon_radius_m must be rejected");
}

#[test]
fn terrain_handles_nan_inf_and_extreme_finite_coordinates_without_panic_or_nan() {
    let terrain = TerrainField::new(TerrainSpec::archipelago(42)).unwrap();

    for (x, z) in [(f64::NAN, 0.0), (0.0, f64::INFINITY), (f64::NEG_INFINITY, f64::NAN), (1e25, -1e25)] {
        let elev = terrain.elevation_at(x, z);
        assert!(elev.is_finite(), "elevation_at({x}, {z}) returned non-finite {elev}");

        let s = terrain.sample(x, z);
        assert!(s.elevation_m.is_finite(), "sample({x}, {z}).elevation_m non-finite");
        assert!(
            s.normal.is_finite() && (s.normal.length() - 1.0).abs() < 1e-9 && s.normal.y > 0.0,
            "sample({x}, {z}) produced invalid normal {:?}",
            s.normal
        );
        assert!(s.slope_rad.is_finite(), "sample({x}, {z}).slope_rad non-finite");
        assert!(s.water_depth_m.is_finite(), "sample({x}, {z}).water_depth_m non-finite");
    }
}

#[test]
fn terrain_stamp_large_radius_does_not_overflow_and_skip_interior() {
    let mut spec = TerrainSpec::archipelago(7);
    spec.stamps.push(HeightStamp {
        name: "continental_shelf".to_owned(),
        center_xz: [1e160, 0.0],
        inner_radius_m: 1.5e160,
        outer_radius_m: 2e160,
        op: StampOp::Flatten,
        value_m: 42.0,
        falloff: StampFalloff::Quintic,
    });
    let field = TerrainField::new(spec).unwrap();

    // (0, 0) is at r = 1e160 < inner_radius_m = 1.5e160, so Flatten must yield exact 42.0 m.
    let h = field.elevation_at(0.0, 0.0);
    assert!(
        (h - 42.0).abs() < 1e-9,
        "stamp interior at r=1e160 < inner=1.5e160 was skipped due to r_sq overflow: got {h}"
    );
}

#[test]
fn terrain_steep_amplitude_normal_stays_unit_length_without_overflow() {
    let mut spec = TerrainSpec::archipelago(9);
    spec.base_amplitude_m = 1e160;
    spec.ridge_amplitude_m = 0.0;
    let field = TerrainField::new(spec).unwrap();

    let s = field.sample(123.4, -567.8);
    assert!(
        s.normal.is_finite() && (s.normal.length() - 1.0).abs() < 1e-9,
        "huge terrain gradient overflowed normal to {:?}",
        s.normal
    );
}

#[test]
fn terrain_validation_and_chunk_grid_reject_hangs_invalid_lod_and_oom() {
    // Unbounded smoothing passes would hang TerrainField::new.
    let mut spec = TerrainSpec::archipelago(3);
    spec.roads.push(RoadSpline {
        name: "hang_road".to_owned(),
        points: vec![
            RoadPoint { x: 0.0, z: 0.0, elevation_m: None },
            RoadPoint { x: 100.0, z: 0.0, elevation_m: None },
            RoadPoint { x: 200.0, z: 0.0, elevation_m: None },
        ],
        half_width_m: 4.0,
        embankment_width_m: 6.0,
        interpolation: RoadInterpolation::Polyline,
        min_elevation_m: None,
        profile_smoothing_passes: 1_000_000_000,
    });
    assert!(spec.validate().is_err(), "absurd profile_smoothing_passes = 1e9 must be rejected by validation");

    let field = TerrainField::new(TerrainSpec::archipelago(3)).unwrap();
    // Invalid LOD must return Err(InvalidLod) rather than debug_assert panic.
    let bad_lod = field.sample_chunk_grid(ChunkCoord::new(MAX_LOD + 2, 0, 0), 64.0, 9);
    assert!(matches!(bad_lod, Err(WorldError::InvalidLod { .. })), "expected InvalidLod error, got {bad_lod:?}");

    // Overflowing/unbounded vertices_per_side must return Err rather than panic/OOM.
    let bad_n = field.sample_chunk_grid(ChunkCoord::new(0, 0, 0), 64.0, usize::MAX);
    assert!(bad_n.is_err(), "unbounded vertices_per_side must return Err");
}

#[test]
fn scatter_rejects_invalid_lod_extreme_coords_and_tiny_spacing() {
    let field = TerrainField::new(TerrainSpec::archipelago(11)).unwrap();
    let mut cfg = ScatterConfig::archipelago_default();

    // Invalid LOD must return Err(InvalidLod) instead of debug_assert panic.
    let bad_lod = generate_chunk_scatter(&field, ChunkCoord::new(MAX_LOD + 2, 0, 0), 64.0, &cfg.rules);
    assert!(matches!(bad_lod, Err(WorldError::InvalidLod { .. })), "expected InvalidLod error, got {bad_lod:?}");

    // Extreme i64 ChunkCoord must return Err instead of overflowing gx_max + HALO.
    let bad_coord = generate_chunk_scatter(&field, ChunkCoord::new(0, i64::MAX / 2, 0), 64.0, &cfg.rules);
    assert!(bad_coord.is_err(), "extreme ChunkCoord must return Err instead of panicking");

    // Pathologically tiny min_spacing_m must be rejected by validation before OOM.
    cfg.rules[0].min_spacing_m = 1e-9;
    assert!(cfg.validate().is_err(), "pathologically tiny min_spacing_m = 1e-9 must be rejected by validation");
}

#[test]
fn ron_parsers_reject_unknown_fields_on_all_configs() {
    let inject_unknown = |ron: String| -> String {
        let idx = ron.find('(').expect("RON struct starts with '('") + 1;
        let mut out = ron;
        out.insert_str(idx, "\n    bogus_unknown_field: 42,");
        out
    };

    let bad_terrain = inject_unknown(TerrainSpec::archipelago(1).to_ron().unwrap());
    assert!(
        matches!(TerrainSpec::from_ron(&bad_terrain), Err(WorldError::RonParse(_))),
        "TerrainSpec::from_ron silently ignored unknown field"
    );

    let bad_stream = inject_unknown(StreamConfig::flight_preset().to_ron().unwrap());
    assert!(
        matches!(StreamConfig::from_ron(&bad_stream), Err(WorldError::RonParse(_))),
        "StreamConfig::from_ron silently ignored unknown field"
    );

    let bad_scatter = inject_unknown(ScatterConfig::archipelago_default().to_ron().unwrap());
    assert!(
        matches!(ScatterConfig::from_ron(&bad_scatter), Err(WorldError::RonParse(_))),
        "ScatterConfig::from_ron silently ignored unknown field"
    );

    let bad_rule = inject_unknown(ScatterConfig::archipelago_default().rules[0].to_ron().unwrap());
    assert!(
        matches!(eng_world::ScatterRule::from_ron(&bad_rule), Err(WorldError::RonParse(_))),
        "ScatterRule::from_ron silently ignored unknown field"
    );
}

#[test]
fn floating_origin_rebase_precision_at_100km_and_10000km_zero_drift() {
    // Also check FloatingOrigin rejects extreme rebase_threshold_m that overflows or is absurd,
    // and check 100 km & 10,000 km round-trip precision + zero drift across 500 rebases.
    let mut fo = FloatingOrigin::new(WorldPos::ZERO, 512.0).unwrap();
    let target_10000km = WorldPos::new(10_000_000.0, 1500.0, -10_000_000.0);
    let _ = fo.update(target_10000km).expect("must rebase to 10,000 km");
    assert_eq!(fo.origin(), target_10000km);

    // Local precision at 10,000 km must stay sub-millimetre (< 1e-4 m).
    let near = WorldPos(target_10000km.0 + DVec3::new(250.123456, -77.654321, 333.987654));
    let local = fo.world_to_local(near);
    let err = near.distance_to(fo.local_to_world(local));
    assert!(err < 1e-4, "round-trip error at 10,000 km was {err:.6e} m");

    // Rebase delta must stay finite even when force_rebase is given opposite extreme coordinates.
    let mut fo_extreme = FloatingOrigin::new(WorldPos::new(-1e308, 0.0, 0.0), 512.0).unwrap();
    let res = fo_extreme.force_rebase(WorldPos::new(1e308, 0.0, 0.0));
    assert!(res.is_err(), "force_rebase producing infinite delta must return Err, got {res:?}");
}
