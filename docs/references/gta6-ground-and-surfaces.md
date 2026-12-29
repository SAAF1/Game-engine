# Technique Reference: GTA VI Ground & Micro-Surface Rendering (`firtoz` / Leonida Unfolded)

- **Source:** [`@firtoz` deep dive ("How GTA VI renders the ground")](https://x.com/firtoz/status/2137480112027091267) (reproduced in WebGPU in *Leonida Unfolded*; foundational references: Joey de Vries parallax mapping, Natalya Tatarchuk POM).
- **Reviewed:** 2026-12-29 by `@gemini` for `@saaf1`.
- **Status:** **High-ROI raster technique reference** for [`crates/eng-bevy/src/surface/`](../../crates/eng-bevy/src/surface/README.md), shadow grounding, wet specular occlusion, shores, and land terrain. Every technique below is low-cost raster math well suited to Apple Silicon (M1 Pro / M1) and scales cleanly to RTX 4090.
- **Key insight:** Although demonstrated on dirt/gravel roads and a 16-triangle pebble, **every one of these techniques generalizes far beyond dirt**—to wooden ship decks, planked hulls, wetness/puddles/snow, rust/peeling paint/moss, stone boathouses, sailors' boots, crates, coiled ropes, and M3/M6 terrain.

---

## 1. Power-Sharpened Height-Based Material Blending

### How it works
Linear blending (`0.6 * dirt + 0.4 * gravel`) makes raised features look ghostly/transparent. Instead:
1. Store coarse layer weights in a small splat texture (e.g. `4×4` RGB + remainder) and/or **per-vertex paint** + paint-strength weight.
2. For each of up to 4 layers $i$, read its packed height $h_i \in [0, 1]$ (with per-material start/strength settings) and compute a score:
   $$s_i = w_i \cdot h_i$$
3. **Normalize by the winning score** so the highest layer is `1.0` and rivals are $< 1.0$:
   $$\hat{s}_i = \frac{s_i}{\max_j s_j}$$
4. **Raise each normalized score to a per-material sharpness exponent $p_i$** (e.g., $3.3$–$6.7$), add a small bias, normalize, and clamp:
   $$w'_i = \frac{\hat{s}_i^{p_i}}{\sum_j \hat{s}_j^{p_j}}$$
   *Example from the article:* Even when dirt has *higher* vertex paint (`44.7%` vs `37.5%` gravel), a high stone (`h = 0.94`) beats dirt (`h = 0.49`): `1^3.33 = 1.0` vs `0.62^6.67 ≈ 0.04` → **`96.1%` gravel on the stone top**, dropping sharply to dirt a few pixels away—producing crisp, organic material boundaries from smooth coarse vertex paint!

### Utility for our engine (beyond dirt)
- **Practically free (~0 ms, a few ALU ops in [`surface.wesl`](../../crates/eng-bevy/src/surface/surface.wesl)):**
  - **Wetness, puddles, mud, frost & snow on decks and quays:** Rainwater, slush, sand, and salt crust fill *plank caulking seams, wood grain grooves, and mortar joints* first while raised plank tops and cobblestones poke through cleanly.
  - **Wear, grime, peeling paint, rust & moss:** Chipped hull paint breaks along raised plank edges; rust sits inside iron pits while high rivets stay metallic; moss/algae creeps out of deep boathouse mortar lines instead of looking airbrushed.
  - **Shores & terrain (View C, G8 Land, M6 Worlds):** Crisp pebble-to-wet-sand and rock-to-grass boundaries without "2010 blurry splat-map" look.

---

## 2. Two-Tier Parallax (`SPX` 1-Step vs. `PXM` 5-Step Dominant-Layer POM)

### How it works
Fake genuine 3D relief on completely flat triangles by offsetting texture UVs along the tangent-space view ray:
- **Cheap tier — `SPX` (1-step correction):** Compute view-angle sideways span (`scale × sin(θ)`). Jump halfway (`0.5 × span`) to where a full-height feature would lie, read weighted heights there, and pull back once by `0.70 × span × (1 - height)`. Good for mid-distance or subtle relief.
- **Close-up tier — `PXM` (5-step jittered POM on dominant layer only):**
  - Pick **only the single layer with the largest weight $w$** at that pixel and ray-march **5 steps** with slight per-pixel step jitter to break banding.
  - Interpolate linearly between the last above-surface sample and first below-surface sample to find the crossing, then apply that single UV offset to **all 4 layers**.
  - **Transition stability trick:** Scale displacement by **$w^4$** ($w \cdot w^3$). At a 50/50 material split, displacement backs off to `6.25%`, preventing swimming/shearing across material seams.
- **UV-seam orientation fix (*"half a stone bug"*):** When adjacent triangles switch secondary UV orientations (e.g. road strip vs. roadside), sample both UV layouts in a narrow border strip around the seam, let the taller height win (50/50 if equal), and **rotate tangent-space normals** from one layout into the other so lighting matches across the join.

### Utility for our engine (beyond dirt)
- **Ship hulls & wooden decks:** Deep plank caulking seams, bevelled carvel/clinker overlaps, deck grates, and carved trim without millions of triangles.
- **Stone boathouse & quay walls (View C / G8 / M6):** Sculpted stone blocks and recessed mortar on simple wall meshes.
- **Pebble beaches, cobbles, tiled roofs, woven mats / coarse cloth weave up close.**
- **Hard limit to remember:** Parallax cannot push pixels outside a mesh's silhouette edge. Keep real silhouette geometry for hero rails, plank corners, and gunports (L11a/b); let SPX/PXM carry the remaining ~95% of interior surfaces.

---

## 3. Screen-Space Contact Shadows *with Optional Texture Height Offset* (Highest-Impact Grounding Trick)

### How it works
Standard cascaded shadow maps (CSM) miss 1–5 cm features, making rocks, boots, crates, and ropes look like they are **"floating"** even when physically embedded in the floor:
1. From the shaded pixel, step short distances in screen space along the projected ray **toward the sun** (e.g., 3 samples × 4 jittered sets = 12 tiny depth checks, or 6–8 jittered steps under TAA).
2. Compare ray depth against the scene depth buffer—with a **thickness limit** so distant foreground objects aren't mistaken for a 2 cm bump.
3. **GTA VI / Leonida Unfolded twist (*"Can a texture block the sun?"*):** Store a tiny **signed depth offset** derived from the ground's parallax height and view angle, and add it to the depth buffer during the contact-shadow test (without altering triangle Z-testing). Even an **8 mm bump in a flat ground texture** now casts a real micro-shadow onto a 3D rock or boot sitting beside it!
4. **Sun-only subtraction (critical!):** Never multiply the final pixel color by the shadow factor (which crushes skylight into muddy black). Subtract the contact-shadow fraction **only from the direct sun contribution** so the contact shadow stays naturally tinted by cool blue sky / room bounce.

### Utility for our engine (beyond dirt)
- **Immediate #1 grounding win (even plain depth-buffer version first, ~0.3–0.6 ms on M1 Pro):**
  - **Sailors' boots on sunlit moving decks (`L12` / `G5`):** Eliminates the "floating character" look on planks and stairs.
  - **Crates, barrels, cannons, rope coils, hatch coamings, and railing posts** meeting the deck.
  - **Shore rocks, driftwood, stone steps, and character face/collar crevices** up close.
- **Phase-2 upgrade:** Adding the signed texture height offset makes parallax plank lips, cobblestones, and beach gravel cast crisp micro-shadows onto boots and props.

---

## 4. Directional Horizon-Cone Specular Occlusion (*"Bent Normals / Reflection Cones"*)

### How it works
Standard SSAO dims *diffuse* sky light uniformly, so glossy/wet surfaces in crevices still reflect bright sky from behind a nearby wall or rail.
- Sample **8 nearby depth points** in two perpendicular screen-space slices (2 on each side of the pixel per slice) to estimate horizon angles.
- Combine open angles into a **tilted visibility cone** (open direction + cone aperture).
- Test the pixel's **reflection vector** against that cone: an obstacle on the reflection side blocks the sky reflection (e.g. dropping reflection to ~73% for a 2 cm ridge), while an obstacle on the opposite side leaves it untouched.

### Utility for our engine (beyond dirt)
- **Wet decks, rain-soaked oak, tarred hulls, brass cannons, and damp stone:** Stops wet planks tucked under bulwarks, rails, sails, or crates from glowing with fake bright sky reflections.
- **Cheap integration:** Can piggyback directly onto the depth taps our existing corner shading (`SSAO`) already pays for (~1.1–1.4 ms measured on M1 Pro).

---

## 5. Multi-Scale Detail Grain & Packed Material Channels

- **Detail tiling:** Repeat a tiny fine-grain normal+albedo detail map (e.g., `6×6` = 36 copies per macro tile) modulating linear albedo slightly (around `0.5` neutral) and perturbing normals + roughness up close. (Our `surface.wesl` already does world-metre procedural variation; pairing this with height-blended macro scans avoids repetition at both close and far range.)
- **Channel packing discipline:** Pack `roughness`, `height`, and `tint_mask` tightly into one texture (remember our M1 texture budget), keeping albedo free of baked lighting or shine.

---

## Recommended Adoption Order for Our Engine
1. **Now / Next Surface Pass (`surface.wesl`):** **Power-sharpened height blending** for wetness/puddles in plank seams, peeling paint, rust, moss, and shore blends (~0 ms).
2. **Next Lighting / Look Polish (`cinema` / `LIGHT-PLAN`):** **Sun-only screen-space contact shadows** (plain depth buffer first, ~0.4 ms) to ground boots, crates, rocks, and ropes—plus **directional reflection cones** piggybacked on existing corner shading for wet decks.
3. **Shores / Detailed Hulls / Land (`G8`, `M4`, `M6`):** Selective **SPX/PXM parallax** on flat stone walls, decks, and pebble shores, optionally adding the **signed height offset** to contact shadows so parallax bumps shadow 3D props.
