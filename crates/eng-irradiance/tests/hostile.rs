//! Hostile integration tests designed to expose physical, numerical, and geometric defects
//! in `eng-irradiance`.

use eng_irradiance::{
    BakeConfig, Bvh, IrradianceError, LightEnvironment, PointLightSpec, SceneMesh, Sh9, TriSurface, bake_probe,
    bake_probe_grid, bake_sample, relight_grid, relight_sample, relight_sample_breakdown, sample_probe_grid,
};
use glam::{DQuat, DVec3};
use std::f64::consts::PI;

/// Builds a huge horizontal diffuse floor at `y = 0` covering `[-500, 500]^2`.
fn build_infinite_floor(albedo: DVec3) -> SceneMesh {
    let mut mesh = SceneMesh::new();
    mesh.push_quad(
        DVec3::new(-500.0, 0.0, 500.0),
        DVec3::new(500.0, 0.0, 500.0),
        DVec3::new(500.0, 0.0, -500.0),
        DVec3::new(-500.0, 0.0, -500.0),
        albedo,
        true,
    );
    mesh
}

/// Builds a sealed dark room on `x in [-4.0, 0.0], y in [0.0, 3.0], z in [-3.0, 3.0]`
/// separated from the sunlit outdoors (`x > 0.20`) by a solid `20 cm` (`0.20 m`) opaque wall
/// occupying `x in [0.0, 0.20]`.
fn build_dark_room_with_20cm_wall() -> SceneMesh {
    let mut mesh = SceneMesh::new();
    let wall_albedo = DVec3::splat(0.5);
    let ground_albedo = DVec3::new(0.6, 0.55, 0.45);

    // The critical 20 cm solid opaque dividing wall at x in [0.0, 0.20].
    mesh.push_box(DVec3::new(0.0, -0.2, -3.2), DVec3::new(0.20, 3.2, 3.2), wall_albedo, true);
    // Back wall (x in [-4.2, -4.0]).
    mesh.push_box(DVec3::new(-4.2, -0.2, -3.2), DVec3::new(-4.0, 3.2, 3.2), wall_albedo, true);
    // Floor (y in [-0.2, 0.0]).
    mesh.push_box(DVec3::new(-4.2, -0.2, -3.2), DVec3::new(0.20, 0.0, 3.2), wall_albedo, true);
    // Ceiling (y in [3.0, 3.2]).
    mesh.push_box(DVec3::new(-4.2, 3.0, -3.2), DVec3::new(0.20, 3.2, 3.2), wall_albedo, true);
    // North wall (z in [-3.2, -3.0]).
    mesh.push_box(DVec3::new(-4.2, -0.2, -3.2), DVec3::new(0.20, 3.2, -3.0), wall_albedo, true);
    // South wall (z in [3.0, 3.2]).
    mesh.push_box(DVec3::new(-4.2, -0.2, 3.0), DVec3::new(0.20, 3.2, 3.2), wall_albedo, true);

    // Sunlit outdoor ground outside the 20 cm wall (x in [0.20, 12.0]).
    mesh.push_quad(
        DVec3::new(0.20, 0.0, 12.0),
        DVec3::new(12.0, 0.0, 12.0),
        DVec3::new(12.0, 0.0, -12.0),
        DVec3::new(0.20, 0.0, -12.0),
        ground_albedo,
        true,
    );
    mesh
}

/// Builds an open-sided alcove with distinct floor/wall/ceiling albedos.
fn build_alcove_scene() -> SceneMesh {
    let mut mesh = SceneMesh::new();
    let warm_floor = DVec3::new(0.85, 0.35, 0.12);
    let stone_wall = DVec3::new(0.45, 0.50, 0.55);
    let ceiling = DVec3::new(0.70, 0.70, 0.65);

    // Floor (+Y)
    mesh.push_quad(
        DVec3::new(-2.0, 0.0, 2.0),
        DVec3::new(5.0, 0.0, 2.0),
        DVec3::new(5.0, 0.0, -2.0),
        DVec3::new(-2.0, 0.0, -2.0),
        warm_floor,
        true,
    );
    // Roof overhang (-Y)
    mesh.push_quad(
        DVec3::new(-2.0, 2.4, -2.0),
        DVec3::new(0.6, 2.4, -2.0),
        DVec3::new(0.6, 2.4, 2.0),
        DVec3::new(-2.0, 2.4, 2.0),
        ceiling,
        true,
    );
    // Back wall (+X)
    mesh.push_quad(
        DVec3::new(-2.0, 0.0, -2.0),
        DVec3::new(-2.0, 0.0, 2.0),
        DVec3::new(-2.0, 2.4, 2.0),
        DVec3::new(-2.0, 2.4, -2.0),
        stone_wall,
        true,
    );
    // Side walls (+Z and -Z)
    mesh.push_quad(
        DVec3::new(-2.0, 0.0, -2.0),
        DVec3::new(-2.0, 2.4, -2.0),
        DVec3::new(0.6, 2.4, -2.0),
        DVec3::new(0.6, 0.0, -2.0),
        stone_wall,
        true,
    );
    mesh.push_quad(
        DVec3::new(-2.0, 0.0, 2.0),
        DVec3::new(0.6, 0.0, 2.0),
        DVec3::new(0.6, 2.4, 2.0),
        DVec3::new(-2.0, 2.4, 2.0),
        stone_wall,
        true,
    );
    mesh
}

fn transform_mesh(mesh: &SceneMesh, rotation: DQuat, translation: DVec3) -> SceneMesh {
    let mut out = SceneMesh::new();
    for tri in &mesh.triangles {
        out.push_triangle(TriSurface::new(
            rotation * tri.v0 + translation,
            rotation * tri.v1 + translation,
            rotation * tri.v2 + translation,
            tri.albedo,
            tri.double_sided,
        ));
    }
    out
}

// ------------------------------------------------------------------------------------------------
// 1. Claude's Break A: Volumetric probe bounce & furnace irradiance off by up to 64%
//    (3.29 where 2.0 is right, 0.66 where 1.0 is right).
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_probe_bounce_and_furnace_irradiance_exact() {
    let mesh = build_infinite_floor(DVec3::ONE);
    let bvh = Bvh::build(&mesh).unwrap();
    let cfg = BakeConfig { samples_per_probe: 256, bounce_sky_samples: 16, ..BakeConfig::default() };

    let probe = bake_probe(&bvh, DVec3::new(0.0, 1.0, 0.0), &cfg).unwrap();
    let grid = bake_probe_grid(&bvh, DVec3::new(-1.0, 1.0, -1.0), DVec3::new(2.0, 1.0, 2.0), [2, 2, 2], &cfg).unwrap();

    // Case 1: Overhead sun E_0 = 2.0 on albedo=1 infinite floor, zero sky.
    // Exact Lambertian outgoing radiance from floor: L = 2.0 / PI.
    // Exact bounced irradiance at probe:
    //   normal = -Y (facing floor): PI * L = 2.0
    //   normal = +X (sideways)    : (PI/2) * L = 1.0
    //   normal = +Y (away)        : 0.0
    let sun_only = LightEnvironment {
        sun_dir: DVec3::Y,
        sun_rgb: DVec3::splat(2.0),
        sky_sh: Sh9::ZERO,
        ground_rgb: DVec3::ZERO,
        local_lights: Vec::new(),
        bounce_gain: 1.0,
    };

    let lit_probe = relight_sample(&probe, &sun_only);
    let lit_grid = relight_grid(&grid, &sun_only);

    let e_down = lit_probe.evaluate_clamped(DVec3::NEG_Y);
    let e_side = lit_probe.evaluate_clamped(DVec3::X);
    let e_up = lit_probe.evaluate_clamped(DVec3::Y);

    assert!(
        (e_down - DVec3::splat(2.0)).length() < 0.05,
        "facing-floor bounce irradiance off (expected 2.0, got {e_down:?})"
    );
    assert!(
        (e_side - DVec3::splat(1.0)).length() < 0.05,
        "sideways-to-floor bounce irradiance off (expected 1.0, got {e_side:?})"
    );
    assert!(e_up.length() < 0.05, "up-facing normal should not receive floor bounce (expected 0.0, got {e_up:?})");

    // Same check via ProbeGrid trilinear query.
    let g_down = sample_probe_grid(&lit_grid, DVec3::new(0.0, 1.5, 0.0), DVec3::NEG_Y);
    let g_side = sample_probe_grid(&lit_grid, DVec3::new(0.0, 1.5, 0.0), DVec3::Z);
    assert!(
        (g_down - DVec3::splat(2.0)).length() < 0.05,
        "grid facing-floor irradiance off (expected 2.0, got {g_down:?})"
    );
    assert!(
        (g_side - DVec3::splat(1.0)).length() < 0.05,
        "grid sideways irradiance off (expected 1.0, got {g_side:?})"
    );

    // Case 2: White furnace test (uniform sky L = 1 over upper hemisphere + white albedo=1 floor).
    // Direct sky (y >= 0, L=1) + 1st-bounce floor (y < 0, L=(1/PI)*PI = 1) = uniform L=1 over S^2,
    // so total irradiance E(n) MUST equal PI for EVERY normal n!
    let furnace_env = LightEnvironment {
        sun_dir: DVec3::Y,
        sun_rgb: DVec3::ZERO,
        sky_sh: Sh9::project_hemisphere_sky(DVec3::ONE, DVec3::ONE, DVec3::ONE),
        ground_rgb: DVec3::ONE,
        local_lights: Vec::new(),
        bounce_gain: 1.0,
    };
    let lit_furnace = relight_sample(&probe, &furnace_env);
    for n in [DVec3::Y, DVec3::NEG_Y, DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::new(0.3, -0.7, 0.6).normalize()] {
        let e = lit_furnace.evaluate_clamped(n);
        let expected = DVec3::splat(PI);
        assert!(
            (e - expected).length() < 0.08,
            "white furnace failed for normal {n:?}: expected PI ({PI:.4}), got {e:?}"
        );
    }

    // Case 3: Open-space uniform L=2 radiance (full sphere -> 2*PI everywhere; upper hemisphere -> 2*PI / PI / 0).
    let far_probe = bake_probe(&bvh, DVec3::new(0.0, 50_000.0, 0.0), &cfg).unwrap();
    let full_l2 = LightEnvironment {
        sun_dir: DVec3::Y,
        sun_rgb: DVec3::ZERO,
        sky_sh: Sh9::project_hemisphere_sky(DVec3::splat(2.0), DVec3::splat(2.0), DVec3::splat(2.0)),
        ground_rgb: DVec3::splat(2.0),
        local_lights: Vec::new(),
        bounce_gain: 1.0,
    };
    let lit_full = relight_sample(&far_probe, &full_l2);
    for n in [DVec3::Y, DVec3::NEG_Y, DVec3::X, DVec3::new(-0.5, 0.4, 0.75).normalize()] {
        let e = lit_full.evaluate_clamped(n);
        assert!(
            (e - DVec3::splat(2.0 * PI)).length() < 0.05,
            "open-space L=2 full-sphere irradiance mismatch at {n:?}: expected {}, got {e:?}",
            2.0 * PI
        );
    }

    let upper_l2 = LightEnvironment {
        sun_dir: DVec3::Y,
        sun_rgb: DVec3::ZERO,
        sky_sh: Sh9::project_hemisphere_sky(DVec3::splat(2.0), DVec3::splat(2.0), DVec3::ZERO),
        ground_rgb: DVec3::ZERO,
        local_lights: Vec::new(),
        bounce_gain: 1.0,
    };
    let lit_upper = relight_sample(&far_probe, &upper_l2);
    assert!((lit_upper.evaluate_clamped(DVec3::Y) - DVec3::splat(2.0 * PI)).length() < 0.05);
    assert!((lit_upper.evaluate_clamped(DVec3::X) - DVec3::splat(PI)).length() < 0.05);
    assert!(lit_upper.evaluate_clamped(DVec3::NEG_Y).length() < 0.05);
}

// ------------------------------------------------------------------------------------------------
// 2. Claude's Break B: Light leaks through a thin 20 cm solid opaque wall!
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_no_light_leak_through_20cm_wall() {
    let mesh = build_dark_room_with_20cm_wall();
    let bvh = Bvh::build(&mesh).unwrap();
    let cfg = BakeConfig { samples_per_probe: 256, bounce_sky_samples: 16, ..BakeConfig::default() };

    // Probe grid straddles the 20 cm wall at x in [0.0, 0.20]:
    // X probe planes sit at x = -1.5, -0.5 (inside dark room), +0.5, +1.5 (bright outdoors).
    let grid = bake_probe_grid(&bvh, DVec3::new(-1.5, 0.5, -1.5), DVec3::new(3.0, 2.0, 3.0), [4, 3, 3], &cfg).unwrap();

    let bright_day = LightEnvironment::from_sky_and_sun(
        DVec3::new(0.55, 0.80, 0.20).normalize(),
        DVec3::splat(5.0),
        DVec3::new(0.6, 0.8, 1.2),
        DVec3::new(0.9, 0.95, 1.0),
        DVec3::splat(0.3),
    );
    let lit = relight_grid(&grid, &bright_day);

    // Sanity: outdoor probes are bright and indoor probes are completely dark.
    let outdoor_probe = lit.probe_at(2, 1, 1).evaluate_clamped(DVec3::Y);
    let indoor_probe = lit.probe_at(1, 1, 1).evaluate_clamped(DVec3::Y);
    assert!(outdoor_probe.x > 1.5, "expected bright outdoor probe, got {outdoor_probe:?}");
    assert!(indoor_probe.length() < 1e-6, "expected sealed indoor probe to be dark, got {indoor_probe:?}");

    // 1. Interior wall face (normal -X, facing away from wall into dark room) 2 cm inside wall.
    let dark_wall_face = sample_probe_grid(&lit, DVec3::new(-0.02, 1.5, 0.0), DVec3::NEG_X);
    assert!(
        dark_wall_face.length() < 0.01,
        "light leaked through 20 cm wall onto interior wall face: {dark_wall_face:?}"
    );

    // 2. Interior point near wall with UP normal (+Y, e.g. floor/tabletop inside dark room).
    let dark_floor_up = sample_probe_grid(&lit, DVec3::new(-0.05, 1.5, 0.0), DVec3::Y);
    assert!(
        dark_floor_up.length() < 0.01,
        "light leaked through 20 cm wall onto interior +Y surface: {dark_floor_up:?}"
    );

    // 3. Interior point near wall with +X normal (object inside dark room facing the dark wall).
    let dark_facing_wall = sample_probe_grid(&lit, DVec3::new(-0.05, 1.5, 0.0), DVec3::X);
    assert!(
        dark_facing_wall.length() < 0.01,
        "light leaked through 20 cm wall onto interior +X surface: {dark_facing_wall:?}"
    );

    // 4. Exterior side of the 20 cm wall must still be brightly lit!
    let bright_exterior = sample_probe_grid(&lit, DVec3::new(0.25, 1.5, 0.0), DVec3::X);
    assert!(bright_exterior.x > 1.0, "exterior side of 20 cm wall lost lighting after leak fix: {bright_exterior:?}");

    // 5. Asymmetric grid placement: wall at x in [0.0, 0.20] while cell spans x in [-0.7, +0.3],
    //    so query at x = -0.05 has tx = 0.65 (closer to outdoor probe at +0.3 than indoor probe at -0.7),
    //    yet is STILL inside the sealed dark room!
    let asym_grid =
        bake_probe_grid(&bvh, DVec3::new(-0.7, 0.5, -1.5), DVec3::new(2.0, 2.0, 3.0), [3, 3, 3], &cfg).unwrap();
    let asym_lit = relight_grid(&asym_grid, &bright_day);
    let asym_dark = sample_probe_grid(&asym_lit, DVec3::new(-0.05, 1.5, 0.0), DVec3::Y);
    assert!(
        asym_dark.length() < 0.01,
        "light leaked through asymmetrically placed 20 cm wall (tx=0.65): {asym_dark:?}"
    );
}

// ------------------------------------------------------------------------------------------------
// 3. Odd 3D rotation invariance: rotate scene + sun + sky + probes by 137.3 deg around arbitrary axis.
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_rotation_invariance_137_3_deg_arbitrary_axis() {
    let base_mesh = build_alcove_scene();
    let base_bvh = Bvh::build(&base_mesh).unwrap();
    let cfg = BakeConfig { samples_per_probe: 256, bounce_sky_samples: 16, ..BakeConfig::default() };

    let axis = DVec3::new(0.73, 0.29, -0.62).normalize();
    let angle = 137.3_f64.to_radians();
    let q = DQuat::from_axis_angle(axis, angle);

    let rot_mesh = transform_mesh(&base_mesh, q, DVec3::ZERO);
    let rot_bvh = Bvh::build(&rot_mesh).unwrap();

    let base_pos = DVec3::new(-0.8, 1.4, 0.15);
    let rot_pos = q * base_pos;

    let base_sun_dir = DVec3::new(0.55, 0.80, 0.22).normalize();
    let rot_sun_dir = q * base_sun_dir;
    // Confirm this rotation actually tilts the sun below the world Y=0 plane!
    assert!(rot_sun_dir.y < 0.0, "test setup sanity: expected rotated sun_dir.y < 0, got {}", rot_sun_dir.y);

    let base_sky = Sh9::project_hemisphere_sky(
        DVec3::new(0.20, 0.40, 0.85),
        DVec3::new(0.55, 0.65, 0.80),
        DVec3::new(0.10, 0.12, 0.15),
    );
    let base_env = LightEnvironment {
        sun_dir: base_sun_dir,
        sun_rgb: DVec3::new(4.0, 3.6, 3.0),
        sky_sh: base_sky,
        ground_rgb: DVec3::new(0.10, 0.12, 0.15),
        local_lights: vec![PointLightSpec::new(DVec3::new(0.2, 1.2, -0.4), DVec3::new(6.0, 3.0, 1.0), 5.0)],
        bounce_gain: 1.0,
    };
    let rot_env = LightEnvironment {
        sun_dir: rot_sun_dir,
        sun_rgb: base_env.sun_rgb,
        sky_sh: base_sky.rotate(q),
        ground_rgb: base_env.ground_rgb,
        local_lights: vec![PointLightSpec::new(q * DVec3::new(0.2, 1.2, -0.4), DVec3::new(6.0, 3.0, 1.0), 5.0)],
        bounce_gain: 1.0,
    };

    let base_probe = bake_probe(&base_bvh, base_pos, &cfg).unwrap();
    let rot_probe = bake_probe(&rot_bvh, rot_pos, &cfg).unwrap();

    let base_bd = relight_sample_breakdown(&base_probe, &base_env);
    let rot_bd = relight_sample_breakdown(&rot_probe, &rot_env);

    // Sun bounce must survive arbitrary 3D rotation (not vanish when rot_sun_dir.y < 0!).
    let base_sun_b = base_bd.sun_bounce.evaluate_clamped(DVec3::NEG_Y);
    let rot_sun_b = rot_bd.sun_bounce.evaluate_clamped(q * DVec3::NEG_Y);
    assert!(base_sun_b.x > 0.3, "base alcove probe should have strong warm sun bounce, got {base_sun_b:?}");
    let sun_rel_err = (base_sun_b - rot_sun_b).length() / base_sun_b.length().max(1e-6);
    assert!(
        sun_rel_err < 0.12,
        "137.3 deg rotation broke sun bounce: base={base_sun_b:?}, rotated={rot_sun_b:?}, rel_err={sun_rel_err:.3}"
    );

    // Total irradiance across multiple rotated query normals must agree closely.
    let base_total = base_bd.total();
    let rot_total = rot_bd.total();
    for n in [DVec3::NEG_Y, DVec3::Y, DVec3::X, DVec3::NEG_X, DVec3::Z] {
        let e_base = base_total.evaluate_clamped(n);
        let e_rot = rot_total.evaluate_clamped(q * n);
        let denom = e_base.length().max(0.25);
        let rel_err = (e_base - e_rot).length() / denom;
        assert!(
            rel_err < 0.12,
            "137.3 deg rotation broke total irradiance at n={n:?}: base={e_base:?}, rot={e_rot:?}, rel_err={rel_err:.3}"
        );
    }

    // Surface sample rotation invariance as well.
    let surf_pos = DVec3::new(-0.8, 2.38, 0.0);
    let base_surf = bake_sample(&base_bvh, surf_pos, DVec3::NEG_Y, &cfg).unwrap();
    let rot_surf = bake_sample(&rot_bvh, q * surf_pos, q * DVec3::NEG_Y, &cfg).unwrap();
    let es_base = relight_sample(&base_surf, &base_env).evaluate_clamped(DVec3::NEG_Y);
    let es_rot = relight_sample(&rot_surf, &rot_env).evaluate_clamped(q * DVec3::NEG_Y);
    let surf_rel_err = (es_base - es_rot).length() / es_base.length().max(0.25);
    assert!(
        surf_rel_err < 0.12,
        "137.3 deg rotation broke surface sample irradiance: base={es_base:?}, rot={es_rot:?}, rel_err={surf_rel_err:.3}"
    );
}

// ------------------------------------------------------------------------------------------------
// 4. Translation invariance at 100 km away (100_000.0 m).
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_translation_invariance_100km_away() {
    let offset = DVec3::new(100_000.0, -40_000.0, 100_000.0);
    let base_mesh = build_alcove_scene();
    let far_mesh = transform_mesh(&base_mesh, DQuat::IDENTITY, offset);

    let base_bvh = Bvh::build(&base_mesh).unwrap();
    let far_bvh = Bvh::build(&far_mesh).unwrap();
    let cfg = BakeConfig { samples_per_probe: 128, bounce_sky_samples: 12, ..BakeConfig::default() };

    let origin = DVec3::new(-1.5, 0.4, -1.5);
    let extent = DVec3::new(4.0, 1.6, 3.0);
    let dims = [3, 2, 3];

    let base_grid = bake_probe_grid(&base_bvh, origin, extent, dims, &cfg).unwrap();
    let far_grid = bake_probe_grid(&far_bvh, origin + offset, extent, dims, &cfg).unwrap();

    let mut base_env = LightEnvironment::default();
    base_env.local_lights.push(PointLightSpec::new(DVec3::new(-0.4, 1.2, 0.2), DVec3::new(8.0, 4.0, 1.5), 6.0));
    let mut far_env = base_env.clone();
    far_env.local_lights[0].position += offset;

    let base_lit = relight_grid(&base_grid, &base_env);
    let far_lit = relight_grid(&far_grid, &far_env);

    let test_points = [
        (DVec3::new(-0.8, 1.2, 0.0), DVec3::NEG_Y),
        (DVec3::new(0.2, 0.8, 0.4), DVec3::Y),
        (DVec3::new(1.5, 1.6, -0.5), DVec3::X),
    ];
    for (p, n) in test_points {
        let e0 = sample_probe_grid(&base_lit, p, n);
        let e1 = sample_probe_grid(&far_lit, p + offset, n);
        assert!((e0 - e1).length() < 1e-4, "100 km translation drift at {p:?}, {n:?}: origin={e0:?}, far={e1:?}");
    }

    // Surface sample at 100 km must match origin as well.
    let s0 = bake_sample(&base_bvh, DVec3::new(-0.8, 2.38, 0.0), DVec3::NEG_Y, &cfg).unwrap();
    let s1 = bake_sample(&far_bvh, DVec3::new(-0.8, 2.38, 0.0) + offset, DVec3::NEG_Y, &cfg).unwrap();
    let es0 = relight_sample(&s0, &base_env).evaluate_clamped(DVec3::NEG_Y);
    let es1 = relight_sample(&s1, &far_env).evaluate_clamped(DVec3::NEG_Y);
    assert!((es0 - es1).length() < 1e-4, "100 km surface sample drift: {es0:?} vs {es1:?}");
}

// ------------------------------------------------------------------------------------------------
// 5. Grazing-angle thin triangles, degenerate zero-area triangles, and energy conservation.
// ------------------------------------------------------------------------------------------------
#[test]
fn hostile_grazing_thin_triangles_and_degenerate_rejection() {
    // A. Degenerate zero-area triangles must be rejected cleanly.
    let mut identical_verts = SceneMesh::new();
    identical_verts.push_triangle(TriSurface::new(
        DVec3::ONE,
        DVec3::ONE,
        DVec3::new(2.0, 1.0, 1.0),
        DVec3::splat(0.5),
        true,
    ));
    assert!(matches!(Bvh::build(&identical_verts), Err(IrradianceError::InvalidTriangle { index: 0, .. })));

    let mut collinear = SceneMesh::new();
    collinear.push_triangle(TriSurface::new(
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(3.0, 4.0, 5.0),
        DVec3::new(6.0, 8.0, 10.0),
        DVec3::splat(0.5),
        true,
    ));
    assert!(matches!(Bvh::build(&collinear), Err(IrradianceError::InvalidTriangle { index: 0, .. })));

    // B. Valid thin sliver triangle (1 cm wide x 1 cm long, area = 0.5e-4 m^2, |cross| = 1e-4)
    //    hit at a steep grazing angle (cos(theta) = 1e-9, so |det| = 1e-13 < old 1e-12 DET_EPSILON!).
    let mut thin_mesh = SceneMesh::new();
    thin_mesh.push_triangle(TriSurface::new(
        DVec3::new(-0.005, 0.0, -0.005),
        DVec3::new(0.005, 0.0, -0.005),
        DVec3::new(0.0, 0.0, 0.005),
        DVec3::splat(0.7),
        true,
    ));
    let bvh = Bvh::build(&thin_mesh).unwrap();

    // Ray aimed straight at centroid (0, 0, -0.001666...) from elevation 1e-9 above the plane,
    // distance 1.0 m along -X so ray hits the triangle at grazing cos(theta) = 1e-9.
    let target = DVec3::new(0.0, 0.0, 0.0);
    let ray_dir = DVec3::new(1.0, -1e-9, 0.0).normalize();
    let ray_origin = target - ray_dir * 1.0;

    let hit = bvh.intersect(ray_origin, ray_dir, 0.0, 10.0);
    assert!(hit.is_some(), "BVH missed valid thin triangle at grazing angle cos(theta)=1e-9");
    let hit = hit.unwrap();
    assert!((hit.t - 1.0).abs() < 1e-6, "grazing thin triangle hit distance wrong: {}", hit.t);
}

#[test]
fn hostile_energy_conservation_albedo_le_1() {
    let mesh = build_infinite_floor(DVec3::new(1.0, 0.8, 0.5));
    let bvh = Bvh::build(&mesh).unwrap();
    let cfg = BakeConfig { samples_per_probe: 256, bounce_sky_samples: 16, ..BakeConfig::default() };

    let probe = bake_probe(&bvh, DVec3::new(0.0, 1.0, 0.0), &cfg).unwrap();

    // 1. Direct sun E_0 = 3.0 on floor with albedo = (1.0, 0.8, 0.5):
    //    Bounce irradiance for ANY normal on S^2 must NEVER exceed albedo * E_0!
    let sun_env = LightEnvironment {
        sun_dir: DVec3::Y,
        sun_rgb: DVec3::splat(3.0),
        sky_sh: Sh9::ZERO,
        ground_rgb: DVec3::ZERO,
        local_lights: Vec::new(),
        bounce_gain: 1.0,
    };
    let lit = relight_sample(&probe, &sun_env);
    let max_allowed = DVec3::new(1.0, 0.8, 0.5) * 3.0;
    for i in 0..64 {
        let y = 1.0 - 2.0 * (i as f64 + 0.5) / 64.0;
        let r = libm::sqrt((1.0 - y * y).max(0.0));
        let phi = 2.0 * PI * ((i as f64 * 0.618_033_988_749_894_9) % 1.0);
        let n = DVec3::new(r * libm::cos(phi), y, r * libm::sin(phi));
        let e = lit.evaluate_clamped(n);
        assert!(e.is_finite() && e.x >= 0.0 && e.y >= 0.0 && e.z >= 0.0);
        assert!(
            e.x <= max_allowed.x + 0.05 && e.y <= max_allowed.y + 0.05 && e.z <= max_allowed.z + 0.05,
            "energy conservation violated at {n:?}: bounce {e:?} exceeded incident albedo*E_0 {max_allowed:?}"
        );
    }

    // 2. Uniform sky L = 1 on albedo <= 1 floor: total irradiance (direct + bounce) must NEVER exceed PI.
    let sky_env = LightEnvironment {
        sun_dir: DVec3::Y,
        sun_rgb: DVec3::ZERO,
        sky_sh: Sh9::project_hemisphere_sky(DVec3::ONE, DVec3::ONE, DVec3::ONE),
        ground_rgb: DVec3::ONE,
        local_lights: Vec::new(),
        bounce_gain: 1.0,
    };
    let lit_sky = relight_sample(&probe, &sky_env);
    for n in [DVec3::Y, DVec3::NEG_Y, DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z] {
        let e = lit_sky.evaluate_clamped(n);
        assert!(
            e.x <= PI + 0.05 && e.y <= PI + 0.05 && e.z <= PI + 0.05,
            "sky+bounce exceeded passive white-furnace bound PI at {n:?}: {e:?}"
        );
    }

    // 3. Zero-albedo black floor produces strictly zero bounce.
    let black_mesh = build_infinite_floor(DVec3::ZERO);
    let black_bvh = Bvh::build(&black_mesh).unwrap();
    let black_probe = bake_probe(&black_bvh, DVec3::new(0.0, 1.0, 0.0), &cfg).unwrap();
    let black_lit = relight_sample(&black_probe, &sun_env);
    assert!(black_lit.evaluate_clamped(DVec3::NEG_Y).length() < 1e-12);
}
