# Testing Both Answers on All Nine Things

*Number tags: **(m)** measured in the repo/trial, **(s)** from a cited source, **(g)** guess.*

Each of the nine items from `BRIEF.md` part 8 is tested against **both** `1-my-own-view.md` (blind view) and `docs/specs/MAKING-THINGS.md`. Where either answer turns out too heavy or broken, we change it openly and say so.

---

## 1. Block and tackle
*Why it's here: small, simple shape, must work, used everywhere.*

- **Where the two answers differ:**
  - `MAKING-THINGS.md` (§3) gets this right on the engineering trick (2 blocks + hook + drawn rope + `MACHINES.md` 4:1 ratio, wheels turning for the eye), **but** its Level 2 label ("Level 1 comes apart + working joints") awkwardly implies it should break into many wooden pieces.
  - `1-my-own-view.md` separates **Moves** from **Breaks** — and multiplies **closeness × count**: because a block and tackle appears dozens of times on ships, cranes, barns, and castle gates, it deserves **one crisp reusable recipe** with zero wasted internal pieces.
- **What gets made:** 2 wooden pulley blocks (shell + sheave wheel drawn inside; wheel spins visually with rope speed), 1 iron hook on a ball/hinge joint, and 1 `MACHINES.md` multi-fall rope line (`4:1` or `2:1` knob).
- **How many pieces:** **4 physics pieces** (top block, bottom block, hook, optional strop/shackle) + 1 machine rope (g).
- **Who makes the shape:** **Our recipe** (`turned` sheaves + `block` cheeks + `turned`/bent hook). About 25 lines of text (g).
- **What lies on top:** **Coat** only — weathered elm wood + oiled iron + dark rope tar/wear in the pulley groove.
- **What a player sees up close:** Wood grain on the rounded cheeks, iron binding strap, spinning grooved wheel, braided rope running smoothly through the block and tightening under load.
- **Hit by a cannonball or truck:** Rope snaps cleanly (`JOINTS.md`/`MACHINES.md` strength) and the hanging load drops at once; a direct hit knocks a block loose or splits its wooden shell (`BREAKING.md` snap).
- **Left out:** Rope friction against the wheel, rope jumping off the groove, individual iron pins/rivets as separate physics pieces, hand-over-hand hauling animations.

---

## 2. Plastered castle wall with moss
*Why it's here: variation, coats, a hidden core, cannon fire.*

- **Where the two answers differ:**
  - Both answers agree on the exact core trick: **a peelable `Crust`/`Coat` of plaster hides the stones until hit, and moss is driven by damp/shade rules.**
  - `MAKING-THINGS.md` puts "thick moss" into the rigid plaster `Coat` system (unnecessary complexity). We drop that and keep moss purely as a zero-thickness shader **Look/Coat**.
  - Both answers initially risked too many stones on a long wall (a real 20 m × 8 m castle wall has >3,000 facing stones + rubble (g), above the 2,000-piece sweep budget (m)). **Adjustment:** build facing courses in reasonable ashlar/rubble blocks (30–50 cm wide (g)) and keep the rubble core in **coarse hidden lumps** (40–60 cm (g)) that only draw/spawn when an outer stone pops out.
- **What gets made:** Outer stone face + inner stone face (`stacked` with `craft: rough`, `age: weathered`, grouped quarry colour bands), coarse rubble-core blocks sandwiched inside, topped by a single bumpy plaster **Crust** over intact areas.
- **How many pieces:** **~450 to 900 pieces** for a 15 m × 8 m × 2 m wall bay (~250 outer stones, ~250 inner stones, ~150 hidden core lumps, ~20 crenellation capstones (g)). Under `BREAKING.md`'s 2,000-piece sweep budget (m)!
- **Who makes the shape:** **Our recipe** (`stacked` rows with `craft: rough` visual edge-chipping and face wobble over clean physics boxes).
- **What lies on top:**
  - **Crust:** Lime plaster (15–25 mm visual thickness (g), carries zero weight, hides underlying stones while intact).
  - **Coat (shader stack on top of plaster and exposed stone):** Limewash → rain streaks from battlements → dark damp band at ground → green **moss** in shaded/damp crevices and upward ledges.
- **What a player sees up close:** Uneven hand-trowelled plaster with faint stone lumps beneath, damp moss near the base and ledges, subtle older repair patches — **not** a checkerboard of clean boxes.
- **Hit by a cannonball or truck:**
  - *Cannonball:* Blasts a **wide jagged patch** of plaster off (2× wider than the stone hole (g)), exposing the real uneven stones and recessed mortar underneath! Knocks 3–6 outer stones loose (`BREAKING.md` rule 4), spills 2–4 hidden rubble chunks out of the core, and raises dust. Repeated shots at the base trigger `BREAKING.md` rule 5.2: the upper wall tips outward as a massive slab and breaks up when it hits the ground.
  - *Truck:* Scrapes off plaster crust in a streak, chips 1–2 corner stones, and wrecks the truck's front end.
- **Left out:** Individual small pebbles inside the rubble mortar, individual moss blades/ivy physics vines, hairline plaster settling cracks before impact.

---

## 3. Farm cart
*Why it's here: should be easy. If it isn't, the idea is too heavy.*

- **Pressure test — BOTH prior estimates were too heavy! Here is the fix:**
  - `MODELS.md` §The steps estimated **~60 pieces** for a cart (m), and `1-my-own-view.md` didn't stop an agent from modelling 12 spokes + 6 felloes + hub + iron tyre × 4 wheels = **~80 pieces**!
  - **That IS too heavy for a simple farm cart.** Nobody in a game shoots out spoke #7 of a farm cart wheel, and writing 60–80 pieces for a background cart violates the 80/10 rule.
  - **Change made (and written into the rule):** **A spoked wheel is 1 physics piece** (a single smooth cylinder/disc collider with detailed spokes and iron tyre *drawn* in the mesh — optionally rough-cut into 3–4 splinters only if smashed directly!).
- **What gets made:** 2 chassis shafts/beams, 2 axles, 4 spoked wheels on `JOINTS.md` hinges (no limits), 1 plank floor (grouped into 3–5 broad board pieces, or 6 planks), 4 low side boards (2 per side + front/tailgate, tailgate optionally hinged).
- **How many pieces:** **16 to 22 pieces** (g) — down from ~60–80! Takes ~20 lines of recipe text (g), cooks in <0.1 s (g).
- **Who makes the shape:** **Our recipe** (`stick` chassis/boards + 1 reusable `wheel` from the shelf — or a clean CC0 spoked wheel mesh re-dressed in our oak/iron `surface:*` library).
- **What lies on top:** **Coat** only — dry weathered ash/pine wood, mud splashed along the wheel rims and lower boards, dark grease around the axle hub, rusted iron tyre look.
- **What a player sees up close:** Wood grain, iron tyre and hub bands, spokes turning smoothly over cobblestones, worn floorboards with hay/dirt stains.
- **Hit by a cannonball or truck:** Side boards and floor planks snap and splinter (`BREAKING.md` rule 3); a heavy hit breaks a wheel's hinge joint (`JOINTS.md` strength) so the wheel rolls away loose and the cart drops onto its axle and skids.
- **Left out:** Individual wheel spokes as separate physics pieces, wooden pegs/bolts as solids, leaf springs, metal linchpins as separate colliders.

---

## 4. Two trucks that crash
*Why it's here: curved metal, and it should bend.*

- **Where both answers hit an honest engine wall:**
  - `MAKING-THINGS.md` (§10 line 126) admits the engine has **no bending metal** yet, so trucks lose doors and wheels without crumpling.
  - `1-my-own-view.md` says: never try to build curved stamped truck cabs from procedural plank recipes, AND add a **10% fake** for metal dents instead of pretending steel doesn't bend.
  - *Also note from `JOINTS.md` §What it can't do:* Jolt's 47 rad/s angular limit caps a 90 cm truck wheel at ~76 km/h (g) (60 cm car wheel caps at 51 km/h (m)) — fine for a town crash, tight for highways.
- **What gets made:** **Hybrid assembly.**
  - Underbody: simple **recipe ladder chassis** (2 steel rails + 3 cross-members + cargo bed).
  - Body shell: **free CC0 truck mesh** split into **10–14 breakable outer parts** (cab shell, hood, front bumper, left/right doors, front fenders, windshield, side windows, cargo tailgate, 4–6 wheels on `JOINTS.md` hinges + springs from `MACHINES.md` M1).
  - **The 10% crumple fake (cheap, no FEM!):** Store **1 pre-dented vertex shape** (or simple inward impact-sphere vertex push on the drawn mesh) on the cab front, hood, and bumper — plus a scratched bare-metal/crease look. When a hard front hit lands, push vertices inward at the hit zone, pop the hood hinge/latch open, shatter the tempered side glass into particle cubes, spiderweb the laminated windshield texture, and tear off the bumper + 1 wheel!
- **How many pieces:** **~18 to 26 physics pieces per truck** (g). Engine inside stays 1 heavy lump (see #5).
- **Who makes the shape:** **Finished free CC0 model** (cut into major body panels) mounted on a **simple recipe chassis** — dressed in our shared painted-steel/rubber/glass surfaces.
- **What lies on top:** **Coat** (car paint, mud along wheel arches, road dust, rust chips on an old truck) + impact scrape coat revealing primer/bare steel at collision points.
- **What a player sees up close:** Real curved cab, glass windshield, rubber tyres, swinging doors, cargo bed — looks like a real vehicle, not a wooden crate on wheels.
- **Hit by each other (crash) or a cannonball:**
  - *Head-on crash:* Front bumpers fly off; hood pops up and creases inward (vertex dent fake); headlights vanish with glass particles; windshield turns white spiderweb; radiator puffs steam; one axle/wheel hinge breaks under peak load.
  - *Cannonball:* Punches straight through cab door/cargo bed, breaks glass, knocks loose a door or wheel, and stops inside the heavy engine lump.
- **Left out:** Continuous soft-body BeamNG accordion crumpling, interior dashboard/wiring/seats as breakables, tyre deformation/blowouts, fluid puddles.

---

## 5. Car engine
*Why it's here: complicated, important to nobody, unless the game is about engines.*

- **Both answers agree 100% — and this is the cleanest proof of "a piece must earn its place":**
  - **In 95% of games** (town, chase, war, siege): The engine sits under a closed hood. **Break depth = None, Moves = Still.**
    - **What gets made:** **1 single heavy solid block** (cast-iron mass ~180–250 kg (g)) bolted inside the chassis bay so the truck has real nose-heavy balance and stops bullets/cannonballs.
    - **How many pieces:** **1 piece** (or **2** if the hood opens and you want a drawn textured engine-top cover + 1 spinning fan belt/pulley!).
    - **Who makes the shape:** If the hood never opens: a plain `block` (0 minutes). If the hood can pop open in a crash: a **free CC0 low-poly engine-bay mesh** used purely as `trim` attached to the 1 solid mass block!
    - **What lies on top:** **Coat** (oily cast metal, soot, rust).
    - **What a player sees up close:** Through a popped hood, a greasy realistic engine top with pipes and fan; nobody can pull out spark plugs.
    - **Hit by a cannonball or truck:** Stops the ball with a metallic clang, emits dark smoke/steam, and sets engine drive power (`MACHINES.md`) to 0 so the vehicle stalls.
    - **Left out:** Pistons, valves, crankshaft, cylinders, belts, alternator, radiator fins, bolts (hundreds of useless parts saved!).
  - **Only if the game IS a mechanic simulator** (explicit exception): Ask `@saaf1` at the Scope Gate first, because then the engine becomes a hero moving assembly (~20–40 explicit parts, never built by a general wall/hull recipe).

---

## 6. Clay hut with a thatched roof
*Why it's here: no pieces at all, and wood inside the walls.*

- **Where both answers agree (and refine each other):**
  - Look at `BRIEF.md` part 6: clay/cob IS the wall (not a plaster coat), AND there is wood (wattle poles/posts) inside it.
  - Both answers refuse to fake this out of bricks!
- **What gets made:**
  - **Walls:** Monolithic clay/mud walls (`block`s split into **8–12 bay/corner wall slabs** (g) so no single hit deletes the whole hut), with a **hidden-bar skeleton** (vertical timber posts every ~0.6 m + thin horizontal woven hazel/wattle sticks (g)) stored as data — NOT drawn or simulated until clay breaks away!
  - **Roof:** Simple **recipe pole frame** (8–12 round timber rafters + ridge pole) topped by **6–10 thick monolithic thatch cushions/blocks** (`lump`/`block` with shaggy visual edge cards — NEVER individual straws!).
  - **Door:** 1 simple wooden door on hinges (or open doorway + timber lintel).
- **How many pieces:** **~28 to 45 pieces untouched** (~10 clay wall slabs, ~12 roof poles, ~8 thatch chunks, 1 lintel, 1 door (g)).
- **Who makes the shape:** **Our recipe** (simple circular or rectangular wall slabs + round pole rafters + soft-edged thatch blocks).
- **What lies on top:**
  - **Coat** (shader): Sun-baked mud/limewash, rain erosion streaks at the bottom, dust and moss/lichen on the shaded side of the thatch.
  - **Hidden wood inside clay:** Exposed procedurally ONLY inside a broken crater!
- **What a player sees up close:** Softly rounded hand-daubed mud walls (no razor 90° edges!), uneven thick overhanging shaggy thatch with visible pole ends tucked under the eaves, weathered lintel.
- **Hit by a cannonball or truck:**
  - *Cannonball:* Punches a rough dusty chunk out of one clay slab (local rough-cut + brown dust cloud), **revealing broken wooden wattle sticks poking across the hole**! A second hit snaps the wattle poles and opens a full breach.
  - *Truck:* Smashes straight through the clay wall slab and snaps 2–3 timber roof poles; the roof rafters lose support and sag down with 2–3 heavy thatch chunks sliding off onto the truck. (And if `FIRE.md` is added later, thatch catches fire fast!)
- **Left out:** Thousands of individual woven twigs while untouched, individual straw blades, hand-sculpted interior hearth pottery.

---

## 7. HMS Victory
*Why it's here: worth a lot, very hard, seen from close up.*

- **Where the two answers combine best:**
  - **Break depth = Full (hero flagship); Moves = Joints + Machines** (rudder, gun ports when opened, capstan, cannons on recoil ropes, yards/rigging).
  - **Crucial honesty from `trial/REPORT.md`:** A pure surface recipe made a great 57 m three-decker midships (4,620 pieces (m)), yet had **615 clashes** at the extreme bow and stern (m). And no recipe can sculpt the carved figurehead or ornate stern galleries!
  - **So HMS Victory MUST be a 3-source hybrid** (not pure recipe, and not pure mould):
    1. **Mould → Recipe for the middle 80% of the hull & 4–5 decks:** Read hull lines, deck heights, and gun ports from the game's private art model into our recipe format (`victory-timbers.md` sizes (s)), keeping piece count near **~4,500–7,500 pieces** (s/g) by combining hidden under-deck carlings/ledges into main beams.
    2. **Sculpted end-blocks + `trim` for extreme bow, figurehead, and stern galleries:** Stop fighting bow/stern plank slivers (`FROM-A-MODEL.md` stop rule (m)); keep complex ends as larger shaped oak blocks + decorative `trim` + annealed glass stern windows.
    3. **Reusable shelf kits for repeated fittings:** 1 cannon-on-carriage recipe stamped ~100 times (only nearest/active ones wake physics), 1 block-and-tackle recipe stamped on tackles, 3 turned masts + yards + `JOINTS.md` shrouds/stays + `WIND-AND-CLOTH.md` sails.
- **How many pieces:** **~5,000 to 8,000 structural hull/deck/mast pieces** (s/g) + ~100 instanced guns (~10 pieces each, asleep until moved/hit) + ~300 gun-port lids (kept **static parts of the hull** while closed, per `JOINTS.md` §Measured which showed 300 moving doors cost 1 ms/step on a moving hull (m)!).
- **Who makes the shape:** **Private art model as Mould** (outer shape + paint + carved `trim`) + **Our recipe** (real planks, ribs, beams, knees, decks, masts) + **Shelf kits** (guns, blocks & tackles, anchors, boats).
- **What lies on top:** **Coat** only (NO `Crust` needed!) — black/ochre naval paint, tarred seams, salt waterline scum, worn deck planking down walkways, and **copper sheathing as Look/Coat on underwater planks** (0 extra physics pieces, matching `MODELS.md` (m)).
- **What a player sees up close:** Thick oak bulwarks, iron bolts/treenails drawn as detail marks (never 40,000 physics pieces (s)), caulked deck seams, real timber knees overhead, coiled ropes, working blocks & tackles, painted carvings.
- **Hit by a cannonball:** Punches splintering holes across 2–4 outer oak planks (`BREAKING.md` rule 3), snaps ribs behind them, throws flying wooden splinters inside the gun deck, opens real daylight/water holes (`BREAKING.md` parts g & h), and knocks out nearby guns or cuts shrouds so a damaged mast snaps and crashes across the rail.
- **Left out:** 40,000 treenails as solids (s), 4,450 tiny hidden under-deck carlings/ledges (s), individual hemp rope strands in physics, cabins/furniture below decks nobody enters, plank-by-plank cant-frame bends at the very tip of the bow.

---

## 8. A stone statue
*Why it's here: we can't make it from recipes. It should chip and topple.*

- **Both answers agree 100% — zero tension here:**
  - **Break depth = Simple (lump + rough-cut); Moves = Still** (can topple as a rigid body once base breaks!).
- **What gets made:** 1 closed outer sculpted mesh mounted on 1 simple recipe stone plinth (`block`s). Untouched, the statue itself is **1 solid piece** resting on the plinth with a mortar fastening.
- **How many pieces:** **2 to 6 pieces untouched** (1 statue + 1–5 plinth blocks (g)). Only splits lazily into **8–14 rough-cut chunks** (`FROM-A-MODEL.md` Step A measured <0.1 s for 14 lumps (m)) if struck hard!
- **Who makes the shape:** **Finished free CC0 museum scan** (e.g., public-domain sculpture) OR **Image-to-3D** for a bespoke figure, closed watertight if needed, stripped of foreign textures and dressed in our engine's stone `surface:*` material.
- **What lies on top:** **Coat** (shader) — weathered limestone/marble, rain streaks under arms/chin, green lichen/moss on shoulders, head, and damp plinth base.
- **What a player sees up close:** Real sculpted anatomy and drapery folds matching the exact stone tone and lighting of the nearby walls (because it uses the same `surface:*` library!).
- **Hit by a cannonball or truck:**
  - *Glancing blow / rifle shot:* Chips a sharp rough chunk off an arm or head (`BREAKING.md` scar + small chip lump) showing bright pale fresh stone inside.
  - *Cannonball or truck:* Breaks the mortar joint at the ankles/plinth so the heavy statue **topples whole** (`BREAKING.md` rule 5.2), then shatters along 3–5 pre-seeded rough-cut fracture planes when it slams onto the cobblestones (`BREAKING.md` rule 6 landing break!).
- **Left out:** Internal iron armature pins, dust-level micro-carving physics, procedural recipe sculpting.

---

## 9. A village street (12 houses, none a copy, for the price of two)
*Why it's here: filling a place cheaply without clones.*

- **Where `MAKING-THINGS.md` (§9) falls slightly short — and the better fix:**
  - `MAKING-THINGS.md` §9 says *"change copies by their knobs... Most of it is level 0."* That's close, **but** if 10 of the 12 houses are indestructible Level 0 boxes while 2 are breakable Level 3 houses, a player driving a truck or firing cannons down the street immediately spots which houses are fake!
  - **The 80/10 upgrade (Build-on-First-Hit / Lazy Expansion):**
    - Author **ONLY 2 clean parametric house recipes**:
      1. *Timber-frame & plaster cottage* (knobs: width, depth, 1 or 2 storeys, roof pitch, mirror left/right, door/window slots, porch/dormer toggle, plaster colour, craft/age).
      2. *Stone/brick townhouse* (same knobs + chimney side + shutters/shopfront toggle).
    - Stamp **12 unique houses** by varying those knobs + seed + roof tilt + street-grade foundation skirt (so houses sit cleanly on sloped ground!).
    - **Crucial performance trick:** At load time, bake all 12 houses as **lightweight outer shells + simple box colliders** (~10–20 draw lumps total for the whole street, ~0 ms physics!). **Keep the recipe text attached.** Only the **1 or 2 houses a player actually enters or hits** expand into real structural pieces (and even then, ONLY the hit wall/roof bay needs fine pieces — the back wall nobody touched stays cheap!).
- **How many pieces:**
  - **Untouched street of 12 houses:** **~12 to 36 coarse shell pieces** in physics (~0.01 ms (g)).
  - **One house under active cannon/truck attack:** **~250 to 600 macro-pieces** (g) (grouping bricks into 2×2 clusters and roof tiles into 6-tile patches so even 3 damaged houses stay well under budget).
- **Who makes the shape:** **2 our-recipe templates** (12 distinct knob combinations) + **5–8 shared shelf props** (doors, shutters, chimneys, barrel, cart, signpost, flower box) scattered differently on each house.
- **What lies on top:**
  - **Crust** (plaster over stone/timber on half the houses — saves drawing hidden frames until hit!).
  - **Coat** (shader): Different limewash/paint colours per house, shared street-level mud splash, rain streaks under eaves, moss on north-facing roofs, soot above chimneys, slightly different roof-tile batch tones.
- **What a player sees up close:** Twelve distinct silhouettes (heights, pitches, mirrored layouts, porches, colours, age, grime, shutters, street props) — zero obvious clones, even walking door to door.
- **Hit by a cannonball or truck:**
  - *Truck clips House #4:* Plaster crust flakes off in a wide jagged patch, 2–3 timber studs/brick clusters smash inward, the glass window shatters, the hinged front door blows open, and roof tiles slide off the eaves above.
  - *Cannonball hits House #9:* Blows a clean hole right through the front wall and out the back, letting daylight flood the dark interior; take out two ground-floor corners and the upper storey tips into the street!
- **Left out:** Unique bespoke floorplans/furniture inside all 12 houses (only 2–3 interior room layouts reused with doors shut on unused ones), plumbing/pipes, individual roof tiles as separate physics pieces.

---

## Summary Table: All Nine Things at a Glance

| Thing | Break / Moves | Pieces (untouched) (g) | Shape source | On top | Biggest change from testing it |
|---|---|---|---|---|---|
| **1. Block & tackle** | Simple / Machine | 4 + 1 rope | Recipe (shelf kit) | Coat | Separate Moves from Breaks (don't over-piece it) |
| **2. Castle wall** | Full / Still | 450–900 (per bay) | Recipe (`rough`) | Crust (plaster) + Coat (moss) | Keep moss in Coat (shader), not rigid Crust; coarse hidden rubble |
| **3. Farm cart** | Simple / Joints | **16–22** *(cut from 60!)* | Recipe + shelf wheel | Coat (mud/rust) | **1 piece per spoked wheel** — 60 pieces was way too heavy! |
| **4. Two trucks** | Simple / Joints | 18–26 each | Free CC0 body + recipe chassis | Coat + scrape | Add cheap **10% vertex-dent fake** on front panels |
| **5. Car engine** | None / Still | **1** (or 2 with trim) | Plain block (+ CC0 trim) | Coat (oil/soot) | Zero internal parts unless game is a mechanic sim |
| **6. Clay hut** | Simple / Still | 28–45 | Recipe (monolithic + poles) | Coat + hidden wattle bars | Don't fake clay as bricks; spawn wattle sticks only inside holes |
| **7. HMS Victory** | Full / Joints + Mach. | 5,000–8,000 | **3-way hybrid** (mould + recipe + kits) | Coat (copper = Coat!) | Keep closed port lids static; end-blocks for extreme bow/stern |
| **8. Stone statue** | Simple / Still | 2–6 (→ 8–14 on smash) | Free scan / Image-to-3D + recipe plinth | Coat (moss/stains) | Strip foreign textures; use shared engine stone surface |
| **9. Village street** | Full-on-hit / Joints | 12–36 shells (→ 300/hit house) | 2 recipe templates + shelf props | Crust + varied Coats | **Expand house into pieces lazily on first hit** so all 12 break! |
