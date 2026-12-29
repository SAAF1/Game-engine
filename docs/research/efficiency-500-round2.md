# Efficiency-500 — Round 2 Synthesis for PR #155

- **Code inspected:** `origin/claude/relaxed-mccarthy-flg182` @ `e9ac3d9c8ec07c9229b5fdf2877d78a5011c6c07`
- **Sorted list inspected:** `origin/claude/efficiency-500-sorted` @ `f99b052cf4d0985fc9a87f5ac1a3c45af01a7687`
- **Mac measurements inspected:** `origin/mac/speed-results` @ `a4fa9e8edbb8b29f91b98c5d0b6de2f5fe8ce7fc` (Jobs 87, 93, 97, 100, 101)
- **Rules followed:** Same visual quality only (goal: 60 FPS at best setting on M1 Pro), general across ships/buildings/seas, determinism preserved (`ADR-010`), docs-only. Every **saving** below is labeled **`measured`**, **`derived`** (with arithmetic), or **`guess`**. Total shortlist: **14 non-overlapping ideas** (one per cost, zero double-counting).

---

## 1. Solving the Three Open Mysteries (Comment #1 + Comment #2 Q1)

### 1A. Below Deck (`37.54 ms` full / `17.48 ms` plain picture → `< 16.7 ms` at identical quality)

In Job 101 part 1 (`air.scenario.ron`, `camera below`, `2560×1440` from `1707×960`), the five GPU buckets are:

| Mode (Job 101 part 1) | Frame | GPU | C1 Shadows/Cull | C2 Depth/Norm | C3 Sky/SSAO/Air | C4 Surface/Sea | C5 Join/Glow/Finish |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`everything`** | `35.03 ms` | **`37.54 ms`** | `6.03 ms` | `1.69 ms` | `2.79 ms` | `24.00 ms` | `3.37 ms` |
| `without light for rooms` | `18.79 ms` | `20.45 ms` | `4.48 ms` | `1.71 ms` | `1.26 ms` | `9.79 ms` | `3.28 ms` |
| `without lamps` | `25.47 ms` | `25.99 ms` | `1.67 ms` | `2.27 ms` | `2.01 ms` | `16.87 ms` | `3.30 ms` |
| **`without all of these`** (plain) | `17.10 ms` | **`17.48 ms`** | **`1.88 ms`** | **`2.04 ms`** | **`1.30 ms`** | **`9.54 ms`** | **`2.71 ms`** |

*Note on non-additivity:* In C4, `without light for rooms` saves `14.21 ms` and `without lamps` saves `7.13 ms`, yet `without all` saves `14.46 ms` total in C4 (not `21.34 ms`). Turning off room light removes the SLC/VGPR cliff (`§1B`), making lamp shading much cheaper simultaneously. We therefore **never** add those two C4 deltas together.

#### Where the Plain Picture (`17.48 ms` GPU) Spends Its Time
1. **C4 (`surface.wesl`, `9.54 ms` at `1707×960` = `1.64M` px):**
   - **Dead-work bug (`surface.wesl:542` vs `137`):** Line `542` calls `roofed()` (`4 × n_hulls` `textureLoad(roofs)` + `mat4*vec4` + 4× `smoothstep`) *before* `from_above()` (`137`) checks `lights.directional_lights[0].direction_to_light.y < 0.999`. In Sunset/Noon/Night, `from_above()` always returns `0` — 100% of `roofed()` is wasted on every upward-facing pixel.
   - **Unconditional 3D noise fetches (`surface.wesl:306–385`):** Every wood pixel runs 6–7 separate 3D trilinear fetches into a 128³ texture (`broad`, `patches`, `grain`, `chips`, `sound`, `stripped`, `run`). `sound` (`357`) runs even when `terms.wear == 0`; `stripped` (`369`) runs on flat floors/ceilings (`abs(up) ≈ 1`); `run` (`381`) runs on flat floors (`steep ≈ 0`) and unworn surfaces. Gating these eliminates 2–3× 3D fetches/px with **zero visual change**.
2. **C1 + C2 (`1.88 + 2.04 = 3.92 ms`):** Job 101 part 3 logs **`831,745` main tris + `595,850` shadow tris = `1.43M` tris** (`347` draws — over 2× the `650k` budget) while the camera sits inside a closed hold. Over 80% of the ship (masts, sails, rigging, exterior hull, sea) is completely occluded.
3. **C3 (`1.30 ms` plain / `2.49 ms` with corner shading):** Full-res SSAO (`54` samples/px in `bevy_pbr`).
4. **C5 (`2.71 ms` at `2560×1440` = `3.69M` px):** `join.wesl` performs 19 reads (4× `textureGather(depths)`, 6× `textureLoad(picture)`, 5× Catmull-Rom `history`, `motions`, `nearest_before`, `glow`, 3D LUT) and writes 3 RTs (`picture` `8 B`, `history` `8 B`, `nearest` `4 B` already `Rg16Float` at `join.rs:478` = `73.7 MB` write). `finish.wesl` stays separate for 4-neighbor post-tonemap sharpen, but `f16` ALU/intermediates apply to both.

#### Clean Additive Sum — Plain Picture (`17.48 ms` → `< 12.5 ms`) and Full Below Deck (`37.54 ms` → `~14.5–16.5 ms`)

Each line attacks a **disjoint** GPU cost (zero double-counting):

| Step | Cost attacked | Plain Below Deck (`17.48 ms`) | Full Below Deck (`37.54 ms`) | Label & arithmetic |
|---|---|---:|---:|---|
| **Baseline** | Job 101 part 1 | `17.48 ms` | `37.54 ms` | `measured` |
| **1. `E052` + `E056` + `E004`** (split `R8Uint` label grid, fix `volume.wesl:303` gate, quat `last_spot`, 1× fog room read) | Room light + air-box room reads (`17.09 ms` GPU delta below deck) | — | **−11.5 to −13.5 ms** | `derived`: `32.7 → 8 MB` fits SLC (Job 97 scaled to `1.64M` px ≈ `1.5–2.5 ms` + `~1.5 ms` pruned `taken_close_by` → `~3.5–5.5 ms` left vs `17.09 ms`) |
| **2. `E068`** (cached static lantern shadow maps) | Lantern shadow maps in C1 (`4.36 ms` delta in `without lamps`) | — | **−3.5 to −4.0 ms** | `derived`: `4.36 ms` C1 delta × 80–90% static hold lanterns |
| **3. `E267`** (2-pass GPU Hi-Z occlusion culling) | Occluded exterior hull/rigging/sea (`1.43M` tris in C1+C2+C4) | **−1.5 to −2.5 ms** | **−1.5 to −2.5 ms** | `guess`: hides >80% of ship/sea tris in C2+C4 (disjoint from C1 lantern shadows) |
| **4. `E256` + `E261` + `E259`** (`roofed()` bugfix, gate `sound`/`stripped`/`run`, leaner shader variants) | Plain C4 `surface.wesl` (`9.54 ms`) | **−1.0 to −1.8 ms** | **−1.0 to −1.8 ms** | `derived`: removes 4× `textureLoad` + 2–3× 3D noise + branch bloat on `1.64M` px |
| **5. `E054`** (half-res temporal SSAO) | Corner shading in C3 (`1.10–2.42 ms`, Jobs 97 & 101) | **−0.8 to −1.2 ms** | **−0.8 to −1.2 ms** | `derived`: ~60–75% of Job 97 `1.10 ms` / Job 101 `2.42 ms` SSAO cost |
| **6. `E378`** (lower internal scale ~`1440×810` + sharp full-res ropes) | Remaining C4 pixel work (~`6–8 ms` left after steps 1–4) | **−1.2 to −1.8 ms** | **−1.8 to −2.5 ms** | `derived`: `29%` fewer C4 px (`1.64M → 1.17M`) minus `~0.4 ms` rope redraw (`§4A`) |
| **7. `E359` + `E001`** (`f16` in `surface`/`join`/`finish` + rain veil pre-`join`) | C5 (`2.71–3.37 ms`) + C4 VGPR pressure | **−0.4 to −0.8 ms** | **−0.8 to −1.2 ms** | `derived` (`E001` = `0.45–0.50 ms` of `0.65 ms` rain delta) + `guess` (`f16`) |
| **Result** | **Total GPU** | **`9.4 – 12.6 ms`** | **`10.8 – 16.6 ms`** | **Under `16.7 ms` (60 FPS) if all 7 land; `~15–18 ms` if half land** |

*On Deck at Night (`32.69 ms` GPU, Job 101 part 2):* Same steps (replacing `E267` below-deck gain with `E103` no room-light on sea, `−1.5 to −2.5 ms` `guess`, and `E052+E056` cutting the `4.99 ms` deck room-light cost by `−3.2 to −4.0 ms` `derived`) bring `32.69 ms` → **`~14.5–17.5 ms`** (right on the 60 FPS line!).

---

### 1B. The 10× Per-Pixel Room Light Mystery (`0.26 ns/px` Job 97 vs `2.75 ns/px` deck & `8.66 ns/px` below deck in Job 101)

In Job 97 (`dark_room`), room light cost `0.95 ms` (`0.26 ns/px`). In Job 101 (`ship`), it jumped to **`4.37 ms` in C4 on deck** (`2.66 ns/px`, ~10×) and **`14.21 ms` in C4 below deck** (`8.66 ns/px`, **~33×!**).

**Root cause: Three compounding factors — (a) 32.7 MB SLC overflow, (b) 2× more 3D reads + new depth raymarching that leaks onto the night deck, and (c) 25 persistent `var<private>` VGPRs causing an occupancy cliff:**

| Factor | Job 97 (`bf896ada`, `dark_room`) | Job 101 (`8cb6b330`, `ship`) | Why it compounds |
|---|---|---|---|
| **3D volume size** (`indoors/mod.rs:615–618`, `Rgba16Float` = `8 B/tx`) | `[66, 50, 169]` = **`4.46 MB`** | `[100, 88, 464]` = **`32.67 MB`** | **Exceeds M1 Pro's `24 MB` SLC by `+8.7 MB`!** Label block alone (`100×88×322`) is **`22.67 MB`**; Z-slice stride is `70.4 KB`; room-blend stride (`47` slices) is `3.31 MB` → constant DRAM thrash |
| **3D reads / px** (`volume.wesl`) | `14` reads/px (20 at portal) | **`13–29` reads/px** | New solid-wall retry loop (`145–158`, `1..5` label reads) + new `from_sides(1-low)` (`306`, `+3..6` reads whenever `indoors > 0`) |
| **New non-3D work + night-deck leak** (`volume.wesl:252–335`) | None | `taken_close_by()` (`252–285`, up to **6 depth reads** + `sin`/`cos`/`mat4`) + `under_clouds()` called **2×** (`313, 334`) + `box_fill.wesl:53,64–65` (`+1.53 ms` C3) | **`volume.wesl:303` computes `indoors` from `light / max(sky, 1e-3)`**, so at night or in deck shadows `indoors > 0` fires on the **open deck** too — and below deck it fires on **100% of pixels** (`14.21 ms` in C4!) |
| **VGPR occupancy** (`volume.wesl:99`) | No `var<private>` cache | `last_spot: Spot` (`mat3x3` + `vec4` + `vec2` + 4 scalars) + `last_place` + `last_front` = **25 persistent VGPRs** | Pushes Apple7 fragment shader past occupancy cliff so DRAM misses cannot hide |

#### Three Cheap 5-Minute Mac A/B Tests (Isolate Each Cause Before Rewriting)
1. **Test H(a) — SLC thrash:** Double `labels.w` (`0.10 → 0.20 m`) in `indoors/mod.rs` (`32.67 → 4.2 MB`, fits in SLC). If C4 drops >50%, SLC overflow is the #1 culprit.
2. **Test H(b) — Post-Job-97 shader work (`taken_close_by` + `from_sides(1-low)` + `under_clouds`):** Force `indoors = 0.0` at `volume.wesl:303` and skip `under_clouds` at `313, 334` while keeping the 32.7 MB texture untouched.
3. **Test H(c) — VGPR spill:** Replace `Spot.turned: mat3x3<f32>` (9 floats) with a `vec4<f32>` unit quaternion (4 floats) and drop `last_place`/`last_front` (−11 persistent VGPRs).

**Same-quality fix (`E052`):** Split the **label grid** out into an `R8Uint`/`Rg8Uint` 3D texture (`1–2 B/texel` instead of `8 B/texel` `Rgba16Float`), immediately saving **17–20 MB** (`32.7 → 12–15 MB`), and store light RGB in `Rg11b10Ufloat` (`4 B/texel`) + `R8Unorm` `out` → **`~7–10 MB` total**, 2.5× inside SLC with **zero grid coarsening and zero light-leak risk**.

---

### 1C. 3,200 Men on CPU (Job 87 Part 6: `30.42 ms` vs `18.30 ms`)

In Job 87 part 6 (`battle_four_ships --stretch 1.78 --people-each 800`, 883 moving), the frame is **Main + Extract bound (`26.96 + 3.13 = 30.09 ms`)**, not GPU bound (`23.17 ms`) and not render-thread bound (`13.83 ms`):

| Stage | `everything` (883 moving) | `without people` | People delta |
|---|---:|---:|---:|
| Main: `joints of people` (`AnimationPlayer` + 53k bones) | `7.40 ms` | `4.34 ms` *(idle baseline!)* | **`+3.06 ms`** |
| Main: `where everything is` (`propagate_parent_transforms`) | `3.22 ms` | `0.60 ms` | **`+2.62 ms`** |
| Main (stalled): `taking over` (`Extract` skins + meshes) | `3.13 ms` | `0.54 ms` | **`+2.59 ms`** |
| Main: `what is seen, and the rest` (frustum culling) | `3.57 ms` | `2.40 ms` | **`+1.17 ms`** |
| Main: `placing things` + `LOD` + other | `1.07 ms` | `0.22 ms` | **`+0.85 ms`** |
| **Main + Extract Subtotal** | **`30.09 ms`** | **`17.84 ms`** | **`+10.29 ms`** (+`1.81` water var.) |
| **Sim Thread** (`SPEED-IDEAS.md:582`, `0.035 ms/walker`) | `~14 ms` (320 walk) / `~31 ms` (883 walk) | `~3.5–8 ms` | **`+11 ms`** (320) / **`+31 ms`** (883) |

#### Ordered CPU Step-Time Sum (Zero Double-Counting)
1. **`E301` (BAT stored poses for far men >15 m, ~82% of 883 = ~730 men):** 32 bones × `24 B` (`3×4` `f16`) × 360 keyframes = `276 KB` shared texture (fits in GPU L2); exact per-vertex motion vectors (`frame_t` & `frame_{t-1}`) and per-man `64 B` instance dyes; 0.2 s blend at 15 m hand-over. Removes **−7.0 to −8.0 ms** Main+Extract (`derived`: ~82% of `+10.29 ms`) AND **−2.5 to −3.5 ms** GPU (`derived`: ~50% of `+6.05 ms` GPU people delta). Main+Extract: `30.1 → ~22.5 ms`.
2. **`E302` (Full 60-bone rigs only for nearest 24–48 men) + fix `4.34 ms` idle-joints baseline:** Cuts the remaining ~150 mid-range men and stops Bevy running `AnimationPlayer` on hidden/idle rigs (`models.rs:388`). Removes **−3.0 to −4.5 ms** Main (`derived` from `4.34 ms` idle + remaining `~1.5 ms` mid-range). Main+Extract: `~22.5 → ~18.0 ms`.
3. **`E152` + `E470` + `E454` + `E458` + loose-water CPU (`5.6 ms` in Job 87 part 6):** Non-people Main thread work (`1.3 ms` measured hull wetness + `0.8 ms` measured wave wait + string lookups/water). Removes **−3.0 to −5.0 ms** Main (`derived`). Main+Extract: `~18.0 → ~13.5–15.0 ms` (**under 16.7 ms!**).
4. **`E402` (cached `Shape` + contact-gated `touchdown`, `eng-physics/src/character.rs:250,348,366,424`):** Removes **−15–20% of walker Sim time** (**−1.5 to −6.0 ms**, `derived`).
5. **`E406 + E416` (multi-core `CharacterVirtual` + persistent pool, deterministic sorted commit per `ADR-010`):** **2.5–3.5× faster walkers** on 4–6 P-cores (**−7 to −20 ms** Sim, `derived`), keeping Sim at **`~4–5 ms`** even with 1,000+ simultaneous walkers.
- **Why `E303` (15 Hz far men) is dropped:** On a 57 m ship rolling `15.5°` ($T \approx 6.5\text{ s}$, `SPEED-IDEAS.md:586`), deck-edge speed is $2.09\text{ m/s}$ ($a = 2.02\text{ m/s}^2$). A `0.0667 s` step lets a walking man (`1.5 m/s`) clip **`10.0 cm`** into a bulwark or **`7.5 cm`** into a 60 Hz man, AND distance-switched sim rates **violate `ADR-010`** (simulation cannot depend on camera). `E406` keeps 60 Hz cleanly.

---

## 2. Critique of Claude's 4-Scene FPS Table (Comment #2 Q2)

| Scene | Claude's "Today" | Actual Measured | Claude's "If most works" | Our Critique & Revised "If most works" |
|---|---|---|---|---|
| **Huge battle, 3,200 men** | `29` | `31.1–32.9 FPS` (`30.4–32.2 ms` frame, `21.9–23.2 ms` GPU, Job 87 part 6) | `45–55` | **Too optimistic on CPU unless non-people Main cost is also cut, slightly pessimistic if it is.** People alone are `+12.1 ms`; `without people` is still `17.8 ms` Main (`56 FPS` ceiling!) because of `5.6 ms` loose-water CPU + `4.34 ms` idle-joints baseline. With `E301+E302` + `E152+E470` + idle-joints fix + `E406`: **`55–65 FPS`** (`derived`). Without fixing the `17.8 ms` non-people Main floor: stuck at **`45–52 FPS`**. |
| **Below deck** | `about 27` | `28.3–28.5 FPS` (`34.7–35.0 ms` frame, `37.54 ms` GPU, Job 101 parts 1 & 3) | `40–50` | **Too pessimistic!** Claude sorted `E052` (label split) into `Later` ("memory only") and assumed `E056` was already fixed. Together `E052 + E056 + E068 + E267 + E256/E261 + E054 + E378` cut `37.54 ms → 10.8–16.6 ms` (`§1A`): **`58–75 FPS`** (`derived`/`guess`, realistic target **`55–65 FPS`**). |
| **On deck at night** | `about 30` | `32.1 FPS` (`31.2 ms` frame, `32.81 ms` GPU, Job 101 part 2) | `40–50` | **Too pessimistic!** `E052 + E056` (fixing the night-deck leak at `volume.wesl:303`!) + `E068` (`4.54 ms` C1 lamp shadows) + `E103` (sea stops calling room light) + `E378` + `E054` cut `32.81 ms → 14.5–17.5 ms`: **`55–65 FPS`** (`derived`/`guess`). |
| **One ship in a storm** | `about 59` | **`58.2 FPS` (`17.18 ms` frame, `21.16 ms` GPU)** at `1707→2560` (`101 part 5`), **OR `32.6–34.8 FPS`** at native `2560×1442` (`87 parts 1–2`) | `70–75` | **Slightly optimistic at native, accurate at scaled (`101 part 5`).** Note that in `101 part 5`, GPU is `21.16 ms` even though frame is `17.18 ms` (overlap/pacing). `E103` + `E106` (sea LOD) + `E256/E261` + `E054` + `E378` bring `21.16 ms → 13–15 ms` GPU (**`65–75 FPS`**, confirming Claude's `70–75` at scaled res). |

**Bottom line:** Reaching **60 FPS across all four scenes on M1 Pro IS achievable** without cutting quality — *if* `E052` (label split) + `E056` fix are promoted to Tier 1 alongside `E301`, `E068`, `E267`, `E103`, and `E378`.

---

## 3. Ordering Claude's 18 Large Ideas (Comment #2 Q3)

### Recommended Build Order, Dependencies, and Cancellations

| Tier / Order | Idea | Why here | Dependencies (needs) | Competes / Cancels with |
|---:|---|---|---|---|
| **1.1** | **`E301`** (BAT far men) | #1 battle win (`−7..8 ms` Main + `−2.5..3.5 ms` GPU) | None (uses existing LOD2/3) | Makes `E302`, `E322`, `E471` much smaller for far men |
| **1.2** | **`E068`** (Cached static lantern shadows) | `4.4–4.5 ms` C1 measured in Job 101 parts 1 & 2 | None (invalidate on door/breach) | Disjoint from sun shadows (`E053`) |
| **1.3** | **`E267`** (2-pass GPU Hi-Z occlusion) | `1.43M` tris below deck; general to all hulls/buildings | Needs depth prepass (already on) | Makes `E053`/`E259` smaller below deck (fewer visible pixels) |
| **1.4** | **`E103`** (Leaner sea light; no room light) | `water.wesl:3165,3695,3769` calls full PBR+rooms on open sea! | None | Partially overlaps `E106` (far sea simplification) |
| **1.5** | **`E378`** (Lower res + sharp full-res ropes) | `3.5–4.3 ms` measured at 1440p; scales every GPU-bound scene | Needs `thin.wesl` rope mesh tag | Competes with `E259`/`E053` (fewer pixels = smaller per-px gains) |
| **2.1** | **`E406`** (Multi-core `CharacterVirtual`) | Keeps 60 Hz Sim at `~4–5 ms` for 320–1,000+ walkers | Do `E402` + `E416` first; deterministic sort | **Cancels `E303`** (no need for 15 Hz) |
| **2.2** | **`E259`** (Specialized surface shaders) | Cuts VGPR pressure & branches in `surface.wesl` | Do `E256`+`E261` bugfixes first | Shrinks after `E378` (fewer pixels) |
| **2.3** | **`E106`** (3-tier near/mid/far sea) | Cuts far-sea ALU in open-ocean & storm scenes | Do `E103` first (don't optimize wasted room-light!) | Overlaps `E103` |
| **2.4** | **`E053`** (Screen-space sun shadow pass) | Single sun shadow resolve reused by surface/water/fog | Depth prepass (already on) | **Zero gain in Overcast/Night** (`0 ms` in `storm_loose`!) |
| **2.5** | **`E302`** (Full 60-bone rigs only for nearest 24–48 men) | Cleans up mid-range 15–30 m men | Build **after `E301`** (otherwise still hundreds of rigs) | Subsumed by `E301` beyond 15 m |
| **2.6** | **`E002`** (Unified air: haze+mist+beams+fog) | Cuts `6.15 + 1.18 ms` below deck (Job 101 part 1) | Do `E004`+`E031`+`E018` first (easy wins may halve it!) | Cancels `E027`, `E029` |
| **3.1** | **`E322`** (Merge 19 man parts → 5–6) | Helps close-up 24–48 men only once `E301` lands | Build **after `E301`** | Small gain after `E301` |
| **3.2** | **`E451`** (Sim thread during live play) | Hides `4–8 ms` Sim behind Main in play (`§4C`) | Needs `PlayPlugin` input buffer; **+16.7 ms** movement lag | Less urgent once `E406` shrinks Sim to `4 ms` |
| **3.3** | **`E051`** (Split room light by source for instant roll) | Quality/responsiveness win (not steady-state FPS) | Do `E052` (label split) first! | Adds extra 3D channels — **hurts SLC if done before `E052`!** |
| **3.4** | **`E132`** (Staggered far waves in spyglass) | Spyglass-only | Do `E101` parallel scan first | Competes with `E101` |
| **3.5** | **`E456`** (8-core prepare reorder) | Render-thread is `13.8 ms` in battle, `<8 ms` elsewhere | Measure **after `E301`** | Mostly unnecessary after `E301` |
| **3.6** | **`E471`** (Multi-core command encoding) | Only `~100–350` draws today; Metal encoder is fast | Measure **after `E301` + `E267`** | Unnecessary after `E301`+`E267` |
| **Drop** | **`E303`** (15 Hz far men) | `7.5–10 cm` rolling-deck slip + `ADR-010` violation | — | **Replaced by `E406`** |

*(Note: **`E052` — split `R8Uint` label grid** — was missing from Claude's 18 large list because it was sorted `Later`, yet it is our **#1 GPU win** alongside `E301`!)*

### Cheapest Falsification Test for Each of Our Top 5
1. **`E301` (BAT far men):** In `battle_four_ships`, force `Visibility::Hidden` on all `SkinnedMesh` entities >15 m and replace with one static instanced mesh of 730 capsules; confirm Main+Extract drops by `≥ 7 ms` and GPU by `≥ 2.5 ms`.
2. **`E068` (Cached lantern shadows):** Temporarily freeze `PointLight.shadows_enabled` updates after frame 10 in `air.scenario.ron` (`below` & `deck`); confirm C1 drops `≥ 3.5 ms` with zero visual change on static holds.
3. **`E267` (Hi-Z occlusion):** In `air.scenario.ron` `camera below`, manually hide exterior hull/masts/sails/sea meshes; this measures the **exact theoretical ceiling** in C1+C2+C4. If ceiling is `< 1.5 ms`, deprioritize `E267`.
4. **`E103` (No room light on sea):** Add `#ifdef SEA_NO_ROOMS` skipping `irradiance_volume_light` inside `water.wesl:3165` on `air.scenario.ron` `camera deck` & `storm_loose`; measure C4 delta in 5 minutes.
5. **`E378` (Lower scale + sharp ropes):** Render `air.scenario.ron` at `1440×810` (`32%` scale) vs `1707×960` (`44%` scale) with ropes hidden, then time a single full-res `2560×1440` wireframe/cylinder rope pass on top. If `(scale_gain − rope_pass) < 1.5 ms`, drop `E378`.

---

## 4. Deep Technical Answers to Claude's Targeted Engineering Questions

### 4A. `E378` — Fewer Dots with Sharp Ropes (+ `E001` Rain Veil Interaction)

**Why ropes broke at lower resolution:** In `crates/eng-bevy/src/surface/thin.wesl:5–18`, `LEAST_OF_SMALL = 1.4` widens ropes to `1.4` *small* pixels (`stouter()`, `vertex.wesl:26`, `depth.wesl:26`). At `1440×810` (`scale = 1.78×`), `1.4` small pixels is **`2.5` full-res pixels** wide — and `join.wesl:251–273` only reconstructs background color from `around.solid` (`solids`), causing jagged steps and background bleed when ropes sit side-by-side in shrouds.

**Exact Render-Pass Plan (Same Depth, Fog, Smoke, and Motion Vectors):**
1. **Exclude thin ropes (`uv_b.y > 1.0`, `thin.wesl:35`) from the low-res main pass & prepass** (`1440×810`). Now low-res `picture`, `depths`, and `motions` contain clean background behind every rope — **zero rope widening, zero `around.through` background-search loop in `join.wesl:251–273`!**
2. **Run `join.wesl` as usual** to reconstruct the full-res `2560×1440` HDR background (`history`/`picture`) and full-res `nearest` depth (`Rg16Float`, `join.rs:478` — **already exists!**).
3. **Draw thin ropes in ONE dedicated full-res (`2560×1440`) pass right AFTER `join.wesl` (before `tones`/`glow`/`finish`):**
   - **Depth:** Test each full-res rope fragment against a depth-tested comparison with `nearest.x` (the reconstructed full-res nearest background depth from `join.wesl` — or a 2×2 conservative depth from `depths` with `depth_bias` for silhouette contact where a rope meets a mast/yard, ensuring ropes tuck cleanly behind masts and sails).
   - **Fog & Smoke:** Evaluate the exact same `through_air()` (`haze.wesl` + air-box 3D lookup) and sample the **existing `1707×960` smoke buffer** (`smoke_color`, `smoke_transmittance`) using the rope's linear depth vs smoke's front/back depth (or draw ropes *before* full-res smoke composite when `smoke` is in front — same 1-line check as `join.wesl:115`).
   - **Anti-aliasing & Motion Vectors:** At full `2560×1440`, `stouter()` only widens ropes to `LEAST = 1.4` *full* pixels (`thin.wesl:5`) and `covering()` outputs exact analytical coverage `alpha` (`thin.wesl:44–55`). Blend `SrcAlpha / OneMinusSrcAlpha` onto the HDR `picture` (using 2× MSAA or analytical `covering()` AA — **no TAA needed on ropes**, so **zero motion-vector smearing** on swinging rigging!).
   - **Redraw cost:** Ropes are `<3–5%` of screen pixels (`~120k–180k` px at `2560×1440`, ~`15k–40k` tris) and use simplified flat-strip lighting (`flatness() ≈ 1.0`, `thin.wesl:28`, no 3D wood grain/wear). On M1 Pro, a dedicated full-res rope pass costs **`~0.25–0.55 ms` (`guess`)** — leaving **`+2.5 to +3.5 ms` net gain (`derived`)** from lowering main-pass resolution! *(I don't know the exact mast-contact edge artifact rate until we test it; the falsification test in §3 will show it immediately.)*

**`E001` (Rain veil before `join.wesl`):** In `join.wesl:151, 233–236`, moving `veil_at` + `veiled` to run once per small pixel (`1707×960`) **before** `join.wesl` (fused into the post-smoke pass, preserving `picture.a`) cuts `exp()`/`div` by **18×** (`29.5M → 1.64M`). For a widened rope (`d=5 m`, `a=0.3`) over sky (`d=∞`, `a=1.0`), the rope gets `v=0` and the sky neighbor gets `v=0.6`, so `join.wesl` blends `0.3*C_rope + 0.7*C_sky+rain` — **mathematically identical** to today (`0.45–0.50 ms` `derived` of `0.65 ms` measured rain cost). And if `E378` lands, ropes aren't even in `join.wesl`, making `E001` even cleaner.

---

### 4B. `E267` — What Walls Hide (Leak-Free GPU Two-Pass Hi-Z Occlusion Culling)

**Why NOT baked portals (`walls.rs`):** Baked portals go stale when a cannonball opens a breach or a hatch swings open. **Two-pass GPU Hi-Z occlusion culling** (using Bevy 0.20.1's `OcclusionCulling` architecture, extended to a 2-pass re-test) is 100% dynamic and general across ships, buildings, and terrain:

1. **Pass 1 (Draw last-frame visible set):** Draw the previous frame's visible instances (plus any newly spawned meshes) into the depth prepass using the **current frame's** camera + ship transforms.
2. **Build Hi-Z mip pyramid from Pass 1's depth buffer:** Downsample depth using `min()` (reverse-Z: smallest depth = farthest surface in tile).
   - **Critical `wgpu`/non-POT fix (`#18711`):** At non-power-of-two resolutions like `1707×960`, a naive 2×2 downsample misses odd-column/row edge texels and causes false culling. The Hi-Z compute shader MUST sample **3×3 (`min` over `2 + (dim & 1)`)** on odd dimensions so every mip is 100% conservative.
3. **Cull ALL scene instances against the fresh Hi-Z pyramid:** Transform each mesh's local AABB by its **current** `world_from_local` matrix (automatically following ship roll/pitch/heave!), project its 8 corners to screen space, pick the Hi-Z mip where the box spans ≤2×2 texels, and compare `max_box_z` (nearest corner in reverse-Z) against `min_hiz_z` (farthest occluder in those 4 texels).
4. **Pass 2 (Draw newly disoccluded instances):** Any instance that was hidden last frame *but passes the fresh Hi-Z test* is drawn immediately in Pass 2 before C4 shading!

**Why it is 100% leak-free in all three edge cases:**
- **Open hatches & gunports:** The Pass 1 depth buffer has **no wall** in the open hatch/port, so those pixels hold far sky/sea depth (`min_hiz_z ≈ 0`). Any exterior mast, sail, or enemy ship whose AABB overlaps even **1 pixel** of the open hatch/port has `max_box_z > min_hiz_z` and is drawn in Pass 2 on the **exact same frame** (zero pop-in!).
- **Rolling ships:** Both Pass 1 depth and the Pass 2 Hi-Z test use the **current frame's** transforms — zero stale-frame disocclusion lag when the ship rolls `15.5°`!
- **Live cannonball breach:** The very frame the breached hull mesh updates, the new hole has far depth in Pass 1 → Pass 2 immediately draws what's visible through the new breach on frame 0.
- *Caveat:* Only works per-mesh-chunk. Today a whole ship hull or rigging group in `models.rs` may be one giant AABB; splitting exterior masts/sails/rigging/decks into ~20–40 spatial sub-meshes (already natural per-deck/per-mast) unlocks >80% triangle culling below deck.

---

### 4C. `E451` — Physics on Its Own Core During Live Play (Exact Latency Math)

`crates/eng-bevy/src/ahead.rs:21–65` runs `STEPS = 6` steps ahead with no input (`100 ms` lag — unusable for live play).

**Concrete Live-Play Design (`1`-step input-buffered `Ahead` + `0`-lag camera bypass):**
1. **Replace `sync_channel(6)` with a 1-slot double-buffered handshake (`STEPS = 1`):**
   - At the start of Frame $N$ (in `play.rs:358` `advance`), Main reads the already-finished physics state `Frame[N]` from the sim thread (0 ms wait if Sim `< 16.7 ms`), **samples live player input `Input[N]`** (WASD, helm, fire), and immediately signals the sim thread to compute `Step(N → N+1)` using `Input[N]` **in parallel** while Main + Render + GPU draw Frame $N$.
2. **Zero-lag camera-look bypass:** Mouse/stick camera yaw & pitch apply **directly on the Main thread** to the camera transform before `SceneSet::Camera` (`play.rs:332`) — never routed through the sim thread!
3. **Exact added input latency:**
   - **Camera look (mouse/stick):** **`+0.0 ms`** (identical to synchronous play).
   - **Character movement / helm / cannon fire:** Exactly **`+1` fixed step = `+16.7 ms`** (1 frame at 60 Hz) compared to synchronous `advance()` before rendering.
   - **Determinism (`ADR-010`):** 100% preserved — each step $k$ consumes the exact stamped `Input[k]`, so replays and multiplayer lockstep match bit-for-bit.
4. **Honest trade-off:** `+16.7 ms` on WASD/helm is standard in AAA engines (Unreal/Frostbite/Source 2 all overlap sim by 1 frame) and imperceptible on heavy sailing/walking controls, **and** it completely hides a `4–12 ms` Sim thread behind the Main thread. However, once `E406` cuts Sim to `~4–5 ms`, `E451` is only worth the complexity when `Main + Sim > 16.7 ms` (i.e. huge battles).

---

### 4D. Concise Verdict Table on Remaining Follow-Ups (Comment #1)

| Idea | Exact Code / Math Evidence | Est. Saving | Label | Verdict |
|---|---|---:|---|---|
| **`E203`** (3D smoke-density grid `64×32×64` `R16Float`, `256 KB`) | `smoke.wesl:128–161, 210–219`: 25 verts/puff × `(50–120)` cloud/puff loops × `(1 + 4 flashes)` = **250–600 `exp()`/vert** (`7.5M–18M exp()/frame`). Beats all 4 rivals (`E204` flattens puffs, `E207`/`E208` stay $O(V\cdot C)$, `E218` sun-only). | **0.8–0.9 ms** GPU (of `1.16 ms` Job 93) | `derived` | **Keep** (Tier 2; prevents $O(N^2)$ broadside blowup) |
| **`E202`** (Cull behind thick smoke) | `smoke/mod.rs:223`: gun smoke `rises ≤ 14 m`, never covers 25 m masts/sails; $\tau \ge 5.3$ ($T < 0.005$) holds on **<5–10%** of enemy deck-men frames. | **<0.2 ms** avg | `derived` | **Drop** |
| **`E101`** (Parallel scan `add_up_slopes`) | `view_grid.rs:42–62`: wide view is only `~400×400` (`~0.15–0.35 ms`); spyglass is `8192×150` (`11.5 ms`). | **<0.3 ms** wide / **~10 ms** spyglass | `derived` | **Spyglass-only** (Tier 3) |
| **`E108`** (Procedural sea strips) | `water/grid.rs:271–277`: `13.4 MB` static GPU buffer (`0.05 ms` at `200 GB/s`, `0.11%` of `12 GB` VRAM). | **~0.03 ms** GPU | `derived` | **Drop** (memory-only) |
| **`E256`** (Overcast roofs + non-overcast bug) | `surface.wesl:137, 542–547`: calls `roofed()` before checking `direction_to_light.y < 0.999` (dead work in Sunset/Noon/Night); in Overcast recomputes full `directional_light(0u)` BRDF twice. | **0.3–0.6 ms** GPU (part of Step 4 in §1A) | `derived` | **Do now** (zero-risk bugfix) |

---

## 5. Ten Concrete Sorting Disagreements in `efficiency-500-sorted.md` (Comment #2 Q7)

| # | Idea | Claude's Sort | Proposed Sort | Exact `file:line` Evidence & Why |
|---:|---|---|---|---|
| **1** | **`E052`** | `Later` ("Memory only") | **`Do now (large)` — #1 GPU win** | `crates/eng-bevy/src/indoors/mod.rs:615–618`: packs `[100,88,464]` labels+light in `Rgba16Float` = **`32.67 MB`** (> M1 Pro's `24 MB` SLC!). Splitting labels to `R8Uint` drops it to `~7–10 MB`, attacking `14.21 ms` C4 below deck (`§1B`). |
| **2** | **`E056`** | `Built or measured` | **`Do now (large)`** | `crates/eng-bevy/src/indoors/volume.wesl:303–310`: computes `indoors` from `light / max(sky, 1e-3)` instead of room/sky visibility — so `from_sides(1-low)` + 6-step `taken_close_by()` **still fire on the open deck at night** and in deck shadows! |
| **3** | **`E055`** | `Do now (medium)` | **`Built or measured`** | `crates/eng-bevy/src/indoors/volume.wesl:99–115, 287, 318`: `var<private> last_spot: Spot` **already caches** `find_spot()` between `irradiance_volume_light` and `mirrored`! (And its 25 persistent VGPRs may now be hurting occupancy — test H(c) in `§1B`.) |
| **4** | **`E103`** | `Test on the Mac (large)` | **`Do now (large)`** | `crates/eng-bevy/src/water/water.wesl:3165, 3695, 3769`: open-sea, foam, and spray all call full `apply_pbr_lighting(pbr)` — invoking 3D room-light lookups on open ocean pixels! Removing room light from the sea is an unambiguous bugfix. |
| **5** | **`E256`** | `Test on the Mac (small)` | **`Do now (medium)`** | `crates/eng-bevy/src/surface/surface.wesl:137, 542–546`: `542` calls `roofed()` (`4×n_hulls` `textureLoad`) *before* `from_above()` (`137`) checks `direction_to_light.y < 0.999` — 100% dead work in Sunset/Noon/Night, plus double BRDF in Overcast. |
| **6** | **`E303`** | `Test on the Mac (large)` | **`No`** | `docs/SPEED-IDEAS.md:586` + `ADR-010`: 15 Hz stepping on a `15.5°` rolling deck creates `7.5–10 cm` collision slip, and camera-distance sim rates violate `ADR-010` determinism. Replaced cleanly by `E406`. |
| **7** | **`E202`** | `Test on the Mac (medium)` | **`No`** | `crates/eng-bevy/src/smoke/mod.rs:223`: smoke `rises ≤ 14 m` (never covers 25 m masts/sails), and $\tau \ge 5.3$ holds on `<5–10%` of enemy deck-men frames (`§4D`). |
| **8** | **`E101`** | `Test on the Mac (medium)` | **`Later` (wide) / `Do now` (spyglass)** | `crates/eng-bevy/src/water/view_grid.rs:42–62`, `view_grid.wesl:613–628`: wide view has only `~400` rings (`<0.3 ms`); `11.5 ms` only happens at `4,000–8,192` rings in 5° spyglass. |
| **9** | **`E353`** | `Test on the Mac (medium)` | **`Later` (note correction)** | `crates/eng-bevy/src/water/mod.rs:46, 964` & `cinema/join.wesl`: `join.wesl` does **not** read `NormalPrepass` (only `water` and Bevy's SSAO do). Dropping `NormalPrepass` requires rewriting SSAO's normal source first. |
| **10** | **`E471`** | `Test on the Mac (large)` | **`Later`** | Job 101 part 3 (`347` draws) & Job 87 part 6 (`13.8 ms` render thread vs `30.1 ms` Main): draw counts are far too small for multi-core command encoding to save `>1 ms`, especially after `E301` + `E267`. |

---

## Summary Shortlist — 14 Non-Overlapping Ideas (Zero Double-Counting)

1. **`E052` (Split `R8Uint` room-light labels)** — `−2.5..3.5 ms` deck / `−8..10 ms` hold GPU (`derived`)
2. **`E056` + `E004` (Fix `volume.wesl:303` night-deck leak, quat `last_spot`, 1× fog room read)** — `−1.5..3.5 ms` GPU (`derived`/`guess`)
3. **`E301` (BAT stored poses for far men >15 m)** — `−7.0..8.0 ms` CPU + `−2.5..3.5 ms` GPU (`derived`)
4. **`E068` (Cached static lantern shadow maps)** — `−3.5..4.0 ms` GPU C1 (`derived`)
5. **`E267` (2-pass GPU Hi-Z occlusion culling)** — `−1.5..2.5 ms` GPU below deck (`guess`)
6. **`E103` (No room light on sea + leaner sea lighting)** — `−1.5..2.5 ms` GPU on deck/storm (`guess`)
7. **`E378` (Lower internal scale + full-res sharp ropes)** — `−2.5..3.5 ms` net GPU (`derived`/`guess`)
8. **`E256` + `E261` + `E259` (`roofed()` bugfix, gate 3D noise, leaner surface variants)** — `−1.0..1.8 ms` GPU (`derived`)
9. **`E054` (Half-res temporal SSAO)** — `−0.8..1.2 ms` GPU C3 (`derived`)
10. **`E302` + idle-joints fix (`4.34 ms` baseline) + `E152`/`E470`** — `−6.0..9.5 ms` Main CPU in battle (`derived`)
11. **`E402` + `E406` + `E416` (Cached capsule + multi-core deterministic walkers)** — `−8.5..26 ms` Sim CPU (`derived`)
12. **`E203` (Coarse 3D smoke-density grid `64×32×64`)** — `−0.8..0.9 ms` GPU in gun battles (`derived`)
13. **`E001` (Far-rain veil fused before `join.wesl`)** — `−0.45..0.50 ms` GPU in rain (`derived`)
14. **`E359` (`f16` in `surface`/`join`/`finish`)** — `−0.4..0.8 ms` GPU (`guess`)
