# 7. Trying to Break Our Own Design — 10 Real Defeats

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

A design is only as honest as the list of things that defeat it. Here are **10 concrete things** that break or seriously hurt our 6-way + 6-seam Creation Engine, and what actually happens with each — with zero hand-waving.

---

### 1. A real steam engine or car engine (working internals)
- **Why it defeats us:** Pistons, cylinders, slide valves, eccentrics, gearboxes, and crankpins require tight sliding clearances (0.1 mm (g)), rotating eccentric linkages, and pressurized steam/gas. None of the 6 structural ways describe them; hand-writing 150 precision parts in JSON is brittle; and `JOINTS.md` / `MACHINES.md` explicitly leave out gear teeth and fluid pressure (s).
- **What happens:** You cannot build a dissectible working engine. Instead, the engine block becomes a heavy `monolithic` cast-iron block (maybe with 3–5 visible external `explicit` parts like flywheel, chimney, and drive rod powered by `MACHINES.md`). If someone asks to smash open an engine and watch individual pistons fly out, the design refuses or fakes it.

### 2. A high-Gothic cathedral with compound rib vaults and carved stone tracery
- **Why it defeats us:** Our `vault_arch` way handles clean arches, barrel vaults, domes, and simple 4-part groin vaults. A real Gothic cathedral has asymmetrical intersecting tierceron/lierne ribs, curved 3D stone webbing, delicate branched window tracery, and carved flying-buttress pinnacles.
- **What happens:** The piers, lower walls (`stacked`), simple vaulted bays (`vault_arch`), and timber roof above (`framed_skin`) build and collapse well. The intricate stone tracery, rose windows, and carved pinnacles fall back to `trim` (or rough `monolithic` blocks). Up close, it looks like a simplified model rather than Notre-Dame.

### 3. A modern car in a 60 km/h head-on crash (crumple zones)
- **Why it defeats us:** Modern cars are thin (0.7–1.5 mm (g)) stamped unibody steel shells engineered to fold smoothly like an accordion. Our engine uses rigid physics pieces + localized hit dents/petals (`metal_yield`). Even with an `open_frame` safety cage + `monolithic` sheet panels, rigid pieces cannot fold continuously through 60 cm of plastic deformation like a soft-body simulator (BeamNG). Also, Jolt's 47 rad/s wheel spin cap limits a 60 cm wheel to ~51 km/h (s, [`JOINTS.md`](../../specs/JOINTS.md)).
- **What happens:** Doors, hood, and fenders dent, tear, and fly off; windshields spiderweb and side glass bursts cleanly. It looks great for cannon hits, gunfire, and light collisions, **not** for slow-motion crash-test crumpling.

### 4. Extreme double-curved ship bows, tumblehome, and stern galleries
- **Why it defeats us:** At a bluff 18th-century warship bow, planks twist sharply, taper to near zero, and need hand-fitted "drop strakes" and "stealers"; ribs switch from perpendicular frames to angled fan-like "cant frames". Even the simple test ship in `FROM-A-MODEL.md` had worst-case errors of **22 cm at ports and stern** (m).
- **What happens:** Automated `framed_skin` planking either kinks (>5° bend check fails!) or pinches into tiny slivers. The system hits `FROM-A-MODEL.md`'s stop rule: fall back to larger sculpted end-blocks at the extreme bow/stern, losing individual plank fidelity at the two most dramatic ends of the ship.

### 5. Irregular, hand-crafted, or organic structures (crooked cottage, dry-stone field wall, thatch, treehouse)
- **Why it defeats us:** All 6 ways assume clean geometry — grids, flat courses, straight sticks, smooth lofts. A dry-stone rubble wall has irregular boulders fitted by eye; a medieval cruck cottage uses naturally curved oak trunks; a thatched roof is 30 cm of packed reeds with zero rigid boards.
- **What happens:** `stacked` makes a rubble wall look too neat and regular unless we add heavy Voronoi-in-wall jitter; crooked natural timbers must be hand-authored as `explicit` bent sticks; thatch has to be faked as a soft `monolithic` roof slab that burns/tears in chunks rather than straw.

### 6. Guessing multi-room building interiors from a bare painted `.glb` exterior
- **Why it defeats us:** A 3D mesh skin from a store or artist shows ONLY outside walls and windows. It has zero information about where interior load-bearing walls, hallways, stairs, or room partitions go. Without interior bearing walls, a 12 m × 12 m house's wooden floor joists would snap under their own weight (`load-check` refuses it!).
- **What happens:** The Mould Reader can extract the outer envelope, roof slopes, and window voids, **and then MUST stop and ask the AI Architect** to invent a plausible interior bearing-wall and floorplan layout before compiling. The generated inside will stand up and match the windows, but it won't match any specific real building's true floorplan.

### 7. Scale explosion on mega-structures (brick mansion, skyscraper, full battleship)
- **Why it defeats us:** Real brick count for a modest two-storey house is ~10,000–15,000 bricks (g); a real battleship has >100,000 steel plates and stiffeners (g); a 40-storey skyscraper has >50,000 beams, floor slabs, and glass panes (g). Our engine hard-caps any single model at **65,536 piece IDs** (`MODELS.md` §4 (m)), targets **3,000–12,000 pieces** for hero ships, and `BREAKING.md`'s static gravity sweep takes ~1.3 ms at 2,000 pieces and ~35 ms at 20,000 pieces (m).
- **What happens:** You MUST group small parts into "macro-pieces" (e.g., 2×2 or 3×3 brick clusters as shown in Recipe 3, bay-sized concrete slabs, multi-storey facade panels) OR split mega-structures into several linked bodies. On a huge building, a cannonball knocks out a 45 cm brick cluster instead of one 21 cm brick.

### 8. Dynamic structural instabilities (column buckling, progressive pancake collapse, ship breaking its back in waves)
- **Why it defeats us:** `BREAKING.md` rule 5.2 (top-down gravity sweep) + rule 5.3 (single beam bending) + our two V2 tie/arch checks are intentionally fast static approximations, not nonlinear finite-element physics. They do NOT compute slender Euler column buckling, dynamic impact amplification from a falling upper storey smashing a lower storey, or continuous wave-crest hogging/sagging girder stress along a 200 m ship hull.
- **What happens:** A steel skyscraper column won't silently buckle sideways under weight alone until hit; a falling upper floor breaks the lower floor via Jolt heavy-contact hits (`BREAKING.md` §1) which works reasonably well but can feel slightly stiff or chunky; a battleship won't snap in half mid-wave unless you add a dedicated longitudinal girder-bending check on floating hulls.

### 9. Multi-layer thin assemblies (drywall + insulation + OSB sheathing + wrap + wood siding; spaced composite armour)
- **Why it defeats us:** Real modern walls have 5–7 thin layers (1–2 cm each) stacked tight together. Generating every layer as separate `MODELS.md` pieces multiplies piece count 5×, causes z-fighting at 50 m, and creates physics solver jitter when layers touch across 5 mm.
- **What happens:** The AI Architect MUST collapse thin non-structural layers into **1 or 2 physical layers** (e.g., outer siding+sheathing as one skin, studs as frame, drywall as inner skin — or even one combined composite panel on big buildings). Close-up cross-sections won't show fibreglass insulation or vapour barriers.

### 10. "Geometrically clean, structurally stupid" AI recipes
- **Why it defeats us:** An AI writing `.creation.json` can easily produce a model with zero overlaps and zero gaps that is still physical nonsense: 2 cm floor joists spanning 8 m, a brick chimney resting on wooden floorboards with no foundation, a steel ship with 50 cm thick hull plates that sinks like a stone, or a tower crane with its counterweight on the wrong side.
- **What happens:** Geometry checks pass completely! **Only our physics & domain checks catch it** (`load-check` static strength < 50%, mass range bounds, GM > 0 hydrostatic stability, and the independent reviewer agent checking the contact sheet). If someone ever weakens or skips those checks, broken recipes slip straight into the game.
