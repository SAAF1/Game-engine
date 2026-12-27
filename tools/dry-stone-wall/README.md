# Dry-Stone Wall (`tools/dry-stone-wall/`)

Deterministic headless Blender (`bpy 5.3.1`, Cycles CPU) generator, high-to-low normal/AO/albedo baker, and proof renderer for northern coastal random-rubble dry-stone walls (**zero duplicate stones, zero even rows, zero toy bricks**).

## Modular Sections

| Section | Dimensions (`W × H × D`, m) | Unique Stones | High-Poly Tris | LOD0 / LOD1 / LOD2 Tris | Convex Hulls | Height CV / Ratio | Row Residual | Horiz Seam Align |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `dry_stone_wall_straight` | `2.58 × 1.22 × 0.75` | 245 (245 unique) | 171,960 | 5,450 / 1,360 / 268 | 1 | `0.508` / `6.28×` | `0.225` | `10.1%` |
| `dry_stone_wall_corner` | `2.02 × 1.22 × 2.02` | 311 (311 unique) | 207,248 | 5,450 / 1,360 / 268 | 2 | `0.535` / `6.20×` | `0.225` | `10.7%` |
| `dry_stone_wall_end` | `1.69 × 1.20 × 0.72` | 109 (109 unique) | 77,960 | 5,450 / 1,360 / 268 | 2 | `0.529` / `6.41×` | `0.190` | `16.1%` |

All three sections share a battered DSWA-style northern coastal profile (`~0.68 m` base tapering to `~0.42 m` below coping, `~1.18–1.22 m` total height with ragged canted coping stones, `min_y = 0.000 m`), dark recessed rubble hearting cores (zero daylight leaks through joints), full-width protruding through-stones, and seamlessly mate along their flat vertical ends.

## Method

1. **Unique-Seed Coastal Fieldstone Sculptor (`rock_sculpt.py`):**
   - Every stone in every section (`665` stones total) is generated from its own deterministic FNV-1a/LCG seed (`fieldstone::<section>:<face>:<idx>::<role>`) — never cloned or scaled from templates.
   - Applies an asymmetric wedge/skew fieldstone envelope, `4–7` smooth-clamped cleavage fracture planes (split bedding faces + angled broken ends with crisp weathered arrises), and **3-frequency multi-scale 3D noise** (macro broken mass, anisotropic meso bedding ledges + ridged fracture cracks, and micro crystalline coastal grain).
   - Stores per-vertex geological variation (`StoneVar`: brightness/slate-to-granite value, cool-slate-to-warm-buff temperature, crustose lichen density, base dampness/moss weight) and unique per-stone rotated/offset box UVs into `G16/rock_lichen.jpg`.

2. **Random-Rubble Skyline Masonry Packer (`wall_packer.py`):**
   - Builds each battered face independently via a 1 cm resolution **lowest-valley skyline solver** — never fixed horizontal brick courses.
   - Unequal heavy footing boulders (`0.12–0.34 m` tall) immediately establish an undulating base skyline; iterative valley filling mixes tall chunky **jumper/riser** boulders (`0.19–0.29 m`), long thin **spanner/slate** slabs (`0.055–0.105 m` tall, `0.26–0.46 m` wide) crossing vertical joints below ("one on two, two on one"), medium irregular fieldstones, and angular **pinning wedges**, followed by a 2 cm 2D occupancy chocking sweep to close bare pockets.
   - Adds full-thickness protruding **through-stones**, recessed dark rubble **hearting cores**, alternating long/short irregular corner **quoins** (`dry_stone_wall_corner`), weathered **cheek-end** tie-stones & tumbled fallen fieldstones (`dry_stone_wall_end`), and canted **cock-and-hen** ragged coping stones along the ridge.

3. **Remesh, Clean Spatial-Zone UVs & Deterministic Cycles CPU Baking (`bake_and_export.py`):**
   - Voxel-remeshes (`0.016 m`) each high-poly stone wall into a watertight closed 2-manifold outer skin, decimates to `LOD0 <= 6,000`, `LOD1 <= 1,500`, `LOD2 <= 300` tris (`min_y = 0`), and unwraps via `6–8` clean spatial-zone sheets (Front, Back, Coping, Ends, shrunk Bottom cap) to maximize texel density without UV shard confetti.
   - Bakes deterministically in Cycles CPU (`Selected to Active`, `cage_extrusion = 0.032 m`, fixed seed `202605`, zero denoising):
     - `maps/<section>_normal.webp`: **`1024 × 1024` Tangent-Space OpenGL `+Y` normal map** combining sculpted stone joints/fractures + `G16/rock_lichen.jpg` micro-bump.
     - `maps/<section>_ao.webp`: **`1024 × 1024` Cycles Ambient Occlusion** (`distance = 0.22 m`).
     - `maps/<section>_color.webp`: **`1024 × 1024` Unlit G16 `rock_lichen` + per-stone geological tint + G18 `ivy_moss` joint moss + baked crevice darkening**.
     - `maps/<section>_orm.webp`: `512 × 512` packed ORM (`R = AO`, `G = Roughness [0.64–0.96]`, `B = 0.0` metallic).
   - Populates `TEXCOORD_0` (`UVMap`), `TEXCOORD_1` (`UVLook`, derived from baked crevice AO), and `TANGENT` (MikkTSpace), attaches `surface:rock`, and marks all scene root nodes `extras.private = false`.

## Proof Renders (`renders/`)

- `renders/wall_vs_photo.jpg` — Low coastal sun (`16°` raking) & overcast northern daylight views of all three modular sections joined seamlessly on `G16/turf_wind.jpg` coastal turf, beside `G16/rock_lichen.jpg` and `G16/turf_wind.jpg` reference photos.
- `renders/wall_bake_proof.jpg` — Side-by-side comparison of `[High-Poly Sculpt (171,960 tris)]` vs `[LOD0 (5,450 tris) + Baked 1024 Normal]` vs `[Closeup 0.5 m]`.
- `renders/wall_lineup.jpg` — All three modular sections (`Straight`, `90° Corner`, `Weathered End`) beside a `1.80 m` reference figure.

## Usage

```bash
# 1. Generate all 3 wall sections, bake 1024x1024 maps, cook GLBs (BC7 + ASTC), and run Bevy load check
/home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/make_wall.py --cook --bevy-check

# 2. Verify 2-run byte-exact determinism (raw GLBs, baked maps, and cooked outputs)
/home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/make_wall.py --cook --check-determinism

# 3. Render all 3 Cycles CPU proof sheets
/home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/render_wall.py

# 4. Run full positive + damaged-result negative verification suite
/home/antigravity/.cache/bpy531-venv/bin/python tools/dry-stone-wall/test_wall.py
```

## Verification & What Was Not Measured

- **Verified:**
  - Unique-stone vertex-shape signatures (all 665 stones unique; negative tests reject both exact clones and `1.45×` uniformly scaled clones).
  - Anti-even-row irregularity gates (height CV `0.51–0.53`, height ratio `6.2–6.4×`, row residual `0.19–0.22`, horizontal seam alignment `10–16%`; negative test rejects synthetic even-row brick wall).
  - High-poly `>= 60,000` tris (`77.9k–207.2k`), watertight closed 2-manifold & outward winding on all 9 LOD meshes (`negative` test rejects 1-triangle punched hole), LOD budgets (`5,450 / 1,360 / 268 <= 6,000 / 1,500 / 300`), convex colliders (`1–2 <= 8`, `min_y = 0`), non-flat `1024 × 1024` OpenGL `+Y` normal maps (`negative` tests reject flat `(128,128,255)` and `512 × 512` maps).
  - Cooked GLBs (`BC7` + `ASTC`) pass `tools/cooker/cook.mjs` (`0 mm` move, `0` warnings) and Bevy `cooker-load-check poses` (`<= 0.0008 mm` max vertex delta).
  - Bit-exact determinism across two independent runs.
- **Not measured:**
  - In-game Bevy frame timings on Apple M1/M2 or discrete desktop GPUs (this machine is a headless Linux CPU VM; render/bake timings reflect 4-core CPU only and say nothing about M1 GPU performance).
  - Runtime Bevy visual rendering using the external `maps/<section>_*.webp` normal/AO overrides (committed cooked GLBs link `surface:rock` for repository size compliance `<= 6 MB`, while `maps/` provides the full `1024 × 1024` baked normal/AO/albedo maps verified in Cycles CPU renders).

## Proposed `assets/CREDITS.md` Rows

*(Per strict task scope, `assets/CREDITS.md` was not edited on this branch; add these rows on integration:)*

| Asset | Creator / Pipeline | Source Inputs & Licenses |
|---|---|---|
| `dry_stone_wall_straight.{glb,astc.glb}`, `maps/dry_stone_wall_straight_*.webp` | Procedural Blender (`bpy 5.3.1`, GPL-3.0-or-later tool; generated outputs CC0 / project-owned) via `tools/dry-stone-wall/` | Project photo sheets `G16/rock_lichen.jpg`, `G16/turf_wind.jpg`, `G18/ivy_moss.jpg` (branch `gemini/photos`, project-generated); shared `assets/surfaces/rock.surface.json` |
| `dry_stone_wall_corner.{glb,astc.glb}`, `maps/dry_stone_wall_corner_*.webp` | Procedural Blender (`bpy 5.3.1`, GPL-3.0-or-later tool; generated outputs CC0 / project-owned) via `tools/dry-stone-wall/` | Project photo sheets `G16/rock_lichen.jpg`, `G16/turf_wind.jpg`, `G18/ivy_moss.jpg` (branch `gemini/photos`, project-generated); shared `assets/surfaces/rock.surface.json` |
| `dry_stone_wall_end.{glb,astc.glb}`, `maps/dry_stone_wall_end_*.webp` | Procedural Blender (`bpy 5.3.1`, GPL-3.0-or-later tool; generated outputs CC0 / project-owned) via `tools/dry-stone-wall/` | Project photo sheets `G16/rock_lichen.jpg`, `G16/turf_wind.jpg`, `G18/ivy_moss.jpg` (branch `gemini/photos`, project-generated); shared `assets/surfaces/rock.surface.json` |
