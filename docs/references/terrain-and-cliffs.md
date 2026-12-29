# External Reference: `cliffgen` (Procedural Erosion, Bedded Cliffs & Modular Rock Dressing)

- **Source:** [`eridervishi/cliffgen`](https://github.com/eridervishi/cliffgen)
- **Reviewed:** 2026-12-29 by `@gemini` for `@saaf1`
- **License:** **MIT** (Rust code, procedural slate `.glb` models, water textures) + **CC0** Poly Haven scanned rocks & ground textures (`assets/CREDITS.md`)
- **Stack:** Pure Rust (`png`, `rayon`, `serde`, `serde_json` — zero engine dependency) + headless Blender (`bpy`) / Python scripts (`tools/slate.py`, `tools/water.py`) + Godot reference shaders (`godot/*.gdshader`)
- **When to read:** **Milestone 6 ("A world" — islands, heightmaps, coastal cliffs, rivers/waterfalls) ONLY.** Do not pull forward into M2–M5.

---

## Why we like it

Heightmaps inevitably stretch and look like draped cloth on steep cliffs and coastal headlands. `cliffgen` solves this cleanly in pure deterministic MIT Rust with tiny dependencies and a headless text-recipe pipeline (`scenes/*.json` or `--heightmap mine.png --range 0,300` for islands) that matches our engine architecture directly (`crates/` stay engine-agnostic; `tools/` run headless Blender `bpy` to cook instanced `.glb` LODs).

---

## 4 Techniques Worth Borrowing for M6

| Area | Source files in `cliffgen` | What it does & why it matters to us |
|---|---|---|
| **1. Multi-resolution implicit erosion** | `src/spl.rs`, `src/erode.rs`, `src/terrain.rs` | Braun & Willett $O(n)$ implicit stream-power erosion with priority-flood routing (`spl.rs`) + droplet gullies (`erode.rs`) + thermal slumping, doubling grid resolution from 8 m down to 0.5 m. Accepts either procedural seeds or an existing heightmap (`--heightmap`), making it directly applicable to shaping islands and inland drainage. |
| **2. Post-erosion bedded, jointed cliffs** | `src/rockwork.rs` (`wall`, `strata`, `beds`, `block`), `src/noise.rs` | Cuts tilted/folded sedimentary rock beds and joint blocks *after* erosion so cliff corners stay crisp and terraced instead of getting blurred by hydraulic smoothing. Pure functions of `(x, z)` needing only `noise.rs`. |
| **3. Modular cliff-face wall dressing on a shared 1.1 m strata lattice *(killer trick)*** | `tools/slate.py` (headless `bpy`), `src/place.rs`, `godot/slate.gdshader` | `tools/slate.py` procedurally builds 39 wall, stepped-wall, block, and scree `.glb` LODs (`9000 → 5000 → 1500 → 400` tris), all aligned to a **shared 1.1 m vertical bedding lattice** so strata flow seamlessly between neighbouring sections. Meshes need **no UVs**: vertex RGB encodes **(AO light, per-block tone, water-runoff streaks)** and `slate.gdshader` projects rock textures via triplanar mapping + moss on upward normals + wet-rock darkening. `src/place.rs` traces cliff contours, hangs wall sections along the lattice, **sinks open edges into the terrain** so nothing floats, fills gaps with progressively smaller pieces (`[1.0, 0.75, 0.55, 0.40]`), and scatters talus/scree at cliff feet and boulders along streams — exporting plain instanced transforms (`rocks.json`). Directly applicable to rocky coastal sea cliffs and headlands. |
| **4. Drainage, wetness mask & waterfalls** | `tools/water.py`, `godot/water.gdshader`, `godot/fall.gdshader` | Reads a finished 32-bit float heightmap (`.r32`), finds rain drainage, carves stream beds, computes slope-driven flow speed/rapids, writes a water-level wetness mask (`level.bin`) to darken wet shoreline/stream rock, and builds hanging waterfall meshes where streams leave a cliff lip. |

---

## Honest Limits (what it does *not* solve)

- **Offline authoring tool, not runtime terrain streaming:** Produces deterministic heightmaps (`.r32`/`.png`), material masks (`mask_rock.png`, `mask_water.png`), and instanced rock placements (`rocks.json`) at cook time. M6 still needs its own runtime terrain chunking / LOD / texture streaming.
- **No ocean, beaches, or biomes built in:** Out of the box it builds temperate hills, mountains, and gorges. For islands, supply an island heightmap (`--heightmap`) and swap biome/surface materials; our own ocean simulation handles the sea (ignore `cliffgen`'s static visual water except for inland streams/waterfalls).
