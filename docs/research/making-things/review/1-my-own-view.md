# My Own View (Written Before Reading `MAKING-THINGS.md`)

*Number tags: **(m)** measured in the brief/repo, **(s)** from a cited source, **(g)** guess.*
*Read before writing this: ONLY `docs/research/making-things/BRIEF.md` and `docs/pictures/2026-12-30-ways-to-build/one-code-many-things.jpg`.*

---

## 1. Are we asking the right question?

**No. We are starting from the wrong end.**

The question right now is: *"How should an AI build real things out of their real parts?"* That starts with how factories and shipyards work. It pulls you straight into building a mini CAD/engineering program for the whole physical world.

**Start from the player instead:** *"For this scene, what is the cheapest asset that looks right at the closest distance the player reaches, does the actions the player uses, and reveals believable guts ONLY if the player can break it?"*

Look at `one-code-many-things.jpg`. That trial proves a big split we haven't named clearly yet:
- **Job 1 — Looking real** (silhouette, uneven stone, worn wood, plaster, moss, grime, curved car bodies, carved statues). Pure boxes-on-a-surface are *bad* at this. In the trial image, the structures read clearly, yet every tower, brick corner, arch, and cannon looks like clean plastic toys.
- **Job 2 — Working and breaking** (hinges, ropes, falling walls, splintering planks, holes you walk or flood through). Pieces are *great* at this — **but only when something actually moves or breaks.**

Most objects in any game are never broken, and even on things that do break, nobody sees the inside until a hit opens it. Trying to make one piece-by-piece builder solve *both* Job 1 and Job 2 for every asset is why the project feels gigantic. Film sets don't build whole towns out of real bricks: 90% is light facades and bought props, and only the one wall the truck hits is built to shatter.

---

## 2. How to decide which things deserve a lot of work, a little, or none

"Worth vs difficulty" is too vague on its own — nobody agrees on "worth", and it mishandles cheap props that appear 400 times.

Use a **three-question triage** based on observable facts about the game, not taste:

1. **Can the player break it open or walk/shoot through it?**
   - **No** → **Shell (Tier 0):** 1 clean outside shape, 1 simple collider, 0 internal pieces. Done in minutes.
   - **Yes, just smash/chip/topple** (crate, barrel, statue, rock, clay hut) → **Simple Breakable (Tier 1):** 1 outside shape rough-cut into chunks, OR a tiny 10–30 piece (g) recipe.
   - **Yes, real holes, collapse, or flooding** (castle wall under siege, wooden warship, house in a raid) → **Real Skeleton (Tier 2):** structured pieces and fastenings.
2. **Does it have moving parts the player operates or watches up close?**
   - **Yes** → Build **only the parts that actually move** (wheels, doors, rudder, crane jib, pulley wheel + rope). Never build immobile insides (car engine pistons, clock gears inside a closed box).
3. **Multiply Closeness × Count on Screen (the "400 Barrels" rule).**
   - Seen **once** at medium range (a town statue)? Spend 15 minutes (g): free model or image-to-3D.
   - Seen **400 times** up close (a crate, barrel, block and tackle, roof bay, standard house shell)? Spend real effort **once**, make one clean reusable kit with variation dials, and reuse it everywhere.

**What if a thing is BOTH important AND we make it badly from recipes?** (Example: a hero statue, a modern truck body, a carved ship stern.)
Use the **film-set hybrid**: recipes build ONLY the straight/repeatable skeleton underneath (chassis beams, hull planks, walls), and a free model or image-to-3D provides the sculpted skin or outer body bolted onto it. If the engine lacks a physics feature the thing truly needs (like crumpling steel in a car-crash game), say so up front and either fake it simply (pop off doors/hood/wheels + swap a dented look) or park that game idea until the engine supports it.

---

## 3. Who should make the shape: recipes, free models, or image-to-3D?

Draw one clean line by **shape and function**, not by guesswork:

| Source | Use it for | Never use it for |
|---|---|---|
| **Our recipes** (text) | Anything made of straight, flat, round, or smooth math curves that **repeats** or **breaks along real joints**: walls, timber frames, hulls, decks, bridges, cranes, sheds, barrels, carts, blocks & tackles. | Statues, trees, rocks, sculpted furniture, modern stamped car bodies. |
| **Finished free models** (CC0 / permissive rights) | Standardized, hard-to-sculpt shapes that already exist in clean libraries: vehicles, tools, chairs, cannons/props, organic rocks, foliage. For breakables, either rough-cut them or hang their parts on a simple recipe frame. | Whole breakable buildings or ships that need exact interior decks and rooms. |
| **Image-to-3D** | **Unique organic or sculpted one-offs** not in free libraries: a specific figurehead, a gargoyle, a custom statue, a strange boulder, a ruined shrine. | Anything with straight edges, flat walking floors, moving hinges, or interior rooms (comes out blobby and lumpy). |

**How to stop them looking like three different games:**
Strip the incoming textures from free models and image-to-3D meshes (keep only their shape and ambient occlusion/curvature bake), and dress **all three sources** with the engine's **single shared Surface Library + shared Coat/Weather shader**. Visual clash between assets comes mostly from mismatched color palettes, roughness, and surface scale (~80–90% of the clash (g)), not from polygon origin. One shared material and lighting pipeline glues them into one world.

---

## 4. Natural variation: real craft, not dice

Look at the stone tower and brick corner in `one-code-many-things.jpg`. Every block has an independent random shade of grey or red, and every corner is razor-sharp. That is the **dice look**. Real things never roll an independent die on every brick.

### Why real variation looks real (4 rules)
1. **Variation comes in groups (batches and repairs), not single random pieces.**
   Stones from one quarry bed share one colour band across 3–5 courses (g). Planks cut from one log share warmth. A patch of 4 newer boards or 12 newer bricks tells a story ("repaired here"). Use **slow, wide 3D noise (patches 1–3 m wide (g))** plus a tiny per-piece jitter (5–10% (g)) — NOT big per-piece random rolls!
2. **Weather follows gravity, sun, water, and hands (world-space, not random).**
   Damp and mud darken the bottom 0.5–1.0 m (g) of walls. Rain streaks down from window sills and eaves. Sun bleaches top faces. Hands polish rails and door edges. Feet wear a lighter path down the middle of stairs and decks.
3. **Variation belongs to Craft + Age, not to 50 material tables.**
   Replace per-material variation spreadsheets with **two plain dials** on any section:
   - **`craft`**: `machine` (rolled steel, factory parts), `trade` (sawn planks, kiln brick, cut ashlar stone), `rough` (hand-hewn beams, fieldstone, rustic timber).
   - **`age`**: `new`, `used`, `weathered`, `ruin` (drives edge chips, mortar depth, subtle sag/lean, colour fade, grime).
4. **Vary the picture, keep the physics box clean.**
   - **Must NOT vary (keep exact):** Overall wall bounds, door/window/port openings, hinge axes, walking floor heights (so feet don't snag and crates don't rock), and average course height (so rows still close cleanly).
   - **Vary ONLY in the drawn mesh / shader:** Face protrusion, tiny face tilt, chipped/rounded corners, slight plank bow away from ends, recessed mortar lines, and grouped colour/grain shifts.

### Rough real-world variation ranges (all (g) — check against photos before locking)

| Material / Craft | Size / gap wobble | Face in-out wobble | Tilt / bow |
|---|---|---|---|
| Rolled steel / machined (`machine`) | ±0.5–1 mm (g) | ±0.5 mm (g) | ~0° (g) |
| Sawn planks (`trade`) | ±1–3 mm (g) | ±1–2 mm (g) | 1–4 mm bow over 3 m (g) |
| Kiln brick (`trade`) | ±2–4 mm (g) | ±2–3 mm (g) | ±0.5° (g) |
| Dressed ashlar stone (`trade`) | ±2–5 mm (g) | ±2–4 mm (g) | ±0.5° (g) |
| Hand-hewn timber (`rough`) | ±5–15 mm (g) | ±5–10 mm adze wave (g) | 5–15 mm curve (g) |
| Fieldstone / rubble (`rough`) | ±15–50 mm (g) | ±10–30 mm (g) | ±3–8° (g) |

**How to check it without a human:**
- *Machine check:* Neighbor-to-neighbor shade difference should be *smaller* than patch-to-patch or top-to-bottom difference (catches the noisy dice/checkerboard look). Opening edges and floor tops must stay within 2 mm (g) of exact.
- *AI eye check:* Inspect at 2 m (edge chips, mortar depth, grain) and 20 m (no tiling repeat, no checkerboard, believable weather gradient).

---

## 5. What lies on top: the fewest ideas that cover the whole table

The brief lists seven very different things that feel like "layers": paint/tar/soot, plaster/render/ice, moss/lichen/ivy, copper/tiles/thatch, facing stones over rubble, clay/cob/concrete, and rebar inside concrete.

**Do NOT build seven layer systems. Three ideas cover every single row cleanly:**

### Idea 1: **Coat** (Zero thickness, carries no weight — shader only, 0 extra pieces)
- **Covers:** Paint, limewash, tar, soot, rust, water stains, moss, lichen, thin dust/frost, AND thin metal cladding like copper sheathing (drawn on outer faces, never separate physics pieces).
- **How it works:** A short ordered stack (0 to 3 layers) evaluated in the material shader:
  1. Base material (oak, stone, steel)
  2. Applied finish (paint, limewash, tar, copper) — may peel/wear along edges
  3. World-driven growth/weather (damp at bottom, moss on shaded/wet faces, soot above chimneys/ports, snow on upward faces)
- **Order matters:** Yes — moss grows over paint, never under it. Any fresh break exposes bare inner material with zero coats.
- **Cost:** Almost nothing. Zero pieces, zero physics, zero memory per brick.

### Idea 2: **Crust** (Thin fragile shell over a skeleton, carries no weight — 1 visual skin that peels where hit)
- **Covers:** Plaster, stucco, lime render, thick ice crust, mud daub over sticks, drywall over studs.
- **The big speed trick:** **While untouched, a plastered stone wall doesn't even draw the hidden stones!** It draws ONE bumpy plaster surface (using normal/bump detail for faint stone bumps underneath).
- **When hit:** A hit pops a ragged patch off the crust — **wider than the hole in the wall**, because brittle plaster always flakes wider than the impact — and turns on the real stones/studs **only inside that exposed patch**. If a stone behind the crust is knocked out, the crust patch anchored to that stone vanishes with it (never floating plaster!).
- **Cost:** Actually **saves** triangles on untouched buildings! Only costs work where a player hits it.

### Idea 3: **Real Part (with optional Hidden Core / Hidden Bars)** (Carries weight — normal pieces)
- **Covers:**
  - **Cladding made of real thick parts** (slates, roof tiles, wooden siding): normal outer pieces — grouped into macro-panels (e.g., 6–12 tiles as one piece (g)) on big roofs so piece counts stay sane.
  - **Clay, cob, rammed earth, adobe, poured concrete:** **They ARE the wall.** Build them as solid bay-sized blocks (`block` / `lump`) that chip, crater, and rough-cut when hit. No fake bricks inside!
  - **Facing stones over a rubble core (castle wall):** Outer stones + inner stones + cheap coarse rubble core blocks between them, **hidden from drawing until an outer stone leaves a hole**.
  - **Steel rebar inside concrete / wooden wattle poles inside clay:** Store as a lightweight **hidden-bar rule** on the wall block (spacing, thickness, material — zero physics bodies while whole!). When a chunk of clay or concrete breaks out, spawn/draw the exposed bent steel bars or wooden sticks across the hole and let them keep holding tension until severed!

That's it: **Coat** (shader), **Crust** (peelable fragile shell), **Part** (load-bearing piece, optionally hiding a rubble core or bar grid). Three ideas cover the entire table with zero bloat.

---

## 6. When the AI should ask the owner, and when it should just decide

The owner should steer **scope, style, and hard trade-offs** — never geometry trivia.

### The AI should JUST DECIDE (and log its choices in 2 lines):
- Any Tier 0 or Tier 1 prop (rocks, crates, barrels, carts, fences, background houses).
- Internal hidden sizes, timber counts, plank stagger, brick bonds, fastening counts, craft/age variation numbers, and sensible guesses when historical data is missing.
- Splitting a big wall into macro-pieces to stay within the 2,000-piece sweep budget (m).

### The AI should ASK ONLY at 3 clear gates:
1. **Before a big or ambiguous job ("Scope Pitch", 3 lines):** Whenever a request would take > 1 hour (g) or implies many assets (*"build a village"*, *"build a truck with engine"*), propose the triage first: what gets Tier 2 structure, what stays Tier 0/1 shell, and what gets left out (e.g., *"Engine stays 1 solid block under a hinged hood. OK?"*).
2. **When recipes won't look right ("Source Gate"):** If an important visible asset is sculpted or curved (hero statue, car body, carved ship stern) and our recipes will make it look boxy, ask: free CC0 model, image-to-3D, or simplified blocky stand-in? And **always** ask before spending money.
3. **First hero look OR "Two Tries Failed" gate:** Show a quick picture for the *first* hero asset of a new style (first castle wall, first village house, first warship) to lock in look and wear. After that, build the rest silently — and stop to ask **only** if a build fails checks or visual review twice.
