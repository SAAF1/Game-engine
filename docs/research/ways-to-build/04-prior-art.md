# 4. What Others Have Done — What to Borrow, What Is Overkill

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

Nobody needs to invent this from scratch. Six different fields have spent decades solving pieces of this exact problem. Below is what each actually does, what we should borrow (ideas only — **zero GPL code**), and what would bloat a game engine.

---

## 1. Shape Grammars & CityEngine (CGA)

- **What it is:** Invented by Müller, Wonka et al. (SIGGRAPH 2006) and shipped commercially in Esri ArcGIS CityEngine (s, [CityEngine Tutorial 6](https://doc.arcgis.com/en/cityengine/2025.1/tutorials/tutorial-6-basic-shape-grammar.htm), opened). Starts with a coarse mass box ("lot" extruded to building height), then recursively splits it with plain text rules:
  - `comp(f)` separates top, front, and side faces.
  - `split(y)` cuts floors; `split(x)` repeats window tiles using flexible `~` sizes so any building width gets a whole number of bays with zero ugly leftovers.
  - `offset()` insets roofs or windows; `s()` gives walls thickness.
- **What it gets right:** Flexible repeat operators (`~tile_width` stretches slightly to fit whole numbers of studs/bays/windows cleanly), deterministic text rules, easy LOD swaps per rule.
- **Where it fails for us:** CGA builds **hollow painted facades**, not load-bearing interiors. Two adjacent faces don't know about structural corners, framing behind the wall, beams inside, or physics load paths. It also struggles with double-curved organic/ship shapes.
- **Borrow:**
  - Flexible whole-count repeat fitting (`~spacing` so studs, ribs, and windows divide a span evenly without creating tiny 3 cm slivers!).
  - Clean `comp` / face-selection thinking for splitting a box into walls, floors, and roof planes.
- **Overkill / Skip:** Full recursive grammar scripting language. JSON datums + 6 fixed builders are far easier for an AI to write without syntax bugs and far easier to check.

---

## 2. Houdini (Procedural SOPs & RBD Material Fracture)

- **What it is:** SideFX Houdini is the gold standard in film/AAA games for procedural geometry and destruction (s, [RBD Material Fracture 4.0](https://www.sidefx.com/docs/houdini/nodes/sop/rbdmaterialfracture.html), [Wood](https://www.sidefx.com/docs/houdini/destruction/wood.html), [Glass](https://www.sidefx.com/docs/houdini/destruction/glass.html), all opened).
- **What it gets right:**
  - **Material-specific fracture recipes:** Houdini explicitly separates **Concrete** (recursive Voronoi + corner chipping + interior noise), **Wood** (anisotropic cuts along grain + cross-cuts + pulled-out splinters + clustering), **Glass** (radial + concentric cracks around an impact point, with interior faces hidden on unbroken panes via *Connected Faces* so transparent glass doesn't show ugly internal cracks!), and **Metal** (thin-sheet secondary proxy fracture so panels bend/deform before tearing).
  - **Proxy geometry + constraint network generated alongside the mesh:** Every fracture outputs both the visual mesh, a simpler convex physics proxy, and a typed constraint graph (glue bonds with distinct strengths per cut type, e.g., stronger across grain than along grain, or glue switching to soft bending constraints!).
  - **Wood MUST be separated into boards first** (also noted in `FROM-A-MODEL.md` (s)).
- **Where it fails for us:** Houdini is paid, offline, and **pre-fractures** everything into fixed chunks ahead of time (massive triangle/memory cost and predetermined break lines). Our `BREAKING.md` cuts *lazily at hit time* with 32 bytes per break (m) — way better for real-time games!
- **Borrow:**
  - Houdini's four clean material fracture patterns (Concrete, Wood, Glass, Thin Metal) as **lazy hit-time recipes** in `BREAKING.md`.
  - The *Connected Faces* trick for glass/concrete: never render internal crack geometry until a hit happens.
  - Distinct bond strengths by cut type (e.g., mortar vs stone; grain split vs cross-cut; weld seam vs plate middle).
- **Overkill / Skip:** Node-graph visual programming, full Boolean meshing at runtime, pre-shattering untouched buildings.

---

## 3. Building Information Modeling (BIM / IFC — ISO 16739)

- **What it is:** The open international standard for buildings — and as of IFC 4.3 (ISO 16739-1:2024), also bridges, roads, and ports (s, [IFC4.3 `IfcRelVoidsElement`](https://github.com/buildingSMART/IFC4.x-development/blob/ifc4.3-main/docs/schemas/core/IfcProductExtension/Entities/IfcRelVoidsElement.md), opened; search snippets for `IfcRelConnectsElements` & IFC 4.3).
- **What it gets right:**
  - **Openings as first-class objects (`IfcOpeningElement` + `IfcRelVoidsElement`):** A window hole isn't a mesh edit — it is a named void object linked to the wall(s) it subtracts from, and a separate filling element (`IfcWindow` / `IfcDoor`) fills that void!
  - **Explicit connections (`IfcRelConnectsElements` / `IfcRelConnectsPathElements`):** Connections between walls, slabs, and columns are stored as explicit relationships, not rediscovered by geometry collisions.
  - **Shared spatial datums:** Building storeys (levels) and structural grids sit *above* individual walls and beams.
- **Where it fails for us:** IFC has **hundreds** of verbose classes for HVAC ducts, electrical conduits, fire codes, cost schedules, and legal sign-off. It is painfully verbose and poor at doubly-curved hulls or mechanisms.
- **Borrow:**
  - The **Void + Filler** pattern (`Void` subtracts from one or more sections; a window/door/port fills it).
  - **Levels + Grids** as shared datums above sections.
  - **Explicit Seam records** instead of hoping proximity finds every engineered connection.
- **Overkill / Skip:** The IFC file format itself, 800+ entity types, MEP (plumbing/wiring), and STEP geometry kernels.

---

## 4. Ship Design Software (NAPA Steel, CADMATIC Hull, AVEVA Marine)

- **What it is:** Industrial naval architecture tools used to design real steel ships (s, [NAPA Structural Design](https://www.napa.fi/software-and-services/ship-design/structural-design/), search snippets; [MetaCAD Ship Construction Basics](https://metacad.io/en/knowledge/ship-construction-basics/), opened).
- **What it gets right:**
  - **Hull form + Reference surfaces + Compartments FIRST, steel structure SECOND!** In NAPA Steel, designers never place individual plates in empty 3D space. They define the smooth hull surface, deck surfaces, and bulkhead planes first; then assign framing rules (transverse vs longitudinal stiffener spacing, plate thickness) to each surface. When the hull curve changes, every bulkhead and deck trims automatically to the new hull!
  - **Classification-society rule checks:** Automated checks verify plate thickness, stiffener spacing, double bottom height (`>= B/15` or `760 mm` (s)), and watertight bulkhead counts against engineering rules.
- **Where it fails for us:** Paid enterprise software, hyper-specialized for steel merchant ships, outputs manufacturing weld-prep data (bevels, nesting sheets, CNC cut paths) we never need.
- **Borrow:**
  - **Surface-driven trimming:** Define the outer shell surface and internal cutting planes (decks, bulkheads) first; let fixed code intersect and trim every interior structure against the shell automatically! That single idea solves curved ship interiors AND sloped house roofs with the exact same math.
  - **Rule tables separated from geometry:** Keep timber/steel scantlings in clean data tables (`victory-timbers.md`, IRC tables, IACS steel rules), not hardcoded in the builder.
- **Overkill / Skip:** Full NURBS surface editors, CNC plate unfolding/nesting, weld-sequence planning, full FEM ship meshing.

---

## 5. Parametric CAD (CadQuery, OpenSCAD, SolveSpace)

- **What it is:** Code-first and constraint-based 3D CAD tools.
  - **CadQuery** (Apache 2.0 (s, [LICENSE](https://github.com/cadquery/cadquery/blob/master/LICENSE), opened); [CadQuery Intro](https://cadquery.readthedocs.io/en/latest/intro.html), opened): Python fluent API on top of OpenCascade (LGPL 2.1 with exception) that selects faces/edges semantically (`.faces(">Z").hole(...)`) so features stay attached when sizes change.
  - **OpenSCAD** (GPLv2, memory): Pure CSG scripting language — great for simple mechanical parts, weak at referencing faces of previous parts, slow Boolean meshes.
  - **SolveSpace** (GPLv3 (s, search snippet [solvespace.com](https://solvespace.com/))): 2D/3D geometric constraint solver + linkage kinematics.
- **Licence warning (per `AGENTS.md` & prompt):** OpenSCAD and SolveSpace are **GPL** — ideas only, never copy code or link them! CadQuery itself is Apache 2.0, though its underlying OpenCascade kernel is massive (~100+ MB C++) and overkill for a lean Rust/Node game cooker.
- **What it gets right:**
  - **Semantic selection ("top face of Wall A", "inner edge of Frame B")** instead of brittle hardcoded coordinates! When Wall A grows 20 cm taller, anything attached to `wall_A.top` moves with it automatically.
  - **Exact 2D/3D profile sweeps and extrusions** driven by plain numbers.
- **Where it fails for us:** Exact B-Rep CAD kernels (fillets, chamfers, NURBS booleans) are slow, heavy, and fragile on messy game meshes, and produce bloated tessellations unsuitable for 60 fps destruction.
- **Borrow:**
  - **Semantic anchors** (`section.top`, `section.inner`, `seam.curve`) in our recipe format so changing one dimension updates every touching section cleanly!
- **Overkill / Skip:** Full B-Rep CAD kernels (OpenCascade), iterative 3D geometric constraint solvers (a deterministic DAG of datums is simpler, faster, and never fails to converge!).

---

## 6. Research on Turning 3D Models into Parts & Real-Time Fracture

Four landmark research threads are directly relevant (links below note opened vs search snippets):

1. **Lau, Ohgawara, Mitani & Igarashi (SIGGRAPH 2011) — *Converting 3D Furniture Models to Fabricatable Parts and Connectors*** ([project page](https://www.jst.go.jp/erato/igarashi/en/projects/furniture/), opened; PDF search snippets):
   - *Idea:* Takes an existing 3D mesh of a cabinet or table, parses it against a formal part grammar to identify boards, then performs structural analysis to generate **real connectors (nails, screws, dowels)** between parts.
   - *Lesson for us:* Even for simple rectangular furniture, they admitted the biggest limitation was needing hand-authored grammars per object class and lacking dimension checks. **In our engine, an AI replaces the hand-authored classifier**, while deterministic code executes the grammar and checks!

2. **ShapeAssembly (Jones et al., SIGGRAPH Asia 2020) & Carpentry Co-Optimization (Nandi et al., ACM TOG 2022) & 3D2EP (SIGGRAPH 2025)** (search snippets only):
   - *Idea:* Represent man-made 3D shapes as short **programs** that declare primitive parts and **attach** them to faces/edges of other parts (`attach(partA, partB, u, v)`), rather than raw triangle soups.
   - *Lesson for us:* Attachment-based programs are compact, editable, structurally valid by construction, and vastly easier for an AI to write accurately than raw vertex coordinates.

3. **Matthias Müller, Nuttapong Chentanez & Tae-Yong Kim (SIGGRAPH 2013) — *Real Time Dynamic Fracture with Volumetric Approximate Convex Decompositions*** (search snippets from [fractureSG2013.pdf](https://matthias-research.github.io/pages/publications/fractureSG2013.pdf)):
   - *Idea:* **Partial Fracture** — when an impact hits a large monolithic solid, ONLY cut cells inside a local impact sphere! Leave everything outside the impact sphere completely untouched in one piece. Also: clip using **general polygons**, not triangles, to avoid sliver-triangle explosion.
   - *Lesson for us:* Directly solves [Section 6](./06-no-natural-pieces.md) (poured concrete walls & slabs)! Zero pre-fracture cost on untouched concrete, local real-time Voronoi punching only where hit.

4. **Parker & O'Brien (SCA 2009) — *Real-Time Deformation and Fracture in a Game Environment*** (LucasArts *The Force Unleashed* DMM, search snippets):
   - *Idea:* Real-time tetrahedral FEM for wood/metal/glass deformation and fracture in games.
   - *Lesson for us:* **Overkill for our engine!** Requires full volumetric tetrahedral meshes, heavy implicit linear solves per frame, and still suffers from numerical jitter on aligned contacts. Our piece-graph + lazy local cuts gives 90% of the game feel for 1% of the CPU cost.

---

## Summary Table: Borrow vs Skip

| Source | Borrow this idea | Skip (overkill for our engine) |
|---|---|---|
| **CityEngine (CGA)** | Flexible `~spacing` repeat fitting so frames/bays divide spans evenly without slivers. | Full recursive facade-only grammar language. |
| **Houdini RBD** | Material-specific fracture patterns (Wood, Concrete, Glass, Thin Metal); hide internal faces until hit; bond strengths by cut type. | Paid offline workflow; pre-fracturing untouched buildings. |
| **BIM / IFC** | Shared Levels & Grids; first-class **Void** cutouts (`IfcOpeningElement`); explicit **Seam** relationships. | 800-class IFC schema, plumbing/electrical, STEP files. |
| **Ship CAD (NAPA)** | Define outer shell & cutting planes first; auto-trim decks/bulkheads to the shell; external scantling tables. | Full NURBS editors, CNC plate unfolding, full FEM meshing. |
| **Parametric CAD (CadQuery)** | Semantic face/edge references (`wall.top`, `hull.inner`) so edits cascade cleanly. | Heavy B-Rep kernels (OpenCascade) and iterative constraint solvers (GPL SolveSpace). |
| **SIGGRAPH Research** | Attachment-based part recipes (Lau 2011, ShapeAssembly); **Partial Fracture** inside impact sphere only (Müller 2013). | Real-time tetrahedral FEM (Parker & O'Brien 2009); blind mesh-to-grammar inference with no AI. |

---

## Sources Opened vs Search Snippets

- **Opened and read directly:**
  - [ArcGIS CityEngine 2025.1 — Tutorial 6: Basic Shape Grammar](https://doc.arcgis.com/en/cityengine/2025.1/tutorials/tutorial-6-basic-shape-grammar.htm)
  - [SideFX Houdini 22.0 — RBD Material Fracture 4.0](https://www.sidefx.com/docs/houdini/nodes/sop/rbdmaterialfracture.html)
  - [SideFX Houdini 22.0 — Working with wood](https://www.sidefx.com/docs/houdini/destruction/wood.html)
  - [SideFX Houdini 22.0 — Working with glass](https://www.sidefx.com/docs/houdini/destruction/glass.html)
  - [buildingSMART IFC 4.3 — `IfcRelVoidsElement.md`](https://github.com/buildingSMART/IFC4.x-development/blob/ifc4.3-main/docs/schemas/core/IfcProductExtension/Entities/IfcRelVoidsElement.md)
  - [MetaCAD — Purpose of a Ship's Framing System](https://metacad.io/en/knowledge/ship-construction-basics/)
  - [CadQuery Documentation — Introduction](https://cadquery.readthedocs.io/en/latest/intro.html) and [CadQuery Apache 2.0 LICENSE](https://github.com/cadquery/cadquery/blob/master/LICENSE)
  - [JST ERATO — Converting 3D Furniture Models to Fabricatable Parts and Connectors (Lau et al., SIGGRAPH 2011)](https://www.jst.go.jp/erato/igarashi/en/projects/furniture/)
- **Seen in search snippets only (not fully opened):**
  - [NAPA Structural Design](https://www.napa.fi/software-and-services/ship-design/structural-design/) and NAPA Steel documentation snippets
  - [SolveSpace](https://solvespace.com/) (GPLv3)
  - [Müller et al. 2013 — Real Time Dynamic Fracture with Volumetric Approximate Convex Decompositions](https://matthias-research.github.io/pages/publications/fractureSG2013.pdf)
  - [Parker & O'Brien 2009 — Real-Time Deformation and Fracture in a Game Environment](https://escholarship.org/content/qt2kj9p4bw/qt2kj9p4bw.pdf)
  - [ShapeAssembly (Jones et al., 2020)](https://rkjones4.github.io/pdf/shapeAssembly.pdf), [Carpentry Co-Optimization (Nandi et al., 2022)](https://cnandi.com/docs/tog22-carpentry-cr.pdf), [3D2EP (SIGGRAPH 2025)](https://www.siggraph.org/wp-content/uploads/2025/08/Conference-Papers.html)
- **From memory (not fetched):** OpenSCAD GPLv2 license and CSG characteristics; AVEVA Marine and OpenCascade LGPL 2.1 packaging size.
