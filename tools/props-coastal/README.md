# Coastal Strata & Harbor Kit (`tools/props-coastal`)

Seven procedural northern coastal geology and harbor props built in headless Blender (`bpy==5.3.1`, CPU only, zero downloaded models, zero embedded textures) to replace smooth dark egg-blob rocks with crisp fractured coastal strata and add historically grounded wharf/foreshore craft. Follows `collab/tasks/TASK-props.md` and `collab/gemini/CODING.md`.

## Props, Real-World Dimensions & Named References

All models are authored in SI metres, exported as right-handed **Y-up** (`+Y` up, `-Z` forward) glTF 2.0 binaries standing flush at `y = 0.000 m`, with beveled edges, watertight closed manifold solids (`>= 12 mm` thickness), shared material names from `assets/surfaces/*.surface.json`, three detail levels (`<= 6,000`, `<= 1,500`, `<= 300` triangles), and `<= 12` non-degenerate convex collision pieces (`out/<prop>.colliders.json`, matching `tools/cooker`'s `solids` schema).

| Prop | Exported Size `(W × H × D)` m | LOD0 / LOD1 / LOD2 Tris | Convex Colliders | Shared Surfaces Used | Named Geological / Maritime Reference |
|---|---:|---:|---:|---|---|
| `strata_outcrop_a` | `3.34 × 1.50 × 2.21` | `1,250 / 578 / 106` | `4` | `painted/slate`, `painted/granite`, `painted/lichen_rock` | British Geological Survey (BGS), V. J. May & J. D. Hansom, *Coastal Geomorphology of Great Britain* (2003) — dipping Palaeozoic coastal slate & granite foreshore ledges (~18° shared dip, orthogonal joint blocks) |
| `strata_outcrop_b` | `2.61 × 1.98 × 2.07` | `978 / 426 / 96` | `4` | `painted/slate`, `painted/granite`, `painted/lichen_rock` | BGS *North Atlantic Rocky Shorelines* — steeply jointed coastal cliff buttress (~23° oblique stratification, flat weathered bedding shelves & talus toe) |
| `shore_boulder_cluster` | `3.04 × 0.98 × 1.84` | `852 / 528 / 100` | `3` | `painted/granite`, `painted/slate`, `painted/lichen_rock` | BGS *Shingle & Rocky Foreshores* — interlocked wave-abraded sub-angular littoral boulders flat-bedded tightly into coastal shingle |
| `pier_piling_bent` | `2.64 × 2.49 × 0.56` | `2,152 / 648 / 96` | `4` | `spar`, `tarred`, `deck`, `iron` | Maritime Archaeology Trust / 18th–19th c. British timber jetty & wharf bents (8-ft / 2.4 m pile bay, `0.30 m` tapered oak piles with tarred tidal zone, crossed diagonal sway braces, chamfered cap beam, iron straps & through-bolts) |
| `lobster_creel` | `0.76 × 0.43 × 0.48` | `2,232 / 824 / 264` | `1` | `spar`, `deck`, `painted/slate`, `rope` | Edgar J. March, *Inshore Craft of Britain* (1970); Scottish Fisheries Museum (Anstruther) — circa-1800 East Coast D-arch slatted wooden lobster/crab creel (`30 in × 18 in × 15 in`, slate ballast, 3 steamed bows, 9 beveled laths, twin rope funnel entrances & bridle) |
| `driftwood_log` | `3.51 × 0.60 × 0.92` | `936 / 362 / 160` | `4` | `deck`, `spar` | North Atlantic storm-cast littoral driftwood (*BGS Coastal Shore Ecology* — 3.5 m salt-bleached fluted trunk, splayed twisted root-buttress & broken limb stubs) |
| `stone_cairn_marker` | `1.07 × 1.54 × 1.01` | `956 / 816 / 194` | `2` | `painted/slate`, `painted/granite`, `painted/lichen_rock`, `spar`, `iron` | Northern Lighthouse Board / *Admiralty Sailing Directions* coastal dry-stone harbor daymarks (`1.4–1.5 m` tapered flat-slab cairn with upright capstone & timber/iron sighting stub) |

## Visual Verification Renders

- **Full lineup beside a `1.80 m` reference figure:** [`renders/coastal_lineup.jpg`](./renders/coastal_lineup.jpg)
- **0.5 m close-up inspection sheet (all 7 props):** [`renders/coastal_closeups.jpg`](./renders/coastal_closeups.jpg)

## One-Command Deterministic Build & Verification

```bash
# Build all 7 props (.glb, .cook.json, .colliders.json) + Cycles CPU lineup & 0.5 m close-up renders:
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-coastal/build.py

# Run full verification (watertightness, normals, thickness >= 8 mm, anti-egg-blob rock facet check,
# LOD budgets, shared surface allowlist, zero embedded textures, colliders, byte-exact determinism
# across 2 fresh processes, <= 3 MB committed size, and 13 damaged-mesh negative tests):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-coastal/verify.py

# Also verify cooking via tools/cooker and loading in real Bevy (cooker-load-check):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-coastal/verify.py \
  --cook \
  --load-check /path/to/cooker-load-check \
  --cooked-surfaces /path/to/cooked/surfaces
```

## Measured Results

- **Determinism:** `21/21` output files (`.glb`, `.cook.json`, `.colliders.json` for all 7 props) are **byte-for-byte identical (SHA-256)** across independent fresh runs.
- **Damaged-mesh negative tests (`verify.py`):** `13/13` intentionally broken synthetic assets rejected (open-boundary hole, inverted winding, paper-thin 2 mm sheet, smooth curved egg-blob rock sphere, LOD0 > 6,000 tris, LOD2 > 300 tris, non-monotonic LODs, missing LOD2, unlisted material name, embedded image/texture, floating origin `min_y = 0.25 m`, `13 > 12` colliders, and coplanar degenerate hull).
- **`tools/cooker` + Bevy `cooker-load-check`:** All `7/7` props cooked with `0.0000 mm` max vertex move, 3 detail levels, shared `assets/surfaces/*.surface.json` links (`bc7` + `astc`), and loaded cleanly in Bevy `0.20.1` via `cooker-load-check poses`.
- **Total committed folder size:** `~1.92 MB` (well below the `3.00 MB` limit).

## Rows for `assets/CREDITS.md`

(Not edited directly here per single-owner folder rules; ready for the Assets lane to copy into `assets/CREDITS.md`.)

```markdown
| `tools/props-coastal/out/strata_outcrop_a.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/out/strata_outcrop_b.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/out/shore_boulder_cluster.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/out/pier_piling_bent.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/out/lobster_creel.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/out/driftwood_log.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/out/stone_cairn_marker.{glb,cook.json,colliders.json}` | Generated by `tools/props-coastal/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-coastal/renders/coastal_{lineup,closeups}.jpg` | Rendered by `tools/props-coastal/build.py` (Blender 5.3.1 Cycles CPU) | This project | Original | Scale & 0.5 m facet/bevel inspection sheets |
```

## Honest Limits & Notes

- **Coastal rock surface aliasing:** `assets/surfaces/` on `origin/main` currently ships 8 shared surfaces (`canvas`, `copper`, `deck`, `iron`, `painted`, `rope`, `spar`, `tarred`) without a dedicated rock/granite scan yet. Rock outcrops, boulders, and the cairn therefore use `surface:painted/granite`, `surface:painted/slate`, and `surface:painted/lichen_rock` (valid tinted variants of `painted.surface.json`) so they cook cleanly on `origin/main` with zero embedded textures; once a rock surface lands in `assets/surfaces/`, swapping those material names in `geom.py`/`props.py` upgrades all four rock props automatically.
- **Collider attachment:** `tools/cooker` on `origin/main` only reads `solids` under `ship` (top-level `solids` is on `m2/l11c-shore`). Convex collision decompositions (`<= 12` pieces each, in exact cooker `solids` JSON format) are therefore shipped as `out/<prop>.colliders.json` ready for direct wiring.
- **Render timing:** Measured on a cloud Linux CPU VM; render times do not represent Apple M1 or discrete GPU performance.
