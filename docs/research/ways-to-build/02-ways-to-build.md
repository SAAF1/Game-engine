# 2. The Smallest Honest Set of Ways to Build

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

## Verdict on the two-way claim

`FROM-A-MODEL.md` claims that two general ways — **"a skin on a frame"** and **"stacked"** — cover most things.

**They do not.** Looking at the 21 real things in [Section 1](./01-how-things-are-made.md), two ways cover only about **a third** of how real things carry loads and come apart. They leave out bare triangulated frames (bridges, cranes, skyscrapers), compression curves (arches, vaults), continuous poured or cast materials (concrete, glass, cast iron, stamped sheet metal), tension structures (tents, suspension bridges, rigging), and precision moving assemblies (engines, cannons, carts).

Trying to force a truss bridge into "skin on a frame" (with zero skin!) or a Gothic vault into "stacked" (horizontal courses!) produces fake geometry that breaks in the wrong way.

## The smallest honest set: 6 procedural ways + 1 explicit escape hatch

If we want a set where every way has a **genuinely different geometry and load path**, and nothing is forced into a wrong box, the smallest honest set is **six procedural ways**:

| # | Way | Plain description | Main load path | Typical pieces generated |
|---|---|---|---|---|
| **1** | **Framed Skin** (`framed_skin`) | Skeleton of ribs, studs, joists, or stringers covered on one or both sides by staggered planks, boards, or plates. | Skin passes local push to frames; frames carry bending and hold shape. | Bent or straight `stick`s (ribs, planks, plates); `block`s (flat panels). |
| **2** | **Stacked Courses** (`stacked`) | Blocks laid in flat horizontal rows with staggered vertical joints, mortar, and lintels over openings. | Straight downward compression; weak in pull; fails along mortar zigzags. | `block`s (bricks, cut stones, lintels). |
| **3** | **Open Frame / Truss** (`truss_frame`) | Bare sticks joined at shared corners (nodes), stiffened by triangles or rigid corner joints. No load-bearing skin. | Push/pull along bars (triangles) or rigid bending at nodes. | `stick`s (chords, posts, diagonals), `block`s (gusset plates). |
| **4** | **Compression Arch & Vault** (`vault_arch`) | Wedge-shaped blocks fitted along a curved line of thrust, locked by a keystone, pushing *outward* at their base. | Curved compression + sideways outward thrust that MUST meet a buttress or tie. | Tapered `block`s (voussoirs, keystones, ribs). |
| **5** | **Monolithic Solid** (`monolithic`) | Continuous poured, cast, stamped, or glazed volumes with **no natural assembly joints** (may hide steel rebar inside). | Continuous solid; breaks by material rule (concrete spall, metal dent/tear, glass shatter, rough chunk). | Large bay-sized `block`s / `turned` / `lump`s with lazy hit-time fracture ([Section 6](./06-no-natural-pieces.md)). |
| **6** | **Tension & Membrane** (`tension_net`) | Cables, ropes, chains, or stretched cloth pulling tight between anchor points and compression poles. | Pure tension; collapses or goes slack the moment a line or anchor lets go. | `JOINTS.md` ropes + `WIND-AND-CLOTH.md` cloth sheets + compression poles (`stick` / `turned`). |

### What about small, unique, or moving things? (Not a 7th "generator")

A Creation Engine should **not** pretend a procedural wall/hull generator can invent a steam engine, a cannon carriage, a barrel, or a dining chair. Those have few pieces (10 to 80 (g)) and bespoke shapes.

Instead, they stay **Explicit Part Recipes** — the direct piece-and-joint text format `MODELS.md`, `JOINTS.md`, and `MACHINES.md` already define (written directly by the AI or pulled from a small parametric library), plus **`trim`** for pure non-structural sculpture (figureheads, carvings, door handles).

That draws one sharp, healthy line:
- **The 6 procedural ways** build **bulk structure** (hundreds to thousands of repeated, trimmed pieces no human or AI should list by hand).
- **Explicit Part Recipes** build **unique components and mechanisms** (10 to 100 bespoke parts with hinges, axles, gears, and clearances).

---

## All 21 Things Mapped Against the 6 Ways

Legend: **●** = primary way for major sections · **○** = secondary sections / details · **E** = needs Explicit Part Recipe (`MODELS.md` + `JOINTS.md` + `MACHINES.md`) · **✗** = fits poorly or nowhere (see below).

| # | Real Thing | 1. Framed Skin | 2. Stacked | 3. Open Frame / Truss | 4. Arch / Vault | 5. Monolithic | 6. Tension / Membrane | Explicit / Mechanisms | Fits cleanly? |
|---|---|---|---|---|---|---|---|---|---|
| 1 | **Rowing boat** | ● Hull, benches | | | | | | ○ Oars, rowlocks | **Yes** |
| 2 | **HMS Victory** | ● Hull, 4–5 decks, stern | | ○ Masts/yards (poles) | | ○ Stern glass | ● Rigging, sails | ● Guns, capstan, helm, trim | **Mostly** (bow/stern curves hard) |
| 3 | **Steel battleship** | ● Hull, decks, bulkheads, deckhouse | | ○ Mast/cranes | | ● Armour blocks, welded plates | ○ Cables | ● Turrets, guns, rudder | **Yes** (with metal dent/tear) |
| 4 | **Submarine** | ● Ring-framed pressure hull & outer casing | | | | ● Welded dome end-caps, cast bits | | ○ Hatches, planes, screw | **Mostly** (depth implosion is special) |
| 5 | **Timber house** | ● Walls, floors, roof | | ○ Roof trusses | | ○ Foundation, window glass | | ○ Doors, windows, stairs | **Yes** |
| 6 | **Brick house** | ● Timber floors, pitched roof | ● Brick walls, chimney | ○ Roof trusses | ○ Brick door arches | ○ Footing, lintels, glass | | ○ Doors, windows | **Yes** |
| 7 | **Skyscraper** | ○ Floor decks | | ● Steel column/beam/brace frame | | ● Concrete core, slabs, curtain glass | | ○ Lifts (`MACHINES.md`) | **Yes** (with piece aggregation) |
| 8 | **Concrete building** | | ○ Non-load partition walls | | | ● Reinforced concrete slabs/columns/core, glass | | ○ Doors | **Yes** (needs rebar rule) |
| 9 | **Castle** | ○ Timber keep floors/roof | ● Curtain walls, towers, keep | ○ Hoarding | ● Gate arches, cellars | ○ Rubble core fill | ○ Drawbridge chains | ● Portcullis, drawbridge | **Yes** |
| 10 | **Cathedral vault** | ○ Timber roof above vault | ● Piers, buttress walls | | ● Ribbed vaults, flying buttresses | ○ Stained glass | | ✗ Carved tracery/statues (`trim`) | **Partially** (compound Gothic ribs hard) |
| 11 | **Truss bridge** | ○ Timber/steel deck | ○ Masonry piers | ● Main side trusses & bracing | | ○ Concrete piers/deck | | ○ Expansion bearings | **Yes** |
| 12 | **Suspension bridge** | ○ Stiffened box deck | ○ Masonry piers (if old) | ● Deck truss, steel towers | | ● Concrete anchorages/towers | ● Main cables, hangers | | **Yes** |
| 13 | **Tower crane** | | | ● Lattice mast, jib, counter-jib | | ● Concrete base & counterweights | ● Pendant ties, hoist cable | ● Slewing ring, trolley, winch | **Yes** |
| 14 | **Cart** | ○ Plank bed & sides | | ● Chassis frame | | | | ● Spoked wheels, axles, linchpins | **Via Explicit + Frame** |
| 15 | **Barrel** | | | | | | ○ Iron hoops (tension) | ✗ **Fits nowhere** (hoop-compressed staves → Explicit) | **No** (use Explicit recipe) |
| 16 | **Plane** | ● Stressed-skin fuselage, wings, tail | | ○ Engine mount, wing spar box | | ○ Canopy glass | ○ Control cables | ● Landing gear, props, flaps | **Mostly** (wing root & crash fold hard) |
| 17 | **Car** | ○ Stamped floor/panels | | ● Unibody safety cage pillars | | ● Stamped sheet metal, glass, engine block | | ● Wheels, doors, suspension, steering | **Partially** (unibody crumple & engine don't fit) |
| 18 | **Cannon** | | | ○ Simple carriage cheek frame | | ● Cast-iron barrel | ● Breech rope, tackles | ● Carriage, trucks, cap-squares | **Via Explicit + Monolithic** |
| 19 | **Steam engine** | ○ Riveted boiler shell | | ○ Chassis frame | | ● Cast bedplate, cylinder, flywheel | | ✗ **Fits nowhere** (pistons, valves, linkages → Explicit) | **No** (use Explicit + `MACHINES.md`) |
| 20 | **Chair** | | | ○ Simple 4-leg frame | | ○ Moulded shell seat (modern) | | ● Mortise-tenon bespoke joinery | **Too small for generators** (use Explicit) |
| 21 | **Tent** | | | ○ Poles (compression) | | | ● Canopy fabric, guy ropes | ○ Pegs | **Yes** |

---

## What Fits Nowhere — Stated Honestly

Do not twist the 6 ways to swallow these four categories. Name them clearly and handle them honestly:

1. **Precision machinery and moving internals (steam engine, car engine, clockwork, cannon breech).**
   - Every piece has a unique machined shape, tight sliding clearance, and mechanical timing. No general "fill a shape with parts" rule can invent valves, pistons, or gears.
   - *Honest handling:* Build visible external mechanisms as **Explicit Part Recipes** + `JOINTS.md` + `MACHINES.md`. Treat sealed engine blocks as single heavy `monolithic` cast-metal pieces.

2. **Hoop-bound compression vessels (wooden barrel, bucket, wooden spoked artillery wheel).**
   - There is no internal frame (unlike `framed_skin`), no horizontal stacking (unlike `stacked`), and no fixed ground buttress (unlike `vault_arch`). The staves only hold together because outer metal rings squeeze them radially.
   - *Honest handling:* A barrel is ~35 pieces (g) and a wheel is ~20 pieces (g). Write a tiny reusable **Explicit Part Recipe** (or parametric helper script), with a hoop-tension fastening rule: when hoops break, staves lose their bond and fly apart. Do **not** invent a 7th general building way just for barrels!

3. **Complex ergonomic, sculpted, or stamped-crumple freeforms (modern unibody car fenders, moulded plastic chairs, carved figureheads, Gothic stone tracery).**
   - Stamped car skins are pressed from flat sheets into compound curves with hidden stiffening beads and engineered crumple zones. Sculpted carvings follow art, not structural rules.
   - *Honest handling:* Pure ornament stays `trim` (or `monolithic` rough-cut chunks if big enough to hit). Stamped car panels are approximated as thin `monolithic` sheet-metal panels bolted to an `open_frame` safety cage — good enough for impacts and tearing, NOT soft-body crash simulation.

4. **Small furniture and props (chairs, tables, chests, ladders, tools).**
   - A chair has 12 to 20 pieces (g). Setting up datums, sections, and seams for a 14-piece chair takes *more* text than just listing its 14 pieces in `MODELS.md`!
   - *Honest handling:* Anything under ~50 pieces (g) with bespoke joinery should be written directly in `MODELS.md`'s piece list.

---

## Notice the Surprise in the Table

Look back at the table across all 21 things:
- **Almost NO real complex thing uses just one way.** Even a "brick house" mixes `stacked` walls + `framed_skin` floors/roof + `monolithic` foundation/lintels/glass + hinged doors. HMS Victory mixes `framed_skin` + `tension_net` + `monolithic` glass + `explicit` guns/capstan. A tower crane mixes `truss_frame` + `monolithic` concrete + `tension_net` cables + `MACHINES.md` slewing/winch.
- **Only 3 ways (`framed_skin`, `stacked`, `truss_frame`) plus `monolithic` and `explicit` already cover the structural core of 17 out of 21 items.**
- **What actually makes a thing look real and break right is NOT just the 6 ways — it is how two or three different ways meet at their seams.** That is [Section 3](./03-how-ways-combine.md).
