# eng-irradiance Design Document

## 1. Architectural Overview

`eng-irradiance` implements the pure-Rust, Bevy-free, GPU-free irradiance and bounced-light layer required by `docs/specs/LOOK-PLAN.md` §"How we get there" #3:

> *"One world on every machine. The same scene, materials and waves. Precomputed sky visibility, relit live, gives bounced light without ray tracing. Nothing may depend on ray tracing."*

The crate separates light transport into two cleanly decoupled phases:

1. **Offline / Load-Time CPU Bake (`bvh.rs`, `bake.rs`):**
   - Builds a deterministic binned-SAH CPU BVH over static diffuse scene geometry (`SceneMesh`).
   - Traces deterministic low-discrepancy rays from surface points (`bake_sample`) or 3D volume grid vertices (`bake_probe` / `bake_probe_grid`).
   - Records compact, RON-serializable light-transport metadata (`BakedSample`, `ProbeGrid`):
     - `sky_vis` and `bent_normal` (Landis 2002),
     - `visibility_sh` (full-sphere Order-2 SH mask $V(\omega)$) and `sky_transfer_sh` (cosine-weighted PRT transfer vector),
     - `BounceTransfer` (6 cardinal hit-normal lobes capturing nearby occluding surfaces' albedo, normal, incoming direction, and secondary sky exposure).
2. **Per-Frame Microsecond Live Relight (`sh.rs`, `relight.rs`):**
   - Takes the live atmospheric/solar/local-light state (`LightEnvironment`) and updates every `BakedSample` into a ready-to-evaluate Order-2 diffuse irradiance `Sh9` probe (`LitProbeGrid`) with zero runtime ray tracing and zero per-frame heap allocations (`relight_grid_into`).
   - Exposes exact trilinear CPU sampling (`sample_probe_grid`) and 16-byte-aligned `[[f32; 4]; 9]` packing (`Sh9::to_gpu_f32`) for direct WGSL shader upload in `eng-bevy`.

## 2. Mathematical Formulations & Published References

### 2.1 Real Orthonormal Order-2 Spherical Harmonics (`src/sh.rs`)
Follows **Ramamoorthi & Hanrahan (2001)**, *"An Efficient Representation for Irradiance Environment Maps"* (SIGGRAPH 2001, Eq. 3 & Eq. 7–8), with positive real orthonormal basis functions on $S^2$:

- Band 0 ($l = 0$): $Y_{0,0} = \frac{1}{2}\sqrt{\frac{1}{\pi}}$
- Band 1 ($l = 1$): $(Y_{1,-1}, Y_{1,0}, Y_{1,1}) = \frac{1}{2}\sqrt{\frac{3}{\pi}}(y, z, x)$
- Band 2 ($l = 2$):
  - $Y_{2,-2} = \frac{1}{2}\sqrt{\frac{15}{\pi}}xy$, $Y_{2,-1} = \frac{1}{2}\sqrt{\frac{15}{\pi}}yz$, $Y_{2,1} = \frac{1}{2}\sqrt{\frac{15}{\pi}}xz$
  - $Y_{2,0} = \frac{1}{4}\sqrt{\frac{5}{\pi}}(3z^2 - 1)$
  - $Y_{2,2} = \frac{1}{4}\sqrt{\frac{15}{\pi}}(x^2 - y^2)$

**Clamped-cosine irradiance convolution:** Lambertian irradiance $E(\mathbf{n}) = \int_{S^2} L(\omega)\max(0, \omega\cdot\mathbf{n})\,d\omega$ is diagonal in the SH basis with exact zonal factors $\hat{A}_0 = \pi$, $\hat{A}_1 = 2\pi/3$, $\hat{A}_2 = \pi/4$.

**Analytical Y-up hemisphere sky projection:** For elevation $y = \omega_y \in [-1, 1]$ with linear upper-hemisphere gradient $L(y) = H + (Z - H)y$ ($y \ge 0$) and uniform ground radiance $G$ ($y < 0$), integrating azimuthally around $+Y$ leaves only four non-zero SH coefficients ($Y_0, Y_1, Y_6, Y_8$) determined by closed-form 1D moments:
- $M_0 = \frac{Z + H}{2} + G$, $M_1 = \frac{2Z + H - 3G}{6}$, $M_2 = \frac{H - Z}{4}$.

### 2.2 Exact $SO(3)$ SH Rotation via Traceless Band-2 Tensor
Rather than Euler-angle ZYZ decompositions (prone to gimbal-lock edge cases and Wigner-D sign conventions), `Sh9::rotate(DQuat)` converts the unit quaternion to an orthogonal $3\times 3$ matrix $R$ and uses the exact geometric representations of $SO(3)$:
- Band 0: invariant ($c'_0 = c_0$).
- Band 1: $(c_3, c_1, c_2)$ transforms directly as a Euclidean 3-vector $\mathbf{v}' = R\mathbf{v}$.
- Band 2: Every Band-2 spherical harmonic $f_2(\omega) = \sum_{m=-2}^{2} c_{2,m} Y_{2,m}(\omega)$ corresponds bijectively to a symmetric traceless $3\times 3$ tensor $M$ such that $f_2(\omega) = \omega^T M \omega$. Under $R \in SO(3)$, $M' = R M R^T$ remains symmetric and traceless, and the 5 rotated Band-2 coefficients are read straight off $M'$. This achieves `< 1e-12` rotation invariance across arbitrary 3D orientations with zero trigonometric calls in the quaternion path.

### 2.3 Exact Order-2 SH Triple-Product Tensor ($\Gamma_{ijk}$)
For volumetric probes (`bake_probe`), the unoccluded visibility mask $V(\omega) \in \{0, 1\}$ is projected over $S^2$ into `visibility_sh`. At live relight time, the occluded sky radiance $L_{\text{occ}}(\omega) = V(\omega) L_{\text{sky}}(\omega)$ is computed via the exact sparse Gaunt triple-product tensor $\Gamma_{ijk} = \int_{S^2} Y_i Y_j Y_k \, d\omega$ (only 25 unordered non-zero index triples for $l \le 2$), directly operating on `[DVec3; 9]` RGB vectors before cosine convolution (**Sloan 2008**, *"Stupid Spherical Harmonics (SH) Tricks"*).

### 2.4 Antithetic Low-Discrepancy Baking & 6-Lobe Bounce Transfer (`src/bake.rs`)
- **Surface samples (`bake_sample`):** Uses Duff et al. (2017) branchless orthonormal bases and antithetic-paired golden-ratio cosine-weighted hemisphere sampling so transverse errors cancel identically over unoccluded hemispheres (`bent_normal == normal` to machine precision). Computes exact cosine-weighted PRT sky transfer $T_j = \frac{\pi}{N}\sum_{i\in\text{sky}} Y_j(\omega_i)$ (**Sloan, Kautz, Snyder 2002**).
- **Volumetric probes (`bake_probe`):** Uses mirrored upper/lower antithetic quads over $S^2$ so upper-hemisphere `bent_normal == +Y` in open sky and exact analytical shortcuts (`[2*sqrt(PI), 0..0]` / `[0..0]`) eliminate quadrature drift in completely open or completely enclosed spaces.
- **6-lobe bounce transfer:** Hit surfaces within `max_bounce_distance` are binned by their dominant surface normal axis (`+X, -X, +Y, -Y, +Z, -Z`). Binning prevents opposite surfaces (e.g. warm floor `+Y` vs dark ceiling `-Y`, or sunlit east wall vs shaded west wall) from averaging away their normals. Each hit also traces `bounce_sky_samples` secondary rays to measure the hit surface's own sky visibility (`hit_sky_vis`) and bent normal (`hit_bent_normal`).

### 2.5 Energy-Conserving Live Bounce & Non-Negative Impulse Projection (`src/relight.rs`)
- **Bounce sun reach:** A circular sky aperture of half-angle $\alpha$ has cosine-weighted sky visibility $v = \sin^2\alpha$, giving cone cosine $\cos\alpha = \sqrt{1 - v}$. Live sun visibility on a bounce lobe is evaluated smoothly against `sun_dir · hit_bent_normal` around $\cos\alpha$ (and strictly `0.0` when `sun_dir.y <= 0.0` or `hit_sky_vis == 0.0`).
- **Energy conservation:**
  - Surface samples: cosine-weighted form factor $F_k = N_k / N$ yields exact radiosity transfer $E_{\text{bounce}, k} = \rho_k F_k E_{\text{hit}}$.
  - Volumetric probes: lobe solid angle $\Delta\Omega_k = 4\pi w_k$ multiplied by Lambertian outgoing radiance $L = \frac{\rho_k}{\pi} E_{\text{hit}}$ yields directional irradiance impulse $I_k = 4 w_k \rho_k E_{\text{hit}}$. Over a uniform white enclosure ($\sum w_k = 1, \rho = 1$), this conserves $E(\mathbf{n}) = E_{\text{hit}}$ identically.
- **Ring-free directional projection:** Directional bounce impulses and local point lights are projected into Order-2 irradiance SH with band weights `(w0 = 1.0, w1 = 0.80, w2 = 0.55)`. The resulting angular lobe $H(\mu) = \frac{1}{4} + 0.40\mu + 0.55\cdot\frac{5}{32}(3\mu^2 - 1)$ has an analytical global minimum of `+0.0089 > 0` at $\mu \approx -0.776$, guaranteeing zero negative ringing while preserving 100% of `L0` energy and strong `L1 + L2` directionality without iterative per-probe deringing.
- **Local point lights:** Uses **Karis (2013)** smooth inverse-square windowing $(1 - (d/R)^4)^2 / (d^2 + r_{\text{soft}}^2)$ so lights reach exact zero at `range` with $C^1$ continuity and no singularity near `d = 0`.

## 3. Alternatives Considered & Rejected

| Alternative | Why Rejected |
|---|---|
| **Hardware / software runtime ray tracing** | Violates `LOOK-PLAN.md` ("Nothing may depend on ray tracing"); plain M1 lacks RT cores and fails frame budgets under software tracing. |
| **Single averaged bounce vector per probe** | Averages opposite walls/floors together, cancelling normals and causing sunlit-wall bounce to vanish or respond to the wrong sun angle. Six cardinal normal bins cost only ~430 bytes/probe and preserve independent floor/wall/ceiling responses. |
| **Euler ZYZ / Wigner-D SH rotation tables** | Fragile sign conventions and gimbal-lock edge cases near pitch $\pm 90^\circ$. The symmetric traceless $3\times 3$ tensor similarity transform $R M R^T$ is 15 lines of algebra and exact to `< 1e-12` everywhere on $SO(3)$. |
| **Per-probe iterative deringing on every live relight** | Would evaluate 96 directions x 14 binary-search iterations per probe per frame (~50x slower). Keeping `dering_non_negative()` as an explicit `Sh9` utility while using analytically non-negative `(1.0, 0.80, 0.55)` impulse projection in the hot relight loop keeps 256-probe relighting at ~`111 us`. |
| **OS `f64::sin/cos/sqrt` in SH and BVH** | Produces subtle 1-ULP platform drift between Linux glibc and macOS libSystem. Routing all math through `libm` guarantees bit-exact determinism across CI and user machines. |

## 4. Integration Contracts with Engine Crates

- **`eng-optics` (atmospheric/sky module):** `FrameOptics` supplies `sun_dir`, `sun_rgb`, zenith/horizon/ground sky radiance (or directly a pre-projected `Sh9`), which populates `LightEnvironment` once per frame.
- **`eng-env` (weather/cloud cover):** Cloud cover and fog density modulate `LightEnvironment::sun_rgb` (attenuated by cloud transmittance) and flatten the zenith-to-horizon contrast in `sky_sh`.
- **`eng-physics` / Rigid Moving Assemblies:** Static structures attached to a moving rigid body (e.g. a moving platform, vehicle interior, or floating structure with world `Pose { position, rotation }`) bake their `ProbeGrid` once in **local body space**. Each frame:
  1. Transform `LightEnvironment` into body-local space: `local_sun_dir = pose.rotation.inverse() * world_sun_dir`, `local_sky_sh = world_sky_sh.rotate(pose.rotation.inverse())`, `local_light.position = pose.point_to_local(world_pos)`.
  2. Call `relight_grid_into(&local_grid, &local_env, &mut local_lit)`.
  3. Either sample in body-local space in the vertex/fragment shader (zero per-probe rotation cost!) or rotate queried SH back to world space with `Sh9::rotate(pose.rotation)`.
- **`eng-bevy` (GPU rendering bridge):** Uploads `LitProbeGrid::probes` via `Sh9::to_gpu_f32()` into a storage buffer (`array<array<vec4<f32>, 9>>`) or three 3D `Rgba16Float` textures (packing `L0 + L1` or full `L0..L2` per probe) with `origin`, `extent`, and `dims` in a uniform buffer. Shaders sample trilinearly and evaluate the 9-term Ramamoorthi-Hanrahan dot product in ~12 ALU instructions per pixel.

## 5. Plain M1 vs. RTX 4090 Performance & Memory Budget

| Metric | 256 probes (`8x4x8`) | 1,024 probes (`16x4x16`) | Budget Context (`LOOK-PLAN.md`) |
|---|---|---|---|
| GPU buffer size (`[[f32; 4]; 9]` / probe, 144 B) | **36 KiB** | **144 KiB** | Negligible vs M1 384 MB texture cap (< 0.04%) |
| CPU baked `ProbeGrid` RAM (`f64`) | ~180 KiB | ~720 KiB | Fits cleanly in L2/L3 cache |
| Live CPU relight (1 cloud x86_64 core, measured) | **0.11 ms** | ~**0.44 ms** | M1 Beautiful light budget: `4.5 ms`; Smooth: `2.0 ms` |
| Estimated Apple M1 Firestorm core (single-thread) | ~**0.06–0.09 ms** | ~**0.25–0.35 ms** | < 2% of 30 fps frame, zero GPU compute pass required |
| RTX 4090 desktop CPU (single-thread) | ~**0.05 ms** | ~**0.20 ms** | Can easily afford 2,048–4,096 probes or multiple grids |

## 6. Open Questions for `@claude` (Opus) Review

1. **Moving-assembly local-space contract:** Should `eng-irradiance` expose a helper `LightEnvironment::to_local(origin: DVec3, rotation: DQuat) -> LightEnvironment` directly (using `Sh9::rotate(rotation.inverse())`), or should `eng-bevy` / `eng-sim` perform that transform at the integration boundary?
2. **Wall-straddling light leak mitigation in `eng-bevy`:** For thin interior/exterior walls inside a single Cartesian `ProbeGrid`, do we prefer (a) separate per-zone `ProbeGrid`s, (b) normal-offset lookup `pos + normal * 0.25 * cell_size` at query time, or (c) storing a validity mask / Chebyshev visibility weight per probe (DDGI-style) in `BakedSample`?
3. **Sky-bounce toggle vs physically unified bounce:** Currently `relight_sample` includes both `sun_bounce` and `sky_bounce` (modulated by `hit_sky_vis`). Should `LightEnvironment` expose separate `sun_bounce_gain` and `sky_bounce_gain` dials for art direction, or keep a single physically unified `bounce_gain`?
4. **Binary cache vs RON for large probe grids:** RON is human-readable and validated (`ProbeGrid::from_ron`), which is great for 64–512 probes (~250 KB–2 MB text), while a 4,096-probe level grid would be ~15 MB in pretty RON. Should `tools/cooker` handle binary cooking while `eng-irradiance` stays strictly text/RON per `AGENTS.md` rule 4?

## 7. Hostile Audit & Mend Notes

**What broke, what was mended, and what is still limited:** Hostile testing (`tests/hostile.rs`) broke five assumptions in the initial crate: (1) volumetric probe bounce collapsed full hemispheres into single-direction Dirac-delta impulses, over-reporting facing-floor irradiance by `+64%` (`3.24`–`3.29` where `2.0` is exact), under-reporting sideways irradiance by `-34%` (`0.66` where `1.0` is exact), violating energy conservation (`albedo <= 1`), and dropping shallow floor rays beyond the `50 m` default `max_bounce_distance`; (2) unweighted trilinear grid interpolation leaked `> 1.3 W/m^2` straight through a solid `20 cm` wall into a sealed dark room; (3) rotating an alcove + sun + probes by `137.3°` around an arbitrary axis wiped out `100%` of sun bounce because `sun_reach_on_lobe` hardcoded `sun_dir.y <= 0.0` and the 6 world-axis normal bins merged orthogonal walls; and (4) `DET_EPSILON = 1e-12` dropped valid thin triangles hit at grazing angles (`cos(theta) = 1e-9`). All five were mended by projecting each bounce lobe's exact solid-angle SH mask (`incoming_sh`) convolved with exact cosine factors `(1, 2/3, 1/4)`, switching to sparse 12-lobe regular dodecahedral bins (angular diameter `74.8° < 90°` so orthogonal faces never collide under $SO(3)$ rotation), raising default `max_bounce_distance` to `1,000 m`, removing the `sun_dir.y <= 0.0` guard, adding per-probe `8×8` octahedral radial distance maps (`oct_dist`) with DDGI Chebyshev visibility + smooth backface weighting in `LitProbeGrid`, lowering `DET_EPSILON` to `1e-24`, and removing duplicated Gaunt/relight/SAH/unused code (`src/` production lines reduced from `2,827` to `1,780`, total `src/` from `3,595` to `2,549`). What is still limited: the `8×8` octahedral depth map has ~`14°` angular texel spacing, so narrow baffles or razor-thin dividers smaller than one texel can still bleed slightly; multiplying two discontinuous Order-2 SH step functions (such as an upper-hemisphere-only `sky_sh` with `ground_rgb = 0` against an upper-hemisphere `visibility_sh` over a floor) still loses ~`12.5%` Band-0 energy due to Order-2 SH truncation; bounce remains single-bounce static diffuse with unshadowed local point lights; and CPU Chebyshev-weighted `sample_probe_grid` does 8 octahedral bilinear lookups per query (~`5×` slower on CPU than plain trilinear, though it maps cleanly to hardware bilinear texture sampling in `eng-bevy`).

