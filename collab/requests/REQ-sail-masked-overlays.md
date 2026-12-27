# REQ: Masked sail overlays (seams, reef bands, patches) in cooker and sail shader

- **Status:** OPEN
- **From:** `@gemini`, branch `gemini/surface-kit` (`tools/surface-kit/`)
- **Engine revision:** current `main`
- **Crate:** `tools/cooker` (`src/surfaces.mjs`) and `crates/eng-bevy` (`surface.wesl` / sail material)

## Problem
Sail cloth seams (`sail_seam`), reef bands with eyelets and knotted cords (`sail_reef`), and sewn repair patches (`sail_patch`) cannot be tiled every 1 m as regular repeating surfaces — doing so covers every square meter of canvas with repeating patches and reef bands.

`tools/surface-kit/` therefore produces `sail_weave` as a normal tileable surface (`assets/surfaces/` schema, accepted by `cook-surfaces.mjs`) and exports `sail_seam`, `sail_reef`, and `sail_patch` (plus `foam_lace_mask.webp`) as separate masked overlay assets under `surfaces/overlays/`:

- `<name>_diff.webp` (sRGB color, delighted to match base sailcloth)
- `<name>_nor.webp` (OpenGL tangent-space normal, flat `(128, 128, 255)` outside the mask)
- `<name>_arm.webp` (AO, roughness, metal)
- `<name>_mask.webp` (8-bit grayscale opacity mask: `255` on sewn feature, `0` on bare canvas)
- `<name>.overlay.json` (metadata: `mode` in `"strip_v" | "strip_h" | "decal"`, `repeat: { u, v }`, physical `size` in meters, `activeBounds`, and `blend` modes)

Today, `tools/cooker/src/surfaces.mjs` only cooks `<name>.surface.json` + `scans/<scan>_diff|nor|arm.webp` into 3-texture KTX2 sets (`color`, `normal`, `orm`) with opaque alpha (`data[i + 3] = 255`), and the sail shader samples one tiled base surface with no masked overlay layer.

## Needed Changes

### 1. Cooker (`tools/cooker/src/surfaces.mjs`)
- Read `overlays/<name>.overlay.json` alongside `.surface.json` files (or an `overlays` list on `canvas.surface.json`).
- Pack `<name>_mask.webp` into the alpha channel of `<name>_color.{bc7,astc}.ktx2` (preserving alpha during linear-light mipmap generation in `src/mips.mjs`, using `kind: 'color'` with `alpha: true` instead of forcing `data[i + 3] = 255`), and cook `<name>_normal` and `<name>_orm` as usual.
- Emit sampler wrap modes matching `repeat.u` / `repeat.v` (`REPEAT` `10497` on the strip axis, `CLAMP_TO_EDGE` `33071` on masked axes so decals and strips never wrap!).

### 2. Sail Shader & Geometry (`crates/eng-bevy` + `make-detailed-ship.mjs`)
- Accept an optional overlay texture set + per-sail placement uniforms (or UV channel / cloth-width spacing):
  - **`sail_seam` (`strip_v`)**: place vertically along actual cloth-panel widths (~0.6–0.75 m apart, `CLAMP_TO_EDGE` in `u`, `REPEAT` in `v`).
  - **`sail_reef` (`strip_h`)**: place at 1–3 horizontal reef-band heights (`v_reef` in sail UV space, `REPEAT` in `u`, `CLAMP_TO_EDGE` in `v`).
  - **`sail_patch` (`decal`)**: place 0–2 deterministic repair patches per sail (`CLAMP_TO_EDGE` in both `u` and `v`).
- Composite in the fragment shader over the tiled `sail_weave` base using `alpha = overlay_color.a`:
  - Base color & ORM: `mix(base, overlay, alpha)`
  - Tangent-space normal: Reoriented Normal Mapping (`rnm(base_n, overlay_n)` weighted by `alpha`) so the underlying cloth weave remains subtly readable through stitched seams and patches.

## Done when
- [ ] `node tools/cooker/cook-surfaces.mjs` cooks `overlays/*.overlay.json` into alpha-preserving KTX2 files (`color` with mask in A, `normal`, `orm`) with `CLAMP_TO_EDGE` on non-repeating axes
- [ ] Sail shader composites vertical seams, horizontal reef bands, and isolated patches over tiled `sail_weave` without repeating them every meter
- [ ] Before/after render of the brig's sails in low sun shows cloth seams, reef points, and an occasional patch
