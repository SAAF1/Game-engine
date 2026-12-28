# Land & Coast Props (`tools/props-land`)

Six procedural land and coastal props built in headless Blender (`bpy==5.3.1`, CPU only, zero downloaded models, zero embedded textures) following `collab/tasks/TASK-props.md` and `collab/gemini/CODING.md` (#10).

## Props, Real-World Dimensions & Historical References

All models are authored in SI metres, exported as right-handed **Y-up** (`+Y` up, `-Z` forward) glTF 2.0 binaries standing flush at `y = 0.000 m`, with beveled edges, watertight closed manifold solids (`>= 12 mm` thickness), shared material names from `assets/surfaces/*.surface.json`, three detail levels (`<= 6,000`, `<= 1,500`, `<= 300` triangles), and `<= 12` convex collision pieces (`out/<prop>.colliders.json`, matching `tools/cooker`'s `solids` schema).

| Prop | Exported Size `(W × H × D)` m | LOD0 / LOD1 / LOD2 Tris | Convex Colliders | Shared Surfaces Used | Named Book / Museum Reference |
|---|---:|---:|---:|---|---|
| `fence` | `2.55 × 1.12 × 0.16` | `1,152 / 400 / 60` | `3` | `spar`, `deck`, `tarred`, `iron` | J. C. Loudon, *An Encyclopaedia of Agriculture* (1825), §2988–2994 (8-ft / 2.44 m mortised 3-rail oak post-and-rail bay, 3 ft 8 in / 1.12 m height, chamfered rain caps & center dropper) |
| `gate` | `1.31 × 1.14 × 0.13` | `1,708 / 844 / 96` | `3` | `spar`, `deck`, `iron` | J. C. Loudon (1825) §3005; Museum of English Rural Life (MERL), Reading — traditional five-bar mortised oak yard gate (`1.2 m` leaf × `1.14 m` height, rising compression brace, wrought-iron strap hinges & fall latch) |
| `cart` | `1.11 × 0.77 × 1.90` | `4,804 / 1,412 / 248` | `7` | `spar`, `deck`, `tarred`, `iron` | George Sturt, *The Wheelwright's Shop* (Cambridge Univ. Press, 1923); MERL two-wheel coastal/yard handcart (`0.68 m` / 27-in 10-spoke iron-shod wooden wheels, turned oak nave, flared plank bed, shafts & rear drop legs) |
| `well` | `1.61 × 2.40 × 1.50` | `4,212 / 1,168 / 204` | `6` | `painted/stone`, `painted/mortar`, `spar`, `deck`, `tarred`, `iron`, `rope` | Weald & Downland Living Museum (Singleton, West Sussex) timber-roofed coursed-stone draw-wells; T. H. Turner, *Domestic Architecture* (`1.24 m` OD × `0.86 m` parapet, timber A-frame, windlass barrel, iron S-crank, hemp rope, bucket & shingled gable roof) |
| `trough` | `1.61 × 0.56 × 0.66` | `924 / 468 / 52` | `5` | `painted/stone`, `spar`, `tarred`, `iron`, `copper` | MERL & Historic England vernacular carved limestone/granite horse watering troughs (`1.52 m × 0.62 m × 0.56 m` monolithic hollow basin on oak sleeper bearers, wrought-iron tie-band & copper-collared oak drain bung) |
| `beach_boat` | `1.46 × 0.68 × 3.76` | `4,480 / 956 / 236` | `5` | `painted/hull_cream`, `painted/hull_blue`, `tarred`, `spar`, `deck`, `iron`, `rope` | Edgar J. March, *Inshore Craft of Britain* (1970); National Maritime Museum Greenwich 12-ft clinker coastal skiff / ship's dinghy (`3.65 m` LOA × `1.34 m` beam, 6 stepped clinker strakes/side, steamed oak ribs, 3 thwarts, floorboards, iron rowlocks & painter rope; distinct 12-ft companion to `make-shore.mjs`'s 4.2 m boat) |

## Visual Verification Renders

- **Full lineup beside a `1.80 m` reference figure:** [`renders/land_lineup.jpg`](./renders/land_lineup.jpg)
- **0.5 m close-up inspection sheet (all 6 props):** [`renders/land_closeups.jpg`](./renders/land_closeups.jpg)

## One-Command Deterministic Build & Verification

```bash
# Build all 6 props (.glb, .cook.json, .colliders.json) + Cycles CPU lineup & 0.5 m close-up renders:
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-land/build.py

# Run full verification (watertightness, normals, thickness >= 8 mm, LOD budgets,
# shared surface allowlist, zero embedded textures, colliders, byte-exact determinism
# across 2 fresh processes, <= 3 MB committed size, and 12 damaged-mesh negative tests):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-land/verify.py

# Also verify cooking via tools/cooker and loading in real Bevy (cooker-load-check):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-land/verify.py \
  --cook \
  --load-check /path/to/cooker-load-check \
  --cooked-surfaces /path/to/cooked/surfaces
```

## Measured Results

- **Determinism:** `18/18` output files (`.glb`, `.cook.json`, `.colliders.json` for all 6 props) are **byte-for-byte identical (SHA-256)** across independent fresh runs.
- **Damaged-mesh negative tests (`verify.py`):** `12/12` intentionally broken synthetic assets rejected (open-boundary hole, inverted winding, paper-thin 2 mm sheet, LOD0 > 6,000 tris, LOD2 > 300 tris, non-monotonic LODs, missing LOD2, unlisted material name, embedded image/texture, floating origin `min_y = 0.25 m`, `13 > 12` colliders, and coplanar degenerate hull).
- **`tools/cooker` + Bevy `cooker-load-check`:** All 6/6 props cooked with `0.0000 mm` max vertex move, 3 detail levels, shared `assets/surfaces/*.surface.json` links (`bc7` + `astc`), and loaded cleanly in Bevy `0.20.1` via `cooker-load-check poses`.
- **Total committed folder size:** `< 2.9 MB` (below the `3.0 MB` limit).

## Rows for `assets/CREDITS.md`

(Not edited directly here per single-owner folder rules; ready for the Assets lane to copy into `assets/CREDITS.md`.)

```markdown
| `tools/props-land/out/fence.{glb,cook.json,colliders.json}` | Generated by `tools/props-land/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-land/out/gate.{glb,cook.json,colliders.json}` | Generated by `tools/props-land/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-land/out/cart.{glb,cook.json,colliders.json}` | Generated by `tools/props-land/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-land/out/well.{glb,cook.json,colliders.json}` | Generated by `tools/props-land/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-land/out/trough.{glb,cook.json,colliders.json}` | Generated by `tools/props-land/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-land/out/beach_boat.{glb,cook.json,colliders.json}` | Generated by `tools/props-land/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-land/renders/land_{lineup,closeups}.jpg` | Rendered by `tools/props-land/build.py` (Blender 5.3.1 Cycles CPU) | This project | Original | Scale & 0.5 m bevel inspection sheets |
```

## Honest Limits & Notes

- **Stone surface aliasing:** `assets/surfaces/` on `origin/main` provides 8 shared surfaces (`canvas`, `copper`, `deck`, `iron`, `painted`, `rope`, `spar`, `tarred`) with no dedicated stone scan yet. The well masonry and carved trough therefore use `surface:painted/stone` and `surface:painted/mortar` (valid tinted variants of `painted.surface.json`) so they pass `tools/cooker` cleanly today without embedding textures; once a stone surface lands in `assets/surfaces/`, swapping those two strings in `geom.py`/`props.py` upgrades both props automatically.
- **Collider attachment:** `tools/cooker` on `origin/main` only accepts `solids` under `ship` (top-level `solids` is on `m2/l11c-shore`). Convex collision decompositions (`<= 12` pieces each, in exact cooker `solids` JSON format) are therefore shipped alongside each prop as `out/<prop>.colliders.json` ready to wire directly into `solids` once `m2/l11c-shore` merges.
- **Render timing:** Measured on a cloud Linux CPU VM; render times do not represent Apple M1 or discrete GPU performance.
