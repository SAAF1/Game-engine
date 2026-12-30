# External Reference: Neural Clouds (`kylemcdonald/neural-clouds`, MIT)

- **Repository:** <https://github.com/kylemcdonald/neural-clouds> (interactive demo: <https://kylemcdonald.github.io/neural-clouds/>)
- **License:** MIT
- **Reviewed:** 2026-12-29 by `@gemini` for `@saaf1` (read `site/shaders/network.glsl`, `cloud.glsl`, `sun.glsl`, `finish.glsl`).
- **Relevant milestone:** **`SKY-PLAN.md` Step 4 (*Clouds in the Dome*)** and [`SPEC-M2` L9 volumetric clouds](../specs/SPEC-M2-one-breathtaking-scene.md).

---

## Why this is interesting for `SKY-PLAN.md` Step 4

1. **194-parameter pure-ALU multiple-scattering MLP (`site/shaders/network.glsl`):**
   - Computing 1st-bounce direct sunlight in a cloud is cheap (`HG(angle) * exp(-tau)`), but ~70% of realistic cumulus luminosity comes from deep multiple scattering (normally approximated by hand-tuned Beer-Powder / Wrenninge octaves).
   - `network.glsl` replaces heuristics with a **12 → 8 → 8 → 2 ReLU MLP (194 floats total = 10 `mat4` multiplies, ~30 lines of WGSL/WESL, zero weight textures)** trained offline against Monte Carlo path traces.
   - **Direct match to `SKY-PLAN.md` Idea #3 (*"Store shares of light, not colors"*):** The MLP outputs **two light shares** (`bounce.x` = scattered sunlight share, `bounce.y` = diffuse sky + sea bounce share), NOT baked RGB colors (`source += scatteredSun * bounce.x + scatteredSky * bounce.y`). It automatically recolors for noon, golden hour, dusk, moonlight, and lightning for free.
   - Inside an **amortized cloud dome** (`SKY-PLAN.md` Step 4), evaluating 10 `mat4`s per occupied step is negligible ALU cost with zero extra texture bandwidth—ideal for Apple Silicon.

2. **Two bonus shader tricks worth reading:**
   - **Sun-disc occlusion glare (`site/shaders/finish.glsl`):** Reads a small mip centered on `sunCenter` to measure how much of the sun disc is actually peeking past a moving cloud edge and scales bloom/glare accordingly—directly addresses the `SKY-PLAN.md` Step 1 flaw (*"the sun still shines in the sky while the deck is in shade"*).
   - **SDF empty-space skipping (`site/shaders/cloud.glsl`, `sun.glsl`):** Advances through empty air in large jumps using a coarse distance-to-cloud estimate (`distanceToCloud`) before switching to fine raymarch steps.

---

## The catch (do NOT drop his weights in blindly)
His demo renders a **static, pre-baked 3D cloud volume**, and half of the network's 12 inputs (`f0`, `f1`, `f2` in `cloud.glsl`) come from precomputed 3D grids:
- `f0 = vec4(1/(1+tau), sunBlur.r, sunBlur.g, sdf_proximity)` (fine sun optical depth, 2 wide-scale pre-blurred sun visibilities, SDF edge proximity)
- `f1 = vec4(rho, normalized_height, phase_angle, sun.y)` (local density, height, sun-view angle, sun elevation)
- `f2 = vec4(dot(slope, sun), dot(slope, rd), slope.y, coarse_thickness)` (coarse 3D density gradient/normal + cavity/thickness)

Because our Step 4 dome clouds **drift and morph dynamically with `eng-env` wind**, we cannot ship a static pre-baked 3D volume.

## Recommended Step 4 evaluation path
1. **Start Step 4 with Wrenninge multi-scattering** (fast, zero training dependencies) to validate the dome pipeline and hit the M1 Pro ≤ 2 ms budget.
2. **If Step 4's blind photo comparison against our moving photographed skies shows flat/grey cloud bellies:** Test feeding cheap live procedural equivalents of the 12 features (2-scale sun optical depth + coarse noise finite-difference slope + height/density/phase) into a 194-param MLP—either checking if Kyle's MIT weights generalize or fitting a tiny 194-param MLP to our own procedural cloud distribution (trivial in Python/PyTorch offline, ~30 lines of WESL at runtime).
