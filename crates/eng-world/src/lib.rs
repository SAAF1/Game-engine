//! Deterministic world streaming, double-precision floating-origin coordinates, hybrid
//! procedural + hand-authored terrain, and chunk-boundary-safe biome scatter.
//!
//! Pure Rust simulation crate (`f64`, SI units, right-handed `+Y` up / `-Z` north) with zero
//! Bevy dependency and bit-exact cross-platform math via `libm`.

pub mod error;
pub mod origin;
pub mod scatter;
pub mod stream;
pub mod terrain;

pub use error::WorldError;
pub use origin::{
    ChunkCoord, DEFAULT_REBASE_THRESHOLD_M, FloatingOrigin, LocalPos, MAX_LOD, MAX_WORLD_EXTENT_M, RebaseEvent,
    WorldPos, chunk_size,
};
pub use scatter::{ScatterConfig, ScatterInstance, ScatterRule, generate_chunk_scatter};
pub use stream::{ChunkTicket, StitchMask, StreamConfig, StreamManager, StreamMetrics, StreamUpdate, Viewer};
pub use terrain::{
    BiomeKind, BiomeSpec, ChunkHeightGrid, HeightStamp, RoadInterpolation, RoadPoint, RoadSpline, StampFalloff,
    StampOp, TerrainField, TerrainSample, TerrainSpec,
};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use std::collections::{BTreeMap, BTreeSet};

    /// Helper: builds a rich hybrid island terrain with a harbor flatten stamp, volcanic Add peak,
    /// carved bay channel, and a Catmull-Rom road running straight through forested highlands.
    fn build_hybrid_island() -> TerrainField {
        let mut spec = TerrainSpec::archipelago(42_069);
        // Ensure a lush island centered near (0, 0) for deterministic feature testing.
        spec.stamps.push(HeightStamp {
            name: "main_island_uplift".to_owned(),
            center_xz: [0.0, 0.0],
            inner_radius_m: 140.0,
            outer_radius_m: 320.0,
            op: StampOp::Add,
            value_m: 55.0,
            falloff: StampFalloff::Quintic,
        });
        spec.stamps.push(HeightStamp {
            name: "harbor_plaza".to_owned(),
            center_xz: [120.0, -80.0],
            inner_radius_m: 35.0,
            outer_radius_m: 75.0,
            op: StampOp::Flatten,
            value_m: 12.5,
            falloff: StampFalloff::Cosine,
        });
        spec.stamps.push(HeightStamp {
            name: "harbor_basin".to_owned(),
            center_xz: [210.0, -80.0],
            inner_radius_m: 25.0,
            outer_radius_m: 60.0,
            op: StampOp::Carve,
            value_m: -8.0,
            falloff: StampFalloff::Cubic,
        });
        spec.roads.push(RoadSpline {
            name: "king_highway".to_owned(),
            points: vec![
                RoadPoint { x: -120.0, z: 0.0, elevation_m: Some(24.0) },
                RoadPoint { x: -40.0, z: -12.0, elevation_m: Some(24.0) },
                RoadPoint { x: 30.0, z: -30.0, elevation_m: Some(20.0) },
                RoadPoint { x: 75.0, z: -60.0, elevation_m: Some(12.5) },
            ],
            half_width_m: 5.0,
            embankment_width_m: 10.0,
            interpolation: RoadInterpolation::CatmullRom { subdivisions_per_segment: 12 },
            min_elevation_m: Some(2.0),
            profile_smoothing_passes: 0,
        });
        TerrainField::new(spec).expect("valid hybrid island spec")
    }

    #[test]
    fn floating_origin_precision_at_500km() {
        let base = WorldPos::new(500_000.0, 120.0, -485_000.0);
        let mut fo = FloatingOrigin::new(WorldPos::ZERO, 512.0).unwrap();

        let ev = fo.update(base).expect("moving 500 km must trigger rebase");
        assert_eq!(ev.rebase_count, 1);
        assert_eq!(fo.origin(), base);

        // Verify local coords stay strictly inside [-512, 512] and round-trip error < 1e-4 m (0.1 mm).
        let offsets = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(123.456789, -45.123456, 321.987654),
            DVec3::new(-499.9, 250.333, -499.7),
            DVec3::new(511.5, -511.5, 511.5),
            DVec3::new(0.00123, -0.00456, 0.00789),
        ];
        for off in offsets {
            let world = WorldPos(base.0 + off);
            let local = fo.world_to_local(world);
            assert!(local.max_abs_component() <= 512.0, "local coordinate exceeded threshold: {:?}", local);
            let round_trip = fo.local_to_world(local);
            let err = world.distance_to(round_trip);
            assert!(err < 1e-4, "round-trip error at 500 km was {err:.6e} m (expected < 1e-4 m) for offset {off:?}");
        }
    }

    #[test]
    fn floating_origin_hysteresis_avoids_thrash() {
        let mut fo = FloatingOrigin::new(WorldPos::ZERO, 512.0).unwrap();

        // Approach boundary without crossing: no rebase.
        assert!(fo.update(WorldPos::new(511.9, 0.0, 0.0)).is_none());
        assert_eq!(fo.rebase_count(), 0);

        // Cross threshold: single rebase to (512.5, 0, 0).
        let ev = fo.update(WorldPos::new(512.5, 0.0, 0.0)).expect("must rebase at >= 512 m");
        assert_eq!(ev.rebase_count, 1);
        assert!((ev.delta.x - 512.5).abs() < 1e-12);

        // Jiggle repeatedly back and forth across the old 512 m threshold by +/- 400 m: ZERO thrashing!
        for step in 0..200 {
            let swing = if step % 2 == 0 { -350.0 } else { 350.0 };
            let pos = WorldPos::new(512.5 + swing, 10.0, -20.0);
            assert!(fo.update(pos).is_none(), "hysteresis failed on jiggle step {step}");
        }
        assert_eq!(fo.rebase_count(), 1);

        // Moving 520 m away from the new origin cleanly triggers rebase #2.
        let ev2 = fo.update(WorldPos::new(512.5 + 520.0, 0.0, 0.0)).expect("must trigger rebase #2");
        assert_eq!(ev2.rebase_count, 2);
        assert!((ev2.delta.x - 520.0).abs() < 1e-12);
    }

    #[test]
    fn chunk_coord_hierarchy_and_negative_coordinates() {
        let base = 64.0;
        for lod in 0..=6u8 {
            assert_eq!(chunk_size(base, lod), base * (1u64 << lod) as f64);
        }

        // Negative coordinate containment & parent/child bijection.
        let c = ChunkCoord::from_world(WorldPos::new(-0.001, 0.0, -64.001), base, 0);
        assert_eq!(c, ChunkCoord::new(0, -1, -2));
        assert!(c.contains_xz(-0.001, -64.001, base));
        assert!(!c.contains_xz(0.0, -64.001, base));

        for &parent in &[ChunkCoord::new(2, 0, 0), ChunkCoord::new(2, -1, -1), ChunkCoord::new(3, -5, 7)] {
            let children = parent.children().unwrap();
            for ch in children {
                assert_eq!(ch.parent(), Some(parent));
                assert!(ch.is_descendant_of(parent));
                let center = ch.center_world_xz(base);
                assert!(parent.contains_xz(center.x, center.y, base));
            }
        }

        // Cardinal directions: -Z north, +Z south, +X east, -X west.
        let [n, s, e, w] = ChunkCoord::new(1, 3, -4).neighbors_4();
        assert_eq!(n, ChunkCoord::new(1, 3, -5));
        assert_eq!(s, ChunkCoord::new(1, 3, -3));
        assert_eq!(e, ChunkCoord::new(1, 4, -4));
        assert_eq!(w, ChunkCoord::new(1, 2, -4));
    }

    #[test]
    fn hybrid_terrain_flatten_stamp_produces_exact_flat_harbor() {
        let terrain = build_hybrid_island();

        // Inside inner_radius_m = 35 m around (120, -80), elevation must be exact 12.5 m with flat normal.
        for dx in [-25.0, -10.0, 0.0, 10.0, 25.0] {
            for dz in [-20.0, 0.0, 20.0] {
                if dx * dx + dz * dz <= 32.0 * 32.0 {
                    let s = terrain.sample(120.0 + dx, -80.0 + dz);
                    assert!(
                        (s.elevation_m - 12.5).abs() < 1e-10,
                        "harbor flatten mismatch at ({}, {}): got {}",
                        120.0 + dx,
                        -80.0 + dz,
                        s.elevation_m
                    );
                    assert!((s.normal - DVec3::Y).length() < 1e-8, "harbor normal not vertical: {:?}", s.normal);
                    assert!(s.slope_rad < 1e-8);
                }
            }
        }
    }

    #[test]
    fn hybrid_terrain_add_and_carve_stamps_respect_radii_and_polarity() {
        let base_spec = TerrainSpec::archipelago(77);
        let base_field = TerrainField::new(base_spec.clone()).unwrap();

        let mut stamped_spec = base_spec;
        stamped_spec.stamps.push(HeightStamp {
            name: "peak".to_owned(),
            center_xz: [100.0, 100.0],
            inner_radius_m: 20.0,
            outer_radius_m: 60.0,
            op: StampOp::Add,
            value_m: 85.0,
            falloff: StampFalloff::Quintic,
        });
        stamped_spec.stamps.push(HeightStamp {
            name: "carve_channel".to_owned(),
            center_xz: [100.0, 100.0],
            inner_radius_m: 8.0,
            outer_radius_m: 18.0,
            op: StampOp::Carve,
            value_m: -5.0,
            falloff: StampFalloff::Cubic,
        });
        // Also place a Carve stamp at a deep ocean point where terrain is already < -5.0 m.
        let deep_pt = [-2500.0, -2500.0];
        let deep_before = base_field.elevation_at(deep_pt[0], deep_pt[1]);
        stamped_spec.stamps.push(HeightStamp {
            name: "carve_deep_noop".to_owned(),
            center_xz: deep_pt,
            inner_radius_m: 20.0,
            outer_radius_m: 40.0,
            op: StampOp::Carve,
            value_m: deep_before + 30.0,
            falloff: StampFalloff::Cubic,
        });
        let stamped = TerrainField::new(stamped_spec).unwrap();

        // Inside carve_channel inner radius: carved down to exact -5.0 m.
        assert!((stamped.elevation_at(100.0, 100.0) - (-5.0)).abs() < 1e-12);
        // At r = 19 m (outside carve outer_radius 18, inside peak inner_radius 20): exact +85 m uplift.
        let before = base_field.elevation_at(119.0, 100.0);
        let after = stamped.elevation_at(119.0, 100.0);
        assert!((after - (before + 85.0)).abs() < 1e-12);
        // Outside peak outer_radius (r = 65 m): untouched!
        assert_eq!(base_field.elevation_at(165.0, 100.0).to_bits(), stamped.elevation_at(165.0, 100.0).to_bits());
        // Carve never raises terrain already below its target!
        assert_eq!(deep_before.to_bits(), stamped.elevation_at(deep_pt[0], deep_pt[1]).to_bits());
    }

    #[test]
    fn road_spline_flattens_roadbed_and_reports_exact_distance() {
        let mut spec = TerrainSpec::continental(1337);
        spec.roads.push(RoadSpline {
            name: "straight_causeway".to_owned(),
            points: vec![
                RoadPoint { x: 0.0, z: 0.0, elevation_m: Some(30.0) },
                RoadPoint { x: 200.0, z: 0.0, elevation_m: Some(30.0) },
            ],
            half_width_m: 6.0,
            embankment_width_m: 12.0,
            interpolation: RoadInterpolation::Polyline,
            min_elevation_m: None,
            profile_smoothing_passes: 0,
        });
        let field = TerrainField::new(spec).unwrap();

        // Across the roadbed [-5.5, 5.5] in Z, elevation is strictly 30.0 m and normal is +Y.
        for x in [20.0, 100.0, 180.0] {
            for z in [-5.5, -2.0, 0.0, 2.0, 5.5] {
                let s = field.sample(x, z);
                assert!((s.elevation_m - 30.0).abs() < 1e-12, "roadbed not flat at ({x}, {z}): {}", s.elevation_m);
                assert!((s.normal - DVec3::Y).length() < 1e-9);
                assert!((s.distance_to_road_m - z.abs()).abs() < 1e-12);
                assert!((s.distance_to_road_edge_m - (z.abs() - 6.0)).abs() < 1e-12);
            }
        }

        // Beyond road endpoint (x = 200, z = 0) to (x = 203, z = 4): exact 3-4-5 hypotenuse = 5.0 m.
        let tip = field.sample(203.0, 4.0);
        assert!((tip.distance_to_road_m - 5.0).abs() < 1e-12);
        assert!((tip.distance_to_road_edge_m - (-1.0)).abs() < 1e-12);
    }

    #[test]
    fn analytical_normal_matches_finite_difference_gradient() {
        let terrain = build_hybrid_island();
        let eps = 0.02;
        let mut max_err = 0.0_f64;

        // Sample 225 points across mountains, coasts, stamp rims, and road embankments.
        for ix in -7..=7 {
            for iz in -7..=7 {
                let x = f64::from(ix) * 37.3 + 11.7;
                let z = f64::from(iz) * 41.1 - 19.4;
                let s = terrain.sample(x, z);

                // Unit normal & slope consistency.
                assert!((s.normal.length() - 1.0).abs() < 1e-12);
                assert!(s.normal.y > 0.0);
                assert!((s.slope_rad - libm::acos(s.normal.y.clamp(-1.0, 1.0))).abs() < 1e-12);

                // Independent finite-difference normal at a different step size.
                let dh_dx = (terrain.elevation_at(x + eps, z) - terrain.elevation_at(x - eps, z)) / (2.0 * eps);
                let dh_dz = (terrain.elevation_at(x, z + eps) - terrain.elevation_at(x, z - eps)) / (2.0 * eps);
                let fd_len = libm::sqrt(dh_dx * dh_dx + 1.0 + dh_dz * dh_dz);
                let fd_normal = DVec3::new(-dh_dx / fd_len, 1.0 / fd_len, -dh_dz / fd_len);
                let err = (s.normal - fd_normal).length();
                if err > max_err {
                    max_err = err;
                }
                assert!(
                    err < 1e-3,
                    "normal mismatch at ({x:.2}, {z:.2}): sample={:?} fd={:?} err={err:.6e}",
                    s.normal,
                    fd_normal
                );
            }
        }
        assert!(max_err < 1e-3);
    }

    #[test]
    fn chunk_height_grid_has_bit_exact_shared_edges() {
        let terrain = build_hybrid_island();
        let n = 33;
        let base = 64.0;
        let c00 = terrain.sample_chunk_grid(ChunkCoord::new(0, 0, 0), base, n).unwrap();
        let c10 = terrain.sample_chunk_grid(ChunkCoord::new(0, 1, 0), base, n).unwrap();
        let c0m1 = terrain.sample_chunk_grid(ChunkCoord::new(0, 0, -1), base, n).unwrap();

        // East edge of (0,0) must match West edge of (1,0) bit-for-bit (both elevation and normal).
        for iz in 0..n {
            let a = c00.index(n - 1, iz);
            let b = c10.index(0, iz);
            assert_eq!(c00.elevations_m[a].to_bits(), c10.elevations_m[b].to_bits());
            assert_eq!(c00.normals[a].x.to_bits(), c10.normals[b].x.to_bits());
            assert_eq!(c00.normals[a].y.to_bits(), c10.normals[b].y.to_bits());
            assert_eq!(c00.normals[a].z.to_bits(), c10.normals[b].z.to_bits());
        }

        // North edge (iz = 0) of (0,0) must match South edge (iz = n-1) of (0,-1) bit-for-bit.
        for ix in 0..n {
            let a = c00.index(ix, 0);
            let b = c0m1.index(ix, n - 1);
            assert_eq!(c00.elevations_m[a].to_bits(), c0m1.elevations_m[b].to_bits());
            assert_eq!(c00.normals[a].x.to_bits(), c0m1.normals[b].x.to_bits());
            assert_eq!(c00.normals[a].y.to_bits(), c0m1.normals[b].y.to_bits());
            assert_eq!(c00.normals[a].z.to_bits(), c0m1.normals[b].z.to_bits());
        }
    }

    #[test]
    fn high_speed_flight_soak_10km_at_80ms_60hz() {
        let cfg = StreamConfig::flight_preset();
        let max_budget = cfg.max_loaded_chunks;
        let mut mgr = StreamManager::new(cfg).unwrap();

        // Diagonal 80 m/s flight vector (exercises both X and Z chunk crossings simultaneously).
        let speed = 80.0;
        let dir = DVec3::new(0.8, 0.0, -0.6); // exact unit vector (3-4-5)
        let vel = dir * speed;
        let dt = 1.0 / 60.0;
        let steps = 7_500usize; // 125 s * 80 m/s = 10,000 m

        let mut pos = WorldPos::new(0.0, 250.0, 0.0);
        mgr.warmup(&[Viewer::new(pos, vel)]);
        assert!(mgr.metrics().loaded_count <= max_budget);
        assert_eq!(mgr.metrics().missing_lod0_count, 0);
        assert_eq!(mgr.metrics().missing_lod1_count, 0);

        for step in 0..steps {
            pos.0 += vel * dt;
            let update = mgr.step(pos, vel);
            assert!(
                update.metrics.loaded_count <= max_budget,
                "budget exceeded at step {step}: {} > {max_budget}",
                update.metrics.loaded_count
            );

            // Check that ZERO LOD0 or LOD1 chunks ahead of the camera are ever missing!
            for &coord in mgr.desired_chunks() {
                if coord.lod <= 1 {
                    let center = coord.center_world_xz(mgr.config().base_chunk_m);
                    let rel_x = center.x - pos.0.x;
                    let rel_z = center.y - pos.0.z;
                    let ahead = rel_x * dir.x + rel_z * dir.z >= 0.0;
                    if ahead {
                        assert!(
                            mgr.is_loaded(coord),
                            "missing ahead LOD{} chunk {:?} at step {step}, pos={:?}",
                            coord.lod,
                            coord,
                            pos
                        );
                    }
                }
            }
        }

        // Verify we actually flew 10 km and actively streamed hundreds of chunks.
        assert!((pos.distance_xz(WorldPos::ZERO) - 10_000.0).abs() < 1e-6);
        assert!(mgr.metrics().total_loads > 1_000);
        assert!(mgr.metrics().total_unloads > 800);
        assert!(mgr.metrics().peak_loaded_count <= max_budget);
    }

    #[test]
    fn velocity_lookahead_loads_forward_chunks_ahead_of_backward() {
        let mut cfg = StreamConfig::flight_preset();
        cfg.max_loads_per_step = 12;
        let mut mgr = StreamManager::new(cfg).unwrap();

        let pos = WorldPos::new(0.0, 200.0, 0.0);
        let vel = DVec3::new(100.0, 0.0, 0.0); // Flying fast East (+X)
        let update = mgr.step(pos, vel);
        assert_eq!(update.to_load.len(), 12);

        let mut forward_count = 0usize;
        let mut backward_count = 0usize;
        for ticket in &update.to_load {
            let cx = ticket.coord.center_world_xz(mgr.config().base_chunk_m).x;
            if cx > 0.0 {
                forward_count += 1;
            } else if cx < 0.0 {
                backward_count += 1;
            }
        }
        assert!(
            forward_count > backward_count * 2,
            "expected strong forward priority cone, got forward={forward_count}, backward={backward_count}"
        );
    }

    #[test]
    fn multi_viewer_streaming_respects_budget_and_serves_both_viewers() {
        let mut cfg = StreamConfig::sailing_preset();
        cfg.max_loaded_chunks = 240;
        let mut mgr = StreamManager::new(cfg).unwrap();

        let ship_a = Viewer::new(WorldPos::new(0.0, 2.0, 0.0), DVec3::new(8.0, 0.0, 0.0));
        let ship_b = Viewer::new(WorldPos::new(5_000.0, 2.0, -3_000.0), DVec3::new(0.0, 0.0, -10.0));
        let update = mgr.warmup(&[ship_a, ship_b]);

        assert!(update.metrics.loaded_count <= 240);
        let chunk_a = ChunkCoord::from_world(ship_a.position, mgr.config().base_chunk_m, 0);
        let chunk_b = ChunkCoord::from_world(ship_b.position, mgr.config().base_chunk_m, 0);
        assert!(mgr.is_loaded(chunk_a), "viewer A LOD0 chunk must be loaded");
        assert!(mgr.is_loaded(chunk_b), "viewer B LOD0 chunk must be loaded");
    }

    #[test]
    fn stitch_mask_and_quadtree_2_to_1_balance_invariants() {
        let cfg = StreamConfig::flight_preset();
        let mut mgr = StreamManager::new(cfg).unwrap();
        let pos = WorldPos::new(317.0, 100.0, -542.0);
        let vel = DVec3::new(65.0, 0.0, -45.0);
        mgr.warmup(&[Viewer::new(pos, vel)]);

        // 1. Verify strict 2:1 balance on the desired quadtree: no leaf borders a leaf >= 2 LODs coarser.
        let desired = mgr.desired_chunks();
        for &c in desired {
            for adj in c.neighbors_4() {
                let mut probe = adj;
                while probe.lod < mgr.config().max_lod {
                    let Some(parent) = probe.parent() else { break };
                    if parent.lod >= c.lod + 2 {
                        assert!(
                            !desired.contains(&parent),
                            "2:1 balance violated: {:?} borders coarser {:?}",
                            c,
                            parent
                        );
                    }
                    probe = parent;
                }
            }
        }

        // 2. Verify exact StitchMask invariant on EVERY loaded chunk and EVERY cardinal direction.
        let loaded = mgr.loaded_chunks();
        let mut total_stitched_edges = 0usize;
        for (&c, ticket) in loaded {
            let checks = [
                (ticket.stitch.north, 0_i64, -1_i64, "north"),
                (ticket.stitch.south, 0_i64, 1_i64, "south"),
                (ticket.stitch.east, 1_i64, 0_i64, "east"),
                (ticket.stitch.west, -1_i64, 0_i64, "west"),
            ];
            for (bit, dx, dz, label) in checks {
                let adj = ChunkCoord::new(c.lod, c.x + dx, c.z + dz);
                let mut coarser_loaded = false;
                if !loaded.contains_key(&adj) {
                    let mut probe = adj;
                    while probe.lod < mgr.config().max_lod {
                        let Some(parent) = probe.parent() else { break };
                        if loaded.contains_key(&parent) && !c.is_descendant_of(parent) {
                            coarser_loaded = true;
                            break;
                        }
                        probe = parent;
                    }
                }
                assert_eq!(
                    bit, coarser_loaded,
                    "stitch mask mismatch on {label} edge of {:?}: mask={:?}, expected={coarser_loaded}",
                    c, ticket.stitch
                );
                if bit {
                    total_stitched_edges += 1;
                }
            }
        }
        assert!(total_stitched_edges > 0, "multi-LOD tree must exercise non-trivial stitch masks");
    }

    #[test]
    fn scatter_poisson_spacing_holds_globally_across_chunk_boundaries() {
        let terrain = build_hybrid_island();
        let rule = ScatterRule {
            id: "dense_pine".to_owned(),
            seed_salt: 0xAA55,
            min_spacing_m: 6.0,
            density: 1.0,
            min_elevation_m: -50.0,
            max_elevation_m: 300.0,
            max_slope_rad: 1.2,
            allow_underwater: true,
            min_shore_clearance_m: 0.0,
            road_clearance_m: 0.0,
            allowed_biomes: vec![
                BiomeKind::Seabed,
                BiomeKind::Beach,
                BiomeKind::Grassland,
                BiomeKind::Forest,
                BiomeKind::AlpineRock,
            ],
            scale_min: 0.8,
            scale_max: 1.2,
            align_to_normal: 0.0,
        };

        // Generate 4 adjacent chunks around the origin (0,0), (-1,0), (0,-1), (-1,-1).
        let base = 64.0;
        let coords = [
            ChunkCoord::new(0, 0, 0),
            ChunkCoord::new(0, -1, 0),
            ChunkCoord::new(0, 0, -1),
            ChunkCoord::new(0, -1, -1),
        ];
        let mut all = Vec::new();
        let mut seen_ids = BTreeSet::new();
        for c in coords {
            let chunk_insts = generate_chunk_scatter(&terrain, c, base, std::slice::from_ref(&rule)).unwrap();
            assert!(!chunk_insts.is_empty());
            for inst in chunk_insts {
                assert!(c.contains_xz(inst.position.0.x, inst.position.0.z, base));
                assert!(seen_ids.insert(inst.id), "duplicate scatter ID across chunks: {}", inst.id);
                all.push(inst);
            }
        }
        // Verify count matches textbook Matérn Type II hard-core intensity:
        // N_theory = Area * (1 - exp(-lambda * pi * R^2)) / (pi * R^2), with lambda = 2 / R^2 -> ~144.6.
        let area = (2.0 * base) * (2.0 * base);
        let r = rule.min_spacing_m;
        let expected_matern = area * (1.0 - libm::exp(-2.0 * std::f64::consts::PI)) / (std::f64::consts::PI * r * r);
        let rel_diff = (all.len() as f64 - expected_matern).abs() / expected_matern;
        assert!(
            rel_diff < 0.15,
            "scatter count {} deviated from Matérn Type II theory {:.1} by {:.1}%",
            all.len(),
            expected_matern,
            rel_diff * 100.0
        );

        // Check every pair across all 4 chunks (including cross-boundary pairs!).
        let mut cross_boundary_close_pairs = 0usize;
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                let d = all[i].position.distance_xz(all[j].position);
                assert!(
                    d >= rule.min_spacing_m - 1e-12,
                    "Poisson spacing violated: dist={d:.6} < {} between {:?} and {:?}",
                    rule.min_spacing_m,
                    all[i].position,
                    all[j].position
                );
                if d < rule.min_spacing_m * 1.5
                    && ChunkCoord::from_world(all[i].position, base, 0)
                        != ChunkCoord::from_world(all[j].position, base, 0)
                {
                    cross_boundary_close_pairs += 1;
                }
            }
        }
        assert!(cross_boundary_close_pairs > 0, "test must actively exercise cross-seam neighbors");
    }

    #[test]
    fn scatter_excludes_roads_underwater_and_invalid_biomes() {
        let terrain = build_hybrid_island();
        let rules = ScatterConfig::archipelago_default().rules;
        let base = 64.0;

        let mut total_trees = 0usize;
        let mut total_instances = 0usize;
        // Scan a 7 x 7 grid of LOD0 chunks covering the island, harbor, road, and surrounding sea.
        for cz in -3..=3 {
            for cx in -3..=3 {
                let insts = generate_chunk_scatter(&terrain, ChunkCoord::new(0, cx, cz), base, &rules).unwrap();
                for inst in insts {
                    total_instances += 1;
                    if inst.rule_index == 0 {
                        total_trees += 1;
                    }
                    let rule = &rules[inst.rule_index];
                    let sample = terrain.sample(inst.position.0.x, inst.position.0.z);

                    // Zero underwater placements.
                    assert_eq!(sample.water_depth_m, 0.0, "underwater placement detected at {:?}", inst.position);
                    assert!(
                        sample.elevation_m >= terrain.spec().sea_level_m + rule.min_shore_clearance_m,
                        "shore clearance violated"
                    );
                    // Zero road or shoulder placements.
                    assert!(
                        sample.distance_to_road_edge_m >= rule.road_clearance_m,
                        "instance spawned inside road corridor: edge_dist={} < clearance={}",
                        sample.distance_to_road_edge_m,
                        rule.road_clearance_m
                    );
                    // Exact biome, elevation, slope, and scale compliance.
                    assert!(rule.allowed_biomes.contains(&sample.biome));
                    assert!(sample.elevation_m >= rule.min_elevation_m && sample.elevation_m <= rule.max_elevation_m);
                    assert!(sample.slope_rad <= rule.max_slope_rad);
                    assert!(inst.scale >= rule.scale_min && inst.scale <= rule.scale_max);
                    assert!((inst.normal.length() - 1.0).abs() < 1e-12);
                }
            }
        }
        assert!(total_trees > 50, "expected substantial forest trees, got {total_trees}");
        assert!(total_instances > 200, "expected rich island scatter, got {total_instances}");
    }

    #[test]
    fn ron_round_trip_and_strict_validation_errors() {
        // 1. TerrainSpec round-trip
        let terrain_spec = build_hybrid_island().spec().clone();
        let ron_t = terrain_spec.to_ron().unwrap();
        let parsed_t = TerrainSpec::from_ron(&ron_t).unwrap();
        assert_eq!(terrain_spec, parsed_t);

        // 2. StreamConfig round-trip
        let stream_cfg = StreamConfig::flight_preset();
        let ron_s = stream_cfg.to_ron().unwrap();
        let parsed_s = StreamConfig::from_ron(&ron_s).unwrap();
        assert_eq!(stream_cfg, parsed_s);

        // 3. ScatterConfig round-trip
        let scatter_cfg = ScatterConfig::archipelago_default();
        let ron_sc = scatter_cfg.to_ron().unwrap();
        let parsed_sc = ScatterConfig::from_ron(&ron_sc).unwrap();
        assert_eq!(scatter_cfg, parsed_sc);

        // 4. Validation error paths: NaN, Infinity, out-of-range, inverted bounds, empty collections.
        let mut bad_terrain = TerrainSpec::archipelago(1);
        bad_terrain.base_amplitude_m = f64::NAN;
        assert!(matches!(bad_terrain.validate(), Err(WorldError::NonFinite { .. })));

        let mut bad_stamp = TerrainSpec::archipelago(1);
        bad_stamp.stamps.push(HeightStamp {
            name: "inverted".to_owned(),
            center_xz: [0.0, 0.0],
            inner_radius_m: 50.0,
            outer_radius_m: 20.0,
            op: StampOp::Flatten,
            value_m: 10.0,
            falloff: StampFalloff::Cubic,
        });
        assert!(matches!(bad_stamp.validate(), Err(WorldError::InvalidParameter { .. })));

        let mut bad_road = TerrainSpec::archipelago(1);
        bad_road.roads.push(RoadSpline {
            name: "single_point".to_owned(),
            points: vec![RoadPoint { x: 0.0, z: 0.0, elevation_m: None }],
            half_width_m: 4.0,
            embankment_width_m: 6.0,
            interpolation: RoadInterpolation::Polyline,
            min_elevation_m: None,
            profile_smoothing_passes: 0,
        });
        assert!(matches!(bad_road.validate(), Err(WorldError::TooFewElements { .. })));

        let mut bad_stream = StreamConfig::flight_preset();
        bad_stream.max_loads_per_step = 0;
        assert!(matches!(bad_stream.validate(), Err(WorldError::InvalidParameter { .. })));

        let mut bad_stream_lod = StreamConfig::flight_preset();
        bad_stream_lod.max_lod = 20;
        assert!(matches!(bad_stream_lod.validate(), Err(WorldError::InvalidLod { .. })));

        let mut bad_scatter = ScatterConfig::archipelago_default();
        bad_scatter.rules[0].allowed_biomes.clear();
        assert!(matches!(bad_scatter.validate(), Err(WorldError::TooFewElements { .. })));

        let mut bad_scatter_inf = ScatterConfig::archipelago_default();
        bad_scatter_inf.rules[0].min_spacing_m = f64::INFINITY;
        assert!(matches!(bad_scatter_inf.validate(), Err(WorldError::NonFinite { .. })));

        assert!(matches!(FloatingOrigin::new(WorldPos::ZERO, 0.0), Err(WorldError::InvalidParameter { .. })));
        assert!(matches!(
            FloatingOrigin::new(WorldPos::new(f64::NAN, 0.0, 0.0), 512.0),
            Err(WorldError::NonFinite { .. })
        ));
    }

    #[test]
    fn bit_exact_determinism_across_rebuilds_and_ron_reload() {
        let run_pipeline = |from_ron: bool| -> (Vec<u64>, Vec<(ChunkCoord, u8)>, Vec<u64>) {
            let terrain = if from_ron {
                let ron = build_hybrid_island().spec().to_ron().unwrap();
                TerrainField::new(TerrainSpec::from_ron(&ron).unwrap()).unwrap()
            } else {
                build_hybrid_island()
            };

            let mut terrain_bits = Vec::new();
            for i in -5..=5 {
                let s = terrain.sample(f64::from(i) * 31.7, f64::from(i) * -23.3);
                terrain_bits.push(s.elevation_m.to_bits());
                terrain_bits.push(s.normal.x.to_bits());
                terrain_bits.push(s.normal.y.to_bits());
                terrain_bits.push(s.normal.z.to_bits());
                terrain_bits.push(s.distance_to_road_m.to_bits());
            }

            let grid = terrain.sample_chunk_grid(ChunkCoord::new(0, 0, -1), 64.0, 17).unwrap();
            for &h in &grid.elevations_m {
                terrain_bits.push(h.to_bits());
            }

            let mut mgr = StreamManager::new(StreamConfig::flight_preset()).unwrap();
            let mut pos = WorldPos::new(-120.0, 150.0, 40.0);
            let vel = DVec3::new(72.0, 0.0, -35.0);
            for _ in 0..40 {
                pos.0 += vel * (1.0 / 60.0);
                let _ = mgr.step(pos, vel);
            }
            let stream_state: Vec<(ChunkCoord, u8)> =
                mgr.loaded_chunks().iter().map(|(&c, t)| (c, t.stitch.to_bits())).collect();

            let rules = ScatterConfig::archipelago_default().rules;
            let insts = generate_chunk_scatter(&terrain, ChunkCoord::new(0, 0, 0), 64.0, &rules).unwrap();
            let mut scatter_bits = Vec::new();
            for inst in insts {
                scatter_bits.push(inst.id);
                scatter_bits.push(inst.position.0.x.to_bits());
                scatter_bits.push(inst.position.0.y.to_bits());
                scatter_bits.push(inst.position.0.z.to_bits());
                scatter_bits.push(inst.yaw_rad.to_bits());
                scatter_bits.push(inst.scale.to_bits());
            }

            (terrain_bits, stream_state, scatter_bits)
        };

        let a = run_pipeline(false);
        let b = run_pipeline(true);
        assert_eq!(a.0, b.0, "terrain samples must be bit-identical");
        assert_eq!(a.1, b.1, "streaming state & stitch masks must be bit-identical");
        assert_eq!(a.2, b.2, "scatter instances must be bit-identical");

        // Sanity check that we hashed non-empty deterministic data.
        let mut by_lod: BTreeMap<u8, usize> = BTreeMap::new();
        for &(c, _) in &a.1 {
            *by_lod.entry(c.lod).or_insert(0) += 1;
        }
        assert!(by_lod.contains_key(&0));
        assert!(!a.2.is_empty());
    }
}
