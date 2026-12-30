# Resource: three-waterworks (water shader & wake techniques to cherry-pick)

- **Status:** REFERENCE / CANDIDATE TECHNIQUES (not adopted as a stack; cherry-pick individual WGSL/WESL techniques where they solve open L8b / water faults on M1 Pro).
- **Source:** https://github.com/voyager-so/three-waterworks (checked 2026-12-29; same org as [`physika`](https://github.com/voyager-so/physika)).
- **License:** **Apache-2.0**. If any shader code or constants are adapted directly (rather than cleanly re-implemented from the math), record attribution in [`assets/CREDITS.md`](../../assets/CREDITS.md) per `AGENTS.md` Rule 8.
- **Relevant work:** [`TASK-L8b-richer-water.md`](./TASK-L8b-richer-water.md), [`crates/eng-bevy/src/water/README.md`](../../crates/eng-bevy/src/water/README.md), [SPEC-M2 (`L8b`)](../../docs/specs/SPEC-M2-one-breathtaking-scene.md), and [LOOK-PLAN](../../docs/specs/LOOK-PLAN.md).

---

## Executive Take & M1 Pro Warning (Do NOT Copy Wholesale)

`three-waterworks` is a clean, modular Three.js WebGPU/TSL water library with ready-to-read WGSL functions, including a square-rigged ship (`galleon`), coastal breakers, wakes, and split-waterline underwater views.

**Performance catch (`docs/PROFILE.md`, measured Dec 29, 2026 on Apple M5 Max at `1920×1080`, High preset):**
- `offshore`: `6.21 ms` p50 / `7.04 ms` p95
- `galleon` (square-rigged ship): `7.64 ms` p50 / `14.70 ms` p95
- `sail`: `8.14 ms` p50 / `10.80 ms` p95
- `coast`: `11.70 ms` p50 / `13.80 ms` p95

An M5 Max is several times faster than our target M1 Pro, and `1080p` is ~half the pixels of `2560×1440`. **Porting the full stack (8 mesh cells/m, three `256²` FFT bands, `257²` wake solver, planar reflections, spray) would blow our M1 Pro frame budget several times over.**

**How to use it:** Keep our `eng-ocean` deterministic `f64` wave physics and `crates/eng-bevy/src/water/` architecture intact, and **cherry-pick the 6 specific low-cost WGSL ideas below** that map straight onto our open L8b water issues.

---

## Extracted Techniques & Interpretation for `eng-bevy/src/water`

### 1. Shaded foam lace, hex bubble rings & two-timescale advected foam
- **Source files:** `src/detail/foam-structure.ts` (`coastLace`), `src/foam-history.ts` (`carryFoam`, `airRings`), `docs/FOAM.md`.
- **Directly attacks our open faults:** [`TASK-L8b` #1 ("bow's foam is one flat pure white, also in shade") and #3 ("hard line between foam and water, where the plate has lace and drops")](./TASK-L8b-richer-water.md#left-after-the-pr-worst-first).
- **What they actually do in WGSL:**
  - **Shaded lace instead of flat white (`coastLace`):** Domain-warps a cellular/lace map with two scales of froth noise (`0.082`, `0.31`), combines a rotated second cellular tap (`mat2x2(0.8, 0.6, -0.6, 0.8) * 0.91`), and computes **directional relief** by sampling shifted `0.009 * sun` (`lit - mat`) plus a **coarse-mip self-shadow** (`textureSampleLevel(..., 3.1)` shifted by `offset`). Edge transition uses pixel-footprint anti-aliasing: `aa = 0.048 + min(0.17, 1.4 * max(length(dpdx(q)), length(dpdy(q))))`.
  - **Cheap close-up bubbles (`airRings`):** Uses a **warped hexagonal lattice** (two `fract` grids, picking the nearer center—no 3×3 Voronoi loop!) to output both `body` and directional `rim * light`, fading smoothly as pixel footprint grows (`1 - smoothstep(0.19, 0.78, pixel)`).
  - **Two-timescale advected foam (`carryFoam`):** Stores `(freshFoam, offsetX, offsetZ, airBelow)` in one `vec4f` ping-pong grid (`32 B/cell` total):
    - `fresh` decays as `exp(-2.16 * dt)` (**0.32 s half-life** — crisp white foam).
    - `airBelow` decays as `exp(-0.29 * dt)` (**2.39 s half-life** — lingering turquoise subsurface bubbles).
    - `offset` integrates local flow and relaxes via `(carried.yz + dt * v) * exp(-0.65 * dt)` so foam stretches along the wake without drifting to infinity; shading subtracts `offset` from world XZ.
- **Our interpretation:** **Highest immediate ROI for M1 Pro.** `coastLace`'s sun-offset relief + coarse-mip shadow + pixel-width AA can go directly into `water.wesl` / bow foam with **zero new simulation passes** (~3–4 texture taps, ~0.1–0.2 ms) and fixes flat white foam + hard foam borders immediately. Adding `airBelow` (longer-lived submerged turquoise bubbles) also fixes the "teal band is too green" / abrupt wake cutoff.

### 2. Silhouette-safe screen-space refraction & cheap shallow caustics
- **Source files:** `src/transmission.ts` (`oceanRefract`, `oceanFootprint`), `src/detail/caustics.ts` (`rippleCaustics`), `docs/OPTICS.md`.
- **Directly attacks our open gap:** [`TASK-L8b` ("Missing: the ground under water isn't bent by ripples, and has no dancing light")](./TASK-L8b-richer-water.md#the-shore-shorers).
- **What they actually do in WGSL:**
  - **No halo artifacts around hulls or cliffs (`oceanFootprint`):** Because bilinear color reads mix 4 texels while depth is point-sampled, a single depth test misses an exposed hull/rock edge and drags foreground pixels into the water. Their shader reads all **4 corner depths**, reconstructs each neighbor's world clearance below the local water plane along perspective rays, **clamps local wave-slope extrapolation to `±11 cm`**, checks depth spread (`farGap - nearGap`), and **blends the two validated colors** (never interpolating raw UVs across an unvalidated silhouette!). Large refraction UV offsets are radially compressed via `offset / (1 + 16 * length(offset))`.
  - **Cheap shallow caustics (two tiers):**
    1. *Cheapest (in-shader, zero extra pass, `docs/OPTICS.md`):* Two crossing groups of 4 short waves estimate light concentration from the area change of a refracted ray bundle, softened by projected pixel footprint on the bed—computed right inside the shallow-water fragment pass.
    2. *Richer (`src/detail/caustics.ts`):* Refract a regular ray grid through the short-wave slope tile and `atomicAdd` bilinearly onto 4 fixed depth planes (`[0.12, 0.27, 0.51, 0.88] m`) in a small mipmapped half-float tile (`128²`).
- **Our interpretation:** **Strong M2/L8b shallow-water win.** Our shore pass only pays when shallow water is in view (`TASK-L8b`). Use `oceanRefract` + `oceanFootprint` (only where `depth < 4.5 m`) plus the zero-pass analytical caustics first—cheap on M1 Pro and avoids the classic ugly hull-outline refraction halo.

### 3. Anisotropic screen-space short-wave filtering (crisp waves without TAA mush)
- **Source files:** `docs/OPTICS.md` ("Filtered short waves").
- **Directly attacks our open gap:** [`TASK-L8b` ("plate's sea is full of short, crisp waves that mirror the bright sky, ours is smooth and dark" + TAA smoothing ripples)](./TASK-L8b-richer-water.md#next-in-this-order).
- **What they do:** For analytic short-wave normals (`1.037 m` down to `0.041 m`, `20` components), they project each wavevector onto **both screen-space footprint axes** (`dpdx`, `dpdy`), attenuate unresolved modes with a Gaussian, and **add the filtered-out slope variance into the sunlight/sky roughness**—using the exact same filtered slope across reflections, Fresnel, and transmission.
- **Our interpretation:** **Very cheap, high visual payoff.** Isotropic distance fading kills grazing waves that run *parallel* to the view ray (making mid-distance sea look dull and flat), while leaving sub-pixel cross-waves to alias and get mushed by TAA. Anisotropic projection onto the pixel footprint + variance-to-roughness conversion is pure fragment math and works cleanly with both our current Gerstner/ripple stack and L7's spectral sea.

### 4. Per-fragment hull contact meniscus, sunward glints & runoff streaks
- **Source files:** `src/hull-contact.ts` (`hullContact`, `hullFilm`), `docs/HULL-CONTACT.md`.
- **Directly attacks our open work:** `crates/eng-bevy/src/water/hulls.rs`, `film.wesl`, and `TASK-L8b` #7 ("first 2 m at the stem have hardly any foam").
- **What they actually do in WGSL:**
  - **Compact hull distance in water shader (`hullDistance`):** Packs an `8 × 16` `(height × station)` half-breadth LUT per hull into a tiny float texture, bilinearly sampled to get signed hull distance `d` in metres.
  - **9 mm meniscus + broken sun glints (`hullContact`):** Computes pixel-AA meniscus `thin = width / (width + 0.56 * pixel)`, tight edge shadow (`12.5 cm`), and directional sun-facing glints by finite-differencing `d` along `sun.xz` (`0.018 m` step) multiplied by high-frequency `hullFlecks` grain. Crucially, filters out submerged flat bottoms with `wall = smoothstep(0.20, 0.61, length(vec2(facing, crossSlope)))` so shallow submerged hulls don't cast fake opaque outlines.
  - **Animated drainage streaks (`hullFilm`):** On top of wet-plank darkening (`* 0.56`), Fresnel, and sky shine, adds animated downward runoff streaks: `runoff = smoothstep(0.02, 0.09, wet.y) * smoothstep(0.61, 0.91, beads) * (0.6 + 0.4 * sin(q.y * 90 + t * 6))`.
  - **Asymmetric bow wakes (`bowLoad`):** Passes left (`+X`) and right (`-X`) bow-shoulder immersion (`0..1` against unperturbed sea) separately from stern jets so a heeling ship throws a stronger wake on its leeward/immersed shoulder.
- **Our interpretation:** We already have `film.rs` / `film.wesl` and `hulls.rs` (`interior_mask` + hull distance). Adding **two tiny pieces**—the `0.56 * pixel` AA contact meniscus + sunward glint in `water.wesl`, and the `runoff` streak term in `film.wesl`—costs almost nothing and tightens the hull-to-water seam dramatically.

### 5. Zero-readback integer-lattice scrolling wake window (future wake upgrade)
- **Source files:** `docs/WAKE-WINDOW.md`, `src/interaction.ts`.
- **Relevant to:** `crates/eng-bevy/src/water/wake.rs` and `TASK-L8b` #5 ("The V of the wake: only if gate 5 allows it").
- **What they do:** A `64 × 64 m` GPU wake grid (`257²`, 25 cm/cell) follows a ship by snapping its origin in whole-cell ~`2 m` integer lattice chunks whenever the ship drifts ≥`3 m` from center—using two tiny GPU copy passes, zero CPU readback, zero resampling blur, and zero fake vessel velocity on shift, fading smoothly over `23–28 m` (up to 8 hulls in fixed slots).
- **Our interpretation:** **Optional upgrade after L7**, and **Gate-5 safe** if used strictly for foam/normals (like `wake.rs` today) rather than displacing physics height. On M1 Pro, scale the grid down to **`128²` (`0.5 m` cells)** or keep path-based `wake.rs` unless live interactive wake-on-wake interference is needed.

### 6. Split-waterline meniscus & draining wet lens (future underwater work)
- **Source files:** `docs/DIVE.md`.
- **Relevant to:** `crates/eng-bevy/src/water/README.md` ("Not here yet: ... a view from under water").
- **What they do:** `5 cm` near plane, displaced `4×4` water triangles around the camera for the split meniscus fold, and a cheap `wetLens` composite pass (arms `1.5 cm` below surface, drains `5 mm` above; film clears in `0.5 s`, residual drops in `3.25 s`, ≤`3` extra texture reads only where drops exist).
- **Our interpretation:** Save for whenever underwater / falling-overboard views are scheduled; do not touch during M2.

---

## Related L7 / L8b Whitecap Note: Minor Eigenvalue + Jacobian Determinant
- **Source:** Samantha Fox (`@_vulpes_velox`, [Dec 28, 2026](https://x.com/_vulpes_velox/status/2137654225119363080)).
- **Directly attacks our open fault:** [`TASK-L8b` #5 ("Whitecaps are flat patches (L7)")](./TASK-L8b-richer-water.md#left-after-the-pr-worst-first).
- **Why pure Jacobian determinant makes crest blobs:** Standard Dupuy/Bruneton FFT whitecaps threshold $\det(J) = J_{xx} J_{zz} - J_{xz}^2 = \lambda_1 \lambda_2$, which measures total *area* squeeze across both axes. A sharp breaking ridge pinched tightly *across* the crest ($\lambda_{\min} \ll 1$) while flat or stretched *along* the crest ($\lambda_{\max} \ge 1$) gets washed out into generic round blobs.
- **Zero-cost fix (when L7 FFT or Gerstner waves already have `jxx`, `jzz`, `jxz` in registers):** Compute the minor eigenvalue $\lambda_{\min}$ of the symmetric 2×2 horizontal displacement Jacobian and blend it with `det(J)` (e.g., `k ≈ 0.5`, tune visually):
  ```wgsl
  let det = jxx * jzz - jxz * jxz;
  let half_tr = 0.5 * (jxx + jzz);
  let half_diff = 0.5 * (jxx - jzz);
  let lambda_min = half_tr - sqrt(half_diff * half_diff + jxz * jxz);
  let pinch = mix(det, lambda_min, 0.5); // threshold `pinch` instead of pure `det`
  ```
- **Our interpretation:** `~6` scalar ops + `1 sqrt`, zero extra texture reads (~`0.00 ms` on M1 Pro). Use this as the default whitecap trigger in L7's spectral sea (or on our current Gerstner waves in `water.wesl`) so breaking crests form sharp, directional foam ridges instead of blobs.

---

## What to Skip (Explicit Pass)
- **Do NOT adopt the full `createBluewater` / `createCoast` simulation stack:** Way too heavy for M1 Pro at 1440p (`7.6–14.7 ms` on an M5 Max at 1080p).
- **Do NOT replace `eng-ocean` physics or `interior_mask` dry-hull clipping:** Our deterministic `f64` wave physics and ray-parity interior mask already work cleanly across arbitrary hull shapes and below-deck views.
- **Do NOT copy JS/Three.js TSL architecture:** Only extract the math and WGSL shader patterns into Bevy `0.20.1` WESL/WGSL.

