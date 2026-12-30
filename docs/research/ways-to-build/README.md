# A General Creation Engine: One-Page Summary

*Research & design review on branch `docs/ways-to-build` (from `claude/relaxed-mccarthy-flg182`), 2026-12-30.*
*Number tags across all documents: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

---

## 1. The Verdict

**Can one general system turn plain words + shape + materials into real, standing/floating, believably breakable parts for any man-made thing?**

**Honest answer: No single magic algorithm can — and pretending one can will waste months. Yes, one small, clean system CAN cover ~80–85% of man-made structures cleanly (boats, warships, steel ships, houses, castles, skyscrapers, concrete buildings, bridges, cranes, planes, tents), while handling the rest honestly without hacks.**

The trick is splitting the job into three strict roles:
1. **The AI Architect** reads plain words (or inspects a 3D mould) and writes a short, plain-text structural plan (`*.creation.json`, 50–300 lines (g)) using real-world dimension tables.
2. **A Fixed, Deterministic Compiler** (zero AI inside) builds all repeated pieces using **6 procedural ways + 6 typed seams** and compiles straight into `MODELS.md`'s `.build.json`. Same recipe = identical bytes every time.
3. **Automated Checks** (`load-check`, overlap/sliver checks, hydrostatics, and an independent reviewer agent) refuse bad recipes with exact messages until the AI fixes them.

---

## 2. Our Strongest Disagreements First

1. **Two ways ("skin on a frame" and "stacked") are NOT enough (`FROM-A-MODEL.md`).** Testing 21 real things shows those two only cover about a third of how real structures carry load and break. They miss bare triangulated frames (bridges, cranes, skyscrapers), compression arches/vaults (cathedrals, stone arches), continuous poured/cast/glazed solids (concrete, steel, glass, cast iron), and tension structures (tents, suspension bridges, ship rigging).
2. **"Split into a tree of sections and join the results afterward" will fail at the seams.** Real structures are **not** simple trees, and `MODELS.md`'s 5 mm touch rule cannot fix misaligned ribs, overlapping brick corners, beams blocking gun ports, or roofs pushing walls outward. Sections MUST share a **Datum Skeleton** (surfaces, levels, grids, voids) first, and **6 Typed Seams** must build shared seam hardware (top plates, deck shelves, corner posts, lintels, knees) *before* sections fill in pieces.
3. **Starting from a painted 3D skin ("the mould") is the WRONG main front door.** A painted `.glb` hides all interior structure (bulkheads, rooms, joists, rebar) and causes reading errors (22 cm worst-case error in the trial (m)). Make the **parametric text blueprint (`.creation.json`) the main door**, and make the **Mould Reader an optional adapter** that outputs a draft `.creation.json` for existing art assets.
4. **Do NOT force mechanisms, barrels, or tiny props into structural generators.** A steam engine, cannon carriage, wooden barrel (hoop-compressed staves with no frame), or 14-piece dining chair fits **nowhere** in the 6 ways. Keep them as **Explicit Part Recipes** (`MODELS.md` + `JOINTS.md` + `MACHINES.md`) and `trim`.
5. **Monolithic things (concrete, welded steel, sheet metal, glass, cast iron) must NOT be pre-shattered at cook time.** Split them ONLY into real engineering bays at cook time (zero extra cost when untouched), and break them **lazily at hit time** in `BREAKING.md` using 4 material modes (concrete partial-fracture + rebar cage, brittle cast-metal split, ductile metal dent/petal tear, and annealed/tempered/laminated glass shatter).

---

## 3. The Smallest Honest Set of Ways

Six procedural ways for **bulk structure** + one honest explicit door for **bespoke/moving parts**:

| # | Way | What it builds |
|---|---|---|
| 1 | **Framed Skin** (`framed_skin`) | Ribs/studs/stringers + staggered planks, boards, or steel plates (boats, ships, timber houses, plane wings/fuselage). |
| 2 | **Stacked Courses** (`stacked`) | Bonded horizontal brick/stone courses + mortar + lintels (brick houses, castles, towers, chimneys). |
| 3 | **Open Frame / Truss** (`truss_frame`) | Bare sticks joined at nodes with triangles or rigid corners (truss bridges, tower cranes, steel skyscraper frames, roof trusses). |
| 4 | **Compression Arch & Vault** (`vault_arch`) | Radial wedges along a curve + keystone + outward thrust into buttresses/ties (cathedral vaults, stone arches, domes). |
| 5 | **Monolithic Solid** (`monolithic`) | Bay-sized continuous solids with no assembly seams + lazy hit-time fracture (reinforced concrete, cast iron, sheet metal, glass, rock). |
| 6 | **Tension & Membrane** (`tension_net`) | Cables, ropes, and stretched cloth pulling between anchors and compression poles (tents, suspension bridges, ship rigging/sails). |
| — | *Not a generator:* **Explicit Parts + Trim** | Small/unique/moving things (`MODELS.md` + `JOINTS.md` + `MACHINES.md`): steam engines, cannons, barrels, carts, chairs, carvings. |

Combined by **6 Typed Seams** (`bear_on`, `frame_into`, `interlock`, `pierce`, `tie_or_brace`, `move_on`) in a deterministic **4-phase build order** (Datums → Seam Hardware & Void Frames → Section Infill → Fastenings & Checks).

---

## 4. The Biggest Risk

**Seam drift & hidden structural nonsense — NOT generating planks or bricks.**

Two sub-risks sit right at the top:
1. **Curved seam geometry:** Intersecting cambered decks, bulkheads, and gun ports cleanly with doubly-curved hulls (especially bluff bows and overhanging sterns like HMS Victory) without kinks, slivers, or light leaks. *Mitigation:* Build seam hardware first, enforce strict sliver/straightness checks, and fall back to sculpted end-blocks at extreme bow/stern curves.
2. **Physics blind spots:** `BREAKING.md` rule 5.2 (top-down gravity sweep) was built for stationary stacked walls up to 2,000 pieces (m). Without small V2 hooks for **tension-tie loss** (trusses, roofs, tents, suspension cables) and **arch-thrust loss** (vaults), frames and vaults will either hang in mid-air or collapse wrongly.

---

## 5. What to Build First (80–90% Value for 10% Work)

Build **V1 as a standalone `.creation.json` → `.build.json` compiler in `tools/cooker/`** — zero engine changes needed up front — with only **3 ways** (`framed_skin`, `stacked`, `truss_frame`) + simple `monolithic` + `explicit`, and **4 seams** (`bear_on`, `frame_into`, `interlock`, `pierce`):

1. **Step 1:** Compiler + `stacked` brick room with interlocking corners, door/window voids, and stone lintels.
2. **Step 2:** `truss_frame` Pratt bridge + tower crane mast/jib (checked by Maxwell's rigidity rule & balance).
3. **Step 3:** Flat/sloped `framed_skin` → **Two-storey house** (both timber and brick-with-timber-roof, same code!).
4. **Step 4:** Curved `framed_skin` + `frame_into` → **4 m wooden boat** AND **18 m welded steel tug** (same code, different JSON; verified by Archimedes draft & GM > 0!).
5. **Step 5:** Thin **Mould Adapter** (`.glb` → draft `.creation.json`) verified by melting Step 3 & Step 4 models and reading them back within 2 cm.
6. **Step 6:** Scale up to our 30 m test ship (~3,000 pieces (m)), then HMS Victory (~7,500 pieces (s)) in the game repo.

---

## 6. Repo Files Read (All Opened Successfully)

All files requested from branch `claude/relaxed-mccarthy-flg182` were opened and read directly from the local checkout:
- `AGENTS.md`, `docs/specs/FROM-A-MODEL.md`, `docs/specs/MODELS.md`, `docs/specs/BREAKING.md`, `docs/specs/JOINTS.md`, `docs/specs/NEXT-ROUND.md`, `docs/research/victory-timbers.md`
- Also read for context: `docs/LATER.md`, `docs/specs/MACHINES.md`, and `tools/cooker/` (`README.md`, `cook.mjs`, `src/cook.mjs`, `src/ship.mjs`, `src/holes.mjs`, `src/detail.mjs`, `make-ship.mjs`, `make-detailed-ship.mjs`). Nothing was blocked or guessed.

---

## Chapters in This Folder

1. [01-how-things-are-made.md](./01-how-things-are-made.md) — How 21 very different real things are actually built, loaded, joined, and broken.
2. [02-ways-to-build.md](./02-ways-to-build.md) — The smallest honest set of 6 ways, the 21-thing table, and what fits nowhere.
3. [03-how-ways-combine.md](./03-how-ways-combine.md) — **Deepest chapter:** Datums, Section Graph, 6 Typed Seams, 4-phase build order, and hard seam walkthroughs.
4. [04-prior-art.md](./04-prior-art.md) — CityEngine, Houdini, BIM/IFC, Ship CAD, Parametric CAD, and SIGGRAPH research (borrow vs overkill, zero GPL).
5. [05-words-to-thing.md](./05-words-to-thing.md) — AI vs fixed code vs checks, 3 complete example recipes (boat, steel tug, 2-storey house), and HMS Victory's exact delta.
6. [06-no-natural-pieces.md](./06-no-natural-pieces.md) — Poured concrete, cast iron, welded steel, sheet metal, and glass: cook-time bays + 4 lazy hit-time fracture modes.
7. [07-breaking-our-design.md](./07-breaking-our-design.md) — 10 concrete things that defeat our design and what honestly happens with each.
8. [08-first-version.md](./08-first-version.md) — Smallest V1 roadmap: 7 steps with pre-known exact right answers for human-free AI verification.
