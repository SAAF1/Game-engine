//! `eng-irradiance` — Pure-Rust, Bevy-free, bit-exact deterministic Order-2 Spherical Harmonics
//! irradiance, CPU sky-visibility + 1st-bounce transfer baker, and microsecond live relighting.
//!
//! # Purpose
//! Provides bounced diffuse lighting and directional ambient occlusion without hardware or runtime
//! ray tracing:
//! 1. **Precompute** sky visibility, bent normals (Landis 2002), SH visibility masks, and compact
//!    6-lobe diffuse bounce transfer on arbitrary static scene geometry via a deterministic CPU BVH.
//! 2. **Relight live** in microseconds per frame from dynamic sun direction/color, analytical sky
//!    radiance SH, and local point lights (lanterns, torches, interior lamps).
//!
//! # Units & Coordinate System
//! - SI units throughout: metres (`m`), steradians (`sr`), radiance `W / (m^2 sr)`, irradiance
//!   `W / m^2`, diffuse albedo dimensionless in `[0, 1]`.
//! - Right-handed Y-up coordinate system: `+Y` zenith, `-Z` north, `+X` east.
//! - All transcendental operations route through `libm` for bit-exact cross-platform determinism.

pub mod bake;
pub mod bvh;
pub mod error;
mod math;
pub mod relight;
pub mod sh;

pub use bake::{
    BakeConfig, BakedSample, BounceLobe, BounceTransfer, ProbeGrid, bake_probe, bake_probe_grid, bake_sample,
};
pub use bvh::{Aabb, Bvh, RayHit, SceneMesh, TriSurface};
pub use error::IrradianceError;
pub use relight::{
    LightEnvironment, LitProbeGrid, PointLightSpec, RelightBreakdown, relight_grid, relight_grid_into, relight_sample,
    relight_sample_breakdown, sample_probe_grid,
};
pub use sh::{COSINE_L0, COSINE_L1, COSINE_L2, SH9_COUNT, Sh9, ShBasis, eval_sh9, project_scalar_product};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DQuat, DVec3};
    use std::f64::consts::PI;

    /// Deterministic xorshift64* PRNG for repeatable ray/direction generation in tests.
    struct Rng64(u64);

    impl Rng64 {
        fn new(seed: u64) -> Self {
            Self(seed)
        }

        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn next_f64(&mut self) -> f64 {
            // Uniform in [0, 1)
            ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
        }

        fn next_unit_dir(&mut self) -> DVec3 {
            let y = 2.0 * self.next_f64() - 1.0;
            let phi = 2.0 * PI * self.next_f64();
            let r = libm::sqrt((1.0 - y * y).max(0.0));
            DVec3::new(r * libm::cos(phi), y, r * libm::sin(phi))
        }
    }

    /// Builds a closed 6-wall inward-facing box room `[min, max]`.
    fn build_closed_room(min: DVec3, max: DVec3, albedo: DVec3) -> SceneMesh {
        let mut mesh = SceneMesh::new();
        mesh.push_box(min, max, albedo, true);
        mesh
    }

    /// Builds an open-sided Cornell-style architectural alcove:
    /// - Warm terracotta floor at `y = 0`, extending outside the overhang (`x in [-2, 4]`, `z in [-2, 2]`)
    /// - Roof overhang covering `x in [-2, 0.5]` at `y = 2.2`
    /// - Back wall at `x = -2` (`y in [0, 2.2]`)
    /// - Side walls at `z = -2` and `z = +2` under the overhang (`x in [-2, 0.5]`)
    /// - Open on `+X` so sunlight from `+X/+Y` illuminates the warm floor and bounces onto the shaded ceiling.
    fn build_architectural_alcove() -> SceneMesh {
        let mut mesh = SceneMesh::new();
        let warm_floor = DVec3::new(0.85, 0.35, 0.12);
        let neutral_wall = DVec3::new(0.55, 0.55, 0.55);
        let ceiling_albedo = DVec3::new(0.75, 0.75, 0.75);

        // Floor (normal +Y)
        mesh.push_quad(
            DVec3::new(-2.0, 0.0, 2.0),
            DVec3::new(4.0, 0.0, 2.0),
            DVec3::new(4.0, 0.0, -2.0),
            DVec3::new(-2.0, 0.0, -2.0),
            warm_floor,
            true,
        );
        // Roof overhang (normal -Y on underside)
        mesh.push_quad(
            DVec3::new(-2.0, 2.2, -2.0),
            DVec3::new(0.5, 2.2, -2.0),
            DVec3::new(0.5, 2.2, 2.0),
            DVec3::new(-2.0, 2.2, 2.0),
            ceiling_albedo,
            true,
        );
        // Back wall at x = -2 (facing +X)
        mesh.push_quad(
            DVec3::new(-2.0, 0.0, -2.0),
            DVec3::new(-2.0, 0.0, 2.0),
            DVec3::new(-2.0, 2.2, 2.0),
            DVec3::new(-2.0, 2.2, -2.0),
            neutral_wall,
            true,
        );
        // Side wall at z = -2 (facing +Z)
        mesh.push_quad(
            DVec3::new(-2.0, 0.0, -2.0),
            DVec3::new(-2.0, 2.2, -2.0),
            DVec3::new(0.5, 2.2, -2.0),
            DVec3::new(0.5, 0.0, -2.0),
            neutral_wall,
            true,
        );
        // Side wall at z = +2 (facing -Z)
        mesh.push_quad(
            DVec3::new(-2.0, 0.0, 2.0),
            DVec3::new(0.5, 0.0, 2.0),
            DVec3::new(0.5, 2.2, 2.0),
            DVec3::new(-2.0, 2.2, 2.0),
            neutral_wall,
            true,
        );
        mesh
    }

    // 1. Exact SH9 orthonormality test via spherical numerical quadrature.
    #[test]
    fn sh9_orthonormality_quadrature() {
        // Uniform midpoint quadrature in (cos_theta = y in [-1, 1], phi in [0, 2*PI]).
        // Solid angle element d_omega = dy * d_phi is constant for every cell!
        let ny = 128usize;
        let nphi = 256usize;
        let d_omega = (2.0 / (ny as f64)) * (2.0 * PI / (nphi as f64));

        let mut gram = [[0.0; SH9_COUNT]; SH9_COUNT];
        for iy in 0..ny {
            let y = -1.0 + 2.0 * (iy as f64 + 0.5) / (ny as f64);
            let r = libm::sqrt((1.0 - y * y).max(0.0));
            for ip in 0..nphi {
                let phi = 2.0 * PI * (ip as f64 + 0.5) / (nphi as f64);
                let dir = DVec3::new(r * libm::cos(phi), y, r * libm::sin(phi));
                let b = eval_sh9(dir);
                for i in 0..SH9_COUNT {
                    for j in 0..SH9_COUNT {
                        gram[i][j] += b[i] * b[j] * d_omega;
                    }
                }
            }
        }

        for (i, row) in gram.iter().enumerate() {
            for (j, &val) in row.iter().enumerate() {
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (val - expected).abs();
                assert!(
                    err < 1e-3,
                    "SH9 Gram matrix mismatch at ({i}, {j}): got {val}, expected {expected}, err {err}"
                );
            }
        }
    }

    // 2. Exact Ramamoorthi-Hanrahan irradiance theorem: uniform unit radiance sky yields E(n) = pi.
    #[test]
    fn ramamoorthi_uniform_sky_irradiance_is_pi() {
        let uniform = Sh9::project_hemisphere_sky(DVec3::ONE, DVec3::ONE, DVec3::ONE);
        let test_normals =
            [DVec3::Y, DVec3::NEG_Y, DVec3::X, DVec3::NEG_Z, DVec3::new(0.3, 0.7, -0.5), DVec3::new(-0.8, -0.2, 0.4)];

        for n in test_normals {
            let rad = uniform.evaluate(n);
            assert!((rad - DVec3::ONE).length() < 1e-12, "uniform radiance failed at {n:?}: {rad:?}");

            let irr = uniform.evaluate_irradiance(n);
            let expected = DVec3::splat(PI);
            assert!((irr - expected).length() < 1e-12, "uniform irradiance failed at {n:?}: {irr:?}");
        }

        // Upper-hemisphere-only uniform sky (ground = 0) gives exact E(+Y) = PI and E(-Y) = 0.
        let upper_only = Sh9::project_hemisphere_sky(DVec3::ONE, DVec3::ONE, DVec3::ZERO);
        assert!((upper_only.evaluate_irradiance(DVec3::Y) - DVec3::splat(PI)).length() < 1e-12);
        assert!(upper_only.evaluate_irradiance(DVec3::NEG_Y).length() < 1e-12);
    }

    // 3. Exact Ramamoorthi-Hanrahan directional light cosine convolution.
    #[test]
    fn ramamoorthi_directional_light_cosine_falloff() {
        let e0 = DVec3::new(2.0, 1.5, 0.8);
        let dir_rad = Sh9::project_directional(DVec3::Y, e0);
        let dir_irr = dir_rad.convolve_cosine();

        // Exact Order-2 clamped cosine response H_2(mu) = 1/4 + (1/2)*mu + (5/32)*(3*mu^2 - 1).
        for step in 0..=20 {
            let mu = -1.0 + 2.0 * (step as f64) / 20.0;
            let sin_t = libm::sqrt((1.0 - mu * mu).max(0.0));
            let n = DVec3::new(sin_t, mu, 0.0);
            let got = dir_irr.evaluate(n);
            let h2 = 0.25 + 0.5 * mu + (5.0 / 32.0) * (3.0 * mu * mu - 1.0);
            let expected = e0 * h2;
            assert!(
                (got - expected).length() < 1e-12,
                "directional SH cosine response mismatch at mu={mu}: got {got:?}, expected {expected:?}"
            );
        }

        // Energy conservation: integral of irradiance over sphere equals PI * E_0.
        // Integral of SH function over sphere is 4*PI * c_0 * K0 = 2*sqrt(PI) * c_0.
        let total_integral = dir_irr.coeffs[0] * (4.0 * PI * crate::sh::K0);
        assert!((total_integral - e0 * PI).length() < 1e-12);
    }

    // 4. Exact SH9 rotation invariance under arbitrary 3D quaternions and Y-axis rotations.
    #[test]
    fn sh9_rotation_invariance_arbitrary_quaternions() {
        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        let mut rng = Rng64::new(0xA1B2_C3D4_E5F6_0718);
        for c in &mut coeffs {
            *c = DVec3::new(2.0 * rng.next_f64() - 1.0, 2.0 * rng.next_f64() - 1.0, 2.0 * rng.next_f64() - 1.0);
        }
        let sh = Sh9::from_coeffs(coeffs);

        let quats = [
            DQuat::from_rotation_y(1.234_567),
            DQuat::from_rotation_x(-0.876_543),
            DQuat::from_rotation_z(2.345_678),
            DQuat::from_axis_angle(DVec3::new(1.0, 2.0, -3.0).normalize(), 1.912_345),
            DQuat::from_axis_angle(DVec3::new(-4.0, 0.5, 1.5).normalize(), 2.456_789),
        ];

        for q in quats {
            let rotated = sh.rotate(q);
            for _ in 0..32 {
                let n = rng.next_unit_dir();
                let orig_val = sh.evaluate(n);
                let rot_val = rotated.evaluate(q * n);
                let err = (orig_val - rot_val).length();
                assert!(err < 1e-12, "SH9 rotation error {err} exceeded 1e-12 for q={q:?}, n={n:?}");
            }
        }

        // Verify `rotate_y` matches `rotate(DQuat::from_rotation_y(theta))`.
        let theta = 0.789_123;
        let ry_direct = sh.rotate_y(theta);
        let ry_quat = sh.rotate(DQuat::from_rotation_y(theta));
        for i in 0..SH9_COUNT {
            assert!((ry_direct.coeffs[i] - ry_quat.coeffs[i]).length() < 1e-12);
        }
    }

    // 5. Exact SH9 triple-product tensor matches numerical quadrature.
    #[test]
    fn sh9_triple_product_matches_quadrature() {
        let mut rng = Rng64::new(0x55AA_1234_9876_FEDC);
        let mut a = [0.0; SH9_COUNT];
        let mut b = [0.0; SH9_COUNT];
        for i in 0..SH9_COUNT {
            a[i] = 2.0 * rng.next_f64() - 1.0;
            b[i] = 2.0 * rng.next_f64() - 1.0;
        }

        let analytic = project_scalar_product(&a, &b);

        let ny = 128usize;
        let nphi = 256usize;
        let d_omega = (2.0 / (ny as f64)) * (2.0 * PI / (nphi as f64));
        let mut numeric = [0.0; SH9_COUNT];
        for iy in 0..ny {
            let y = -1.0 + 2.0 * (iy as f64 + 0.5) / (ny as f64);
            let r = libm::sqrt((1.0 - y * y).max(0.0));
            for ip in 0..nphi {
                let phi = 2.0 * PI * (ip as f64 + 0.5) / (nphi as f64);
                let basis = eval_sh9(DVec3::new(r * libm::cos(phi), y, r * libm::sin(phi)));
                let mut va = 0.0;
                let mut vb = 0.0;
                for i in 0..SH9_COUNT {
                    va += a[i] * basis[i];
                    vb += b[i] * basis[i];
                }
                let prod = va * vb * d_omega;
                for k in 0..SH9_COUNT {
                    numeric[k] += prod * basis[k];
                }
            }
        }

        for k in 0..SH9_COUNT {
            let err = (analytic[k] - numeric[k]).abs();
            assert!(
                err < 1e-3,
                "SH triple product mismatch at index {k}: analytic={}, numeric={}, err={err}",
                analytic[k],
                numeric[k]
            );
        }

        // Multiplying by constant 1 (V_0 = 2*sqrt(PI)) must be the exact identity.
        let mut ones = [0.0; SH9_COUNT];
        ones[0] = 4.0 * PI * crate::sh::K0;
        let id = project_scalar_product(&a, &ones);
        for k in 0..SH9_COUNT {
            assert!((id[k] - a[k]).abs() < 1e-13);
        }
    }

    // 6. Deringing eliminates negative lobes while preserving DC (L0) energy.
    #[test]
    fn sh9_deringing_eliminates_negative_lobes_preserving_dc() {
        let sharp = Sh9::project_directional(DVec3::Y, DVec3::new(4.0, 2.0, 1.0)).convolve_cosine();
        // Known Gibbs ringing: negative lobe near mu = -0.5.
        let min_before = sharp.min_channel_on_sphere();
        assert!(min_before.x < -0.05, "expected negative ringing before deringing, got {min_before:?}");

        let deringed = sharp.dering_non_negative();
        let min_after = deringed.min_channel_on_sphere();
        assert!(min_after.x >= -1e-4 && min_after.y >= -1e-4 && min_after.z >= -1e-4, "still negative: {min_after:?}");
        // L0 DC energy must be preserved exactly.
        assert!((deringed.coeffs[0] - sharp.coeffs[0]).length() < 1e-14);
    }

    // 7. BVH matches brute-force O(N) triangle scan identically across 1,000 deterministic rays.
    #[test]
    fn bvh_matches_brute_force_across_1000_rays() {
        let mut mesh = SceneMesh::new();
        let mut rng = Rng64::new(0xDEAD_BEEF_CAFE_BABE);

        // Build a rich scene with 20 boxes (240 triangles) and 40 random tilted triangles (mix of single/double sided).
        for b in 0..20 {
            let cx = (rng.next_f64() - 0.5) * 16.0;
            let cy = (rng.next_f64() - 0.5) * 10.0;
            let cz = (rng.next_f64() - 0.5) * 16.0;
            let half = DVec3::new(0.4 + rng.next_f64(), 0.4 + rng.next_f64(), 0.4 + rng.next_f64());
            let albedo = DVec3::new(rng.next_f64(), rng.next_f64(), rng.next_f64());
            mesh.push_box(DVec3::new(cx, cy, cz) - half, DVec3::new(cx, cy, cz) + half, albedo, b % 2 == 0);
        }
        for t in 0..40 {
            let p =
                DVec3::new((rng.next_f64() - 0.5) * 14.0, (rng.next_f64() - 0.5) * 8.0, (rng.next_f64() - 0.5) * 14.0);
            let e1 = rng.next_unit_dir() * (0.5 + rng.next_f64() * 2.0);
            let e2 = rng.next_unit_dir() * (0.5 + rng.next_f64() * 2.0);
            if e1.cross(e2).length() > 0.1 {
                mesh.push_triangle(TriSurface::new(p, p + e1, p + e2, DVec3::splat(0.5), t % 2 == 1));
            }
        }

        let bvh = Bvh::build(&mesh).expect("valid mesh builds BVH");
        assert_eq!(bvh.triangle_count(), mesh.triangles.len());

        let mut hit_count = 0usize;
        let mut miss_count = 0usize;
        for ray_idx in 0..1000 {
            let origin =
                DVec3::new((rng.next_f64() - 0.5) * 24.0, (rng.next_f64() - 0.5) * 14.0, (rng.next_f64() - 0.5) * 24.0);
            let dir = rng.next_unit_dir();
            let bvh_hit = bvh.intersect(origin, dir, 1e-4, 100.0);
            let bf_hit = mesh.intersect_brute_force(origin, dir, 1e-4, 100.0);
            let any = bvh.any_hit(origin, dir, 1e-4, 100.0);

            assert_eq!(any, bvh_hit.is_some(), "any_hit disagreed with intersect at ray {ray_idx}");
            match (bvh_hit, bf_hit) {
                (None, None) => miss_count += 1,
                (Some(a), Some(b)) => {
                    hit_count += 1;
                    assert_eq!(a.triangle_index, b.triangle_index, "triangle mismatch at ray {ray_idx}");
                    assert!((a.t - b.t).abs() < 1e-12, "t mismatch at ray {ray_idx}: {} vs {}", a.t, b.t);
                    assert!((a.normal - b.normal).length() < 1e-12, "normal mismatch at ray {ray_idx}");
                    assert_eq!(a.albedo, b.albedo);
                }
                (a, b) => panic!("hit/miss mismatch at ray {ray_idx}: bvh={a:?}, brute_force={b:?}"),
            }
        }
        assert!(hit_count > 100 && miss_count > 100, "expected both hits ({hit_count}) and misses ({miss_count})");
    }

    // 8. Single-sided backface culling vs double-sided normal flipping.
    #[test]
    fn bvh_single_vs_double_sided_culling() {
        let mut single_mesh = SceneMesh::new();
        // CCW in XZ plane facing +Y.
        single_mesh.push_triangle(TriSurface::new(
            DVec3::new(-1.0, 0.0, 1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(0.0, 0.0, -1.0),
            DVec3::splat(0.6),
            false,
        ));
        let bvh_single = Bvh::build(&single_mesh).unwrap();

        // Ray coming down from +Y hits front face.
        let front = bvh_single.intersect(DVec3::new(0.0, 2.0, 0.0), DVec3::NEG_Y, 0.0, 10.0).unwrap();
        assert!((front.t - 2.0).abs() < 1e-12);
        assert!((front.normal - DVec3::Y).length() < 1e-12);
        // Ray coming up from -Y is culled.
        assert!(bvh_single.intersect(DVec3::new(0.0, -2.0, 0.0), DVec3::Y, 0.0, 10.0).is_none());

        // Double-sided hits from both sides with flipped normal on back side.
        let mut double_mesh = single_mesh;
        double_mesh.triangles[0].double_sided = true;
        let bvh_double = Bvh::build(&double_mesh).unwrap();
        let back = bvh_double.intersect(DVec3::new(0.0, -2.0, 0.0), DVec3::Y, 0.0, 10.0).unwrap();
        assert!((back.t - 2.0).abs() < 1e-12);
        assert!((back.normal - DVec3::NEG_Y).length() < 1e-12);
    }

    // 9. Open sky visibility == 1.0 and bent_normal == normal.
    #[test]
    fn open_sky_visibility_and_bent_normal() {
        // Place geometry strictly below y = -10 so a point at y = 0 with normal +Y sees 100% open sky.
        let mut mesh = SceneMesh::new();
        mesh.push_quad(
            DVec3::new(-1.0, -10.0, 1.0),
            DVec3::new(1.0, -10.0, 1.0),
            DVec3::new(1.0, -10.0, -1.0),
            DVec3::new(-1.0, -10.0, -1.0),
            DVec3::splat(0.5),
            true,
        );
        let bvh = Bvh::build(&mesh).unwrap();
        let cfg = BakeConfig { samples_per_probe: 128, bounce_sky_samples: 8, ..BakeConfig::default() };

        let normal = DVec3::new(0.2, 0.9, -0.3).normalize();
        let sample = bake_sample(&bvh, DVec3::new(0.0, 1.0, 0.0), normal, &cfg).unwrap();
        assert!((sample.sky_vis - 1.0).abs() < 1e-6, "expected sky_vis=1.0, got {}", sample.sky_vis);
        assert!(
            (sample.bent_normal - normal).length() < 1e-6,
            "expected bent_normal==normal, got {:?} vs {:?}",
            sample.bent_normal,
            normal
        );

        // Volumetric probe completely away from geometry relights under uniform L=1 sky to E(n)=PI.
        let probe = bake_probe(&bvh, DVec3::new(0.0, 50.0, 0.0), &cfg).unwrap();
        assert!((probe.sky_vis - 1.0).abs() < 1e-6);
        let env = LightEnvironment {
            sun_dir: DVec3::Y,
            sun_rgb: DVec3::ZERO,
            sky_sh: Sh9::project_hemisphere_sky(DVec3::ONE, DVec3::ONE, DVec3::ONE),
            ground_rgb: DVec3::ONE,
            local_lights: Vec::new(),
            bounce_gain: 1.0,
        };
        let lit = relight_sample(&probe, &env);
        assert!((lit.evaluate_clamped(DVec3::Y) - DVec3::splat(PI)).length() < 1e-6);
    }

    // 10. Completely enclosed room bakes sky_vis == 0.0 and zero sun bounce leak.
    #[test]
    fn closed_room_zero_sky_visibility_and_zero_sun_bounce() {
        let mesh = build_closed_room(DVec3::splat(-3.0), DVec3::splat(3.0), DVec3::splat(0.8));
        let bvh = Bvh::build(&mesh).unwrap();
        let cfg = BakeConfig { samples_per_probe: 128, bounce_sky_samples: 16, ..BakeConfig::default() };

        let surface = bake_sample(&bvh, DVec3::new(0.0, -2.9, 0.0), DVec3::Y, &cfg).unwrap();
        assert!(surface.sky_vis.abs() < 1e-6, "closed room surface sky_vis must be 0, got {}", surface.sky_vis);

        let probe = bake_probe(&bvh, DVec3::ZERO, &cfg).unwrap();
        assert!(probe.sky_vis.abs() < 1e-6, "closed room probe sky_vis must be 0, got {}", probe.sky_vis);

        // Bright noon sun & sky outside must NOT leak into a sealed room.
        let env = LightEnvironment::default();
        let lit_surface = relight_sample(&surface, &env);
        let lit_probe = relight_sample(&probe, &env);
        assert!(lit_surface.evaluate_clamped(DVec3::Y).length() < 1e-12);
        assert!(lit_probe.evaluate_clamped(DVec3::Y).length() < 1e-12);
        assert!(lit_probe.evaluate_clamped(DVec3::NEG_Y).length() < 1e-12);
    }

    // 11. Half-occluded vertical wall: sky_vis ~ 0.5 and bent normal tilts cleanly away from wall.
    #[test]
    fn half_occluded_overhang_visibility_and_bent_normal() {
        let mut mesh = SceneMesh::new();
        // Huge vertical wall at x = 0 extending upward to y = 50 and z in [-50, 50], blocking -X half of hemisphere.
        mesh.push_quad(
            DVec3::new(0.0, -1.0, -50.0),
            DVec3::new(0.0, -1.0, 50.0),
            DVec3::new(0.0, 50.0, 50.0),
            DVec3::new(0.0, 50.0, -50.0),
            DVec3::splat(0.5),
            true,
        );
        let bvh = Bvh::build(&mesh).unwrap();
        let cfg = BakeConfig { samples_per_probe: 256, bounce_sky_samples: 8, ..BakeConfig::default() };

        // Sample right beside the wall on the +X side facing straight up (+Y).
        let sample = bake_sample(&bvh, DVec3::new(0.01, 0.0, 0.0), DVec3::Y, &cfg).unwrap();
        assert!((sample.sky_vis - 0.5).abs() < 0.05, "expected half-occluded sky_vis ~ 0.5, got {}", sample.sky_vis);
        assert!(
            sample.bent_normal.x > 0.35 && sample.bent_normal.y > 0.5,
            "expected bent_normal to tilt away from wall toward +X/+Y, got {:?}",
            sample.bent_normal
        );
    }

    // 12. Cornell-style alcove: sunlit warm floor bounces warm color onto shaded ceiling; zero when sun off/behind.
    #[test]
    fn alcove_live_sunlit_warm_bounce_and_zero_when_sun_off_or_behind() {
        let mesh = build_architectural_alcove();
        let bvh = Bvh::build(&mesh).unwrap();
        let cfg = BakeConfig { samples_per_probe: 256, bounce_sky_samples: 16, ..BakeConfig::default() };

        // Shaded ceiling underside facing -Y (looking straight down at the warm terracotta floor).
        let ceiling_sample = bake_sample(&bvh, DVec3::new(-0.8, 2.18, 0.0), DVec3::NEG_Y, &cfg).unwrap();
        // Volumetric probe tucked under the shaded roof overhang.
        let shaded_probe = bake_probe(&bvh, DVec3::new(-0.8, 1.5, 0.0), &cfg).unwrap();
        assert!(shaded_probe.sky_vis < 0.45, "under-roof probe should be heavily occluded: {}", shaded_probe.sky_vis);
        assert!(
            shaded_probe.bent_normal.x > 0.3,
            "alcove bent normal should point out through +X opening: {:?}",
            shaded_probe.bent_normal
        );

        let cool_sky = Sh9::project_hemisphere_sky(
            DVec3::new(0.15, 0.25, 0.50),
            DVec3::new(0.30, 0.40, 0.55),
            DVec3::new(0.05, 0.05, 0.05),
        );

        // Case A: Sun shining from +X/+Y onto the warm terracotta floor.
        let env_sun_on = LightEnvironment {
            sun_dir: DVec3::new(0.6, 0.8, 0.0).normalize(),
            sun_rgb: DVec3::new(4.0, 4.0, 4.0),
            sky_sh: cool_sky,
            ground_rgb: DVec3::splat(0.05),
            local_lights: Vec::new(),
            bounce_gain: 1.0,
        };
        // Case B: Sun turned off (same cool sky).
        let env_sun_off = LightEnvironment { sun_rgb: DVec3::ZERO, ..env_sun_on.clone() };
        // Case C: Sun below horizon (behind the floor, sun_dir.y < 0).
        let env_sun_below = LightEnvironment { sun_dir: DVec3::new(0.6, -0.8, 0.0).normalize(), ..env_sun_on.clone() };
        // Case D: Low sun behind the alcove back wall (-X).
        let env_sun_behind_wall =
            LightEnvironment { sun_dir: DVec3::new(-0.95, 0.15, 0.0).normalize(), ..env_sun_on.clone() };

        // Verify surface sample on shaded ceiling:
        let bd_on = relight_sample_breakdown(&ceiling_sample, &env_sun_on);
        let bd_off = relight_sample_breakdown(&ceiling_sample, &env_sun_off);
        let bd_below = relight_sample_breakdown(&ceiling_sample, &env_sun_below);
        let bd_behind = relight_sample_breakdown(&ceiling_sample, &env_sun_behind_wall);

        let e_bounce_on = bd_on.sun_bounce.evaluate_clamped(DVec3::NEG_Y);
        let e_bounce_off = bd_off.sun_bounce.evaluate_clamped(DVec3::NEG_Y);
        let e_bounce_below = bd_below.sun_bounce.evaluate_clamped(DVec3::NEG_Y);
        let e_bounce_behind = bd_behind.sun_bounce.evaluate_clamped(DVec3::NEG_Y);

        assert!(
            e_bounce_on.x > 0.4 && e_bounce_on.x > e_bounce_on.y * 1.8 && e_bounce_on.y > e_bounce_on.z * 2.0,
            "expected strong warm terracotta bounce tint (R > G > B), got {e_bounce_on:?}"
        );
        assert!(e_bounce_off.length() < 1e-12, "sun off must give zero sun bounce: {e_bounce_off:?}");
        assert!(e_bounce_below.length() < 1e-12, "sun below horizon must give zero sun bounce: {e_bounce_below:?}");
        assert!(
            e_bounce_behind.length() < 1e-12,
            "sun low behind back wall must give zero sun bounce: {e_bounce_behind:?}"
        );

        // Total shaded ceiling irradiance jumps significantly when sun illuminates the floor.
        let total_on = bd_on.total().evaluate_clamped(DVec3::NEG_Y);
        let total_off = bd_off.total().evaluate_clamped(DVec3::NEG_Y);
        assert!(
            total_on.x > total_off.x + 0.4,
            "sun bounce should brighten ceiling: on={total_on:?}, off={total_off:?}"
        );

        // Verify volumetric probe too (evaluated on ceiling normal -Y):
        let probe_on = relight_sample_breakdown(&shaded_probe, &env_sun_on);
        let probe_off = relight_sample_breakdown(&shaded_probe, &env_sun_off);
        let probe_bounce = probe_on.sun_bounce.evaluate_clamped(DVec3::NEG_Y);
        assert!(
            probe_bounce.x > 0.2 && probe_bounce.x > probe_bounce.z * 3.0,
            "volumetric probe should receive warm upward floor bounce, got {probe_bounce:?}"
        );
        assert!(probe_off.sun_bounce.evaluate_clamped(DVec3::NEG_Y).length() < 1e-12);

        // Verify fused fast relight path matches breakdown sum to machine precision.
        let fast_surface = relight_sample(&ceiling_sample, &env_sun_on);
        let fast_probe = relight_sample(&shaded_probe, &env_sun_on);
        for i in 0..SH9_COUNT {
            assert!((fast_surface.coeffs[i] - bd_on.total().coeffs[i]).length() < 1e-12);
            assert!((fast_probe.coeffs[i] - probe_on.total().coeffs[i]).length() < 1e-12);
        }
    }

    // 13. Local point light projects smoothly into Sh9 with directional shading and inverse-square falloff.
    #[test]
    fn local_lantern_point_light_directional_shading_and_falloff() {
        let mesh = build_closed_room(DVec3::splat(-5.0), DVec3::splat(5.0), DVec3::splat(0.4));
        let bvh = Bvh::build(&mesh).unwrap();
        let cfg = BakeConfig { samples_per_probe: 64, bounce_sky_samples: 0, ..BakeConfig::default() };

        let near_probe = bake_probe(&bvh, DVec3::new(0.0, 0.0, 0.0), &cfg).unwrap();
        let far_probe = bake_probe(&bvh, DVec3::new(-2.0, 0.0, 0.0), &cfg).unwrap();
        let out_of_range = bake_probe(&bvh, DVec3::new(-4.5, 0.0, 0.0), &cfg).unwrap();

        let lantern = PointLightSpec {
            position: DVec3::new(1.5, 0.0, 0.0),
            intensity_rgb: DVec3::new(12.0, 6.0, 1.5),
            range: 5.5,
            soft_radius: 0.25,
        };
        let env = LightEnvironment {
            sun_dir: DVec3::Y,
            sun_rgb: DVec3::ZERO,
            sky_sh: Sh9::ZERO,
            ground_rgb: DVec3::ZERO,
            local_lights: vec![lantern],
            bounce_gain: 1.0,
        };

        let sh_near = relight_sample(&near_probe, &env);
        let sh_far = relight_sample(&far_probe, &env);
        let sh_out = relight_sample(&out_of_range, &env);

        // Directional shading: +X faces lantern, -X faces away.
        let facing = sh_near.evaluate_clamped(DVec3::X);
        let side = sh_near.evaluate_clamped(DVec3::Y);
        let away = sh_near.evaluate_clamped(DVec3::NEG_X);
        assert!(
            facing.x > side.x * 2.0 && side.x > away.x * 2.0,
            "expected directional falloff: {facing:?} > {side:?} > {away:?}"
        );
        // Warm amber color preserved.
        assert!(facing.x > facing.y * 1.9 && facing.y > facing.z * 3.5);
        // Distance attenuation: near > far > out-of-range (0).
        let facing_far = sh_far.evaluate_clamped(DVec3::X);
        assert!(facing.x > facing_far.x * 3.0);
        assert!(sh_out.evaluate_clamped(DVec3::X).length() < 1e-12);
    }

    // 14. Trilinear ProbeGrid interpolation accuracy and continuity across cell boundaries.
    #[test]
    fn probe_grid_trilinear_interpolation_continuity() {
        let mesh = build_architectural_alcove();
        let bvh = Bvh::build(&mesh).unwrap();
        let cfg = BakeConfig { samples_per_probe: 64, bounce_sky_samples: 8, ..BakeConfig::default() };

        let origin = DVec3::new(-1.5, 0.4, -1.5);
        let extent = DVec3::new(4.5, 1.5, 3.0);
        let dims = [4, 3, 4];
        let grid = bake_probe_grid(&bvh, origin, extent, dims, &cfg).unwrap();
        let env = LightEnvironment::default();
        let lit = relight_grid(&grid, &env);

        // Exact agreement at grid vertices.
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let pos = grid.probe_position(x, y, z);
                    let sampled = sample_probe_grid(&lit, pos, DVec3::Y);
                    let exact = lit.probe_at(x, y, z).evaluate_clamped(DVec3::Y);
                    assert!((sampled - exact).length() < 1e-12);
                }
            }
        }

        // Continuity across interior cell boundary at x = 0.0 (between grid columns 1 and 2).
        let p_left = DVec3::new(-1e-4, 1.15, 0.0);
        let p_right = DVec3::new(1e-4, 1.15, 0.0);
        let e_left = sample_probe_grid(&lit, p_left, DVec3::NEG_Y);
        let e_right = sample_probe_grid(&lit, p_right, DVec3::NEG_Y);
        assert!((e_left - e_right).length() < 1e-2, "discontinuity across cell boundary: {e_left:?} vs {e_right:?}");

        // Out-of-bounds query clamps cleanly to boundary without NaNs.
        let oob = sample_probe_grid(&lit, DVec3::new(100.0, -50.0, 200.0), DVec3::Y);
        let corner = lit.probe_at(dims[0] - 1, 0, dims[2] - 1).evaluate_clamped(DVec3::Y);
        assert!((oob - corner).length() < 1e-12);

        // In-place zero-allocation relight produces bit-identical output.
        let mut lit_inplace = LitProbeGrid::allocate_for(&grid);
        relight_grid_into(&grid, &env, &mut lit_inplace).unwrap();
        assert_eq!(lit.probes, lit_inplace.probes);
    }

    // 15. RON round-trip for BakeConfig, SceneMesh, ProbeGrid, and LightEnvironment.
    #[test]
    fn ron_round_trip_for_configs_mesh_grid_and_env() {
        let cfg =
            BakeConfig { samples_per_probe: 32, bounce_sky_samples: 8, ray_bias: 2e-3, max_bounce_distance: 25.0 };
        let cfg_rt = BakeConfig::from_ron(&cfg.to_ron().unwrap()).unwrap();
        assert_eq!(cfg, cfg_rt);

        let mesh = build_architectural_alcove();
        let mesh_rt = SceneMesh::from_ron(&mesh.to_ron().unwrap()).unwrap();
        assert_eq!(mesh, mesh_rt);

        let bvh = Bvh::build(&mesh_rt).unwrap();
        let grid =
            bake_probe_grid(&bvh, DVec3::new(-1.0, 0.5, -1.0), DVec3::new(2.0, 1.0, 2.0), [2, 2, 2], &cfg).unwrap();
        let grid_rt = ProbeGrid::from_ron(&grid.to_ron().unwrap()).unwrap();
        assert_eq!(grid, grid_rt);

        let mut env = LightEnvironment::default();
        env.local_lights.push(PointLightSpec::new(DVec3::new(0.0, 1.2, 0.0), DVec3::new(8.0, 4.0, 1.5), 6.0));
        let env_rt = LightEnvironment::from_ron(&env.to_ron().unwrap()).unwrap();
        assert_eq!(env, env_rt);
    }

    // 16. Strict validation errors for NaNs, infinities, out-of-range values, and invalid geometry.
    #[test]
    fn validation_rejects_nans_infinities_and_out_of_range() {
        assert!(matches!(
            BakeConfig { samples_per_probe: 2, ..BakeConfig::default() }.validate(),
            Err(IrradianceError::OutOfRange { .. })
        ));
        assert!(matches!(
            BakeConfig { ray_bias: f64::NAN, ..BakeConfig::default() }.validate(),
            Err(IrradianceError::NonFinite { .. })
        ));
        assert!(matches!(
            BakeConfig { max_bounce_distance: f64::INFINITY, ..BakeConfig::default() }.validate(),
            Err(IrradianceError::NonFinite { .. })
        ));
        assert!(matches!(SceneMesh::new().validate(), Err(IrradianceError::EmptyMesh)));

        let mut bad_albedo = SceneMesh::new();
        bad_albedo.push_triangle(TriSurface::new(DVec3::ZERO, DVec3::X, DVec3::Z, DVec3::new(1.2, 0.5, 0.5), true));
        assert!(matches!(Bvh::build(&bad_albedo), Err(IrradianceError::OutOfRange { .. })));

        let mut degen = SceneMesh::new();
        degen.push_triangle(TriSurface::new(DVec3::ZERO, DVec3::X, DVec3::X * 2.0, DVec3::splat(0.5), true));
        assert!(matches!(Bvh::build(&degen), Err(IrradianceError::InvalidTriangle { index: 0, .. })));

        let mesh = build_architectural_alcove();
        let bvh = Bvh::build(&mesh).unwrap();
        assert!(matches!(
            bake_sample(&bvh, DVec3::ZERO, DVec3::ZERO, &BakeConfig::default()),
            Err(IrradianceError::ZeroVector { .. })
        ));
        assert!(matches!(
            bake_probe_grid(&bvh, DVec3::ZERO, DVec3::ONE, [0, 2, 2], &BakeConfig::default()),
            Err(IrradianceError::InvalidGridDimensions { .. })
        ));
        assert!(matches!(
            LightEnvironment { sun_rgb: DVec3::new(-1.0, 0.0, 0.0), ..LightEnvironment::default() }.validate(),
            Err(IrradianceError::OutOfRange { .. })
        ));
        assert!(matches!(
            PointLightSpec { range: -5.0, ..PointLightSpec::new(DVec3::ZERO, DVec3::ONE, 5.0) }.validate(),
            Err(IrradianceError::OutOfRange { .. })
        ));

        let cfg = BakeConfig { samples_per_probe: 16, bounce_sky_samples: 4, ..BakeConfig::default() };
        let grid = bake_probe_grid(&bvh, DVec3::ZERO, DVec3::ONE, [2, 2, 2], &cfg).unwrap();
        let mut wrong_out =
            LitProbeGrid { origin: DVec3::ZERO, extent: DVec3::ONE, dims: [3, 2, 2], probes: vec![], oct_dist: vec![] };
        assert!(matches!(
            relight_grid_into(&grid, &LightEnvironment::default(), &mut wrong_out),
            Err(IrradianceError::GridDimensionMismatch { .. })
        ));
    }

    // 17. Bit-exact determinism across independent builds, bakes, and live relights (`to_bits()`).
    #[test]
    fn bit_exact_determinism_bake_and_relight() {
        let run_once = || {
            let mesh = build_architectural_alcove();
            let bvh = Bvh::build(&mesh).unwrap();
            let cfg = BakeConfig { samples_per_probe: 64, bounce_sky_samples: 8, ..BakeConfig::default() };
            let grid =
                bake_probe_grid(&bvh, DVec3::new(-1.5, 0.4, -1.5), DVec3::new(4.0, 1.5, 3.0), [3, 2, 3], &cfg).unwrap();
            let mut env = LightEnvironment::default();
            env.local_lights.push(PointLightSpec::new(DVec3::new(-0.5, 1.2, 0.0), DVec3::new(6.0, 3.0, 1.0), 5.0));
            let lit = relight_grid(&grid, &env);
            let query = sample_probe_grid(&lit, DVec3::new(-0.4, 1.1, 0.25), DVec3::new(0.2, -0.9, 0.3));
            (grid, lit, query)
        };

        let (grid_a, lit_a, q_a) = run_once();
        let (grid_b, lit_b, q_b) = run_once();

        assert_eq!(q_a.x.to_bits(), q_b.x.to_bits());
        assert_eq!(q_a.y.to_bits(), q_b.y.to_bits());
        assert_eq!(q_a.z.to_bits(), q_b.z.to_bits());

        for (sa, sb) in grid_a.samples.iter().zip(grid_b.samples.iter()) {
            assert_eq!(sa.sky_vis.to_bits(), sb.sky_vis.to_bits());
            assert_eq!(sa.bent_normal.x.to_bits(), sb.bent_normal.x.to_bits());
            assert_eq!(sa.bent_normal.y.to_bits(), sb.bent_normal.y.to_bits());
            assert_eq!(sa.bent_normal.z.to_bits(), sb.bent_normal.z.to_bits());
            for i in 0..SH9_COUNT {
                assert_eq!(sa.visibility_sh[i].to_bits(), sb.visibility_sh[i].to_bits());
                assert_eq!(sa.sky_transfer_sh[i].to_bits(), sb.sky_transfer_sh[i].to_bits());
            }
        }
        for (pa, pb) in lit_a.probes.iter().zip(lit_b.probes.iter()) {
            for i in 0..SH9_COUNT {
                assert_eq!(pa.coeffs[i].x.to_bits(), pb.coeffs[i].x.to_bits());
                assert_eq!(pa.coeffs[i].y.to_bits(), pb.coeffs[i].y.to_bits());
                assert_eq!(pa.coeffs[i].z.to_bits(), pb.coeffs[i].z.to_bits());
            }
        }
    }
}
