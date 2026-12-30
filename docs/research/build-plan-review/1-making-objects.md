# Part 1: Making Objects

*Claim tags: **(CHECKED: file §section)** verified in the repo on `claude/relaxed-mccarthy-flg182`, **(GUESS)** reasonable inference, **(TASTE)** design judgment. No invented speed or time numbers.*

---

## How you used my earlier review — and where I now disagree with myself

You used `docs/making-things-review` well. (CHECKED: `MAKING-THINGS.md` §1–§10, `COATS.md`) You kept the best cuts: the two separate switches (breaking vs. moving), five short questions instead of fourteen, `craft` and `age` dials instead of per-material variation tables, one shared dress for foreign models, trim boards over ugly seams, expected piece counts, a ~20-piece cart, and moss as a thin coat.

**However, reading the full engine plan changed my mind on two ideas you took from me — cut both back out:**
1. **"Untouched houses are shells; their recipe stays attached and only the hit stretch becomes pieces" (`MAKING-THINGS.md` §9).** (CHECKED: `MAKING-THINGS.md` §9) I suggested this in my earlier review, and I was wrong. It implies running a recipe builder *inside the running Rust game engine* when a wall is hit — a whole new runtime system that breaks simplicity and doesn't exist anywhere in `MODELS.md` or `NEXT-ROUND.md`. (CHECKED: `MODELS.md` §4, `NEXT-ROUND.md` §The order) Resting pieces already cost almost nothing in physics (`ENGINE-PLAN.md` §Not sure yet: 0.01 ms at rest, CHECKED), and a thick coat already hides hidden stones from drawing (`COATS.md` §Speed, CHECKED). Pre-cook the house normally — or swap a pre-cooked shell model for a pre-cooked piece model via `COME-AND-GO`'s existing `Change` order. (GUESS)
2. **"Hidden insides (rubble, rebar, wattle sticks) are made only inside a hole when it opens" (`MAKING-THINGS.md` §8).** (CHECKED: `MAKING-THINGS.md` §8) I pushed this too, and it also hides an unspec'd runtime mesh generator inside one sentence. For a castle rubble core, just put a few coarse hidden `lump` blocks inside the cooked wall — `MODELS.md` §4 already skips drawing hidden interior pieces until a hole opens! (CHECKED: `MODELS.md` §4) Leave steel rebar and wattle sticks out until a modern or mud-hut game actually needs them. (TASTE)

---

## 1. Is this the right scope? What is still too much, and what will we regret cutting?

**Verdict:** The core scope is **right** for an 80–90% engine. (TASTE) Building breakables from real pieces, getting sculpted/curved things from free models or photo-to-3D as chunks, keeping non-breakables as one lump, and dressing everything in shared materials and coats avoids the "build a universal CAD tool" trap.

### What is still too much
- **`FROM-A-MODEL.md`'s broad mould ambitions (Steps C, D, E).** Trying to turn melted skins of sheds, boats, steel tugs, AND plane bodies back into real internal frames via the mould (`FROM-A-MODEL.md` §Order, CHECKED) is solving a much harder problem than building from text — especially now that `MAKING-THINGS.md` §2 lets sculpted/curved things come from free models as lumps. (TASTE)
- **A separate floating plaster sheet (`COATS.md` Step 3, Option 1).** Cutting ragged holes in a 3D sheet offset 2 cm in front of walls is a geometry trap on corners, windows, and falling walls (see Question 5). (GUESS)
- **Runtime shell-to-piece expansion and runtime hidden-insides spawning** (`MAKING-THINGS.md` §8–§9, CHECKED). Neither has a spec or a builder slot; both add hidden complexity. (CHECKED: `NEXT-ROUND.md` §The order)

### What we cut that we will regret
- **Glass breaking.** Every house, tavern, shop, truck, car, and ship stern has glass windows. Both `MODELS.md` §What waits and `BREAKING.md` §Left out push glass off to later. (CHECKED: `MODELS.md` §What waits, `BREAKING.md` §Left out) A house or truck whose windows either stay solid or splinter like oak breaks the illusion immediately. (TASTE) A minimal glass rule — *any hit above a tiny energy deletes the pane and spawns sparkle particles* — is tiny compared to full spiderweb cutting and covers most of the feel. (GUESS)
- **A minimal visual dent/scrape on metal.** Cutting full crumpling metal (`MAKING-THINGS.md` §What the engine can't use yet, CHECKED) is wise. Cutting *all* metal dents means cannonballs hitting a steel ship or two trucks colliding leave spotless flat metal until a plate pops off. (TASTE) Even a flat dark scrape + normal-map dent stamp from `COATS.md` (no mesh bending!) would prevent metal looking invincible. (GUESS)
- **A small, shared row-on-surface helper.** `MODELS.md` §1 only has `row`, `mirror`, and `courses` (CHECKED: `MODELS.md` §1). Without the small general row-on-surface helper proved in `trial/REPORT.md` (which was only ~258 lines in the trial, CHECKED: `trial/REPORT.md` §5), an agent still has to write custom one-off scripts for every curved hull, pitched roof, or arch. (GUESS)

---

## 2. Where `MODELS.md`, `FROM-A-MODEL.md`, and `trial/REPORT.md` contradict `MAKING-THINGS.md` or ask for too much

Full side-by-side quotes are in [3-contradictions.md](./3-contradictions.md). Here are the four biggest mismatches:

1. **`MODELS.md` asks for too much on simple props and clashes with `COATS.md` in the shader.**
   - Still targets ~60 pieces for a cart (`MODELS.md` §The steps, Step 4, CHECKED) instead of ~20 (`MAKING-THINGS.md` §4, CHECKED).
   - Stores a shuffled piece ID in the vertex's random-shade slot (`MODELS.md` §4, CHECKED), which directly breaks `COATS.md`'s grouped cartload/repair-patch colouring (`COATS.md` §No two pieces alike, CHECKED).
   - Has no fields for `craft`, `age`, `coats`, or expected piece counts (`MODELS.md` §1, §3, CHECKED).
2. **`FROM-A-MODEL.md` is still written for the old, bigger vision.**
   - Still claims *"The mould knows two general ways to build"* (`FROM-A-MODEL.md` §The idea, CHECKED), which `trial/REPORT.md` §1 disproved (CHECKED).
   - Still says *"Carry the look over... takes the paint of the nearest old point"* (`FROM-A-MODEL.md` §The mould step 4, CHECKED), directly contradicting `MAKING-THINGS.md` §2 (*"Colors and pictures that come with a foreign model are thrown away"*, CHECKED).
   - Still says *"Real plans come before guesses"* everywhere (`FROM-A-MODEL.md` §How real things are made, CHECKED) instead of only for full-break hero assets (`MAKING-THINGS.md` §10, CHECKED).
   - Still asks to build a steel tug and a plane's body through the mould with no code changes (`FROM-A-MODEL.md` §Order Step D, CHECKED).
3. **`trial/REPORT.md` is orphaned from `NEXT-ROUND.md`.**
   - `trial/REPORT.md` §7 lays out an 11-step, 2,250–3,750 line builder with its own `sheets` / `parts` format, `kg per metre` for hollow steel bars (without which its truss bridge weighed 424 t and plane body weighed 5.5 t, CHECKED: `trial/REPORT.md` §5, §6), and "later gives way" clipping.
   - None of those 11 steps appear in `NEXT-ROUND.md` or `MODELS.md`! (CHECKED: `NEXT-ROUND.md` §The order, `MODELS.md` §The steps) Right now, `MAKING-THINGS.md` talks as if agents can write compact recipes with knobs, while `MODELS.md` only gives them raw coordinate lists (`stick`, `block`, `turned`, `row`, `mirror`, `courses`). (CHECKED: `MODELS.md` §1)

---

## 3. Walking seven real objects through the current plan (as the builder agent)

Below I walk through each object **strictly using what the current plans actually give an agent**, showing exactly where I get stuck or have to guess.

### 1. Stone cottage with a plastered wall
- **Shape:** Our recipe (`MODELS.md` + `COATS.md`). (CHECKED: `MAKING-THINGS.md` §2)
- **Pieces:** Walls in `courses` (coarse stones or 2×2 clusters so it stays well under `BREAKING.md`'s 2,000-piece sweep limit, CHECKED: `BREAKING.md` §5.6), wooden roof rafters, roof tiles grouped 6–12 per piece (`MAKING-THINGS.md` §4, CHECKED), stone lintels, 1 hinged door, glass windows. Roughly 300–600 pieces. (GUESS)
- **Covers:** Lime plaster thick `coat` (2 cm) on walls, limewash and damp-foot moss on top (`COATS.md` §What describes a coat, CHECKED).
- **Breaks first:** Plaster flakes wide around a hit; mortar lets go and stones pop out; lose a lintel or corner and the wall/roof above tips (`BREAKING.md` §4, §5.2, CHECKED).
- **Where I get stuck or guess:**
  1. `MODELS.md` has no way to **trim a triangular gable wall** against sloped roof planes (`trial/REPORT.md` needed custom polygon outlines, CHECKED: `trial/REPORT.md` §house recipe).
  2. `MODELS.md` has no rule to **interlock brick/stone courses at 90° corners** without triggering the 10% overlap check (`MODELS.md` §3, CHECKED).
  3. `COATS.md` doesn't say how the 2 cm floating plaster sheet wraps around the **window frame and outside corners** without leaving a 2 cm open slot. (CHECKED: `COATS.md` §How a thick coat is drawn)
  4. **Windows:** `BREAKING.md` has no glass break yet, so I have to guess whether windows are empty holes, invincible blocks, or wooden panes. (CHECKED: `BREAKING.md` §Left out)

### 2. Farm cart
- **Shape:** Our recipe (`MODELS.md` §1 literally has a cart example, CHECKED).
- **Pieces:** ~16–22 pieces: 2 shafts/beams, 2 axles, 4 spoked wheels (1 piece each, spokes drawn only, per `MAKING-THINGS.md` §4, CHECKED), 6–10 bed/side boards. (GUESS)
- **Covers:** Thin coats only — weathered wood (`craft: trade`, `age: weathered`), mud splash on lower rims, rust on iron wheel tyre. (CHECKED: `COATS.md`)
- **Breaks first:** Floor/side boards snap (`BREAKING.md` §3) or a wheel hinge tears off (`JOINTS.md` §4). (CHECKED: `BREAKING.md` §3, `JOINTS.md` §4)
- **Where I get stuck or guess:**
  1. `MODELS.md` §1 only gives `stick`, `block`, `turned` — it has **no clean way to draw spokes inside a 1-piece `turned` wheel** unless spokes are attached as `trim` (which works! `MODELS.md` §1 defines `trim` as drawn with no solid, moving with its piece, CHECKED).
  2. `JOINTS.md` §4 notes that real hinge strength numbers must be **found by trying**, not from an iron table (`JOINTS.md` §4: *"a game chooses its strengths by trying"*, CHECKED) — so I have to guess axle joint strength and test-crash it.
  3. `MODELS.md` §The steps (Step 4) still says ~60 pieces, conflicting with `MAKING-THINGS.md` §4's ~20 pieces. (CHECKED)

### 3. Pickup truck
- **Shape:** Finished free model for the curved body/cab/hood/doors (`MAKING-THINGS.md` §2, CHECKED), mounted on a simple recipe box/rail chassis or used as separated meshes. (GUESS)
- **Pieces:** ~15–25 pieces: 1 main chassis+cab, 4 wheels on `JOINTS.md` hinges, 2 doors, hood, tailgate, front/rear bumpers, windshield, side glass, 1 solid engine lump under the hood (`MAKING-THINGS.md` §4, CHECKED). (GUESS)
- **Covers:** Foreign textures stripped (`MAKING-THINGS.md` §2, CHECKED); dressed in our steel surface + painted coat + road dust + edge rust (`COATS.md`, CHECKED).
- **Breaks first:** Bumpers knock loose, doors/hood fly off hinges (`JOINTS.md` §4), wheels snap off on hard crash. (CHECKED: `MAKING-THINGS.md` §What the engine can't use yet)
- **Where I get stuck or guess:**
  1. **How do I split a free one-piece `.glb` truck into cab + hood + 2 doors + 4 wheels?** Neither `MODELS.md` nor `FROM-A-MODEL.md` has a tool for cutting a free vehicle mesh cleanly along door seams — `FROM-A-MODEL.md`'s rough-cut slices random Voronoi chunks! (CHECKED: `FROM-A-MODEL.md` §The rough cut) I only succeed if the downloaded model *already* has doors, hood, and wheels as separate named nodes! (GUESS)
  2. **It can't be driven!** `GAME-RULES.md` §What waits says no engine order drives/steers a wheeled vehicle yet, `MACHINES.md` isn't approved, and `JOINTS.md` caps 60 cm wheels at 51 km/h. (CHECKED: `GAME-RULES.md` §What waits, `JOINTS.md` §What it can't do)
  3. **Texture mapping:** Stripping the truck's textures and slapping our paint coat on works only if the free model's UVs are clean (or our shader uses world-space mapping) — and loses headlights, grille, and dashboard details unless those are separate materials! (GUESS)
  4. **Zero metal dent and zero glass shatter** — so a head-on crash looks like plastic toys bouncing until a door pops off. (CHECKED: `MAKING-THINGS.md` §What the engine can't use yet, `BREAKING.md` §Left out)

### 4. Small fishing boat
- **Shape:** Our recipe with cross-sections (`MAKING-THINGS.md` §2, CHECKED) — or a mould if a free boat mesh exists (`FROM-A-MODEL.md` Step B, CHECKED).
- **Pieces:** ~80–150 pieces (`MODELS.md` Step 7 says 100–200 pieces, CHECKED): keel, stem, transom, ~15–20 curved ribs, ~30–60 bent planks, 2–3 benches/deck boards, 1 hinged rudder, ballast block. (GUESS)
- **Covers:** Thin coats only — tar below waterline, painted upper strakes, peeling paint and green waterline slime/algae (`COATS.md`, CHECKED).
- **Breaks first:** Side planks snap where hit (`BREAKING.md` §3), opening a hole so sea water pours in (`BREAKING.md` part h, CHECKED).
- **Where I get stuck or guess:**
  1. `MODELS.md` §1 only gives `stick` (with varying width/tilt added in Step 7, CHECKED: `MODELS.md` §From a finished model). It does **not** include `trial/REPORT.md`'s surface lofting or row-laying tool, so I must write a custom Node/Python generator script to output the `.build.json` coordinates. (CHECKED: `MODELS.md` §1 line 55)
  2. **Bow and stern curves:** `trial/REPORT.md` §5 showed even a simple boat needed wide boards or tapered slivers at the bow. (CHECKED: `trial/REPORT.md` §5)
  3. **Watertight seam at the transom and keel:** If any plank stops 6 mm short, the closed-hull ray check (`MODELS.md` §3, CHECKED) refuses the model, and `FROM-A-MODEL.md` isn't built until after Step 7! (CHECKED: `FROM-A-MODEL.md` §Order)

### 5. Marble statue
- **Shape:** Finished free CC0 sculpture scan or photo-to-3D (`MAKING-THINGS.md` §2, CHECKED), sitting on a simple recipe stone plinth (`block`s).
- **Pieces:** 1 statue + 1–4 plinth blocks untouched, rough-cut into ~8–14 lumps (`FROM-A-MODEL.md` §What the trial showed: 14 lumps, CHECKED) via `FROM-A-MODEL.md` Step A.
- **Covers:** Foreign texture stripped; dressed in our stone surface + `COATS.md` rain streaks and damp lichen/moss on shoulders and plinth. (CHECKED: `MAKING-THINGS.md` §2, `COATS.md`)
- **Breaks first:** Mortar at the ankles/plinth snaps so the statue topples whole (`BREAKING.md` §5.2), then splits into rough chunks when it hits the ground (`BREAKING.md` §6, CHECKED).
- **Where I get stuck or guess:**
  1. **Open edges on free / photo-to-3D meshes:** `FROM-A-MODEL.md` §The rough cut explicitly says *"Closed solids only; open or hollow ones are refused."* (CHECKED: `FROM-A-MODEL.md` §The rough cut) Many free scans and photo-to-3D meshes have tiny holes or non-manifold edges, and `fTetWild` (to close broken meshes) is listed only as *"if ever needed"* (`FROM-A-MODEL.md` §How studios do it, CHECKED) — not integrated in the cooker!
  2. **Rough-cut lumps on thin arms/head:** Random Voronoi cuts often slice awkwardly across a statue's torso into blocky chunks instead of breaking naturally at the neck, wrists, and ankles. (GUESS)

### 6. Street of 12 houses
- **Shape:** 2–3 recipe templates (timber house, brick/stone cottage) varied by knobs (`MAKING-THINGS.md` §7, §9, CHECKED) + shared shelf props (doors, shutters, chimneys, carts).
- **Pieces:** Unknown under the current plan because of the contradiction in §9! If pre-cooked as full piece models, 12 houses × ~400–900 pieces = ~5,000–10,000 pieces total (each house is its own body so each stays under `BREAKING.md`'s 2,000-piece sweep limit, CHECKED: `BREAKING.md` §5.6). (GUESS)
- **Covers:** Varied limewash/paint/plaster coats, different roof-tile tints, shared street-level mud splash and eaves streaks (`COATS.md`, CHECKED).
- **Breaks first:** Plaster flakes off, windows/doors blow in, wall corners collapse (`BREAKING.md` §5.2).
- **Where I get stuck or guess:**
  1. **Stuck immediately on `MAKING-THINGS.md` §9 ("Untouched houses are shells; recipe stays attached"):** There is NO engine feature to attach a recipe to a shell and compile pieces on hit! (CHECKED: `MODELS.md`, `BREAKING.md`, `NEXT-ROUND.md`)
  2. **Sloped street ground:** `MODELS.md` §1 builds houses on flat `y = 0`. Putting 12 houses along a sloped street leaves uphill corners buried and downhill corners floating in air unless each house has an adjustable foundation skirt. (GUESS)
  3. **Interiors:** Once a wall breaks open, what is inside the 12 houses? Empty sunlit boxes look fake unless each template includes at least 1–2 dark interior partition walls and a floor. (TASTE)

### 7. A crane (tower crane or dockside wooden jib crane)
- **Shape:** Our recipe (`stick` lattice or timber frame + `block` counterweight + `turned` winch drum/pulleys), following `trial/REPORT.md`'s nested crane recipe (CHECKED: `trial/REPORT.md` §5: 230 pieces).
- **Pieces:** ~30–60 pieces for a dockside timber crane, or ~230 pieces for a steel tower crane (`trial/REPORT.md` §5, CHECKED).
- **Covers:** Thin coats only — weathered timber or painted steel with rust at joints and grease on drum (`COATS.md`, CHECKED).
- **Breaks first:** Overloaded hoist rope snaps (`JOINTS.md` §4 / `MACHINES.md` §Rules #7), or jib pendant breaks and the arm folds down (`BREAKING.md` §5.3). (CHECKED)
- **Where I get stuck or guess:**
  1. **It CANNOT lift anything yet!** `MACHINES.md` is **not approved** (`NEXT-ROUND.md` line 22, CHECKED), and `JOINTS.md` §1 explicitly leaves out *"hauling in a rope"* (`JOINTS.md` §1 line 62, CHECKED). So the crane can rotate on a hinged slewing ring and dangle a fixed-length rope, **not** winch a load up or down!
  2. **Wrong steel weight:** If built from solid `MODELS.md` steel bars, a lattice crane comes out way too heavy — `MODELS.md` doesn't have `trial/REPORT.md` §6's *"kg per metre"* field for hollow/angle steel bars yet! (CHECKED: `MODELS.md` §1, `trial/REPORT.md` §6)
  3. **Collapse check gap:** `BREAKING.md` rule 5.2 (top-down gravity sweep) doesn't understand a triangulated crane jib held up by a diagonal tension cable; only rule 5.3 (single beam bending) partially covers it. (CHECKED: `BREAKING.md` §5.2–§5.3)

---

## 4. Will those seven things look like they belong in the same game? What gives them away as cheap?

**Honest answer: Closer than most mixed-source games, because "One dress for all" + `COATS.md` fixes the #1 visual clash (mismatched colours and roughness).** (TASTE)

**Four things will still give them away as cheap:**
1. **Silhouette contrast between free models and recipes.** A CC0 pickup truck and a museum marble statue have smooth rounded contours. A recipe cottage and cart built from plain `stick` and `block` shapes beside them will look stiff and ruler-straight unless `COATS.md` Step 1 truly adds visible edge rounding, slight face bumps, and ridge/corner trim. (TASTE)
2. **Broken UVs on foreign models.** Stripping textures off a free model or photo-to-3D statue and applying our `surface:*` scans fails whenever the downloaded model has stretched, overlapping, or arbitrary UVs (the stone grain stretches like rubber on the statue's arm!). **Fix needed in `COATS.md` / cooker:** apply shared coats and stone/metal scans using **world-space projection** (triplanar mapping — projecting textures from X, Y, and Z axes in 3D space instead of relying on UV maps) for foreign meshes. (GUESS)
3. **Zero-detail holes and missing glass.** When a pickup truck's headlights/grille disappear (because foreign textures were stripped!) or a cottage's windows are empty gaps or solid wood, the eye spots it immediately. (TASTE) Keep a small set of standard material slots (`glass`, `rubber`, `chrome`, `dark_grill`, `wood`, `stone`, `painted_metal`) that foreign models map onto instead of turning a whole truck one uniform grey paint! (GUESS)
4. **Rigid bounces and spotless metal.** Two trucks crashing with zero dent and unbroken glass, or a cannonball hitting a steel hull plate with zero dent mark, breaks belief instantly. (TASTE)

---

## 5. Coats (`COATS.md` + `one-coat-many-things.jpg`): is one layer enough? What looks fake at 2 meters?

### Is one kind of layer enough?
- **In the text file: YES.** Describing paint, limewash, rust, moss, plaster, and ice with one short table (`stuff`, `where`, `thick`, `even`, `hides`, `sticks`, `order`, `amount`, CHECKED: `COATS.md` §What describes a coat) is clean and easy for an AI to write. (TASTE)
- **In rendering code: NO — `thick = 0` and `thick > 0` are still two completely different problems.** `coats.py` worked with one 20-line function ONLY because it drew a **flat 2D wall as a 2.5 mm height-field image** and blurred it (`coats.py` lines 3, 109, CHECKED). A 3D game engine cannot blur 3D triangles in real time, which is why `COATS.md` §How a thick coat is drawn already splits into two rendering paths. (CHECKED: `COATS.md` §How a thick coat is drawn)

### What looks fake at 2 meters in `one-coat-many-things.jpg` (checked directly in the picture!)
Look closely at all eight panels of `docs/pictures/2026-12-30-coats/one-coat-many-things.jpg`:
- **Panel 2 (cartload stones, worn edges, dark joints, moss):** Huge improvement over Panel 1's dice! (TASTE) **Still slightly fake at 2 m:** the mortar line is a uniform dark outline rather than recessed sandy mortar, and the moss is a blurry soft-edged green airbrush smudge instead of clumpy, textured moss sitting inside the mortar cracks first. (CHECKED: `one-coat-many-things.jpg` Panel 2; TASTE)
- **Panel 4 (2 cm plaster):** Looks like **blurry beige fog/clouds** — way too smooth, zero sand grain, zero trowel marks, zero hairline cracks. (CHECKED: `one-coat-many-things.jpg` Panel 4; `COATS.md` §Does it need a picture of its own? notes `@saaf1` already caught this!)
- **Panel 5 (cannonball hole in plaster):** Convincing dead-on in 2D! **At 2 meters from an angle in 3D**, `COATS.md`'s Option 1 (a thin sheet floating 2 cm in front of the wall) will show a **paper-thin edge** and a hollow gap behind the plaster unless you extrude ragged 3D side-thickness around every hole. (GUESS)
- **Panel 6 (ice):** The upward-pointing wavy bands along the bottom look like melted candle wax or stalagmites rising from the floor, not natural freezing rain or icicles hanging downward from ledges. (CHECKED: `one-coat-many-things.jpg` Panel 6; TASTE)
- **Panel 7 (peeling paint on planks):** Pure horizontally stretched noise clouds that ignore the plank edges and joints — real paint cracks and peels *starting at* plank seams, end grain, and nail heads. (CHECKED: `one-coat-many-things.jpg` Panel 7; TASTE)
- **Panel 8 (steel with primer, paint, rust):** Random floating rust islands sitting in the clean middle of the steel sheet while the **rivet heads and plate seam right beside them stay clean grey!** Real rust blooms *out from* rivets, seams, water traps, and scratched edges. (CHECKED: `one-coat-many-things.jpg` Panel 8; TASTE)

### Three 3D problems `COATS.md` hasn't solved yet
1. **Corners and openings:** A separate sheet offset 2 cm in front of Wall North and Wall East leaves an open 2 cm gap at the corner and overlaps window/door holes unless it is clipped and stitched around every edge and opening. (GUESS)
2. **A coat on something that falls or breaks:** When a plastered wall tips over as a slab (`BREAKING.md` §5.2, CHECKED) and shatters on landing (§6), a separate floating plaster sheet has to split along the exact same break line and move with the falling body — otherwise the plaster either vanishes the instant the wall starts tilting or hangs behind in mid-air! (GUESS)
3. **Bumps and unevenness (`COATS.md` Step 1):** `coats.py` made rounded, bumpy stones using a 2.5 mm height-field (`coats.py` line 55, CHECKED). On real `MODELS.md` box meshes, a plain 6-face stone box still has razor-sharp 90° edges at 2 meters unless the cooker either bevels stone edges (adding triangles!) or uses normal-mapped edge wear plus slight corner jitter. (CHECKED: `coats.py` line 55; GUESS)

---

## 6. Is there a much simpler way to get most of this?

**Yes.** Cut two complicated ideas and replace them with simpler ones that reuse machinery you are *already* building (naming what each replaces):

1. **Replace `COATS.md` Step 3 Option 1 (separate 2 cm floating plaster sheet) AND `MAKING-THINGS.md` §9 (runtime recipe expansion on hit)** with **Region Mesh Swapping already planned in `MODELS.md` §4:**
   - `MODELS.md` §4 *already* groups pieces into regions and copies a region's mesh when a piece breaks. (CHECKED: `MODELS.md` §4)
   - **For plastered walls:** An intact plastered region draws as **one solid, closed, slightly bumpy plastered box/face** (with normal-mapped plaster grit and corners cleanly met — zero stones drawn, zero floating paper sheets!). The moment that region is hit, `MODELS.md` §4 replaces *only that region* with its exposed stones (dressed with a thick plaster-edge shader rim around the untouched outer border of the region). Falling slabs automatically carry their own mesh! (GUESS)
   - **For a village street of 12 houses:** Pre-cook each house once (keeping intact regions hidden under plaster/roof shells, and sleeping in physics at 0.01 ms per resting body, CHECKED: `ENGINE-PLAN.md` §Not sure yet). No runtime recipe compiler ever touches Rust! (GUESS)
2. **Replace `FROM-A-MODEL.md`'s multi-object mould ambition (Steps C & D: shed, steel tug, plane body from melted skins) AND `trial/REPORT.md`'s full 3,750-line builder** with **one small ~300-line preprocessor** (just Steps 1–3 of `trial/REPORT.md`: flat/curved rows + "later gives way" + expected counts) that writes plain `MODELS.md` `.build.json`!
   - Keep `FROM-A-MODEL.md` Step A (**rough-cut** for statues, rocks, stumps) and use the mould **only** for the one private hero ship (Step E/F), never as a general front door for houses, tugs, or planes. (TASTE)
3. **Add one tiny rule to `COATS.md` Step 2 ("anchor wear to seams"):** Let `where` read `edge_distance` and `seam_distance` (already known in the cooker!) so rust starts at rivets/seams, peeling paint starts at plank edges, and moss starts inside mortar cracks — fixing Panels 2, 7, and 8 of `one-coat-many-things.jpg` with almost no extra code. (GUESS)
