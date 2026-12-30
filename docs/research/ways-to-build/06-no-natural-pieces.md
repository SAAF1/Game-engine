# 6. Things With No Natural Pieces

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

A wooden ship has planks. A brick house has bricks. Both break naturally along real pieces.

But five huge classes of real materials have **no natural small pieces** at all:
1. **Poured concrete** (plain and steel-reinforced)
2. **Cast iron** (cannon barrels, engine blocks, bollards, lampposts)
3. **Welded steel** (battleship hulls, submarines, crane box girders)
4. **Stamped sheet metal** (car body panels, aircraft aluminum skin, corrugated roofs)
5. **Glass** (window panes, car windshields, stained glass)

## The trap to avoid

There are two bad ways games usually handle these:
- **Bad way 1 — Pre-shatter at cook time:** Slicing a poured concrete building or steel battleship into 30,000 tiny Voronoi chunks up front blows past our 3,000–12,000 piece budget, hits `MODELS.md`'s 65,536 piece-ID ceiling (m), slows physics, and makes clean glass or concrete show faint seams before anyone touches it.
- **Bad way 2 — Make the whole thing one giant block:** A single hit either deletes an entire 20 m wall or bounces off with a painted decal and never makes a real hole.

## The right answer: Structural Bays at Cook Time + Lazy Material Cuts at Hit Time

We follow the exact philosophy of `BREAKING.md` ("Untouched things cost nothing; a blow writes down ~32 bytes of where and how it broke, and everything else follows deterministically"):

### Rule 1: At cook time, split ONLY along real engineering bays
Every monolithic structure still has real engineering boundaries — pour joints, framing bays, rolled plate sizes, or window openings. Split ONLY there, never into random Voronoi chunks:

| Material | How the Creation Engine builds it at cook time | Typical piece size | Untouched piece count (g) |
|---|---|---|---|
| **Poured / reinforced concrete** | One `block` per **structural bay**: each column (floor to floor), each girder (column to column), each wall panel (between columns/floors), each floor slab bay. Stores a lightweight `rebar` descriptor (`spacing`, `diameter`, `direction`) — **NOT** thousands of steel rod solids! | 2–6 m bay panels/slabs; 3–4 m columns (g) | 200–800 pieces for a 6-storey building (g) |
| **Welded steel hull / structure** | **Real steel ships ARE made of plates!** Rolled plates (typically 2–3 m × 6–12 m (g), 10–35 mm thick (s, [MetaCAD](https://metacad.io/en/knowledge/ship-construction-basics/))) laid over frames (`framed_skin`) with high-strength **weld fastenings** along plate seams and frames. | 1 plate spanning 2–4 frame bays (g) | 400–1,200 hull plates for a warship (g) |
| **Stamped sheet metal** | Split along **real body seams** (car hood, door skin, roof panel, fender; plane wing skin bay between ribs and spars). Thin `block` or curved `stick`. | 0.5–2 m panel (g) | 15–40 panels for a car; 100–300 for a plane (g) |
| **Cast iron / bronze** | **One solid piece** (`turned` or `block` or `lump`) per real casting (cannon barrel, engine block, anvil, flywheel). | Whole functional part | 1–5 pieces per casting (g) |
| **Glass** | **One flat or curved `block` per window/pane** sitting inside its frame opening. Zero pre-cut shards! | One window pane | 1 piece per window (g) |

*(Note on `MODELS.md` §3: rebar is stored as data on the concrete piece, NOT as overlapping stick solids, so it never triggers the 10% overlap rejection rule!)*

---

### Rule 2: At hit time, pick one of 4 lazy break modes (in `BREAKING.md`)

`BREAKING.md` §1 line 15 explicitly reserved a `kind` tag in each ~32-byte break record: *"Glass, sheet metal and slabs get a kind of their own later, and old saves stay valid."* Here are the exact four lazy break modes those materials need:

#### Mode A — Concrete Spall & Rebar Cage (`slab_punch`)
*Used for: poured concrete walls, slabs, columns, concrete bridge piers.*
- **Light hit:** Chips a shallow crater scar (rough dusty grey inside, small gravel particles). Piece stays whole.
- **Heavy hit (punch-through):** Runs **Partial Fracture** (idea from Müller et al. 2013 (s)): clips a deterministic 2D/3D Voronoi cell cluster **ONLY inside the impact radius** around the hit point, leaving the rest of the bay panel as one intact shape!
  - Knocks out 2 to 4 rough concrete rubble chunks (`BREAKING.md` limit (m)) + dust cloud, and registers a real `opening` for light, bullets, and walkers.
- **If the piece has `rebar`:**
  - Concrete chunks fall away, revealing a **procedural bent rebar grid** spanning the hole (drawn from the piece's `rebar` metadata + hit seed — zero extra cost on untouched bays!).
  - Until a second hit or cutter breaks the rebar (or the rebar yields under load), the bay **still holds tension** across the hole and blocks people from walking through!
  - If a column loses >50% (g) of its concrete section, its compression capacity drops sharply, causing the floor above to buckle and drop cleanly in the gravity sweep.

#### Mode B — Cast Metal Crack (`brittle_split`)
*Used for: cast-iron cannon barrels, engine blocks, bollards, cast flywheels, solid stone statues.*
- Cast iron is very hard in compression and stiff, but **brittle** when pushed past its limit — it does not dent like mild steel, and it does not splinter like wood.
- **Below fracture threshold:** Projectile bounces or leaves a small bright metallic gouge/chip scar.
- **Above fracture threshold:** Splits cleanly along 1 to 3 rough, dark crystalline fracture planes radiating through the hit point (reusing `BREAKING.md` rule 4's rough stone cut with metallic fracture shading!). An overcharged cannon barrel or overspeeding flywheel bursts into 3–6 jagged heavy chunks.

#### Mode C — Ductile Metal Dent & Petal Tear (`metal_yield`)
*Used for: welded steel ship plating, submarines, steel girders, stamped car body panels, aircraft aluminum skin.*
- **Steel must NEVER shatter like pottery!** That is the fastest way to ruin believability.
- **Below tear threshold (dent):** Records a compact dent note (`place`, `direction`, `radius`, `depth` — ~24 bytes (g)).
  - Visually displaces vertices of that panel inward smoothly (a few mm to ~15 cm) and scuffs paint off to show shiny/primered metal.
  - **Physics:** Untouched collider until a dent is deep enough to matter, keeping Jolt fast!
  - **Submarine special rule:** If a pressure-hull plate gets a dent deeper than a small fraction of its thickness at high outside water pressure, it triggers sudden inward buckle/rupture.
- **Above tear threshold (punch / petal hole):** Punches an opening through the panel, curling 4–6 jagged triangular metal "petals" outward along the blow direction, and writes a real `opening` (letting seawater rush into a steel ship or bullets through an airplane wing!).
- **Huge blast / overload:** Tears the weld fastenings around the panel's edges so the entire plate peels back or rips loose from its frames, exposing the steel ribs and stringers underneath.

#### Mode D — Glass Shatter (`glass_break`)
*Used for: architectural windows, ship stern windows, car windshields, skylight panes.*
Three real glass types behave totally differently — and take only **one enum field** (`annealed`, `tempered`, `laminated`) on the material file:
- **`annealed` (ordinary window glass, HMS Victory stern):** A hit above a tiny threshold runs a fast 2D radial + concentric spiderweb crack centered on the exact hit point (Houdini's flat-pane glass pattern (s)). Inner shards around the hit drop out as shiny particle flakes (0 rigid bodies needed, or 2–4 large falling triangles for big windows), leaving sharp jagged teeth stuck around the window frame. Writes an `opening` immediately.
- **`tempered` (modern car side windows, glass doors):** Tempered glass holds huge internal stress. The moment a sharp hit cracks it *anywhere*, the **entire pane explodes at once** into thousands of harmless tiny pebble particles (drawn GPU particles, 0 physics bodies!), and the pane collider is deleted immediately. Clean, fast, and 100% realistic.
- **`laminated` (modern car windshields, armoured glass):** Two glass layers glued to a tough plastic middle sheet. First hit draws a dense white spiderweb crack centered on the hit point and sags slightly inward, **staying in one piece** (blocking wind and objects, blocking vision). Repeated heavy hits tear an opening through the plastic layer.

---

## Why This Fits Our Budgets (M1 Pro, 60 fps, Determinism)

| Check | Result |
|---|---|
| **Untouched cost** | **Zero.** A concrete building, steel battleship, or glass skyscraper has NO pre-shattered shards in memory, physics, or draw calls. |
| **Piece count** | Stays well inside 3,000–12,000 pieces even for huge warships and multi-storey concrete buildings (g). |
| **Save file size** | Only the hit notes are saved (~24–48 bytes per hit (g)), just like `BREAKING.md` §9. Replays re-run the exact same deterministic seed. |
| **Visual honesty** | Glass stays crystal-clear until hit (no pre-fracture lines); steel dents and petals instead of shattering; concrete exposes bent rebar instead of turning into clean bricks. |
| **Staging** | V1 of the Creation Engine only needs **Rule 1 (bay-sized pieces + material tags + weld/rebar metadata)**. The 4 lazy hit-time modes plug into `BREAKING.md` later without changing a single model file! |
