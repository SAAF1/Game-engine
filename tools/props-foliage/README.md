# Northern Coastal Foliage & Stone-Wall Village Kit (`tools/props-foliage`)

Seven procedural circa-1800 northern coastal headland and village props built in headless Blender (`bpy==5.3.1`, CPU only, zero downloaded models, zero embedded textures) following `collab/tasks/TASK-props.md` and `collab/gemini/CODING.md`.

## Props, Real-World Dimensions & Named References

All models are authored in SI metres, exported as right-handed **Y-up** (`+Y` up, `-Z` forward) glTF 2.0 binaries standing flush at `y = 0.000 m`, with beveled edges, watertight closed manifold solids (`>= 12 mm` thickness), shared material names from `assets/surfaces/*.surface.json`, three detail levels (`<= 6,000`, `<= 1,500`, `<= 300` triangles), and `<= 12` non-degenerate convex collision pieces (`out/<prop>.colliders.json`, matching `tools/cooker`'s `solids` schema).

| Prop | Exported Size `(W × H × D)` m | LOD0 / LOD1 / LOD2 Tris | Convex Colliders | Shared Surfaces Used | Named Vernacular / Botanical Reference |
|---|---:|---:|---:|---|---|
| `dry_stone_wall_straight` | `2.50 × 1.16 × 0.58` | `2,640 / 1,144 / 24` | `1` | `painted/slate`, `painted/granite`, `painted/lichen_rock` | Dry Stone Walling Association of Great Britain (DSWA), *Dry Stone Walling: A Practical Handbook* (Brooks & Adcock) — battered northern field dyke (`0.55 m` base -> `0.40 m` top, projecting through-stones, canted cock-and-hen coping stones at `1.15 m`) |
| `dry_stone_wall_corner` | `1.51 × 1.14 × 1.51` | `2,772 / 1,496 / 48` | `2` | `painted/slate`, `painted/granite`, `painted/lichen_rock` | DSWA Handbook — matching 90° battered field wall return with alternating long-and-short dressed corner quoins and heavy corner capstone |
| `windswept_pine` | `3.06 × 3.95 × 2.33` | `1,742 / 1,080 / 288` | `3` | `spar`, `painted/pine_needle`, `painted/pine_crown` | Alan Mitchell, *Trees of Britain & Northern Europe* (Collins, 1974); Forestry Commission — salt-pruned coastal Scots pine (*Pinus sylvestris*) wind-flagged ~18° inland with root buttresses, bare windward side, leeward boughs & cleaved angular needle pads (zero smooth lollipop spheres) |
| `coastal_gorse_clump` | `1.63 × 0.73 × 1.19` | `1,202 / 774 / 104` | `2` | `spar`, `painted/gorse_green`, `painted/gorse_bloom` | Kew Royal Botanic Gardens / *Flora of the British Isles* — wind-pruned maritime common gorse (*Ulex europaeus*) hummock (`0.73 m` tall gnarled woody basal stems, faceted foliage cushions & sunlit ochre blossom tufts) |
| `woodpile_shelter` | `1.90 × 1.48 × 0.93` | `2,704 / 880 / 96` | `4` | `tarred`, `spar`, `deck` | MERL / Weald & Downland Living Museum rural cottage firewood lean-to (`1.8 m` bay, ground skids lifting tiered split oak firewood off damp earth under a pitched rough-timber roof) |
| `village_signpost` | `1.09 × 2.33 × 0.98` | `844 / 684 / 72` | `4` | `painted/granite`, `spar`, `iron`, `painted/sign_cream` | Historic England 18th–19th c. Turnpike & Parish timber fingerposts (`2.32 m` stop-chamfered square oak post, granite plinth, forged iron anchor straps & 2 mortised pointed fingerboards) |
| `timber_footbridge` | `3.32 × 1.09 × 1.28` | `1,820 / 1,140 / 236` | `7` | `painted/granite`, `spar`, `deck`, `iron` | Countryside Commission / Historic England vernacular wooden beck & ditch footbridges (`3.2 m` clear span, granite abutment sills, twin cambered oak stringers, beveled plank deck & low mortised oak handrail posts) |

## Visual Verification Renders

- **Full lineup beside a `1.80 m` reference figure:** [`renders/foliage_lineup.jpg`](./renders/foliage_lineup.jpg)
- **0.5 m close-up inspection sheet (all 7 props):** [`renders/foliage_closeups.jpg`](./renders/foliage_closeups.jpg)

## One-Command Deterministic Build & Verification

```bash
# Build all 7 props (.glb, .cook.json, .colliders.json) + Cycles CPU lineup & 0.5 m close-up renders:
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-foliage/build.py

# Run full verification (watertightness, normals, thickness >= 8 mm, anti-lollipop foliage facet check,
# LOD budgets, shared surface allowlist, zero embedded textures, colliders, byte-exact determinism
# across 2 fresh processes, <= 3 MB committed size, and 13 damaged-mesh negative tests):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-foliage/verify.py

# Also verify cooking via tools/cooker and loading in real Bevy (cooker-load-check):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-foliage/verify.py \
  --cook \
  --load-check /path/to/cooker-load-check \
  --cooked-surfaces /path/to/cooked/surfaces
```

## Measured Results

- **Determinism:** `21/21` output files (`.glb`, `.cook.json`, `.colliders.json` for all 7 props) are **byte-for-byte identical (SHA-256)** across independent fresh runs.
- **Damaged-mesh negative tests (`verify.py`):** `13/13` intentionally broken synthetic assets rejected (open-boundary hole, inverted winding, paper-thin 2 mm sheet, smooth lollipop foliage sphere, LOD0 > 6,000 tris, LOD2 > 300 tris, non-monotonic LODs, missing LOD2, unlisted material name, embedded image/texture, floating origin `min_y = 0.25 m`, `13 > 12` colliders, and coplanar degenerate hull).
- **`tools/cooker` + Bevy `cooker-load-check`:** All `7/7` props cooked with `0.0000 mm` max vertex move, 3 detail levels, shared `assets/surfaces/*.surface.json` links (`bc7` + `astc`), and loaded cleanly in Bevy `0.20.1` via `cooker-load-check poses`.
- **Total committed folder size:** `2.82 MB` (`<= 3.00 MB` limit).

## Rows for `assets/CREDITS.md`

(Not edited directly here per single-owner folder rules; ready for the Assets lane to copy into `assets/CREDITS.md`.)

```markdown
| `tools/props-foliage/out/dry_stone_wall_straight.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/out/dry_stone_wall_corner.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/out/windswept_pine.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/out/coastal_gorse_clump.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/out/woodpile_shelter.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/out/village_signpost.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/out/timber_footbridge.{glb,cook.json,colliders.json}` | Generated by `tools/props-foliage/build.py` (Blender 5.3.1 headless) | This project | Original | Procedural source + colliders; uses shared `assets/surfaces/*` |
| `tools/props-foliage/renders/foliage_{lineup,closeups}.jpg` | Rendered by `tools/props-foliage/build.py` (Blender 5.3.1 Cycles CPU) | This project | Original | Scale & 0.5 m detail inspection sheets |
```

## Honest Limits & Notes

- **Foliage & stone surface aliasing:** `assets/surfaces/` on `origin/main` ships 8 shared surfaces (`canvas`, `copper`, `deck`, `iron`, `painted`, `rope`, `spar`, `tarred`) with no dedicated bark/needle/stone scans yet. Masonry and wind-sheared foliage pads therefore use tinted `surface:painted/<variant>` materials so they cook cleanly on `origin/main` with zero embedded textures; once dedicated rock/foliage surfaces land in `assets/surfaces/`, swapping those strings in `geom.py`/`props.py` upgrades the whole kit automatically.
- **Solid foliage pads vs. alpha-card needles:** Because `TASK-props.md` prohibits paper-thin sheets and embedded alpha textures, pine and gorse canopies are modeled as watertight, faceted, wind-sheared botanical volume clusters rather than alpha-cutout needle cards.
- **Collider attachment:** `tools/cooker` on `origin/main` only reads `solids` under `ship` (top-level `solids` is on `m2/l11c-shore`). Convex collision decompositions (`<= 12` pieces each, in exact cooker `solids` JSON format) are shipped as `out/<prop>.colliders.json` ready for direct wiring.
- **Render timing:** Measured on a cloud Linux CPU VM; render times do not represent Apple M1 or discrete GPU performance.
