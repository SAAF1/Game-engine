# 8. The Smallest First Version (80–90% Value for 10% Work)

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

Do NOT build all 6 ways, all 6 seams, a mould reader, and 4 monolithic fracture modes at once.

## What V1 Includes — and What Waits for V2

**V1 is a pure, deterministic compiler inside `tools/cooker/`** that turns a short `*.creation.json` file into the exact `*.build.json` format `MODELS.md` already plans. **Zero new runtime engine code is needed to start!**

| Piece | In V1 (10% work → 80–90% value) | Waits for V2 |
|---|---|---|
| **Front door** | **Parametric `.creation.json` FIRST**, then a thin Mould Adapter (Step 5) that writes `.creation.json` from a `.glb`. | Direct mould-to-interior guessing. |
| **Ways to Build** | **3 procedural ways** (`framed_skin`, `stacked`, `truss_frame`) + `monolithic` (unbroken bay blocks + material tags) + `explicit` (`MODELS.md` direct pieces). | `vault_arch` (cathedrals/stone arches); full cloth `tension_net` (V1 uses `JOINTS.md` ropes directly). |
| **Seams** | **4 core seams:** `bear_on`, `frame_into`, `interlock`, `pierce` + `move_on` passthrough to `JOINTS.md`. | `tie_or_brace` runtime collapse trigger in `BREAKING.md` (V1 checks ties at cook time). |
| **Monolithic breaking** | Bay-sized blocks + `rough_cut` lumps (already Step A of `FROM-A-MODEL.md`) + `glass_tempered` instant vanish. | Concrete rebar cage (`slab_punch`), steel dent/petal (`metal_yield`), annealed spiderweb glass. |

**Why these 3 ways + `monolithic` + `explicit` give 80–90% of the value:** Look back at the 21-object matrix in [Section 2](./02-ways-to-build.md). With just `framed_skin`, `stacked`, `truss_frame`, simple `monolithic` blocks, and `explicit` parts + `JOINTS.md`, you can build: **rowing boats, wooden warships, steel tugs/battleships, timber houses, brick houses, castles (except vaulted rooms), truss bridges, tower cranes, skyscrapers, carts, cannons, and simple planes!**

---

## Seven Small Steps — Each With a Pre-Known Right Answer

Following `NEXT-ROUND.md` ("work with a right answer; an agent that didn't build it judges"), every step below is one small PR with **exact numbers written down BEFORE coding**. No human or Mac is needed for Steps 1 to 6.

### Step 1 — Compiler shell + Datums + `stacked` wall with `pierce` & `interlock`
- **Build:** `.creation.json` → `.build.json` compiler; `surfaces`, `levels`, `voids`; `stacked` brick courses with `interlock` 90° corners and `pierce` stone lintels over openings.
- **Test model:** A 4-wall single-storey brick box (6 m × 4 m × 3 m) with 1 doorway and 1 window (~300 bricks (g)).
- **Pre-known right answers (oracle):**
  1. Compiled twice → **identical SHA-256 bytes** (determinism).
  2. Brick count matches formula `(perimeter / unit_long) × courses − void_bricks ± 2` written down before running.
  3. Zero overlaps > 0.1 mm at all 4 corners; courses strictly alternate at corners.
  4. Both lintels extend exactly `150 mm ± 1 mm` past each jamb onto solid brickwork.
  5. Ray cast passes straight through doorway and window, and hits solid brick everywhere else.
  6. Passes `MODELS.md` checks + stands untouched for 60 s in engine. Removing the window lintel in test drops the brick wedge above it.

### Step 2 — `truss_frame` + `bear_on` + `move_on` (Bridge & Crane Mast)
- **Build:** Node-and-stick generator for 2D/3D triangulated trusses, gusset blocks at nodes, and `bear_on` support bearings.
- **Test models:** (a) A 12 m Pratt truss bridge (6 bays of 2 m); (b) a 15 m vertical lattice crane mast + horizontal jib on a `JOINTS.md` slewing hinge + concrete counterweight block.
- **Pre-known right answers (oracle):**
  1. Exact bar count and node count match hand sum (`6 bays × 2 sides = exact chord/post/diagonal count`).
  2. Structural rigidity check passes **Maxwell's rule** ($m \ge 2j - 3$ in 2D planar truss; $m \ge 3j - 6$ in 3D space truss (s, classical statics)). A test recipe missing one diagonal is **refused** by the compiler!
  3. Total mass matches `sum(stick_volume × density)` within 0.5%; crane center of mass sits within 10 cm of mast center line (does not tip untouched!).
  4. In engine, a 2-tonne test crate rolls across the bridge without falling; cutting one bottom-chord bar drops the span.

### Step 3 — `framed_skin` (flat & sloped) + full `interlock` / `bear_on` / `frame_into` / `pierce` (Two-Storey House)
- **Build:** Flat/sloped `framed_skin` (studs/joists/rafters snapped to shared `grids` + staggered boards/sheathing), `frame_into` floor ledger/hangers, sloped gable trimming, roof ridge `interlock`, ceiling-tie check.
- **Test model:** **Recipe 3** (Two-storey house from [Section 5](./05-words-to-thing.md) — both a all-timber variant AND a brick-walls + timber-roof variant using the **exact same code**!).
- **Pre-known right answers (oracle):**
  1. Every rafter lands within 2 mm of its paired ceiling joist and wall stud/top-plate (`stud_grid` lock).
  2. Zero wall boards poke above the sloped roof planes; zero light leaks at wall corners, eaves, or ridge.
  3. A test recipe omitting `ceiling_ties` on a pitched roof is **refused** with `"roof has outward thrust with no tie_or_brace"`.
  4. Deleting 1 ground-floor corner post/cluster drops the roof corner above it in `BREAKING.md` rule 5.2, with zero floating pieces left behind.

### Step 4 — `framed_skin` (curved loft) + `frame_into` curved seam (Wooden Boat + Steel Tug, Same Code!)
- **Build:** Curved surface loft evaluation + offset `hull_inner` + deck/bulkhead surface-intersection trimming + curved `stick` planks/plates with butt-joint stagger rules + shelf/knee seam hardware.
- **Test models:** **Recipe 1** (4.2 m wooden rowing boat) AND **Recipe 2** (18 m welded steel tug) — **zero changed compiler code between the two, only different `.creation.json` files!**
- **Pre-known right answers (oracle):**
  1. Both models pass every `MODELS.md` check (0 floating pieces, 0 overlaps > 10%, 0 plank slivers < 25% width, seam bend ≤ 5° in 30 cm away from bow/stern (m)).
  2. Zero butt-joint violations (checks Great Lakes / Steel rule: neighbour butts ≥ rule distance, same-frame gap ≥ rule count (s)).
  3. Every deck beam end touches the hull shelf/knee within 5 mm; zero light leaks through hull or deck edge.
  4. Both float in engine within **2 cm** of Archimedes hand calculation (`displaced_water_mass = total_piece_mass + ballast`), with positive righting arm at 20° heel (`GM > 0` (m)).
  5. Removing 2 underwater planks/plates lets water flood in (`BREAKING.md` part h) and sinks/heels the boat; on the steel tug, watertight bulkheads keep flooding inside the damaged compartment!

### Step 5 — The Mould Adapter (`.glb` skin → `.creation.json` → `.build.json`)
- **Build:** A thin front-end script that reads a plain `.glb` mesh (reusing `tools/cooker/src/ship.mjs`'s `HullForm` rasterizer (m) and planar face clustering for buildings) and outputs a **draft `.creation.json`** (hull loft stations, wall planes, roof slopes, detected void boxes) — NEVER bypassing the compiler!
- **Test ("melt and read back", exact oracle from `FROM-A-MODEL.md`):**
  1. Take the finished Step 3 House and Step 4 Rowing Boat, melt each into a hollow painted `.glb` skin (throwing away all internal pieces).
  2. Run the Mould Adapter + the Step 3/4 rules text → recompile to `.build.json`.
  3. Compare rebuilt outside against original: **99% within 2 cm**, all openings within **3 cm**, straightness ≤ **5° in 30 cm** (exact limits from `FROM-A-MODEL.md` (m)).
  4. Compare rebuilt displacement/draft and standing stability against the original known models: within **5%** (g).

### Step 6 — Scale & Hero Test (Our 30 m Test Ship, then HMS Victory in Game Repo)
- **Build:** Thickness-band tables on `framed_skin` (for thick wales / armoured steel belts), segmented compound ribs, bow/stern end-block fallback when curvature exceeds plank twist limits, and instanced `explicit` sub-recipes (cannons, lids).
- **Test model:** First our public 30 m test brig (`make-ship.mjs` melted to skin → Mould Adapter → `.creation.json` → ~3,000 pieces (m)). Later, in the private game repo, HMS Victory sized from [`victory-timbers.md`](../victory-timbers.md) (~7,500 pieces (s)).
- **Pre-known right answers (oracle):**
  1. Public 30 m ship matches current weight (344.7 t (m)), draft, and heel; zero extra draw calls; ≤ 5% more close triangles; ≤ 0.1 ms longer sim step (`MODELS.md` Step 8 budgets (m)).
  2. Piece count stays cleanly inside 3,000–12,000; compile time < 10 s on 4-core cloud machine (g).

### Step 7 — V2 Additions (Only After Steps 1–6 Prove Solid!)
- Add `vault_arch` (arches, barrel/groin vaults + thrust check) → tested on a stone arch bridge and a vaulted castle gatehouse (remove keystone or buttress → collapses).
- Add the 3 remaining lazy hit-time monolithic modes in `BREAKING.md` (`slab_punch` with rebar, `metal_yield` dent/petal, `glass_break` annealed/laminated).
- Add `tension_net` cloth+rope coupling (`WIND-AND-CLOTH.md` + `JOINTS.md`) → tested on a ridge tent (pull 2 pegs → flops) and a suspension bridge (cut main cable → deck drops).

---

## Stop Rules (Borrowing the Repo's Own Discipline)

1. **Two honest tries per step, then park and report** (`NEXT-ROUND.md` rule 3 (m)).
2. **Never add ship-only or house-only `if` branches in the compiler.** If a new object won't fit a way or seam, either generalize the seam rule or move that part to `explicit` — never hack a special case.
3. **Never weaken a check** (overlap limit, straightness limit, 50% untouched strength rule, GM > 0) to push a model through (`AGENTS.md` rule 6 (m)).
4. **Keep the compiler strictly under `tools/cooker/` outputting `.build.json`.** If the Creation Engine ever fails on an asset, hand-authored `.build.json` (`MODELS.md`) still works untouched.
