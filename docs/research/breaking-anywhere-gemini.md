# Breaking Anywhere: Research and Plan

**Branch:** `docs/breaking-anywhere` · **Scope:** Research and design plan only (no engine code).  
**Read first:** `BREAKING-PLAN.md`, `ENGINE-PLAN.md`, `JOINTS.md`, `LATER.md`, `round18/2-breaking.md`, and `09-breaking.md` (`M401–M450`).

Every number below is tagged **[measured]** (from this repo), **[source]** (from a cited talk/paper), or **[guessed]** (engineering estimate).

---

## 1. Attacking the "Shortened Sticks" Idea

The starting idea—treat most breakable pieces as sticks, shorten a snapped stick into two by pulling its far corners back to the break, slap on a ready-made splintered end, track damage as 32 thickness numbers, and spawn 2–4 real falling chunks—gets **~75% of the look for ~5% of the work [guessed]**. It is a strong instinct, but it breaks down in six specific places:

1. **Close-ups (1–2 m away):** Pulling far vertices back to the cut plane squashes the wood-grain texture along the stick unless the shader ignores mesh UVs and projects wood grain in local 3D space. Worse, any end detail (bevels, bolt heads, iron bands, treenails) gets dragged into a crushed ridge at the break. Pasting the same ready-made splintered cap onto three neighboring broken planks also looks stamped-on right next to each other.
2. **Thick masts and tapered spars:** A mast tapers from ~60 cm at the deck to ~20 cm at the top [guessed] and wears iron hoops. Pulling the narrow top vertices down to a mid-mast break creates a sudden pinch/step, and a single ready-made cap will not match the mast's diameter at the cut height.
3. **Curved hull planks:** Ship hull planks bend along the hull's sweep and twist toward the bow and stern. Pulling far corners back to a straight break kinks or straightens the curve, opening unnatural seams beside the intact planks above and below it.
4. **Wide panels (doors, bulkheads, stone slabs, metal plates):** A cannonball hitting the center of a 1.5 m wide door punches a **round hole in the middle** while the left and right edges stay intact. A 1D "shorten the stick" rule cannot make a hole in the middle of a wide piece—it either deletes the whole panel or slices it edge-to-edge.
5. **Glancing hits and blows 1 through 9:** An axe chopping 2 cm deep into a 15 cm rail [derived/measured in `round18/2-breaking.md`], or a glancing shot gouging a 1 m trough along a plank, does not snap the stick yet. The 32 thickness numbers record the weakening, **but** "shorten the stick" draws nothing until the final blow—so the plank looks pristine for 9 blows and then magically explodes on blow 10.
6. **The 32-bin thickness strip:** On a 6 m plank, 32 bins along its length is ~19 cm per bin [worked out]. An 8 cm axe blade hitting twice 15 cm apart lands in the same bin, and a 1D strip cannot tell a top-edge hit from a bottom-edge hit on a wide board.

**Verdict on the starting idea:** Keep the **lazy per-piece damage**, the **2–4 real falling chunks + drawn-only splinters**, and the **sticks-first mental model**. Replace **"pull far corners back"** with **analytic plane slicing (`M426`)** for sticks and timbers, add a **shallow-cut surface scar** for blows 1–9, and add two lightweight paths for non-sticks.

---

## 2. Cheapest Good Way for Things That Aren't Sticks

| Thing | Trick | What it gives | What it costs | What it can't do |
|---|---|---|---|---|
| **Sticks, planks, masts, beams** | **Local plane-cut (`M426`) + jagged splinter cap** (1 cut plane tilted along grain/hit) | Clean snap *anywhere*, preserves taper, hoops, curves, and UVs with zero texture squashing | ~0.05–0.15 ms CPU per snapped piece (100–300 tris) [guessed]; 1–2 extra small meshes | Cannot punch a round hole in the middle of a wide plank |
| **Shallow hits (blows 1–9)** | **Part-local scar list** (up to 4 scars/part, 32 B each [`round18`]) drawn by parallax/normal shader | Visible notches, gouges, and pale fresh wood under grey paint before the piece snaps | 0 B untouched [measured in `round18`]; ~195 KB VRAM + 2 batched draws for 100 hit planks [`round18` est.] | Doesn't change silhouette until the piece snaps |
| **Stone blocks & brick walls** | **Mortar-bond graph + 2–3 pre-cooked Voronoi shatter templates (`M429`)** stretched to the hit | 90% of hits knock out whole bricks cleanly along mortar; heavy hits shatter a big block into 3–4 jagged chunks anywhere | 0 B untouched; ~0.1 ms [guessed] to pick/scale template and spawn 3–4 convex chunks | Repeating crack silhouettes if the same template hits identical blocks side by side (rotate randomly by deterministic seed) |
| **Trees & thick trunks** | **Local plane-cut (`M426`) + hinge-stub tip (`M440`)** at the last 15–20% thickness | Axe bites visibly notch the trunk; on the last strip of wood, the trunk tips away from the cut and falls under gravity | Same as stick plane-cut + 1 temporary hinge joint from `JOINTS.md` for ~1–2 s | Won't split a tree vertically down the middle from a lightning strike |
| **Wide panels (doors, thin walls, plaster)** | **2D hole subtraction (Rainbow Six Siege style)** or **author as narrow plank strips** | True round/jagged holes in the middle of a wide panel, passable by bullets, light, and people | 2D polygon clip + ear-clip triangulate: ~0.3–1.0 ms per hit [guessed]; **0 ms** if wide wooden walls are simply built from plank strips | Overkill for thick 3D masonry; only works on flat/gently curved thin slabs |
| **Metal plates (armor, car doors, iron hulls)** | **Dent/crumple displacement (`W384`) + punch-through tear** above yield energy | Metal bends and dents instead of splintering; high-energy hits punch a clean ragged hole | ~16–18 B per hit plate [measured in `09-breaking` / `W384`]; 0 B untouched | Won't fold a whole car accordion-style like a soft-body solver |

---

## 3. Falling Under Its Own Weight (Without Real Force Solvers)

Full structural force solvers (FEM) are slow, fragile, and overkill for games. Pure connectivity ("still touching the ground") is fast and rock-solid, **but** lets an entire stone tower balance on one toothpick-thin pillar (a classic *Teardown* quirk).

**The right middle ground: Two-Stage Support (Connectivity + Simple Top-Down Load Budget).**
- **Stage A — Grounded connectivity (`M410`):** Every breakable structure has anchor pieces (ground-touching stones for a wall; keel/frames for a ship). When a hit removes pieces or severs bonds, run a fast graph search from the anchors. Anything cut off from every anchor immediately detaches as **one merged rigid body (`M428`)** keeping the parent's motion.
- **Stage B — Top-down load flow (`M418`):** Each piece stores two numbers: its `weight` and its `max_load` (worked out once at cook time from material strength × contact area). When a support is removed, walk *only the affected connected group* from top to bottom: each piece divides its own weight plus everything resting on it evenly among the remaining pieces directly below it.
  - If a pillar's `carried_load > max_load` (for example, 3 of 4 pillars under a tower are gone, so the 4th carries 4× its share), **that pillar breaks**, triggering Stage A so the tower visibly collapses.
- **How to stop walls from falling for no visible reason:**
  1. **Cooker safety check (`M410`/`M411`):** At asset-cook time, run Stage B on the intact building and refuse any model where any piece starts above 50% of `max_load` (2× safety margin). An untouched wall can *never* collapse on its own.
  2. **Only check load paths that lost a support:** A cannonball knocking a window out of a brick wall redistributes load to the bricks directly beside the window; if they stay under `max_load`, the wall stands.
  3. **Visible 0.2–0.5 s warning before overload collapse [guessed]:** When a pillar crosses 100% `max_load`, mark it "failing" for 12–24 steps (play a loud crack/groan + spawn dust/chips) before severing it. Players *see and hear* the last pillar buckle, so the collapse always feels earned, never random.
  4. **Hard escape hatch (`BREAKING-PLAN.md:56`):** If Stage B still causes weird collapses after two tuning passes, disable Stage B and ship Stage A (grounded connectivity) alone.

*What this gives:* Towers fall when you knock out their pillars; arches and windows stay standing when they should. *What it costs:* ~0.1–0.3 ms per hit on a 500–2,000 piece local group [guessed]; 0 ms when untouched. *What it can't do:* True sideways wind-bending or realistic cantilever torque (a long horizontal balcony still needs a simple "max overhang distance from support" cap of e.g. 3–4 m [guessed]).

---

## 4. Surviving 50 Balls per Second (Without Changing Replays)

At 60 FPS, 50 balls/second is under 1 ball/step on average—**but** a broadside lands 15–25 balls in a **single step**. If each hit rebuilt a 20,000-part ship body separately, 20 hits × ~2.1 ms (`ENGINE-PLAN.md:108` **[measured]**: 1.2 ms rebuild + 0.9 ms swap for 20,000 parts in groups of 64) = **42 ms in one frame** (a massive stutter).

Four rules keep it under **4 ms/step** and **100% identical in every replay**:

1. **Batch all hits per body per step:** In step `T`, collect every blow on Ship A first (~0.01–0.02 ms/blow [guessed]), update the damage and bond graph, run connectivity *once*, and rebuild Ship A's Jolt compound shape + joints *once*. Twenty simultaneous hits on one ship then cost **~2.5 ms instead of 42 ms** [worked out from `ENGINE-PLAN.md:108`].
2. **Deterministic per-step budget queue (counted by work, NEVER wall clock):** Cap heavy structural rebuilds to **at most 2 bodies rebuilt per step** and **at most 8 new rigid debris bodies per step** [guessed], processed in fixed `(body_seq, min_piece_id)` order. If all 4 ships are hit in the same step, ships 1 and 2 rebuild on step `T`, and ships 3 and 4 stay in a **saved FIFO queue** and rebuild on step `T+1` (16.7 ms later—invisible to the player, bit-exact across CPUs and saves).
3. **Rigid debris cap + drawn-only overflow (`M416`/`M417`):** Keep at most **150–200 active loose debris bodies** in the world (`BREAKING-PLAN.md:52` [guessed]). Once full, new hits still punch real holes and spawn hundreds of cheap drawn-only splinters, while the oldest/smallest settled rigid chunks are deterministically removed (never based on camera view, per `ADR-010`).
4. **Render mesh updates off the sim critical path:** The simulation only updates simple box/hull colliders and writes compact break facts (`piece_id`, `cut_plane`). The renderer slices visual meshes with its own per-frame cap (~1–2 ms [guessed]), masking any 1-frame delay behind impact dust and splinters.

---

## 5. How Shipped Games Did It (and What to Steal)

| Game & Source | How they did it | What it cost them | Trick worth taking |
|---|---|---|---|
| **Teardown** ([Voxagon Blog](https://blog.voxagon.se/), [Game Developer 2021](https://www.gamedeveloper.com/design/combining-bombastic-heists-with-a-fully-destructible-voxel-world-in-i-teardown-i-), [Smash Hit 2014](https://www.gamedeveloper.com/programming/cracking-destruction)) | Everything is 10 cm voxels [source] with a custom voxel physics engine and connectivity flood-fill. No structural stress—a single voxel can hold up a roof. Multiplayer/replays send *causes*, not broken voxels. | Custom renderer and physics from scratch; blocky voxel art style; floating roofs if one corner stays attached. | **Send causes (blows/orders), not broken meshes**; and from Gustafsson's *Smash Hit*: **cap solver impulse on breakable hits** so fast shots punch through instead of bouncing like rubber. |
| **The Finals** (Embark Studios, [GDC 2024](https://gdcvault.com/play/1034307/Engineering-Mayhem-Technical-Deep-Dive)) | Server-authoritative physics; buildings are modular structural parts (walls, floors, columns) that fracture into coarse rigid islands and break again when they hit the ground. | Heavy server CPU budgets for multi-story collapses; required custom cloud-server physics scaling. | **Merged-island collapse (`M428`) + secondary shatter on landing (`M436`)**—a falling mast or wall falls as 1 big body, then breaks once on impact instead of spawning 50 tiny bodies mid-air. |
| **Rainbow Six Siege** (Ubisoft RealBlast, [GDC 2016](https://media.gdcvault.com/gdc2016/Presentations/LHeureux_Julien_Art_Of_Destruction.pdf)) | Projects flat walls to 2D, subtracts jagged impact polygons, ear-clip triangulates, and extrudes back to 3D. Deterministic hit-order replay. | Required strict spike budgeting (fought **60 ms spikes** [source]); works only on thin planar walls; concave results need careful convex splitting. | **2D polygon subtraction for wide flat panels** (later, if plank strips aren't enough) and their rule: **keep destruction single-threaded-debuggable and budgeted**. |
| **Battlefield** (DICE Frostbite, [SIGGRAPH 2010](https://www.slideshare.net/slideshow/siggraph10-arrdestruction-maskinginfrostbite2/4883521), [The Ringer 2024](https://www.theringer.com/2024/02/02/video-games/destruction-video-games-battlefield-bad-company-red-faction-battlebit-teardown-the-finals)) | Pre-cut modular wall panels + volume distance-field triangle culling to open holes + whole-building collapse once a count of load-bearing walls are destroyed. | Artists must pre-cut and author collapse states; holes look less freeform up close. | **Visibility/triangle hiding without rebuilding untouched meshes** and **clear load-bearing thresholds** for big collapses. |
| **Red Faction: Guerrilla** (Volition Geo-Mod 2.0, [Game Archive Project](https://gamearchiveproject.org/article/geomod-engine), [The Ringer 2024](https://www.theringer.com/2024/02/02/video-games/destruction-video-games-battlefield-bad-company-red-faction-battlebit-teardown-the-finals)) | Buildings authored from real load-bearing steel girders + masonry pieces, backed by a fast structural stress graph (not FEM) that snaps overloaded supports. | Heavy art discipline (every building needed real internal structure); occasional weirdness where a floor hung on one pole [source]. | **Authoring real structure (frames/pillars) + lightweight stress-graph collapse**—what makes knocking out pillars feel magical. |
| **Control** (Remedy Northlight, [GDC 2020](https://www.youtube.com/watch?v=kODJsQGXanU)) | Layered procedural destruction: brittle outer concrete/plaster chips off into a few dynamic chunks + dense dust/particles, revealing tough inner rebar/framing. | Relies on aggressive debris cleanup and heavy particle VFX to hide small rigid-body counts. | **Layered outer skin + inner frame** (planks over ship ribs; plaster over stone) and **selling impacts with dust/splinters while keeping rigid chunks to 2–4 per hit**. |

---

## 6. Three Small Tests to Prove or Kill This Fastest

Run these in order before building full ship breaking. Each takes 1–3 days [guessed].

1. **Test 1 — Close-Up Cut Quality (1 m camera):** Hit a tapered mast, a curved hull plank, and a flat door with 10 axe blows and 1 cannonball. Compare vertex-pullback vs local plane-cut (`M426`) + jagged cap + shallow-cut scar.  
   - **Stop/kill if:** Vertex-pullback smears grain, pinches the tapered mast, or breaks the hull curve at 1 m → **kill vertex-pullback** and commit to local plane-cut (`M426`). If plane-cut + cap still looks like a flat saw cut even with a jagged cap and splinters, add a 1-step stepped-end profile.
2. **Test 2 — 4-Pillar Tower & Windowed Wall (Structural Collapse):** Build a brick wall and a 4-pillar stone tower from real pieces. Punch a window in the wall; then knock out 1, 2, and 3 pillars of the tower.  
   - **Stop/kill if:** Any intact wall collapses on load, a window punch drops the wall, or the tower still balances on 1 thin pillar after two tuning passes → **cut Stage B (load flow)** and ship Stage A (grounded connectivity) alone, as `BREAKING-PLAN.md:56` already plans.
3. **Test 3 — 50 Balls/Second Broadside (Speed & Exact Save):** Four ships of 20,000 pieces each (in 64-part Jolt clusters), taking 50 balls/second including a 20-ball simultaneous salvo, saved mid-broadside and resumed.  
   - **Stop/kill if:** Any single step exceeds **4 ms** sim time on the cloud machine (or drops below 60 FPS on M1 Pro), or the resumed run differs by 1 bit from the uninterrupted run → tighten the deterministic per-step rebuild cap (from 2 bodies/step to 1) and verify before moving to Step 5.

---

## 7. What I Changed From My Earlier Plan (`round18/2-breaking.md` & `09-breaking.md`)

- **Cut 3D SDF grid carving (`M424`), Tsai-Wu stress (`M433`), and Hopkinson spall wave (`M449`):** Too complex for the 90%/10% target; your notes in `09-breaking.md` were right to drop them.
- **Adopted your 64-part Jolt cluster architecture (`ENGINE-PLAN.md:103-111`):** Your measured 1.2 ms rebuild + 0.9 ms swap for 20,000 parts proved we don't need custom incremental BVH surgery—one batched rebuild per ship per step plus a deterministic queue handles broadsides cleanly.
- **Simplified wide walls for v1:** Instead of building full 2D CSG wall-cutting (`RealBlast`) on day one, wooden walls and hulls built of real planks get holes naturally by snapping adjacent planks at different lengths; 2D hole-cutting waits until thin monolithic panels (drywall, car panels) actually need it.
- **Wired directly to `JOINTS.md`:** Piece IDs drive joint hand-off (`Piece::joints` / `lost_joints`) so ropes, doors, and ladders follow broken masts and walls with zero distance heuristics.

---

## 8. Recommended Design (One Choice) — and the Runner-Up

### Recommended: **"Plane-Cut Sticks & Bonded Blocks on One 64-Part-Clustered Graph"**
1. **One `Blow` + one `Material` text file** (`oak`, `stone`, `steel`, `cloth` — 8 numbers each) in `eng-sim`, zero weapon names.
2. **Lazy per-piece damage:** Untouched pieces store `0 B` and cost `0 ms` [measured in `round18`]. Hit pieces store up to 4 compact scars (drawn by shader for blows 1–9) + a remaining-thickness profile (snaps at <15% remaining [`round18`]).
3. **Snapping anywhere:**
   - *Sticks, planks, masts, trees:* **Analytic local plane-cut (`M426`)** + jagged splinter cap (preserving taper, curves, and UVs) + temporary hinge-stub for tipping masts/trees (`M440`).
   - *Stone blocks & chunks:* Weak mortar bonds first (`M446`); heavy direct hits swap the hit block for **1 of 3 pre-cooked Voronoi templates (`M429`)** scaled to the impact.
   - *Metal plates:* Local dent displacement (`W384`), punch-through only above yield energy.
4. **One Jolt body per structure, grouped in clusters of 64 parts** (`ENGINE-PLAN.md:108`: ~2.1 ms per rebuild at 20,000 parts **[measured]**), with cached per-part shapes so cuts only re-link pointers.
5. **Two-stage collapse:** Grounded connectivity (`M410`) + top-down load budget (`M418`) with a 2× cooker safety margin and a brief creak/dust warning before overloaded pillars snap. Detached islands fall as **1 merged body (`M428`)** with secondary shatter on hard landing (`M436`), capped at **2–4 chunks/hit** and **~150–200 loose bodies total** (`M416`/`M417`).
6. **Deterministic broadside throttle:** Batch all hits per body per step; cap to 2 body rebuilds and 8 new debris bodies per step in `(body_seq, min_piece_id)` order, queuing overflow to the next step (saved and replay-exact).

### Runner-Up: **Pure Pre-Fragmented Pieces (No Runtime Cutting)**
Every wall, plank, and mast is pre-cut offline into fixed sub-pieces; hits only sever bonds between pre-made pieces (classic *Battlefield* / *Red Faction* style).
- **Why it lost:** It directly fails the owner's core requirement (*"snap ANYWHERE, where they were hit, not only at ready-made places"*). To fake "snap anywhere" on a 10 m mast or 4 m hull plank by pre-cutting alone, you have to slice every stick into 20–50 tiny segments—exploding a 20,000-piece ship into 400,000+ pieces [worked out], blowing memory and rebuild budgets while still showing boxy, pre-baked seams.
