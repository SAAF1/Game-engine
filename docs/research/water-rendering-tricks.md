# Computational Water Rendering Tricks for M1 Pro

*Companion to `docs/research/round23/` (simulation architecture). This note focuses strictly on **rendering and shading** shortcuts — turning sea pixels photorealistic inside a tight Apple Silicon fragment budget.*

**Target hardware & bottleneck:** Apple M1 Pro (16 GB UMA, TBDR Metal GPU, `wgpu`/`naga` backend), `2560x1440` output (typically rendered around `1707x960` ~1.64M pixels and upscaled), `16.7 ms` total frame budget (`<= 4 ms` sea budget in a storm battle). On this target, water cost is dominated by **fragment ALU, texture bandwidth, register pressure, and transparent overdraw**, not vertex displacement.

**Provenance labels:** `[read]` = verified directly in the cited paper/talk/doc during this survey; `[remembered]` = established graphics practice not re-opened verbatim here; `[guess]` = estimate or engineering hypothesis for our M1 Pro target (must be measured on hardware).

---

## Top 5 — Highest Realism-per-Millisecond Bets (Steal First)

| Priority | Trick | Primary Lever | Why It Wins on M1 Pro |
| :--- | :--- | :--- | :--- |
| **1** | **3-Tier Non-Branching Ring Pipelines + `f16` Fragment Math + Opaque-First HSR** | Fragment ALU, register occupancy, warp divergence, overdraw | `[guess]` Largest immediate ms drop without touching look; lets TBDR HSR kill 100% of hull-occluded sea pixels and doubles ALU rate / halves register pressure where `SHADER_F16` is enabled. |
| **2** | **Bruneton Geometry -> Normal -> BRDF Collapse + Dupuy-Bruneton Mipmapped Whitecaps** | Distant aliasing + texture taps | `[read]` Collapses sub-pixel waves and whitecap coverage into hardware-filtered moments; distant sea becomes both *faster* and *more realistic* (silky anisotropic sun path, zero horizon shimmer). |
| **3** | **1-Tap Sun-Direction Height Self-Shadowing + 4-Line Wave-Crest SSS** | "Plastic sheet" lighting failure | `[read]` Plunges storm troughs into dark navy without rendering the sea into shadow maps, while giving thin backlit crests translucent emerald glow for ~6 ALU ops. |
| **4** | **Chermain GGAA / Deliot-Belcour Binomial Glints + Inline Laplacian Foam Blending** | Specular sparkle & foam lace crispness | `[read]` Diamond-sharp sun glints at 1 spp (`512 KiB` LUT or analytical binomials) and infinite non-repeating foam lace from one small texture without mushy crossfade contrast loss. |
| **5** | **Half-Res Dual-Source Reflections + Gloss-Weighted Upsample + Pre-Integrated Sky/Depth LUTs** | Reflection & refraction bandwidth (~4x cut) | `[read]` Keeps reflected ship silhouettes crisp on moving waves while replacing per-pixel sky scattering and volumetric depth integration with single bilinear LUT taps. |

---

## 1. Slash Fragment Cost 3x–10x (M1 Pro & Bandwidth Exploits)

### 1.1 Three Non-Branching Ocean Ring Pipelines
* **Mechanism:** `[remembered]` Do not pack near, mid, and horizon water shading into one uber-shader with `if (dist < 60.0)` branches. On SIMT/SIMD GPUs, any single divergent pixel in a quad/threadgroup forces the entire group through the slow path and locks worst-case register allocation for the whole mesh. Instead, draw the sea as **three separate concentric ring meshes bound to three separate compiled pipelines**:
  * **Near (`0–60 m`):** Refraction, Beer-Lambert depth tint, 3D foam (POM + micro-shadow), micro-glints, crest SSS, wake flow.
  * **Mid (`60–300 m`):** Normal map + LEAN/Bruneton slope variance + Fresnel/sky LUT + crest SSS + wake mask. *No* refraction, *no* POM.
  * **Far (`> 300 m` to horizon):** Analytical Bruneton BRDF + pre-filtered whitecap moments + horizon fog (~2 texture taps total).
* **Seam discipline:** Match the effective roughness (`sigma^2`) and foam coverage across ring boundaries using a short `5–10 m` overlap/blend band driven purely by distance, never a hard switch.
* **Risk:** Adds 2 extra draw calls (negligible) and requires keeping shared BRDF/fog constants identical across the 3 WGSL entry points.

### 1.2 FP16 (`f16` / `half`) Throughout the Water Fragment Shader
* **Mechanism:** `[read]` Keep world positions, clip-space depth, and large world UV coordinates in `f32` (to avoid precision jitter far from origin), then cast normals, view/light vectors, Fresnel, sky LUT colors, foam weights, SSS, and Beer-Lambert terms to `f16` (WGSL `enable f16;` when `wgpu::Features::SHADER_F16` is active on Metal).
* **Why on M1 Pro:** `[read]` Apple Silicon executes FP16 ALU at up to 2x FP32 throughput and cuts per-thread register usage in half — directly improving threadgroup occupancy so the GPU can hide texture-fetch stalls in fragment-heavy ocean passes.
* **Caveat:** Guard `pow()`, `exp()`, and grazing `dot()` intermediates against `f16` underflow/overflow (max finite `f16` is `65504.0`; keep HDR specular peaks clamped or accumulate final HDR radiance in `f32`).

### 1.3 Apple TBDR Early-Z HSR & Low-Bandwidth Refraction
* **Mechanism:** `[read]` Apple GPUs are Tile-Based Deferred Renderers (TBDR) with hardware Hidden Surface Removal (HSR).
  1. **Draw all opaque ships, decks, hulls, and islands *before* the sea** with depth writes on. HSR discards 100% of ocean fragments hidden behind hulls before running the water fragment shader.
  2. **Avoid full-res framebuffer copies for refraction:** On raw Metal, TBDR programmable blending / imageblocks let a translucent pass read opaque color & depth directly out of on-chip tile SRAM. Because `wgpu` does not yet expose Metal framebuffer fetch everywhere, the portable M1 Pro shortcut is a **half-resolution (¼ pixel count) opaque scene color copy** for underwater refraction. Underwater objects are already refracted, depth-blurred, and tinted by Beer-Lambert absorption — half-res refraction is visually indistinguishable while cutting copy + fetch bandwidth by ~4x (`[guess]`).
  3. **Depth-rejection guard:** When sampling refracted UVs, compare the refracted pixel's depth against the water surface depth; if the refracted sample is *in front* of the water (e.g., a ship hull poking out of the wave), fall back to the unperturbed UV so hulls never bleed halos onto the water around them.

### 1.4 Pre-Integrated 2D Sky-Cone & Depth-Absorption LUTs
* **Mechanism:** `[remembered]` Replace expensive per-pixel atmospheric sky evaluation and underwater light transport with two tiny precomputed LUTs updated only when weather/sun changes (or every few frames):
  * **Sky Reflection Cone LUT (`64x64`, `Rgba16Float`):** Indexed by `(reflected_elevation, surface_roughness)`. Pre-convolves the sky dome + cloud band for each roughness level. Replaces multi-tap IBL / analytic atmosphere math with **1 bilinear tap**.
  * **Depth Absorb + In-Scatter LUT (`128x1` or `64x32`, `Rgba16Float`):** Indexed by `(water_ray_thickness, sun_elevation)`. Pre-integrates Beer-Lambert transmittance $e^{-\sigma_a d}$ in `.rgb` and accumulated volume in-scattering in a paired row/texture. Replaces per-pixel `exp()` + scatter integration with **1 tap**.

### 1.5 Half-Res Reflections + Gloss-Weighted Upsample + Dual-Source Temporal Reprojection
* **Mechanism:** `[read]` Full-res screen-space or planar-assisted reflections of ships/sails/clouds are brutally expensive on ocean pixels. Combine two proven techniques:
  * **Reflectivity/Gloss-Weighted Bilateral Upsampling** (*Bart Wronski, GDC 2014*): Compute reflections at half resolution (¼ pixels), then upsample using bilateral weights combining depth, normal, and **surface glossiness/reflectivity**. Prevents jaggy silhouettes around glossy water meeting rough wooden hulls or rocks.
  * **Dual-Source Temporal Reprojection** (*Stachowiak 2018*; *Eto et al., AMD, SIGGRAPH Asia 2023*): Standard TAA smears water reflections because a reflected ship moves differently on screen than the wave surface holding it. Maintain **two** reprojection candidates per pixel — one from the water surface's motion vector and one from the reflected hit point's motion vector — blend/select by luminance closeness to the current neighborhood, and variance-clamp using a lightweight À-Trous filter (with a 3x3 firefly/missing-hit cleanup pass).

---

## 2. Collapse Distant Waves & Foam Into Hardware Mipmaps

### 2.1 Seamless Geometry -> Normals -> BRDF Collapse (*Bruneton, Neyret & Holzschuch 2010*)
* **Mechanism:** `[read]` Evaluating 3–4 wave/normal cascades all the way to the horizon wastes ALU and creates shimmering specular aliasing. Bruneton et al. (Eurographics 2010) maintain a **3-tier energy-conserving ladder**:
  1. **Close:** Large waves displace vertices; smaller waves perturb normals.
  2. **Mid:** As mesh triangles grow larger than a wave band, fade displacement to 0 and keep that band in normals.
  3. **Far:** As normal-map texels shrink below a pixel footprint, fade normal perturbation to 0 and transfer that band's exact analytical slope variance $(\sigma_x^2, \sigma_y^2)$ into a **Ross / Cox-Munk anisotropic BRDF** (or anisotropic GGX roughness).
* **Why it's magic:** Energy is strictly conserved across distance — distant sea never turns into a flat plastic mirror and never buzzes with sub-pixel noise, while dropping from multi-cascade fetches to a single analytical BRDF evaluation.

### 2.2 Linearly Pre-Filterable Ocean Whitecaps (*Dupuy & Bruneton 2012*)
* **Mechanism:** `[read]` Computing whitecaps with `smoothstep(t0, t1, jacobian)` in the fragment shader is non-linear: mipmapping the Jacobian texture first destroys peaks, while not mipmapping causes severe aliasing at distance. Dupuy & Bruneton (SIGGRAPH Asia 2012) pack the first two moments of the folding metric — mean $J$ and second moment $J^2$ (or slope + folding moments) — into mipmapped channels and let **GPU hardware mipmap generation** filter them linearly. In the fragment shader, recover $\mu = \mathbb{E}[J]$ and $\sigma^2 = \max(\mathbb{E}[J^2] - \mu^2, \epsilon)$, then compute the exact fraction of the pixel footprint above the breaking threshold via a cheap Gaussian CDF / `erfc` approximation.
* **Why it's magic:** Distant storm whitecaps stay rock-solid and physically accurate across kilometers at 1 mipmapped texture fetch.

### 2.3 Temporal Normal Distribution Functions (*KIT 2020*)
* **Mechanism:** `[read]` Fast-moving capillary ripples blur across a single `1/60 s` exposure, softening sharp glints into realistic directional streaks. Rather than running multi-sample temporal motion blur on water, *Temporal Normal Distribution Functions* (KIT 2020) analytically fold the time-derivative of surface slope over the shutter interval into the NDF's 2D covariance matrix (adding a directional variance term along the wave travel velocity).
* **Why it's magic:** Motion-blurred storm chop at 1 sample/pixel with zero extra frames or loops.

---

## 3. Sun Glints & Infinite Detail From Tiny Textures

### 3.1 Alias-Free Micro-Glints & Projected-Half-Vector Specular AA
* **Three tiers from richest to cheapest:**
  1. **Geometric Glint Anti-Aliasing with Normal Map Filtering** (*Chermain et al., I3D / PACMCGIT 2021*) `[read]`: Uses `textureGrad` over a **`512 KiB`** 1D tabulated slope-distribution texture paired with LEAN slope correlation $\rho$. Produces sparkling, temporally coherent sun glints that seamlessly merge into smooth GGX at large footprints; reported at **0.6–4.2% overhead** on an RTX 2080.
  2. **Distributed Binomial Glints on Anisotropic Grids** (*Deliot & Belcour 2023*) `[read]`: Analytically evaluates discrete micro-facet counts using binomial distributions over anisotropic cells — up to **5x faster** than earlier glint methods with tiny memory footprint.
  3. **Zero-Memory Procedural Glints** (*Zirr & Kaplanyan, I3D 2016*) `[read]` or **6-Line Specular AA Fallback** (*Tokuyoshi & Kaplanyan 2019*) `[read]`: If a full glint model is too heavy for mid-ring water, add projected half-vector screen derivatives directly into roughness:
     ```wgsl
     let dhdx = dpdx(H);
     let dhdy = dpdy(H);
     let variance = min(0.5 * (dot(dhdx, dhdx) + dot(dhdy, dhdy)), 0.18);
     let rough_aa = sqrt(rough * rough + variance);
     ```
     Kills single-pixel firefly sparkling across waves in ~6 instructions.

### 3.2 Infinite Non-Repeating Foam & Ripples Without Mushy Blends
* **The problem:** `[read]` Blending two scrolling foam or ripple layers linearly (`mix(A, B, 0.5)`) slashes variance by half ($\operatorname{Var}(\frac{X+Y}{2}) = \frac{1}{2}\operatorname{Var}(X)$ for uncorrelated taps), turning crisp foam lace and sharp ripples into flat gray mud right in the middle of every crossfade.
* **Three battle-tested fixes:**
  * **Inline GPU-Friendly Laplacian Texture Blending** (*arXiv:2502.13945, Feb 2025*) `[read]`: Approximate a 2–3 level Laplacian pyramid **inline using standard hardware mipmaps** (`L0 = mip0 - mip1`, `L1 = mip1 - mip2`, `base = mip2`). Blend coarse low-frequency color with a wide smooth mask and high-frequency foam bubbles/ripples with a tight sharp mask. **Zero offline precomputation**, zero ghosting, preserves full contrast across wide transitions.
  * **Practical Real-Time Hex-Tiling** (*Mikkelsen, JCGT 2022*, adapting *Heitz & Neyret, HPG 2018*) `[read]`: Tiles a single small texture on an equilateral-triangle/hex lattice with per-cell random UV offsets (3 taps). For normal maps, skips offline histogram LUT precomputation completely and applies a cheap contrast curve to the barycentric blend weights.
  * **3-Channel RGB Multi-Ramp Foam Blending** (*Assassin's Creed III*) `[remembered]`: Pack 3 densities of foam (fine lace, mid bubbles, dense crest froth) into the `R`, `G`, `B` channels of a single texture and erode them smoothly against the scalar foam coverage value — one texture fetch gives continuously evolving foam thickness instead of an alpha-faded white sticker.

### 3.3 Phase-Jittered Dual-Phase Flowmaps (*Vlachos SIGGRAPH 2010; Uncharted GDC 2012*)
* **Mechanism:** `[read]` Advect wake foam and micro-ripples along ship wakes and currents using two UV layers offset by half a cycle (`frac(t)` and `frac(t + 0.5)`), **plus** add a low-frequency noise texture to `t` per pixel:
  ```wgsl
  let phase_jitter = textureSample(noise_tex, samp, world_xz * 0.05).r;
  let t0 = fract(time_cycle + phase_jitter);
  let t1 = fract(time_cycle + phase_jitter + 0.5);
  let blend = abs(2.0 * t0 - 1.0);
  ```
  Adding `phase_jitter` desynchronizes the cycle reset spatially so the player never sees the whole wake "breathe" or pulse in unison. Pair with the Laplacian blend above so the mid-cycle crossfade stays crisp.

---

## 4. Fake Expensive 3D Optics in 4–10 Lines of Shader Math

### 4.1 4-Line Wave-Crest Subsurface Scattering (*Sea of Thieves* SIGGRAPH 2018 / *Crest Ocean*)
* **Mechanism:** `[read]` Backlit ocean waves glow translucent turquoise/emerald near thin aerated crests. Approximate volumetric transmission in ~6 ALU ops:
  ```wgsl
  let scatter_dir = normalize(-sun_dir + N * sss_distortion);
  let back_lit = pow(saturate(dot(V, scatter_dir)), sss_power);
  let thin_crest = saturate((world_y - trough_y) * inv_wave_height) * (1.0 - N.y * N.y);
  let sss_radiance = sun_color * sss_tint * back_lit * thin_crest;
  ```
* **Why it's magic:** Adds immediate depth and backlit storm realism without raymarching a single step.

### 4.2 1-Tap Sun-Direction Wave Self-Shadowing (Horizon Mapping Shortcut)
* **Mechanism:** `[remembered]` Rendering the ocean mesh into directional shadow maps is prohibitively expensive, yet unshadowed storm troughs look bright and fake. Since the ocean heightfield is already in a GPU texture, take **1 or 2 height taps** offset horizontally toward the sun (`uv + sun_dir.xz * step_m`) and test whether an upwind crest blocks the sun:
  ```wgsl
  let h_upwind = sample_wave_height(world_xz + sun_dir.xz * step_m);
  let slope_to_crest = (h_upwind - world_y) / step_m;
  let self_shadow = smoothstep(sun_tan_elev + 0.08, sun_tan_elev - 0.08, slope_to_crest);
  ```
  (`sun_tan_elev = sun_dir.y / max(length(sun_dir.xz), 1e-3)`.)
* **Why it's magic:** Costs 1–2 texture taps and immediately plunges deep storm troughs into cold navy shadow while crests catch direct sunlight.

### 4.3 4-Line Screen-Space Analytic Caustics (*Evan Wallace WebGL Water*)
* **Mechanism:** `[read]` When shading submerged hull planking, rocks, or shallow seabed, project the water surface point `old_pos` along the refracted sunlight vector onto the underwater surface to get `new_pos`, then use hardware screen-space derivatives to compute the ratio of incoming to focused light area:
  ```wgsl
  let old_area = length(dpdx(old_pos)) * length(dpdy(old_pos));
  let new_area = length(dpdx(new_pos)) * length(dpdy(new_pos));
  let caustic = saturate((old_area / max(new_area, 1e-4)) * caustic_scale);
  ```
* **Why it's magic:** True wave-driven lensing filaments across underwater hulls and sandbars with **zero photon map and zero extra render target**. Optionally run 3 slightly offset IORs (or a small chromatic UV shift) for faint RGB dispersion in shallow sunlit water.

### 4.4 Single-Pass Additive Thickness + Narrow-Range Surface Fusion (*NVIDIA GDC 2010; Truong & Yuksel 2018*)
* **Mechanism:** `[read]` For dense bow splashes, falling water clumps, and green water rushing over decks:
  1. Splat fluid particles into a **half-res depth buffer** and an **additive thickness buffer** (`R16Float`).
  2. Smooth the depth buffer with a **narrow-range bilateral filter** (clamps depth differences so foreground splashes never blur into background ocean).
  3. Reconstruct normals from smoothed depth and shade the fused fluid once using Beer-Lambert absorption (`exp(-sigma * thickness)`) + Fresnel + sky LUT.
* **Why it's magic:** Turns discrete splash particles into cohesive, glossy liquid sheets in one half-res screen pass.

### 4.5 Vertex-Lift + 4-Step Parallax Occlusion (POM) Foam + Cast Micro-Shadow
* **Mechanism:** `[remembered]` On the **near ring only (`< 40 m`)**, slightly lift ocean vertices (`+2–5 cm`) where thick foam accumulates, run **4 steps of Parallax Occlusion Mapping** against a single-channel foam height map, and take **1 height tap offset toward the sun** to darken the water immediately beneath the foam rim.
* **Why it's magic:** Gives thick foam meringue-like 3D relief and contact shadow on the water so it stops reading as painted-on white decals.

### 4.6 6-Way Lightmaps for Spray Plumes & Breaking Mist
* **Mechanism:** `[remembered]` Bake directional transmittance of spray/mist cards from 6 cardinal directions (`+X, -X, +Y` in texture A; `-Y, +Z, -Z` in texture B). At runtime, dot the light direction (sun, moon, or nearby cannon flash) with the 3 facing channels.
* **Why it's magic:** Gives volumetric, self-shadowed spray sheets and windblown spindrift that react dynamically to golden hour, overcast, moonlight, and gunfire at standard billboard cost.

---

## 5. Overhanging Breaking Waves & 3D Splashes Without Real-Time 3D Fluids

### 5.1 Baked 1D Cross-Section Deformation + Analytic Derivatives + UV-Compensation (*Horizon Forbidden West*, Hugh Malan, SIGGRAPH 2022)
* **Mechanism:** `[read]` A curling breaking wave behaves largely like a **2D cross-section translating along a wave front**. Guerrilla Games baked a single animated cross-section into three tiny 2D textures (`U` = back-to-front across the wave, `V` = breaking age):
  1. **Position offset texture (`RGB` = XYZ displacement from flat surface)** — encodes the full overhanging curl *including the inner tube*.
  2. **Partial-derivative texture** — gives exact analytical tangents/normals on the curling lip with zero finite-difference artifacts.
  3. **UV-offset compensation texture** — counters triangle stretching around the sharp lip so foam textures never smear.
  * One single breaking-wave deformation set powered **every breaking wave in the entire game**, modulated along the wavefront by a 1D variation texture that fades strength to zero to create natural unbroken gaps.
* **Bonus 3D splash baking trick from the same talk:** `[read]` For localized 3D Houdini splashes/eddies (which have disconnected droplets and arbitrary topology), Guerrilla wrapped the fluid in a hemisphere and pulled vertices inward along **Coulomb's-law electrostatic field lines** (*van Overveld & Wyvill 2004*). Because electric field lines never cross and reach deep concavities, arbitrary 3D splashes bake cleanly into a smooth 3D deformation flipbook without mesh topology breaks.

---

## 6. Rendering Tens of Thousands of Individual Water Droplets Cheaply

Most of Sections 1–5 target the **continuous sea sheet**. Drawing discrete flying water droplets (bow spray beads, crest spindrift, splash arcs, rain) hits a completely different set of GPU bottlenecks on M1 Pro:

* **The 2x2 pixel quad tax (`[remembered]`):** Hardware rasterizers always execute fragment shaders in 2x2 pixel quads. A 1-pixel droplet runs 4 fragment invocations and throws 3 helper lanes away (75% wasted ALU + bandwidth).
* **Alpha sorting (`[remembered]`):** Sorting 50,000 transparent sprites back-to-front per frame burns both CPU/GPU compute and memory bandwidth.
* **Transparent overdraw (`[remembered]`):** Stacked spray clouds defeat M1 Pro's opaque Hidden Surface Removal (HSR) and flood tile bandwidth.

### 6.1 Compute-Shader Point Splatting for `<= 2 px` Droplets (Kills the 2x2 Quad Tax)
* **Mechanism:** `[remembered]` Roughly 80–90% of storm droplets project to `<= 2x2` screen pixels. Skip the hardware triangle rasterizer for them completely:
  1. Run one compute pass over the droplet buffer (`pos`, `vel`, `radius`, `energy`).
  2. Project `pos` to screen pixel `(px, py)` and test `clip_z` once against the opaque + sea depth buffer.
  3. Accumulate the droplet's glint luminance directly into an additive full-res or half-res `R16Float` / `Rgba16Float` (or `u32` fixed-point `atomicAdd`) spray-glint buffer, then composite once onto the HDR buffer.
* **Why it's magic:** `[guess]` Eliminates triangle setup, clipping, sorting, and the 75% 2x2 helper-lane tax. Lets M1 Pro draw `100,000+` crisp pinpoint sunlit droplets in a fraction of a millisecond.

### 6.2 Three-Tier Droplet LOD (Hero Beads / Cluster Cards / Glint Specks)
* **Mechanism:** `[remembered]` Never spend the same primitive budget at 2 m and 40 m:
  * **Near (`< 8 m`, camera / deck / bow — ~1,000–3,000 hero drops):** Single-triangle analytic refractive sphere impostors (6.3).
  * **Mid (`8–50 m` — ~2,000–4,000 quads):** **Multi-droplet cluster cards** — each quad samples a crisp, high-contrast atlas containing **20–30 distinct individual droplets** of varying sizes, randomly rotated and stretched along the flight velocity. Cuts primitive count by **~20x** while still reading as discrete flying beads rather than foggy smoke.
  * **Far (`> 50 m`) & fine spray halo:** Half-res 6-way lit mist sheets (4.6) paired with compute-splatted 1-px specular glint specks (6.1).

### 6.3 Single-Triangle Analytic Crystal Spheres (For Hero Drops `< 8 m`)
* **Mechanism:** `[remembered]` Draw each hero droplet as **1 oversized triangle** instead of a 2-triangle quad (halves vertex processing), pulling `(pos, vel, radius)` from a storage buffer via `vertex_index` (no vertex buffer):
  ```wgsl
  // uv in [-1, 1] across the inscribed circle of the oversized triangle
  let r2 = dot(uv, uv);
  if (r2 > 1.0) { discard; }
  let nz = sqrt(1.0 - r2);
  let n_view = vec3<f16>(f16(uv.x), f16(uv.y), f16(nz));
  // 1-tap half-res background refraction + Fresnel + sun glint
  let refr_uv = screen_uv + vec2<f32>(n_view.xy) * refr_strength;
  let bg = textureSampleLevel(half_res_scene_color, linear_samp, refr_uv, 0.0).rgb;
  let fresnel = pow(1.0h - n_view.z, 5.0h);
  let spec = pow(saturate(dot(n_view, half_vec_view)), 64.0h);
  ```
* **Why it's magic:** Produces sharp, crystal-clear refracting water beads flying past the camera and over decks for ~15 `f16` ALU ops and 1 half-res texture tap.

### 6.4 Velocity-Stretched Motion Streaks (1 Primitive = ~10 Drops of Visual Weight)
* **Mechanism:** `[remembered]` At `60 FPS` (`1/60 s` shutter), a storm droplet moving at `10–18 m/s` physically travels `16–30 cm` during a single exposure. Real camera footage shows thin glistening streaks, not frozen round dots (which also strobe badly between frames).
* **Implementation:** Project both `pos` and `pos - vel * shutter_dt` to screen space, expand the triangle/quad width by `max(radius_px, 0.75)` perpendicular to screen velocity, and taper alpha smoothly at both tips.
* **Why it's magic:** Looks *more* photorealistic in motion while letting you spawn **5x–10x fewer primitives** for the same perceived storm density.

### 6.5 Order-Independent Additive Glints (Zero Sorting)
* **Mechanism:** `[remembered]` Against dark storm water, wet hulls, or overcast skies, backlit and side-lit droplets read primarily as bright specular highlights rather than opaque paint. Rendering mid/far droplets and compute-splatted specks with **pure additive blending** (`SrcAlpha`, `One` or `One`, `One`) requires **zero back-to-front sorting** and produces clean, sparkling storm spray with no dark alpha-halo artifacts.

### 6.6 Split Pass: Half-Res Coherent Splash Core + Full-Res Crisp Beads
* **Mechanism:** `[remembered]` Pair Section 4.4 with Sections 6.1–6.4:
  * Run the **half-res additive thickness + narrow-range depth fusion pass** (4.4) *only* on the dense liquid core (thick green water / bow sheet tearing away from the hull) so clumps merge into continuous glossy water at ¼ pixel cost.
  * Layer **full-res compute-splatted specks + cluster cards + hero beads** on top for the crisp flying fringe. You get heavy coherent liquid *and* razor-sharp individual droplets without paying full-res cost on either.

---

## Primary Verified References

1. **Bruneton, E., Neyret, F., & Holzschuch, N. (2010).** *Real-time Realistic Ocean Lighting using Seamless Transitions from Geometry to BRDF.* Eurographics 2010. <https://maverick.inria.fr/Publications/2010/BNH10/index.html>
2. **Bruneton, E. & Neyret, F. (2011).** *A Survey of Non-linear Pre-filtering Methods for Efficient and Accurate Surface Shading.* IEEE TVCG. <https://maverick.inria.fr/Publications/2011/BN11/surveyTVCG.pdf>
3. **Dupuy, J. & Bruneton, E. (2012).** *Real-time Animation and Rendering of Ocean Whitecaps.* SIGGRAPH Asia 2012. <https://www.researchgate.net/publication/262402999_Real-time_Animation_and_Rendering_of_Ocean_Whitecaps>
4. **Chermain, X., Claux, F., & Mérillou, S. (2021).** *Real-Time Geometric Glint Anti-Aliasing with Normal Map Filtering.* I3D / PACMCGIT 2021. <https://igg.unistra.fr/People/chermain/assets/pdf/Chermain2021RealTime.pdf>
5. **Deliot, T. & Belcour, L. (2023).** *Real-Time Rendering of Glinty Appearances using Distributed Binomial Laws on Anisotropic Grids.* <https://www.researchgate.net/publication/371413927_Real-Time_Rendering_of_Glinty_Appearances_using_Distributed_Binomial_Laws_on_Anisotropic_Grids>
6. **Temporal Normal Distribution Functions (2020).** KIT IVD. <https://cg.ivd.kit.edu/publications/2020/tndf/tndf.pdf>
7. **Malan, H. (Guerrilla Games, SIGGRAPH 2022).** *Rendering Water in Horizon Forbidden West.* Advances in Real-Time Rendering. <https://advances.realtimerendering.com/s2022/SIGGRAPH2022-Advances-Water-Malan.pdf>
8. **Eto, K., Meunier, S., Harada, T., & Boissé, G. (AMD, SIGGRAPH Asia 2023).** *Real-Time Rendering of Glossy Reflections Using Ray Tracing and Two-Level Radiance Caching* (dual-source reprojection + À-Trous cleanup). <https://gpuopen.com/download/SA2023_RealTimeReflection.pdf>
9. **Wronski, B. (GDC 2014).** *Screen Space Reflections: Filtering and Up-Sampling.* <https://bartwronski.com/2014/03/23/gdc-follow-up-screenspace-reflections-filtering-and-up-sampling/>
10. **NVIDIA (GDC 2010).** *Screen Space Fluid Rendering for Games.* <https://developer.download.nvidia.com/presentations/2010/gdc/Direct3D_Effects.pdf>
11. **Mikkelsen, M. (JCGT 2022).** *Practical Real-Time Hex-Tiling* (building on Heitz & Neyret, HPG 2018). <https://jcgt.org/published/0011/03/05/paper.pdf>
12. **GPU-Friendly Laplacian Texture Blending (2025).** arXiv:2502.13945. <https://arxiv.org/html/2502.13945v1>
13. **Heckel, M. (2024), citing Evan Wallace's WebGL Water Caustics (`dFdx`/`dFdy` area ratio).** *Shining a light on Caustics with Shaders and React Three Fiber.* <https://blog.maximeheckel.com/posts/caustics-in-webgl/>
14. **Vlachos, A. (Valve, SIGGRAPH 2010) & Gonzalez-Ochoa, C. (Naughty Dog, GDC 2012).** Flowmaps & phase-jittered water advection (*Water Flow in Portal 2*; *Water Technology of Uncharted*).
