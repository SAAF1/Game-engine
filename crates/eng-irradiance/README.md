# eng-irradiance

Pure-Rust, Bevy-free, bit-exact deterministic Order-2 Spherical Harmonics (`L0 + L1 + L2`), CPU sky-visibility + 1st-bounce transfer baker, and microsecond live relighting solver.

Implements the engine's ray-tracing-free bounced-light strategy: precompute sky visibility, bent normals, SH visibility transfer, and compact 6-lobe diffuse bounce transfer on static scene geometry once at offline/load time, then relight probes live every frame in microseconds from dynamic sun, sky, and local point lights.

## Units & Coordinate System

- **SI units throughout:** positions/distances in metres (`m`), solid angle in steradians (`sr`), radiance in `W / (m^2 sr)`, irradiance in `W / m^2`, diffuse reflectance (albedo) dimensionless in `[0, 1]`, point-light radiant intensity in `W / sr`, angles in radians (`rad`).
- **Right-handed Y-up:** `+Y` is zenith (up), `-Z` is north, `+X` is east.
- **Bit-exact determinism:** all transcendental and square-root operations route through `libm`; zero `HashMap`/`HashSet` iteration in math paths.

## Public API

| Need | Use |
|---|---|
| Evaluate Order-2 real SH basis | `eval_sh9(dir) -> [f64; 9]` |
| Project directional light or gradient sky | `Sh9::project_directional`, `Sh9::project_hemisphere_sky`, `Sh9::project_soft_lobe` |
| Convolve radiance SH to diffuse irradiance | `Sh9::convolve_cosine`, `Sh9::evaluate_irradiance` |
| Exact 3D / Y-axis SH rotation | `Sh9::rotate(DQuat)`, `Sh9::rotate_y(f64)` |
| Suppress SH ringing while preserving L0 energy | `Sh9::window`, `Sh9::window_bands`, `Sh9::dering_non_negative` |
| Exact Order-2 SH visibility product | `Sh9::mul_scalar_sh`, `project_scalar_product` |
| Build CPU ray-tracing acceleration structure | `SceneMesh`, `TriSurface`, `Bvh::build`, `Bvh::intersect`, `Bvh::any_hit` |
| Precompute surface or volumetric transfer | `BakeConfig`, `bake_sample`, `bake_probe`, `bake_probe_grid` -> `BakedSample` / `ProbeGrid` |
| Relight probes live from sun/sky/point lights | `LightEnvironment`, `PointLightSpec`, `relight_sample`, `relight_sample_breakdown`, `relight_grid`, `relight_grid_into` |
| Query trilinearly interpolated irradiance | `LitProbeGrid::sample_sh`, `LitProbeGrid::sample_irradiance`, `sample_probe_grid` |
| Upload relit probes to WGSL buffers | `Sh9::to_gpu_f32() -> [[f32; 4]; 9]` |
| Validated text serialization | `from_ron` / `to_ron` / `validate` on `BakeConfig`, `SceneMesh`, `ProbeGrid`, `LightEnvironment` |

## Demo & Benchmark

```bash
cargo run --release -p eng-irradiance --example demo
```

Builds an open-sided architectural alcove with a warm timber floor, shaded roof overhang, stone walls, columns, and a sunlit cream bounce panel, bakes an `8x4x8` (`256`-probe) `ProbeGrid` on CPU, relights all 256 probes live across High Noon, Golden Hour, and Night + Lantern environments, and prints measured `--release` timings.

## Textbook Verification Checks

All 17 unit/integration tests live in [`src/lib.rs`](./src/lib.rs) and verify published analytical identities, conservation laws, BVH parity, alcove bounce behavior, validation errors, and bit-exact determinism:

| Check | Reference | Measured Accuracy |
|---|---|---|
| SH9 orthonormality ($\int_{S^2} Y_i Y_j \, d\omega = \delta_{ij}$) | Ramamoorthi & Hanrahan (2001) Eq. 3 | `< 1e-3` across all 81 Gram entries (128x256 quadrature) |
| Uniform unit sky irradiance ($L = 1 \implies E(\mathbf{n}) = \pi$) | Ramamoorthi & Hanrahan (2001) Eq. 8 | `< 1e-12` for arbitrary normals; exact $E(+Y)=\pi, E(-Y)=0$ for upper sky |
| Directional light cosine convolution ($H_2(\mu)$ + $\pi E_0$ energy) | Ramamoorthi & Hanrahan (2001) Table 1 | `< 1e-12` across 21 elevation angles and sphere energy integral |
| Arbitrary 3D quaternion SH rotation ($f'(q\mathbf{n}) = f(\mathbf{n})$) | $SO(3)$ representation / traceless $L_2$ tensor | `< 1e-12` across 5 arbitrary quaternions x 32 directions |
| Order-2 SH triple product ($\Gamma_{ijk}$) | Sloan (2008) / Gaunt coefficients | `< 1e-3` vs spherical quadrature; `< 1e-13` identity check |
| Gibbs deringing preserves DC energy | Sloan (2008) windowing | Negative lobes eliminated (`>= -1e-4`), `L0` preserved `< 1e-14` |
| BVH vs brute-force $O(N)$ triangle scan | Möller & Trumbore (1997) | 100% identical hit/miss/index/`t` (`< 1e-12`) across 1,000 rays |
| Open sky / closed room visibility | Landis (2002) | Open sky `sky_vis == 1.0`, `bent_normal == normal` (`< 1e-6`); closed room `sky_vis == 0.0` (`< 1e-6`) and zero sun leak (`< 1e-12`) |
| Half-occluded vertical wall | Analytical hemisphere fraction | `|sky_vis - 0.5| < 0.05`, `bent_normal` tilts away from wall |
| Alcove sunlit bounce & occlusion | Radiosity 1-bounce transfer | Strong warm floor tint (`R > G > B`) when sunlit; exact `0.0` (`< 1e-12`) when sun off, below horizon, or low behind back wall |
| Bit-exact determinism | `f64::to_bits()` | 100% bit-identical across independent BVH build, bake, relight, and query runs |

## Cost

Measured with `cargo run --release -p eng-irradiance --example demo` on one cloud Linux x86_64 core:

| Operation | Workload | Measured Cost |
|---|---|---|
| `Bvh::build` | 36 triangles (27 nodes) | `29.8 us` |
| `bake_probe_grid` (offline/load time) | `8x4x8 = 256` probes (128 primary + 12 bounce sky rays/probe) | `79.24 ms` (`309.5 us/probe`) |
| `relight_grid_into` (live per frame) | 256 probes (SH sky product + 6-lobe bounce + 1 local lantern) | `110.99 us/frame` (`433.6 ns/probe`) |
| `sample_probe_grid(pos, normal)` | Trilinear 8-probe SH blend + 9-term evaluation | `177.4 ns/query` |

Scaling linearly, a dense `16x4x16` (`1024`-probe) volume relights in ~`0.44 ms` on a single cloud core (well inside the `4.5 ms` M1 Beautiful / `2.0 ms` M1 Smooth lighting budget, leaving >90% headroom for GPU shading).

## Honest Limits

- **Single-bounce diffuse only:** captures sky -> surface -> receiver and sun -> surface -> receiver (1st bounce). Multi-bounce interreflection (2nd+ bounces in deep labyrinthine interiors) is not iteratively solved; `LightEnvironment::bounce_gain` offers a bounded scalar control (`[0, 4]`) if artistic compensation is desired.
- **Static occlusion geometry per bake:** moving doors, sliding panels, or dynamic props do not update precomputed `visibility_sh` or `BounceTransfer` until rebaked (though rigid moving assemblies can rotate their local probe grid cleanly using `Sh9::rotate(DQuat)`).
- **Order-2 angular resolution:** 9 SH coefficients capture smooth diffuse irradiance accurately (~1–2% error for Lambertian surfaces per Ramamoorthi & Hanrahan 2001), but cannot represent sharp glossy specular reflections or crisp hard shadow edges.
- **Cone-approximated bounce sunlight visibility:** live sun reach on a hit bounce lobe is estimated from its precomputed `hit_sky_vis` and `hit_bent_normal` via a circular cosine-weighted aperture cone ($\cos\alpha = \sqrt{1 - v}$). Complex thin occluders (e.g. narrow slats or distant towers) casting moving shadows onto a bounce floor are smoothed rather than sharp.
- **Local point lights are unshadowed at relight time:** `PointLightSpec` lights project analytically into nearby probes with smooth inverse-square falloff and range windowing, without runtime shadow rays against the BVH.
- **Regular Cartesian probe grids:** trilinear interpolation across a thin wall can leak light from a bright exterior probe to an interior sample if probes straddle the wall; place grids per room/structure or orient normal-biased offsets in the renderer.
