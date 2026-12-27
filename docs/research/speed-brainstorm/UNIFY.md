# Unifying Today's Engine and Milestones 3–6 (One Page)

> **Goal `[read]` (`collab/gemini/SPEED-BRAINSTORM.md`):** Find the *one* math, data structure, or pass that can serve three or more systems across today's engine and Milestones 3–6 (disturbed water, wind/cloth/wetness, breaking planks/smoke/fire/pathfinding, islands/streaming, blended anim, bounced light, clouds, night lamps) — AND flag which shortcuts today will hurt later.

---

## 1. Four Unifying Structures (Build Once, Feed Everything)

### A. One Unified Water Field (`MTLStorageModeShared` Spectral Swell + Lagrangian Wave Packets)
- **What merges:** Ocean height/normals (M2), hull buoyancy & deck wash (M2/M4), shared disturbed water for ships/swimmers/splashes (M4), wake foam & breaking crests (M2/M4), coastal refraction/reflection (M6), and open-sea Max-Mip Hi-Z ray tracing (`[read]` Yuksel 2007, Jeschke & Wojtan 2017, Apple `MTLStorageModeShared`).
- **How:** M1 Pro's CPU/AMX (`vDSP`, `107 GFLOPS` `[read]` Bergach 2026) computes the coarse spectral swell + splats unconditionally stable Lagrangian **Wave Packets** into one shared zero-copy `(height, slope_x, slope_z, foam_energy)` map around the battle (`[guess]`). CPU strip-theory buoyancy, swimmer drag, GPU ocean rendering, and foam/spray emitters all read the **exact same bytes** — guaranteeing ships float on the exact waves shown (`[read]` constraint) with zero GPU wave-update cost!

### B. One Per-Ship Spatial Field (`256×256` Overhead Shelter Map + `64×32×16` `32 KB` Ship-Local Signed-Distance/Occupancy Voxel Grid)
- **What merges (6 systems from `~100 KB`/ship, updated only when something breaks! `[guess]`):**
  1. **Rain & Drizzle Shelter (M2/M4):** Camera-locked rain cylinders do 1 texture read instead of 45 depth compares (`[read]` `docs/SPEED-IDEAS.md`), and height discontinuities tell you where roof/sail drip-lines spawn.
  2. **Water-Inside-Hull Clipping (M2/M4):** Signed distance to the hull shell keeps open-sea waves out of dry lower decks during 25° storm rolls.
  3. **Wetness, Drying & Deck Drainage (M4):** Shelter mask + deck slope drives who/what gets soaked vs dries under overhangs.
  4. **Coarse Sky-AO, Bounce Light (L5) & Below-Deck Lantern Bleed (L18):** Voxel occupancy + coarse light propagation gives soft interior bounce and warm gun-port glow for nearly zero cost.
  5. **Smoke/Fire Containment (M5):** Cannon smoke and shipboard fire bounce off decks/bulkheads using the same occupancy bits.
  6. **Below-Deck Audio Occlusion (`eng-audio`):** Ray-marching 8 steps through the `32 KB` grid muffles cannon thunder and storms below deck.

### C. One Ship-Local Representation (Static Frame + Unique UV Atlas + Modular Breach Grid)
- **What merges:** Ship-space decoupled texture shading (`FastAtlas`/atlas `[read]`), 2-angle rigid self-shadow/bounce lookup, static ship-local Jolt physics (`a_eff`), 2D deck Continuum Crowds pathfinding (M5 `[read]` Treuille 2006), and plank/sail destruction (M5).
- **How:** Every ship owns **one canonical modular grid** (`2 m` cells) + non-overlapping hull UV layout. Intact hulls draw in `1–2` batches, shade diffuse/wetness/wear at `10–15 Hz` in ship UV space, and simulate deck physics in a stationary ship frame. When a cannonball strikes cell `(i, j)`, **one event** flips the same bit in four views: (1) hull shader UV damage bitmask -> spawns a local `2 m` fractured-plank cluster, (2) static ship collider punches that cell, (3) 2D Continuum Crowd nav grid marks the hole/fire impassable, (4) `32 KB` ship voxel grid opens that cell for water/smoke/light/sound (`[guess]`).

### D. One Visual-Budget & Pass Backbone (`PercepTune` JOD Currency + Single-Pass Apple7 Tile Memory + Hardware VRR)
- **What merges:** Shader optimization, LOD thresholds, shadow budgets, storm-visibility inverse scaling, M4 rain/wetness, M5 fire/smoke, M6 foliage, and L9 clouds (`[read]` `PercepTune` Dec 2026; Apple Metal `MTLRasterizationRateMap` & `MTLStorageModeMemoryless`).
- **How:** Keep opaque Visibility Buffer -> Tile-Memory Shading -> Inline Aerial-Perspective Haze -> OIT/Quarter-Res `4-dir` Lightmapped FX inside one unified pass architecture with hardware VRR (`MTLRasterizationRateMap`), and steer *every* subsystem's cost with one automated **`ΔJOD / Δms`** currency trained by our 24/7 AI agents (`[guess]`).

---

## 2. Shortcuts Today That Will Hurt Later (Do NOT Do These!)

| Tempting Shortcut Today | Why It Hurts Milestones 3–6 | Clean Alternative Built Now |
|---|---|---|
| **Blindly welding a whole ship hull into 1 static mesh with overlapping UVs** (`[read]` Claude's warning) | Blocks M5 plank breaking (must swap entire hull mesh), breaks per-hull wetness/scorch masks (M4/M5), and breaks ship-space decoupled shading (`[guess]`). | Merge the intact hull into `1–2` draws **with non-overlapping UVs + a `2 KB` panel-damage bitmask** that punches holes and spawns local `2 m` breach clusters (Swing #12). |
| **Hardcoding 100% static/rigid ship shadows with no dynamic hook** | Breaks when masts topple, sails tear/furl (M4/M5), or two ships pull alongside in boarding range (`[guess]`). | Store static hull self-shadow in 2-angle table + compose dynamic mast/sail/ship blockers via **log-SH exponentiation** (`[read]` `hf_shexp.pdf`) or a lightweight dynamic-only shadow delta! |
| **Baking `3DGS` or screen-space-only lighting that can't relight** | Breaks sunset/storm transitions, lightning bolts, muzzle flashes (M5), and night lamps (L18) (`[read]` `Haberl 2025`). | Use **albedo + normal + depth + roughness** everywhere (Octahedral Impostors, Ship Atlases, `4-dir` Lightmapped Smoke `[read]` *Skull & Bones*) so every proxy relights to any flash/lamp! |
| **Putting Valve-style checkered stencil masking into the renderer** | Active US Patent **`US10311540B2`** until 2037 (`[read]`). | Use Apple's first-party hardware **`MTLRasterizationRateMap`** (`[read]`) + clean resolution/temporal scaling. |
| **Building separate per-feature full-screen post passes (haze, drizzle, AO, glow, reflection, smoke)** | Kills M1 Pro's `200 GB/s` unified DRAM bus as soon as M4–M6 add rain, fire, and clouds (`[read]` WWDC20 TBDR). | Fuse into **one tile-memory pass** (Swing #1) + **one shared quarter-res FX/Dual-Kawase pyramid** for smoke, spray, bloom, and fog scatter (`[guess]`). |
| **Simulating crowds in global 3D Jolt forever** | CPU blows up past `~400` men and gives M5 zero pathfinding (`[read]` `SPEED-BRAINSTORM.md`). | Ship-local static frames + **2D Continuum Crowds** (Swing #7) gives `10–25×` speed *and* M5 pathfinding at once. |
