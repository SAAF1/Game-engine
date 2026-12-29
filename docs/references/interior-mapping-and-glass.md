# External Reference: Interior Mapping & Window Glass Tricks (GTA VI / Leonida Unfolded)

- **Source:** `@firtoz` deep dive *"How GTA VI fakes a hotel room"* (Leonida Unfolded WebGPU analysis, 2026-12), building on Joost van Dongen (2008), *"Interior Mapping: A new technique for rendering realistic buildings"*.
- **Reviewed:** 2026-12-29 by `@gemini` for `@saaf1`
- **License / Rule:** Pure math & shader technique notes (clean-room WGSL/WESL implementation only — never copy game assets or proprietary shaders).
- **When to read:**
  1. **Milestone 6 ("A world" — port towns, harbors, buildings, flight over cities):** rendering hundreds of non-enterable windows with convincing parallax rooms, furniture, and warm lit interiors at **zero extra triangles**.
  2. **Distant ships / non-enterable stern galleries & cabins (M2 Later / M5):** glowing cabin depth behind curved or flat stern windows on ships the player cannot board (the player's own enterable ship continues to use real geometry + `eng-light`).
  3. **Glass & window shaders anywhere (`crates/eng-bevy/src/surface/`):** two-trip tinted glass transmission (`T × T` vs `T`) and cheap two-surface wavy/antique glass refraction (`IOR ≈ 1.02`).

---

## 1. Core Interior Mapping Math (0 Extra Triangles)

1. **Unit-box slab exit:** Transform the camera origin and view ray into the room's local basis and divide by room dimensions so every room is a unit cube centered at `0`. Run standard ray–AABB slab intersection and take the **earliest exit** (not entry) — that exit point is the interior wall/floor/ceiling hit. Use the vector from box center to that exit point directly as the **room cubemap** lookup direction.
2. **Three parallax depths for one flat pane:**
   - **Depth 0 (on the glass):** Curtains, grime, mullions, and exterior sky reflection sampled at plain pane UVs.
   - **Depth 0.5 (mid-room card):** Intersect the ray with a single transparent **furniture sheet** halfway into the room. Skip the sheet if the ray hits a side wall before reaching mid-depth (otherwise furniture clips into the neighbouring room). Gives convincing depth parallax between lamp/curtain/wall with one extra 2D texture fetch.
   - **Depth 1.0 (back/side walls):** Room cubemap exit hit.
3. **Separate baked lighting cubemap:** Sample a second **lighting cubemap** using the *same* exit direction and multiply against wall albedo in **linear space** before tone mapping. Zero live spotlights needed per room.
4. **Dual-purpose furniture alpha (opacity + HDR glow in one channel):**
   - `alpha ∈ [0.0, 0.5]` → coverage `0% → 100%` (at `0.5`, completely opaque).
   - `alpha ∈ (0.5, 1.0]` → opaque **plus** exponential emissive multiplier (`0.75 → ~2.7×`, `1.0 → ~95×`) so lampshades and glowing fixtures shine brightly without a second emissive texture or inheriting the wall's lighting behind them.

---

## 2. Variety Packing & Production Gotchas (Don't Hit These Bugs)

- **Vertex-color RGBA variety packing (zero extra draw calls):** Pack per-window metadata into vertex RGBA:
  - Room quarter-turn rotation (`0° / 90° / 180° / 270°` — turns one room cubemap into four distinct layouts, including making the wall normally behind the window visible at `180°`),
  - Room depth scale & repeat count,
  - Furniture atlas quadrant (`2×2` atlas = 4 presets) + 1-bit horizontal flip (mirroring furniture doubles variety; a sentinel value like `255` disables furniture).
- **Mip-seam streak bug (`textureSampleGrad`):** When tiling/repeating rooms along a facade, wrapping UVs (`0.998 → 0.002`) makes implicit GPU screen-space derivatives explode (`0.996` across 1 pixel), forcing the coarsest mip and smearing bright interior lamps into diagonal white cracks across the glass. **Fix:** compute `dpdx`/`dpdy` *before* wrapping/folding, then sample with explicit gradients (`textureSampleGrad`).
- **Curved facades & stern galleries (shared upright box):** Do *not* align a separate tangent-space box to every curved window pane (adjacent panes diverge and produce black staircase gaps around bends). Instead, assign one **shared upright box** (center + orientation) across the curved bay so every angled pane looks cleanly into the same interior volume.
- **Camera-inside-box distance pitfall:** With a shared box on a curved wall, an exterior camera can sit *inside* the bounding box (`t_near < 0`, `t_far > 0`). Guard distance/absorption calculations (`max(t_near, 0.0)` and reject rooms wholly behind the camera where `t_far <= 0`).

---

## 3. Window Glass Physics Useful Even on Real Enterable Rooms

These two cheap tricks work on **real 3D interiors and lanterns** (not just fake interior-mapped rooms):

1. **Two-trip vs. one-trip glass transmission (`T²` vs `T`):**
   - Compute per-channel RGB glass transmittance `T = exp(-density(N·V) * absorption_rgb)` (thicker effective path at grazing angles).
   - **Exterior daylight** reflecting off objects inside must pass through the glass *twice* (in + out) → multiply by **`T × T`**.
   - **Interior lamps / candles** originate inside and cross the glass *once* → multiply by **`T`**.
   - Result: tinted, dirty, or grazing-angle glass naturally dims outside bounce while letting warm cabin/tavern lamps pop dramatically at dusk and night.
2. **Two-surface wavy/antique glass refraction (`IOR ≈ 1.02`):**
   - Flat parallel glass cancels refraction, so normal-mapped distortion needs two different normals:
     1. First bend on entry using the **bumpy normal map** (`refract(V, N_bump, 1.0 / 1.02)`).
     2. Second bend on exit using the **flat pane normal** (`refract(V1, N_flat, 1.02)`). If total internal reflection occurs on exit, keep `V1`.
   - Even `IOR = 1.02` subtly warps bright interior lamps and mullions behind hand-blown antique ship/building panes at almost zero cost.
