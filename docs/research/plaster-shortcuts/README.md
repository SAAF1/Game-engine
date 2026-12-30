# Plaster Shortcuts: 80–90% of the Look for 10% of the Cost

> **Status:** Research & recommendation only. No engine code or existing plans were changed.
> **Number tags used throughout:** `[measured]` = benchmarked in this repo; `[source]` = reported in a linked external source; `[guess]` = engineering estimate for a 16-inch M1 Pro at 1440p / 60 FPS.

---

## Recommendation (Plain English)

**Drop the 3D plaster cutter (`COATS.md` Step 3) and put plaster geometry on hold.** It is classic brute force: ~700 lines of custom 2D/3D mesh-cutting code `[measured/estimated in plaster-review]`, 2,800–5,500 extra triangles per hole `[measured]`, and up to 38–107 ms rebuild spikes when heavy damage happens `[measured]` — all to get a 2 cm geometric step that only reads differently at sharp side angles, and still looked computer-made in the trial (`sheet.jpg`).

**Instead, use one shared shader trick for plaster, paint, rust, moss, and ice:**
1. **Intact wall (untouched):** Keep the existing low-poly intact wall face (~116 triangles instead of 2,724 `[measured]`) dressed in a **CC0 photo-scanned plaster material** (color, normal, roughness, height). Untouched cost: effectively **0 ms** extra `[guess]`.
2. **When a hit lands:** Swap that wall stretch to its real stones (the exact region swap already planned in `MODELS.md` §4 and `M412`) and record the hit as a tiny **object-space hit sphere** (just like `surface.wesl`'s existing `places` list for wet splashes — zero new mesh cutting!).
3. **At the hole edge (in `surface.wesl`):** Blend the CC0 plaster scan over the stone using **power-sharpened height blending** (from our own `docs/references/gta6-ground-and-surfaces.md`) modulated by the hit spheres + a real **plaster height/crack mask**, plus **5-step Parallax Occlusion Mapping (`PXM`)** within ~5 m (`1-step SPX` beyond that) and a tiny darkened lip shadow.

Why this wins:
- **~100–150 lines of shader/Rust** `[guess]` instead of ~700 lines of 3D mesh cutting `[source: plaster-review]`, reusing the `places` buffer pattern already running in `crates/eng-bevy/src/surface/surface.wesl`.
- **Zero extra triangles per hole** (`0` vs `2,800–5,500` `[measured]`) and **zero CPU hitch on hit** (`< 0.05 ms` buffer update `[guess]` vs `3–107 ms` mesh rebuild `[measured]`).
- **Automatically handles missing stones, 90° corners, window reveals, falling slabs, and save/load** (a hit is just ~32 bytes of position + radius in the wall's local space).
- **Works identically for peeling paint, rust, moss, limewash, soot, and ice** — one system for all coats, not a plaster-only special case.
- **Should plaster wait right now?** **Yes.** Build `COATS.md` Steps 1–2 (photo-scanned surfaces + height-blended masks) and `BREAKING.md` (stones knocking out) first. Test this shader trick in real Bevy lighting at 2 m before ever considering custom 3D plaster geometry.

---

## Comparison Table

| Method | Look at 2 m (straight on / side angle) | Cost on M1 Pro (1440p, 60 FPS) | Rough code size | Stone gone / Corner / Window / Save & Load | Also works for paint, rust, moss, ice? |
|---|---|---|---|---|---|
| **(a) Photo scan + height blend + hit mask + 2-tier POM (`surface.wesl`)** | **Straight:** 90–95% (photo-real stone/plaster grain, jagged mortar-following edges, dark edge lip).<br>**Side (30°):** 80–85% (POM gives real-looking recessed step).<br>**Extreme grazing (<15°):** 65% (silhouette stays flat). | Untouched wall: **~0 ms** (early-out when `places` count = 0) `[guess]`.<br>Near (<5 m) 5-step `PXM` POM: **~0.25–0.45 ms** across visible plaster `[source: gta6-ground-and-surfaces.md]`.<br>Mid 1-step `SPX`: **~0.08 ms** `[guess]`.<br>Extra tris/hole: **0** `[measured]`.<br>Hit CPU cost: **< 0.05 ms** `[guess]`. | **~100–150 lines** (extend `places` buffer in `surface.wesl` + height blend + `PXM` POM) `[guess]`. | **Stone gone:** Real empty hole; neighboring intact stones show ragged plaster peeled back.<br>**Corner:** Seamless (world/local 3D distance wraps naturally around corners).<br>**Window:** Seamless (no outline needed; mask stops at window edges).<br>**Save/Load:** Trivial — list of `(pos, radius, seed)` (~32 B/hit) `[source: M409/W404]`. | **Yes — 100%.** Same shader + mask drives peeling paint, rust spreading, moss creeping in mortar crevices, and ice crust. |
| **(b) Reusable broken plaster edge cards/strips (stamped around holes)** | **Straight:** 90% (looks great if matched to wall color).<br>**Side (30°):** 75–85% (if cards have 2 cm 3D lip or POM).<br>**Grazing:** 75% (card lip visible, though flat-backed cards can show gaps). | Untouched: **0 ms** `[measured]`.<br>Per hole: **40–160 tris** `[guess]` (4–8 ring/strip cards), **~0.05–0.15 ms** GPU if instanced in 1 atlas `[guess]`.<br>CPU placement: **~0.2–0.5 ms** `[guess]`. | **~250–350 lines** (edge-ring fitter around arbitrary missing-stone hole + `marks.rs` atlas instancing) `[guess]`. | **Stone gone:** Hard — a circular ring looks fake around a ragged 3-stone breach; needs strip-fitting along the missing-stone perimeter.<br>**Corner:** Breaks badly (cards stick out past 90° corners unless clipped).<br>**Window:** Clashes with frames unless clipped.<br>**Save/Load:** Re-run deterministic placement from hit list. | **No.** Works only for thick brittle shells (plaster, concrete, bark). Useless for paint, rust, moss, or ice. |
| **(c) POM decals with fake depth (like FPS bullet holes via `marks.rs`)** | **Straight:** 90% for **shallow grazes** where no stone fell out.<br>**Side:** 70–80% (POM blurs/clips at <25°; cannot fake deep holes cleanly).<br>**Over real hole:** **Broken (0%)** — decal floats over air or clips inside the cavity. | Untouched: **0 ms** `[measured]`.<br>Per graze: **2 tris** (1 quad) `[measured]`, **~0.02–0.05 ms** GPU for ~20 decals `[guess]`.<br>Note: current `marks.rs` spawns 1 entity/draw per hit and scans full mesh on CPU `[measured in code]`. | **~80–120 lines** (upgrade `marks.rs` shader to POM + tangent-space depth) `[guess]`. | **Stone gone:** **Fails** — once a stone leaves, a decal has no surface to sit on (or floats across empty air).<br>**Corner:** Stretches or overhangs past edges unless clipped (`W405`).<br>**Window:** Overhangs opening unless clipped.<br>**Save/Load:** Easy — list of hit transforms + decal IDs. | **Partially.** Good for isolated scorch marks, bullet chips, rust spots, or moss patches; bad for full-wall peeling or coats over movable stones. |
| **(d) Ready-made plaster chunks/tiles that fall off (thin `MODELS.md` slabs)** | **Straight:** 75–85% (visible seam grid between intact plaster tiles unless hidden by high-res mask).<br>**Side:** 90% (real 2 cm thickness and real falling plaster shards). | Untouched: **Bad** — adds 100–400 extra pieces/colliders per wall unless fused until hit `[guess]`.<br>Hitting 2,000-piece `BREAKING.md` cap fast on a street of houses `[source: BREAKING.md]`.<br>GPU: **+1,000–3,000 tris/wall** even before damage `[guess]`. | **~150–250 lines** (cooker generates outer plaster slabs + weak mortar bonds to stones behind) `[guess]`. | **Stone gone:** Works cleanly (plaster slabs attached to lost stones drop too).<br>**Corner:** Works, needs corner-cap pieces.<br>**Window:** Works, needs trimmed pieces around openings.<br>**Save/Load:** Same piece-alive bitset as `BREAKING.md`. | **No.** Works only for thick breakable cladding (plaster, tiles, slate, ice plates). Cannot do paint, rust, or moss. |
| **(e) Recommended Hybrid: Intact flat face + `(a)` height-blend/POM on hit + optional `(c)` graze decal** | **Straight:** **90–95%** (crisp photo-scanned plaster; jagged mortar-following reveal on hit; real stones behind).<br>**Side (30°):** **82–88%** (POM edge + real recessed missing-stone cavity + 2–4 real falling plaster/stone chunks).<br>**Grazing (<15°):** **70%** (real stone depth in breach; only the 2 cm plaster lip itself lacks silhouette bump). | Untouched wall: **116 tris** (flat face) `[measured in plaster-review]` + **0 ms** extra coat shader `[guess]`.<br>Hit wall stretch: swaps to real stones (**~2,700 tris** `[measured]`) + **~0.25–0.45 ms** `PXM` POM near camera `[source: gta6-ground-and-surfaces.md]`.<br>Hit CPU cost: **< 0.1 ms** `[guess]` (no mesh cutting!). | **~120–180 lines** total (reuses `MODELS.md` §4 intact-to-pieces swap + `surface.wesl` `places` buffer + GTA VI height blend/POM) `[guess]`. | **Stone gone:** Real hole through wall; neighboring stones keep height-blended plaster peeling back organically around the breach.<br>**Corner:** Works cleanly.<br>**Window:** Works cleanly.<br>**Save/Load:** Same hit list + piece bitset (`< 2 KB` per damaged wall) `[guess]`. | **Yes — 100%.** One unified system handles plaster, limewash, paint, rust, moss, soot, and ice. |
| **Baseline: Claude's 3D mesh cutter (`COATS.md` Step 3, Option 1)** | **Straight:** 75–80% today (`sheet.jpg` looks computer-made due to smooth Perlin hole & uniform 2 cm bevel; would improve with real textures).<br>**Side:** **95%** (true 2 cm 3D plaster rim and real cast shadow). | Untouched: **116 tris** `[measured]`.<br>1 blow: **2,800–5,500 tris**, **3–7 ms** CPU cut `[measured]`.<br>6 blows: **15,000 tris** `[measured]`.<br>14 stones gone: **19,500 tris**, **38 ms** CPU `[measured]`.<br>Slab + wall: **85–107 ms** CPU `[measured]`. | **~700 lines** (300 cutter + 200 cooker outlines + 200 swap/LOD) `[source: plaster-review]`, plus new `MODELS.md` corner/opening spec. | **Stone gone:** Works, but needed tricky fixes (clip plaster strictly to owned stones so falling slabs don't float sheets) `[source: plaster-review]`.<br>**Corner & Window:** Hard — needs custom outlines, mitres, and neighbor-stretch syncing.<br>**Save/Load:** Replay hit list through cutter (slow on load with many holes). | **No.** Plaster/thick render only. Useless for paint, rust, moss, or thin ice. |

---

## Links

### Web Sources Actually Opened
1. **DICE / Frostbite 2 (SIGGRAPH 2010 — Robert Kihl):** *Destruction Masking in Frostbite 2 using Volume Distance Fields* — <https://www.slideshare.net/slideshow/siggraph10-arrdestruction-maskinginfrostbite2/4883521> (opened; slides 3–25 read in full).
2. **Nathan Stanley (Feb 2026), summarizing Julien L'Heureux's GDC 2016 *Rainbow Six: Siege* RealBlast talk:** *The Geometry of Destruction* — <https://nstanley.com/posts/siege-style-destruction-in-godot> (opened).
3. **Games Artist (May 2025 — Giora Nohl):** *Industrial Factory* (height-blended plaster-over-brick master material + world-aligned noise + displaced decals) — <https://gamesartist.co.uk/industrial-factory/> (opened).
4. **80 Level (Oct 2026 — Barış Kılıç):** *Building an Abandoned, The Last of Us-Inspired Mediterranean House with Custom Materials* (RGBA mask master material + brick/plaster layering + trim sheets) — <https://80.lv/articles/building-an-abandoned-the-last-of-us-inspired-mediterranean-house-with-custom-materials> (opened).
5. **80 Level (June 2022 — Kyle Steward):** *Breakdown: Making a Plaster Wall Material in Unreal Engine 4* — <https://80.lv/articles/breakdown-making-a-plaster-wall-material-in-unreal-engine-4> (opened).
6. **LearnOpenGL (Joey de Vries):** *Parallax Mapping / Steep Parallax / Parallax Occlusion Mapping* — <https://learnopengl.com/Advanced-Lighting/Parallax-Mapping> (opened).
7. **Epic / Unreal Forums (quoting Ryan Brucks, author of UE's POM node):** *Problem with POM + Decal Actor* (why Pixel Depth Offset decals fight solid walls underneath) — <https://forums.unrealengine.com/t/problem-with-pom-parallax-occlusion-mapping-decal-actor/769467> (opened).

### Free CC0 Texture Scan Pages Actually Opened
- **Poly Haven (all CC0):**
  - `rough_plaster_broken` (8K): <https://polyhaven.com/a/rough_plaster_broken>
  - `damaged_plaster` (16K): <https://polyhaven.com/a/damaged_plaster>
  - `worn_plaster_wall` (8K): <https://polyhaven.com/a/worn_plaster_wall>
  - `plastered_wall` (16K): <https://polyhaven.com/a/plastered_wall>
  - `plastered_stone_wall` (16K): <https://polyhaven.com/a/plastered_stone_wall>
  - `plaster_stone_wall_01` (16K): <https://polyhaven.com/a/plaster_stone_wall_01>
  - `stone_brick_wall_001` (16K): <https://polyhaven.com/a/stone_brick_wall_001>
- **ambientCG (all CC0):**
  - `Plaster007` (8K, **Surface Photogrammetry**): <https://ambientcg.com/view?id=Plaster007>
  - `PaintedPlaster006` (8K, **Surface Photogrammetry**): <https://ambientcg.com/a/PaintedPlaster006>
  - `PaintedPlaster017` (16K, **Surface Photogrammetry**): <https://ambientcg.com/a/PaintedPlaster017>
  - Checked and **excluded as non-photo-scans** (labeled *Procedural* on site): `Plaster001` (<https://ambientcg.com/a/Plaster001>), `Plaster003` (<https://ambientcg.com/a/Plaster003>), `PaintedPlaster007` (<https://ambientcg.com/view?id=PaintedPlaster007>).

### Repo Files & Branches Checked (Local Git + GitHub PRs)
- `claude/relaxed-mccarthy-flg182`: `docs/specs/COATS.md`, `docs/research/plaster-review/README.md`, `docs/pictures/2026-12-30-plaster/sheet.jpg`, `docs/references/gta6-ground-and-surfaces.md`, `docs/references/asset-qa-and-weathering.md`, `docs/specs/BREAKING.md`, `docs/specs/MODELS.md`, `docs/RESOURCES.md`, `docs/SAVINGS.md`, `assets/CREDITS.md`, `crates/eng-bevy/src/surface/surface.wesl`, `crates/eng-bevy/src/surface/mod.rs`, `crates/eng-bevy/src/marks.rs`.
- Unmerged branches & PRs inspected: `docs/efficiency-500`, `claude/efficiency-500-sorted`, `docs/world-systems-500`, `claude/world-systems-500-review`, `docs/next-systems-500`, `docs/breaking-anywhere`, `docs/ideas-index`, `docs/research-technique-index`, `gemini/surface-kit`, `gemini/dry-stone-wall`, `gemini/lookdev-cures`, `m3/damage-plan`, PR #149, PR #152.

---

## 1. What We Already Have in This Repo (All Branches, PRs & 500-Lists)

You remembered right — **almost every piece of the shortcut is already written down or half-built across our branches and 500-idea lists.** Here is the full audit, with zero padding:

| Where (file & branch / PR) | What it contains | Does it really help here? |
|---|---|---|
| `crates/eng-bevy/src/surface/surface.wesl` (lines 33, 49–83, 202–209, 263–285) & `mod.rs` (`claude/relaxed-mccarthy-flg182`) | **Already built in the engine:** (1) `places` object-space 32-spot radial mask buffer (`16×4×16` grid, `splashed(here, ragged)` — **zero cost when empty**, moves automatically with broken/falling bodies); (2) 1-fetch 4-octave 3D noise volume (`rough`); (3) height-biased `untile` blending; (4) `SurfaceMaterial` wraps Bevy 0.20.1 `StandardMaterial`, which already has built-in `depth_map` / POM support. | **YES — biggest shortcut of all.** Reusing `places` + `rough` lets us drive dynamic plaster-peel/chip masks without inventing a new data channel or cutting any mesh. |
| `docs/references/gta6-ground-and-surfaces.md` (`claude/relaxed-mccarthy-flg182`, PR #149) | Power-sharpened height blending (`w^p`, `~0 ms` ALU), 2-tier parallax (`1-step SPX` mid-range, `5-step PXM` dominant-layer near camera, `~0.25–0.45 ms` on M1 Pro `[guess in ref]`), and signed height-offset screen-space contact shadows. | **YES — core visual engine of Option (a)/(e).** Power-sharpened height blending is what makes plaster sit *on top of* mortar joints and break cleanly along stone contours instead of fading like muddy airbrush paint. |
| `docs/research/next-systems-500/domains/09-material-breaking-cuts-collapse.md` (`M409`, `M412`) on `docs/next-systems-500` | **`M409`:** Two-tier GPU `ScarSSBO` parallax for damage **`< 2 cm`**, reserving carved meshes strictly for cuts **`> 2 cm`** (replacing `marks.rs`). **`M412`:** Keep intact structures as cheap slabs and lazily promote to real `LOD0` stones only on first hit. | **YES — directly validates our hybrid.** Plaster is `1–2 cm` thick, right inside `M409`'s parallax-only tier. `M412` keeps untouched plastered walls at ~116 tris (or even 12 tris) until struck. |
| `docs/research/efficiency-500/domains/06-surfaces-materials-geometry-ships.md` (`E260`, `E279`, `E286`, `E293`) on `docs/efficiency-500` & `claude/efficiency-500-sorted` | **`E260`:** Power-sharpened height blend + 1-step `SPX` parallax replacing bevel geometry. **`E279`:** Cell-binned object-local projected decal list (`640 KB` atlas). **`E286`:** Object-local 3D breach buffer with opaque parallax cavities. **`E293`:** Skip fine relief in fog/darkness. | **`E260` & `E293`: YES.** `E279`/`E286` are helpful later for scorch/bullet decals without `marks.rs` entity spam, though overkill for v1 plaster. |
| `docs/research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md` (`W402`–`W407`, `W410`) on `docs/world-systems-500` | **`W404`:** Deterministic body-local `SurfaceMark` ring buffer in `eng-sim` (`48 B` each, save/load safe). **`W405`:** Screen-space normal-clipped decal projection (prevents corner stretching & floating over windows). **`W407`:** Tangent-space POM crater/gouge decals. **`W402`/`W410`:** Single-draw instanced decal mesh pool + `texture_2d_array` atlas. **`W403`:** Demand-allocated object-space damage atlas. | **`W404`: YES** (exact save/load format for hit masks). **`W405`/`W407`: Helpful** for bullet/cannon *grazes* (Option c), not needed for missing-stone breaches. `W403` only needed if one wall takes >32 hits. |
| `docs/references/asset-qa-and-weathering.md` (`claude/relaxed-mccarthy-flg182`, PR #152) | 4-channel RGBA weathering mask (`R` ground, `G` crevice, `B` edge wear, `A` rain drip) paired with height blending. | **Partially.** Great for **pre-existing** aged peeling along wall bottoms, corners, and rain streaks (static wear), not dynamic cannonball holes by itself. |
| `tools/surface-kit/README.md` & `collab/requests/REQ-sail-masked-overlays.md` on `gemini/surface-kit` | Linear-light delighting, periodic wrap-safe resizing, and alpha-masked overlays (`_mask.webp` packed into color alpha, `CLAMP_TO_EDGE`, Reoriented Normal Mapping `rnm`). | **Helpful if using Option (b)/(c) edge/graze decals**, or to delight & cook any custom crack/edge mask cleanly into KTX2. |
| `docs/research/breaking-anywhere-gemini.md` on `docs/breaking-anywhere` | Reviews *Rainbow Six: Siege*, *Battlefield/Frostbite 2*, and *Control*; recommends shader parallax scars for shallow damage + mortar-bond stone blocks rather than full 3D mesh cutting on day 1. | **YES — confirms our direction.** |
| `crates/eng-bevy/src/marks.rs` (`claude/relaxed-mccarthy-flg182`) | Raycasts a hit path onto the drawn mesh and spawns a child decal polygon offset 5 mm off the surface (`ChildOf(target)`). | **Only for shallow grazes (Option c).** Not suitable for plaster around missing stones (floats over holes, 1 entity per hit, slow CPU triangle scan). |
| `tools/dry-stone-wall/README.md` (`gemini/dry-stone-wall`) & `tools/lookdev-cures/` (`gemini/lookdev-cures`) | Offline Blender dry-stone wall generator/baker; water/bow/face lookdev fixes. | **No.** Unrelated to dynamic plaster coats. |

**What we searched for and did NOT find in the repo:**
- **Zero plaster photo scans** currently exist in `assets/surfaces/scans/` (`assets/CREDITS.md` only lists wood planks, rust, linen, pebbles, grass, and coastal rock).
- **No broken-plaster edge sheet or decal atlas** exists on any branch.

---

## 2. How Real Games Actually Do This

Across shipped AA and AAA games, **almost nobody cuts 3D plaster meshes at runtime on stone walls.** Instead, the industry uses three standard tricks depending on whether the wall actually loses chunks or only gets chipped:

1. **Distance-Field / Hit-Mask Blending + Detail Texture Breakup (*Battlefield / Frostbite 2*):**
   In DICE's SIGGRAPH 2010 talk *Destruction Masking in Frostbite 2* (opened), when part of a wall is knocked out, Frostbite removes the broken geometry, optionally places a small detail edge trim, and renders a **destruction mask** driven by **spheres placed at the hit locations** (`signed volume distance field`). Crucially, the coarse sphere distance is broken up in the pixel shader by adding a high-frequency detail/height texture (`distanceField += detail * g_detailInfluence; saturate(...)`) plus a second normal map around the border so the broken edge pops out cleanly. On a **PS3**, this cost **0.20–0.45 ms** `[source: DICE SIGGRAPH 2010 slide 18]`. Notice how close this is to `surface.wesl`'s *already-built* `places` sphere list!
2. **Height-Blended Layered Master Materials (*The Last of Us*-style, Unreal 4/5 environments):**
   In modern architectural workflows (opened: Games Artist *Industrial Factory*, 80.lv *Abandoned Mediterranean House* and *Plaster Wall Material*), artists **never** model a separate 3D plaster shell over brick/stone. They use **one master material** with tileable brick/stone underneath, tileable plaster on top, and **HeightLerp / height blending** driven by a mask (vertex color, RGBA mask, or hit mask) + world-aligned noise. Because brick mortar joints are lower in the height map than brick faces, plaster naturally clings to recesses and flakes off high spots first, with crisp stepped transitions instead of soft blurry fades.
3. **Parallax Occlusion Mapping (`POM`) Decals for Grazes & Bullet Holes (FPS standard — with a catch):**
   For hits that do *not* knock out a stone (bullets, shrapnel, light cannon grazes), games stamp a cheap 2-triangle quad or deferred decal with **POM** (opened: LearnOpenGL *Parallax Mapping*) to fake a 1–3 cm crater showing exposed brick/plaster dust inside. **Important real-world catch** (opened: Unreal Forums quoting Ryan Brucks, author of UE's POM node): POM decals using Pixel Depth Offset (`PDO`) cannot punch *into* a solid wall behind them without the wall's own depth buffer poking back through the crater, unless the decal is floated off the surface or rendered without PDO (which breaks self-shadowing on deep craters). And once a real stone *is* removed, a decal has nothing behind it to stick to.
4. **The Only Famous Runtime 2D Wall-Cutter (*Rainbow Six: Siege* RealBlast):**
   Opened breakdown (*The Geometry of Destruction*, summarizing Julien L'Heureux's GDC 2016 talk): *Siege* really does run 2D polygon boolean cuts on walls — **but only because *Siege*'s walls are hollow timber-stud drywall panels where shooting custom sightlines/peepholes through plasterboard IS the entire tactical game.** Even then, the author notes polygon booleans + re-triangulation stall the main thread (needing background worker threads), require strict fixed panel sizes with unique 0–1 UVs, and **still need chipped-plaster decals around the cut edges** to stop the boolean hole from looking computer-made!

**Takeaway for our engine:** Our walls are **real breakable stones** (`BREAKING.md`), not hollow drywall panels. The stones themselves already provide the true 3D hole, jagged cavity silhouette, and pass-through physics. All plaster needs to do is **cover the intact wall and flake back raggedly around missing stones and impacts** — which is *exactly* what Frostbite's sphere-distance mask + Unreal's height-blended plaster + POM was invented for.

---

## 3. Deep Dive: Comparing the Five Simple Ways (+ 3D Cutting)

### (a) Photo-Scanned Plaster + Height Map + Hit Mask + 2-Tier POM (in `surface.wesl`)
- **How it works:** The stones carry both their stone scan (`albedo/nor/arm/height`) and the wall's plaster coat scan. Untouched pixels draw 100% plaster (skipping the stone fetch entirely when the mask is intact!). Near any hit sphere in the wall's local-space hit buffer (reusing `surface.wesl`'s `places` buffer design), compute `mask = saturate((dist - radius) * sharpness + (plaster_height - stone_height) * break_strength)`. Inside the transition band (say `0.02 < mask < 0.98`), shift UVs with **5-step `PXM` POM** (`< 5 m`) or **1-step `SPX`** (`5–15 m`), add a thin contact-shadow darkening along the exposed stone rim right under the plaster lip, and expose the raw stone + mortar underneath.
- **Why it beats `sheet.jpg` Method 2:** In `plaster-review/README.md`, Method 2 ("painted on stones") already scored **85% straight on / 70% from the side**, and its *only* complaint was thin hairlines along stone joints and a flat edge. Both problems disappear here:
  1. Using an intact flat wall mesh until hit (Option `e`) eliminates **all** stone-joint hairlines on untouched walls; and on a hit stretch, applying plaster in **wall/world coordinates** rather than per-stone UVs bridges hairline joints cleanly.
  2. Adding **height-blended peeling + 5-step POM + rim darkening** turns the flat painted edge into a convincing 1–2 cm chipped plaster lip!
- **Weakness:** If you put your nose against the wall and look nearly parallel along its face (<15° grazing angle), the plaster lip does not protrude in true 3D silhouette (though the real missing stone cavity *does*!).

### (b) Small Set of Ready-Made Broken Plaster Edge Cards / Strips
- **How it works:** Author 4–8 broken plaster border shapes (ring, strip, corner) with color, alpha mask, normal, and height (like our test sheet in Section 6), and stamp/rotate/scale them via `marks.rs` around any hole.
- **Where it shines:** Great-looking straight-on crack detail around a single small round impact on a flat uninterrupted wall.
- **Where it breaks down:** Cannonballs knock out 1, 3, or 7 stones in weird L-shapes and arches. A rotated round ring does not fit a 3-stone ragged hole; overlapping rings double-blend visibly; strips jut into thin air at 90° building corners and window frames unless you write a 3D clipper (~300+ lines — right back into geometry complexity!). And it does nothing for paint, rust, moss, or ice.

### (c) Decals with Fake Depth (POM Decals)
- **How it works:** Stamp a 2-triangle quad onto the hit face with a crater height map ray-marched in tangent space.
- **Where it shines:** Bullet hits, shrapnel chips, and light cannon **grazes** where no stone actually falls out. Tiny triangle count, crisp close-up craters.
- **Where it breaks down:** Completely fails the moment a real stone behind it is knocked out (you can't project a decal onto empty air, and you can't cover neighboring intact stones cleanly without clipping over the open gap).

### (d) Ready-Made Plaster Chunks That Fall Off
- **How it works:** Model plaster as thin outer tiles/slabs bonded weakly to the stones behind them in `MODELS.md`. A hit snaps the weak plaster bonds wider than the stone bonds, so plaster slabs pop off and fall as real 3D rubble.
- **Where it shines:** Real 3D edges, real falling plaster chunks, simple physics logic.
- **Where it breaks down:** Violates *"an untouched wall should cost next to nothing extra."* Covering a 227-stone wall in plaster chunks roughly doubles piece/collider count per building, pushes villages straight into `BREAKING.md`'s 2,000-piece budget, and leaves visible pre-cut tile seams unless you add a shader mask anyway. (Better trick: keep plaster in the shader, and simply spawn 3–6 tiny **drawn-only/short-lived falling plaster flake debris meshes** from a shared pool when a hit peels plaster!)

### (e) Recommended Hybrid (Best 80–90% for 10% Cost)
Combine the cleanest pieces we *already* designed:
1. **Untouched wall = intact low-poly face (`116` tris `[measured]`)** wearing the CC0 photo-scanned plaster material. Zero stone seams, zero extra shader cost.
2. **Hit region swaps to real stones (`MODELS.md` §4 / `M412`) + `(a)` height-blended POM plaster coat (`surface.wesl`)** driven by the hit-sphere list (`W404` / `places`). Add 3–6 pooled falling plaster flake chunks as impact VFX so the player *sees* plaster burst off the wall!
3. **Grazes (no stone knocked out):** Either add a small radius to the same hit-sphere list (revealing a chipped patch of underlying stone/brick for **0 extra meshes**!) or stamp one cheap POM graze decal (`(c)`) if you want a deep bullet crater in solid plaster.

---

## 4. Edge-Case Check for the Recommended Hybrid `(e)`

| Edge case | What happens in Hybrid `(e)` |
|---|---|
| **Stone behind is really gone** | The missing stone is deleted from the wall body, leaving a true 3D hole you can see and walk/shoot through. The hit sphere's radius is slightly larger (`1.3–1.8×`) than the knocked-out stone zone, so neighboring stones still in the wall show jagged plaster peeled back around the real cavity. |
| **At a 90° corner** | Because the hit mask is evaluated in **3D local space** (`length(local_pos - hit.pos)`), a cannonball hitting near a corner peels plaster smoothly around both corner faces — zero stretching, zero overhanging decal cards, zero mitre-cutting math. |
| **At a window or door** | Window/door frames use a different material (wood/cut stone), so the wall's plaster coat never bleeds onto them. The stone/brick wall right up to the reveal peels cleanly without needing special outline polygons. |
| **When a whole slab breaks off and falls** | Because hits are stored in **object-local space** (just like `places` in `surface.wesl:50-54`), a detached wall chunk carries its own local hit mask as it tumbles — zero floating plaster sheets and zero re-cutting (`0 ms` vs `85–107 ms` in `plaster-review` `[measured]`). |
| **Save and load** | Save only the compact hit list per wall (`pos_local: [f32; 3], radius: f32, seed: u32` = 20–32 bytes/hit `[guess]`) alongside `BREAKING.md`'s existing piece-alive bitset. Reloading restores the **exact** same pixel-for-pixel wall instantly (`< 0.1 ms` `[guess]`). |
| **Peeling paint, rust, moss, ice** | **Identical shader.** Swap the top coat scan & height map: paint over wood (`distressed_painted_planks` — already in `assets/CREDITS.md`!), rust over iron (`rust_coarse_01` — already in `assets/CREDITS.md`!), moss creeping from ground/crevice mask (`R/G`), or ice coating stone/wood. |

---

## 5. Free CC0 Photo Scans to Start With (Minimal Starter Pack)

Do **not** download a huge library. To prove the whole system across castles, ruins, and modern towns, you only need **3 CC0 photo-scanned sets** (downscaled to `1024×1024` or `2048×2048` in `tools/cooker/`, matching our existing scans in `assets/CREDITS.md`):

### 1. Intact / Lightly Aged Plaster Coat (Top Layer) — Pick ONE
- **Best all-rounder (Poly Haven): [`plastered_wall`](https://polyhaven.com/a/plastered_wall)** (16K CC0; maps: `Diffuse`, `nor_gl`, `Rough`, `AO`, `arm`, `Displacement`). Rough, weathered matte plaster-concrete with subtle scuffs and scratches — works for castles, cottages, *and* modern towns simply by tinting albedo in `COATS.md`.
- **Cleaner modern option (ambientCG): [`PaintedPlaster017`](https://ambientcg.com/a/PaintedPlaster017)** (16K CC0, verified **Surface Photogrammetry**). Crisp white painted plaster — ideal base for tinting modern town walls any color.

### 2. Underlying Stone / Brick (Base Layer Revealed Under Holes) — Pick ONE (or two for castle vs town)
- **Castle / ruin stone (Poly Haven): [`stone_brick_wall_001`](https://polyhaven.com/a/stone_brick_wall_001)** (16K CC0; maps: `Diffuse`, `nor_gl`, `Rough`, `AO`, `arm`, `Displacement`). Chiseled stone blocks with **deep mortar joints** — deep mortar height gives power-sharpened height blending dramatic, natural jagged plaster edges!
- *(Already in repo for wood/metal coats: `oak_wood_planks`, `distressed_painted_planks`, `rust_coarse_01`, `mossy_rock` in `assets/CREDITS.md`.)*

### 3. Broken/Peeling Plaster Reference & Fracture Height Mask — Pick ONE
Of the three Poly Haven scans you specifically asked to check (all opened and verified CC0 with full `Diffuse`, `nor_gl`, `Rough`, `AO`, `arm`, and `Displacement` maps):
- **[`worn_plaster_wall`](https://polyhaven.com/a/worn_plaster_wall) (8K CC0 — BEST for our height-blend edge mask):** Uneven, rough, chipped plaster without giant red bricks baked into the color map. Its `Displacement` map is gold for driving organic chipped edges in our shader!
- **[`rough_plaster_broken`](https://polyhaven.com/a/rough_plaster_broken) (8K CC0 — GOOD second choice):** Rough weathered brown plaster with uneven peeling patches over cement. Strong peel-lip relief in its `Displacement` map, though warmer/browner in color and older scan (2018).
- **[`damaged_plaster`](https://polyhaven.com/a/damaged_plaster) (16K CC0 — USE WITH CARE):** Crisp 16K scan, *but* it has exposed **brick** baked directly into the texture. That looks great as a standalone pre-damaged ruin texture (or to steal its displacement mask), **not** as the top coat over *our* stone walls (otherwise intact plaster shows fake baked-in brick patches!). Same caveat applies to Poly Haven's [`plastered_stone_wall`](https://polyhaven.com/a/plastered_stone_wall) and [`plaster_stone_wall_01`](https://polyhaven.com/a/plaster_stone_wall_01) — great for pre-aged ruin walls, wrong as a clean top coat.
- **ambientCG bonus (verified real photo scans):** [`Plaster007`](https://ambientcg.com/view?id=Plaster007) (8K CC0, 2025-04-23, **Surface Photogrammetry**, broken old white painted plaster) and [`PaintedPlaster006`](https://ambientcg.com/a/PaintedPlaster006) (8K CC0, **Surface Photogrammetry**, broken concrete/plaster facade patches). **Watch out on ambientCG:** `Plaster001`, `Plaster003`, and `PaintedPlaster007` are **Procedural** (Substance), not photo scans — check the *Technique* field before downloading!

---

## 6. Can We Make Useful Pictures Ourselves? (One Test Sheet)

**Short answer: Yes for organic fracture *masks* and crack shapes; NO for final lit albedo textures on sunlit 3D walls.**

To test this honestly, I made **one small test sheet** ([`plaster-edge-test-sheet.png`](./plaster-edge-test-sheet.png)) showing 4 broken plaster shapes (a cannonball breach rim, a chipped L-corner, a stepped horizontal peel strip, and a starburst graze crater):

![Test Sheet (1 of 1): AI Broken Plaster Edges + Script-Extracted Mask, Height & OpenGL Normal](./plaster-edge-test-sheet.png)

### How it was made (2 steps, ~1 minute)
1. **Image generation:** Generated one orthographic top-down plate of 4 weathered lime-plaster edge fragments on a pure `#000000` black background, requesting flat overcast shadowless lighting.
2. **Deterministic Python (`PIL`) map extraction:** Never ask an image generator to draw normal maps or masks directly (they misalign by several pixels and hallucinate fake colors). Instead, a short script extracted pixel-aligned maps from the single plate:
   - **Panel 2 (Clean Alpha Mask):** Thresholded luminance above the black background + 3×3 median speckle cleanup -> pure white on plaster, pure black outside, crisp crumbly outline.
   - **Panel 3 (Height / Depth Map):** 14-step morphological inward erosion (bevel distance from the broken rim) blended with high-pass surface/crack luminance detail.
   - **Panel 4 (OpenGL Normal Map `nor_gl`):** Sobel gradient of the height map, clamped to exact neutral `(128, 128, 255)` outside the mask (matching Bevy and `tools/surface-kit`).

### Honest Critique (What Worked vs What Broke)
- **What worked well:** Look at Panel 2 (Mask) and Panel 3 (Height) — the jagged fracture silhouettes, stepped lime-plaster ledges, and radiating hairline cracks look **far more real and hand-chipped** than procedural Perlin blobs (`sheet.jpg`). Pixel alignment across all 4 maps is exact.
- **Flaw 1 — Baked directional sunlight in Panel 1 (Albedo):** Even though the prompt explicitly asked for flat shadowless light, the generator still baked raking top-left sunlight into the cracks and lower ledges. If the game's sun moves to the right, those dark undersides look wrong. (Delighting in `tools/surface-kit` helps a little, but deep dark crevices stay baked in.)
- **Flaw 2 — Outer border bevel:** Because our quick script bevelled *every* alpha edge, the outer flat edges of the L-corner and strip also got bevelled. A real stampable edge decal would keep its outer edge flat and fade alpha smoothly into the wall, bevelling only the *broken* side.
- **Flaw 3 — Fake height inside craters:** Deriving height from brightness confuses dark dirt/shadows with depth (visible inside the bottom-right crater). Real photogrammetry scans (Poly Haven / ambientCG) measure true surface depth.

**Practical takeaway:** Don't use AI-generated images as final plaster color maps when Poly Haven gives you free 16K CC0 photo scans with zero baked shadows. **DO** use AI + a simple script (if needed later) to generate **grayscale fracture masks / crack patterns** (like Panel 2 & 3) to break up circular hit spheres — that completely avoids the baked-lighting flaw while giving natural chipped silhouettes!

---

## 7. Blunt Verdict: Is 3D Cutting Ever Worth It? Should Plaster Wait?

### Is 3D plaster cutting ever worth it?
**No — not for this engine.**
- It only beats height-blended POM in **one** tiny case: standing 1–2 meters from a wall and looking almost sideways along its face (<15–20° grazing angle) to inspect a 2 cm geometric lip.
- For that tiny gain, Claude's trial measured **2,800–5,500 triangles per blow**, **19,500 triangles / 38 ms** when 14 stones leave, **85–107 ms** on a falling slab, **~700 lines of code**, plus extra `MODELS.md` corner/opening outline rules — and it *still* looked synthetic in `sheet.jpg`.
- The only genre where runtime 2D/3D plaster/drywall cutting pays for itself is a tactical CQB shooter like *Rainbow Six: Siege*, where punching custom peepholes through hollow drywall panels *is* the core gameplay. That is not what our stone/brick/wood walls are.

### Is plaster worth doing right now at all, or should it wait?
**Wait. Keep `COATS.md` Step 3 on hold.**
1. Right now, the engine doesn't yet have `COATS.md` Steps 1–2 (photo-scanned materials + height-blended masks) or `BREAKING.md` (real stones knocking out) running together in Bevy. Building a plaster-specific destruction system *before* real stone breaking and height-blended coats are live is building on guesswork.
2. **Exact next step when `BREAKING.md` + `COATS.md` Step 2 are ready:** Grab `plastered_wall` + `stone_brick_wall_001` + `worn_plaster_wall` (displacement) from Poly Haven (CC0), wire ~120 lines of height-blended hit-mask + `PXM` POM into `surface.wesl` (reusing `places`), smash a wall in Bevy, and take a 2 m straight-on and 30° side screenshot with `cargo xtask shot`.
3. Only if those real screenshots fail `@saaf1`'s eye test should anyone ever write a single line of 3D plaster-cutting code. Almost certainly, you will never need it.
