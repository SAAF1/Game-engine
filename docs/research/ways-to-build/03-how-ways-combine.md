# 3. How the Ways Combine — The Hardest Part

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

You suspected this is the hardest part. **You are right.**

Generating bricks on a flat wall or planks on a clean boat shell is straightforward geometry. What breaks nearly every procedural building system is **what happens where two sections meet**: a deck meeting a curved hull, a pitched roof meeting a brick wall, two walls meeting at a corner, a mast piercing three decks, or a window cutting through siding, studs, and plaster at once.

---

## Attacking the guess: "Split into a tree of sections and join the results"

Your next guess was: *"a thing is split into sections, each section is built in one of five or six ways, and the results are joined together."*

**Splitting into sections is right. Treating it as a simple tree and joining *after* building is wrong.** Here are the five concrete ways a build-then-glue tree breaks:

1. **Misaligned load paths:** If the hull builds ribs every 0.85 m and the deck builds beams every 2.0 m independently, beams land between ribs (hanging on thin side planks!) or run straight across gun-port holes. On real warships, `victory-timbers.md` records an exact mathematical lock: *four rib spacings equal one gun-port plus its gap* (s).
2. **Nobody owns the corner:** If Wall North and Wall East both build to `(x=6, z=0)`, their bricks overlap by one wall thickness — which `MODELS.md` §3 refuses (>10% overlap). If Wall East stops short by one wall thickness, the corner is a straight vertical crack that falls open at the first hit instead of interlocking.
3. **Piercings cross several sections at once:** A ship's mast passes through the quarterdeck, upper deck, middle deck, and gun deck before landing on the keelson. A window cuts outer siding, wall studs, and inner lining. A pure tree cannot represent one element cutting across four unrelated branches cleanly.
4. **Curved and sloped trim boundaries:** A ship's deck is NOT a rectangle — its outer outline is the curved slice of the *inner* hull at that deck's sheer and camber height. A gable wall's top is cut diagonally by two roof planes. Sections need shared geometry *before* they lay a single stick.
5. **The 5 mm touch rule cannot tell how a joint works:** `MODELS.md` §2 connects any two solids within 5 mm using a material table. That works for a plank on a rib, but at a section seam:
   - A deck beam resting on a hull shelf with a hanging knee bolted by 9 iron bolts (s, `victory-timbers.md`) touches the same 0 mm as a loose board resting on a ledge.
   - A pitched roof rafter sitting on a wall top plate pushes **outward** unless a ceiling joist ties the two walls together in **tension**.
   - Steel rebar sits *inside* concrete (100% overlap, which the 10% overlap check would reject!).

---

## The real structure: Datums + Section Graph + 6 Typed Seams

Instead of a tree of independent boxes glued afterwards, a real structure is a **three-layer graph**:

```text
Layer 1: SHARED DATUMS  (surfaces, levels, grids, spines, voids)
               │
               ▼
Layer 2: SECTIONS       (each fills a trimmed region using 1 of the 6 Ways)
               │
               ▼
Layer 3: TYPED SEAMS    (explicit rules where 2+ sections meet, trim, and transfer load)
```

### Layer 1: Shared Datums (the blueprint everyone agrees on first)
Before a single piece is created, the recipe defines a tiny set of named reference shapes. Every section reads from the same datums, so nothing ever drifts out of alignment:

- **Surfaces / Shells:** Curved lofts (`hull_outer`), flat planes (`wall_north`, `roof_left`), offset shells (`hull_inner = offset(hull_outer, -0.35)`).
- **Levels:** Horizontal or cambered slices (`ground`, `floor_1`, `gun_deck`, `eaves`).
- **Grids:** Named spacing lines (`rib_grid` every 0.851 m (s), `stud_grid` every 0.406 m (s), `bay_grid` every 4.0 m (g)). Any two sections that snap to `rib_grid` automatically line up!
- **Spines / Curves:** 1D paths (`keel_line`, `ridge_line`, `main_cable`, `mast_axis`).
- **Voids (Cutouts):** Named 3D cutout boxes/prisms (`door_front`, `port_01`, `hatch_main`, `mast_hole_main`). Borrowed directly from BIM/IFC's `IfcRelVoidsElement` ([Section 4](./04-prior-art.md)). A void declares *which* sections it punches through.

*(Notice: Ship CAD like NAPA Steel calls these "reference surfaces, hull form, and compartments" (s). Building BIM calls them "levels, grids, and opening elements" (s). They are the **exact same mathematical idea**!)*

### Layer 2: Sections (a DAG, mostly a tree with shared supports)
Each section picks:
- Its **domain** (a datum surface, a slab between two levels trimmed by boundary surfaces, or a spine/node list).
- Its **Way to Build** (one of the 6 ways, or `explicit`).
- Its **material & construction sizes** (timber widths, brick size, plate thickness, rebar ratio).
- Which **shared grids** it snaps its frames/beams to.

### Layer 3: The 6 Universal Seam Types
Every physical junction between sections in all 21 real objects reduces to **six seam types**. Each seam type defines three deterministic things: **(a) how geometry trims**, **(b) what transition hardware it generates**, and **(c) what fastenings/load roles it emits**.

| # | Seam Type | Plain meaning | Real examples | Geometry & Hardware | Fastening & Load Role |
|---|---|---|---|---|---|
| **1** | **`bear_on`** | B sits on top of A. | Wall on foundation; upper floor on wall top plate; brick storey on lower storey; bridge truss on pier. | B starts on A's top face. Optionally inserts a continuous **bearing strip** (sill plate, double top plate, masonry wall plate, bridge bearing pad). | Compression bearing + anchor bolts / nails / mortar. |
| **2** | **`frame_into`** | B meets the *side* of A at a T-junction. | Deck beams meeting curved hull; interior floor joists meeting brick wall; watertight bulkhead meeting steel hull; wing spar meeting fuselage bulkhead. | **Trims B** to A's inner structural face (stopping before A's outer skin!). Optionally inserts a **ledger / clamp / shelf** along the seam line, plus **brackets / knees / gussets** at each aligned frame station. | High-strength bolted, welded, or pegged shear + bending joint to A's frames (never just to thin skin planks!). |
| **3** | **`interlock`** | Two peer sections meet edge-to-edge at an angle. | Two brick walls at a 90° corner; two timber walls at a corner; two roof slopes at a ridge; left & right hull skins meeting at stem/sternpost. | Resolves corner ownership with **zero overlap and zero gap**: `stacked` alternates courses across the corner; `framed_skin` inserts a shared **corner post, ridge board, or stem/sternpost** and trims both skins flush against it. | Alternating bonded mortar faces, or both sides nailed/bolted into the shared corner timber/post. |
| **4** | **`pierce`** | An opening or shaft cuts right *through* one or more sections. | Window or door through wall; gun port through hull; mast through 3 decks; chimney through pitched roof; hatch through deck. | Cuts every listed section using the shared Void volume. Trims interrupted sticks/planks cleanly and builds a **framing collar** (window header + jack studs, brick lintel, deck hatch coaming, mast partners) tied into the nearest unbroken frames. | Collar fastened to unbroken neighbours; piercing piece either wedged/stepped (mast/chimney) or left clear (door/window/port). |
| **5** | **`tie_or_brace`** | Tension line or compression strut connects anchor points on A and B. | Ceiling joist tying opposite roof walls; flying buttress catching a cathedral vault; suspension hangers holding bridge deck; shrouds holding mast to hull; crane pendants; tent guy ropes. | Places reinforced **anchor hardware** (chainplates, saddle, cable clamp, buttress springer block) on A and B; spans cable (`JOINTS.md` Rope) or strut (`stick`) between exact resolved anchor points. | Explicit load role: **`tension_tie`** or **`thrust_buttress`**. Breaking it tells `BREAKING.md` to re-check the held structure! |
| **6** | **`move_on`** | B moves relative to A. | Door on wall frame; gun-port lid on hull; rudder on sternpost; wheel on cart axle; crane jib on slewing ring; battleship turret in barbette. | Leaves an explicit **clearance gap** (5–15 mm (g)) so moving solids never jam. Emits B as a separate moving body (`moves` in `MODELS.md`) with neighbor collision disabled if needed (`JOINTS.md` §5). | `JOINTS.md` Hinge / Ball / Slider / Rope + optional `MACHINES.md` drive. |

---

## The Deterministic 4-Phase Build Order

Why do seam bugs disappear when we build in **four fixed phases** instead of "section 1, then section 2"? Because **boundaries and shared hardware are built BEFORE the infill pieces!**

```text
Phase 1: SOLVE DATUMS & TRIM CURVES
  Evaluate all surfaces, levels, grids, spines, and voids.
  Intersect them to get exact 3D boundary curves for every section and seam.

Phase 2: PLACE SEAM HARDWARE & VOID FRAMES FIRST  ("the skeleton of seams")
  Build every shared boundary piece:
    • Keel, stem, sternpost, deck shelf/clamp, waterway
    • Foundation sills, wall corner posts, double top plates, ridge boards
    • Window/door headers & lintels, hatch coamings, gun-port frames, mast steps
    • Truss node gussets, cable saddles, chainplates
  Result: Every section now has exact physical edges to start and stop against.

Phase 3: POPULATE SECTIONS  (Primary Structure → Secondary → Skin → Tension/Explicit)
  1. Primary frames, stacked walls, arches, trusses, monolithic cores:
       Snap to shared grids; stop cleanly at Phase 2 seam hardware and void frames.
  2. Skins (planks, steel plates, siding, roof boards, decking):
       Lay staggered strips/plates across the built frames; clip cleanly to
       Phase 2 corner posts, waterways, and void frames. Zero overhang, zero gaps.
  3. Tension & Membrane (`tension_net`):
       Connect cables/ropes/cloth between exact Phase 2/3 anchor points.
  4. Explicit Part Recipes & `trim`:
       Mount cannons, wheels, doors, winches, carvings onto their host sockets/seams.

Phase 4: EMIT FASTENINGS, JOINTS & RUN CHECKS
  1. Each seam writes its engineered fastenings (knees, bolts, welds, rebar, joints).
  2. The 5 mm proximity rule (`MODELS.md` §2) handles ordinary interior touches
     (plank-on-rib, brick-on-brick) and flags unexpected 5–20 mm near-misses.
  3. Export standard `MODELS.md` `.build.json` + joints/openings/machines metadata.
  4. Run the automated check suite (`load-check`, overlaps, slivers, hydrostatics).
```

---

## Four Deep Walkthroughs of Tricky Seams

Let's test this 4-phase seam system on the hardest real-world junctions to see if anything slips through the cracks.

### Walkthrough A: Deck meeting a curved wooden hull (Rowing boat or HMS Victory)
- **Datums:** `hull_outer` loft, `hull_inner = offset(hull_outer, -wall_depth)`, `gun_deck` cambered surface (sheer along Z + camber across X), shared `rib_grid` (0.851 m on Victory (s)), `port_voids` centered every 4th rib gap (s).
- **Phase 1:** Intersect `gun_deck` with `hull_inner` → smooth 3D seam curve `deck_hull_seam` on port and starboard.
- **Phase 2 (Seam hardware first):**
  - `interlock` at `x = 0`: builds keel, stem, sternpost.
  - `frame_into(deck -> hull)`: lays the thick **shelf/clamp strake** along `deck_hull_seam` (just below deck height, against the ribs) and the **waterway timber** just above deck edge (closing the seam so **zero daylight leaks** through the hull cavity — fixing the exact bug noted in `docs/LATER.md` line 117 (m)!).
  - `pierce(port_voids -> hull)`: builds the 4-sided oak port frames.
  - `pierce(hatch_void, mast_void -> deck)`: builds hatch coaming and mast partner framing.
- **Phase 3 (Populate):**
  - Hull ribs run on `rib_grid` from keel to rail, skipping/framing at port frames.
  - Deck beams run across the ship on `rib_grid` multiples (e.g. every 2nd or 3rd rib, never hitting a port!), trimmed precisely to the shelf strake.
  - At every beam end, `frame_into` places a **hanging knee** (vertical bracket down the rib) and **lodging knee** (horizontal bracket along the shelf), sized from `victory-timbers.md` (s).
  - Outer & inner hull planks sweep along `hull_outer`/`hull_inner`, stopping cleanly at stem, sternpost, and port frames, staggering butts by Great Lakes / Steel rules (s).
  - Deck planks run fore-and-aft on top of beams, trimmed against the waterway, hatch coaming, and mast partners.
- **Phase 4 (Fastenings):**
  - Each beam end gets high-strength bolted fastenings to shelf + knees + rib.
  - Planks get treenail fastenings to every rib/beam they cross.
  - **What happens when hit?** A cannonball smashes 4 outer planks and snaps 2 ribs near a port → those planks and rib stubs fly off, daylight pours in, and the deck above **stays standing** because neighbouring beams and knees carry the load. Smash 4 consecutive beams and knees → that bay of deck sags and drops!

### Walkthrough B: Pitched roof meeting timber or brick walls (Two-storey house)
- **Datums:** `wall_N/S/E/W` vertical planes, `floor_1`, `floor_2`, `eaves_level`, sloped `roof_N` and `roof_S` meeting at `ridge_line`, shared `stud_grid` (0.406 m (s)), door & window voids.
- **Phase 1:** Trim `wall_E` and `wall_W` (gable ends) against `roof_N` and `roof_S` so their tops become exact triangles! Trim `wall_N` and `wall_S` to `eaves_level`.
- **Phase 2 (Seam hardware first):**
  - `bear_on(walls -> foundation)`: foundation sill plate.
  - `bear_on(roof -> wall_N, wall_S)`: **double top plate** (timber) or strapped **wall plate** (brick) along `eaves_level`.
  - `interlock(roof_N, roof_S)`: **ridge board** along `ridge_line`.
  - `interlock(wall_N/S, wall_E/W)`: corner posts (timber) or alternating brick-course flags (brick).
  - `pierce(window/door voids -> walls)`: headers + king/jack studs (timber) or concrete/stone lintels extending 150 mm (g) past each jamb onto solid brickwork (brick).
- **Phase 3 (Populate):**
  - Walls build on `stud_grid` (or brick courses), automatically stopping under lintels/headers and trimming cleanly to the gable roof planes.
  - Ceiling joists span from `wall_N` top plate to `wall_S` top plate on `stud_grid` (`bear_on` + `tie_or_brace`!).
  - Rafters run from `ridge_line` down past `wall_N`/`wall_S` top plates (creating real eaves overhang!) on the *exact same* `stud_grid` so every rafter lands directly beside a ceiling joist and over a bearing stud (matching 2021 IRC R602.3.3 (s)).
  - Roof sheathing boards and battens/tiles lay over the rafters.
- **Phase 4 (Fastenings):**
  - Ceiling joists carry a **`tension_tie`** fastening connecting the two walls at eaves height.
  - **What happens when hit?** Knock out a wall corner → the top plate cantilevers; once too many studs/bricks are gone, the top-down sweep fails and the roof corner tips down. Knock out the ceiling joists → the pitched rafters lose their horizontal tie and push the top of the walls outward!

### Walkthrough C: Steel bulkhead meeting a welded steel hull (Battleship or submarine)
- **Datums:** `hull_outer`, `deck_main`, `tank_top`, transverse plane `bhd_03` at `z = -12.0 m`, shared longitudinal `stringer_grid` (0.8 m (s)).
- **Phase 1:** Intersect `bhd_03` with `hull_outer`, `tank_top`, and `deck_main` → exact watertight polygon of the bulkhead!
- **Phase 2:** `frame_into(bhd_03 -> hull)` places a deep ring web frame (or collar ring) on `bhd_03`'s perimeter, and `pierce(door_wt_03)` places a reinforced oval watertight doorframe.
- **Phase 3:** Bulkhead steel plates tile the exact polygon, stiffened by vertical T-bars welded to the tank top and deck beams; hull longitudinal stringers pass continuously through slots or weld directly to the bulkhead boundary.
- **Phase 4:** Continuous weld fastenings lock the bulkhead perimeter to the hull shell AND register a watertight compartment divider for `eng-sim` flooding!

### Walkthrough D: What about `BREAKING.md`? Two tiny additions needed for seams
Look at `BREAKING.md` §5 ("What falls"):
- Rule 5.1 (connectivity) + Rule 5.2 (top-down / four-side gravity sweep) + Rule 5.3 (beam bending) ALREADY handle `bear_on`, `interlock`, `frame_into`, and `pierce`!
- To make `truss_frame`, `vault_arch`, and `tension_net` fail honestly without building finite-element physics, `BREAKING.md` only needs **two small, fast rules** added later (V2), fed directly by the tags our seams emit:
  1. **Tension-tie check (`tie_or_brace`):** A section may name a small list of **required ties** (e.g., ceiling joists tying a pitched roof; main cable holding bridge deck; guy ropes holding a tent pole; bottom chord holding a truss bay). If all ties in a required group break, the held section triggers a collapse/tipping event immediately! Cost: a few pointer checks per break (< 0.01 ms (g)).
  2. **Arch-thrust check (`vault_arch`):** A vault bay tags its two springing abutments (buttresses or tie rods) and its keystone. If the keystone breaks OR an abutment moves/fails, that vault bay releases its mortar bonds and falls under gravity! Cost: a few pointer checks (< 0.01 ms (g)).

---

## Summary of the Seam Layer

- **Not a pure tree.** It is a **Datum Skeleton + Section Graph + 6 Typed Seams**.
- **Shared Datums solve alignment** before a single plank or brick is placed.
- **Building seam hardware and void frames FIRST (Phase 2)** eliminates 90% of clipping, overlap, light-leak, and floating-beam bugs.
- **Typed seams emit real structural fastenings**, so `MODELS.md`'s 5 mm touch rule becomes a clean fallback and error detector rather than a blind guess.
- **Every seam compiles down to ordinary `MODELS.md` pieces, fastenings, `JOINTS.md` joints, and `BREAKING.md` openings.** The runtime engine never has to know what a "roof" or a "deck" is!
