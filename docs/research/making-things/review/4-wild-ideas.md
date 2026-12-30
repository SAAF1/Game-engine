# 12 Wild Ideas From Film, Theatre, Model Makers, Masons, LEGO & Games

*Number tags: **(m)** measured in the repo/trial, **(s)** from a cited source, **(g)** guess.*

Every idea below aims for **80 to 90% of the visual or gameplay punch for 10% of the engineering cost**, and can be tested in **under one hour**.

---

## 1. Carpenter's "Hide the Ugly Seam Under Trim" (Carpentry & Boatbuilding)
- **The trick:** In `trial/REPORT.md`, the hardest bugs were angled roof ridges leaving an open notch and corners clashing. Real carpenters and shipwrights **do not cut razor-exact hidden miters on raw siding** — they slap a **ridge cap, corner trim board, fascia board, or deck waterway** straight over the rough seam!
- **What it gives:** Eliminates ~400+ lines (g) of tricky 3D bevel-cutting math, kills light leaks at ridges/corners, AND makes buildings and ships look *more* real (naked trimless roofs look unfinished!).
- **What it costs:** 1 extra straight `stick` per ridge, corner, or deck edge (~10 lines of recipe text (g)).
- **Try it in 1 hour:** Take the trial's `house` recipe (which has the open ridge notch in `one-code-many-things.jpg`) and lay one 18 cm wide V-cap / flat ridge board over the ridge and 4 corner boards on the outer corners. Re-render and inspect.

## 2. Model-Maker's "Dark Wash & Dry-Brush" (Scale Modelling & Miniatures)
- **The trick:** Tabletop model makers never leave painted stone or wood clean. They apply two cheap passes: a **dark wash** (thinned dark paint that pools in every mortar joint and inner corner) and a **dry-brush** (a light pale graze that catches only outer ridges and sharp edges). Look at `tools/cooker/src/detail.mjs`: the shader *already* reads a `look` wear/dirt number per vertex (m)!
- **What it gives:** Instantly kills the clean plastic/CAD look across **every** recipe, free model, and image-to-3D prop in the entire engine — edges pop, mortar looks deep, corners look old.
- **What it costs:** ~30 lines in the cooker to score vertex convexity (edge = bright dry-brush) and crevice closeness (seam = dark wash), plus 5 shader lines. Zero extra triangles, zero runtime cost.
- **Try it in 1 hour:** Run a 20-line script on the trial's stone tower and brick corner that darkens vertices inside mortar gaps by 35% and lightens outer chamfered edges by 15%, then render side-by-side.

## 3. Stonemason's "Quarry-Load & Repair-Patch" Colouring (Traditional Masonry)
- **The trick:** Real brick and stone walls never roll a fresh random colour on each brick (the "dice" look in `one-code-many-things.jpg`). Stone arrives in cartloads from one quarry bed (so 3–5 horizontal courses share a warm or cool tone), and old walls have **1 or 2 rectangular repair patches** where newer stones were laid decades later.
- **What it gives:** Walls stop looking like noisy checkerboards and immediately tell a human history at 5 m and 50 m.
- **What it costs:** ~25 lines of deterministic math replacing per-brick `random()` with: 60% slow horizontal band noise + 30% occasional 1–2 m repair patch + 10% single-brick jitter (g). Zero runtime cost.
- **Try it in 1 hour:** Swap the colour function on the trial's `round stone tower` and `bonded brick corner`, render old vs new side-by-side.

## 4. Dual-Layer Shader Mask for Plaster & Render (Matte Painting & *Control* / *Siege* VFX)
- **The trick:** Instead of cutting complex jagged polygons out of a separate plaster mesh when a cannonball hits, draw the plastered face with a **two-layer shader** (plaster on top, stone/timber normal+colour beneath) controlled by a tiny list of impact circles + ragged edge noise (like `BREAKING.md`'s 32-byte break notes!). A hit punches a ragged patch out of the plaster mask **2× wider than the physical hole**, adds a crisp broken-plaster lip shadow along the mask rim, and bursts 4–6 flying plaster-flake particles.
- **What it gives:** Solves `BRIEF.md`'s entire plaster/render/limewash problem with **zero mesh boolean cutting**, hides hidden stones cleanly while intact, and lets plaster flake organically wider than the structural hole.
- **What it costs:** One shader blend + impact-circle buffer (~16 bytes per plaster peel (g)). Zero extra physics pieces!
- **Try it in 1 hour:** Mock one brick wall quad in a tiny shader/script with a plaster layer and 2 noisy circular cut-outs showing bricks underneath + a dark bevel lip around the rim; check at 2 m and 15 m.

## 5. Film-Set "Breakaway Swap" / Build-on-First-Hit (Movie Stunts)
- **The trick:** On a movie set, 11 of 12 street buildings are empty hollow shells; only the one the truck hits is wired with breakaway timber. In our engine, store **every** village house as a fast 1-piece shell + simple box collider at load time, keeping its short recipe text attached. The exact step a cannonball or truck hits House #7, swap ONLY the hit wall/bay into its compiled real pieces behind the impact dust cloud!
- **What it gives:** **Every single house** in a 50-house town is genuinely breakable if a player attacks it, while untouched houses cost ~0 physics and ~1 draw call each. Solves the "2 breakable houses vs 10 cardboard fakes" problem!
- **What it costs:** One deterministic cook/cache step per hit bay (~5–20 ms background swap covered by 0.2 s of impact dust (g)).
- **Try it in 1 hour:** Time compiling one single house wall from `ways.py` (or Node) and swapping a 1-box placeholder for its 68 pieces in a tiny test script.

## 6. Model-Railroad "Sag the Ridge & Detail the Edges" (Diorama Craft)
- **The trick:** Model-railroad builders know human eyes judge realism **mostly from silhouettes and corners** (rooflines, eaves, window reveals, corner stones), almost never from flat wall middles. An old cottage with a **2–4 cm sag in the middle of its roofline** (g) and protruding corner stones looks 100 years old even if the middle of the wall is plain flat quads!
- **What it gives:** Huge "hand-made, lived-in" jump on timber houses, barns, and medieval roofs with almost zero polygon increase.
- **What it costs:** One smooth `sin(pi * u) * sag` displacement driven by the `age` dial (`new = 0`, `weathered = 0.02 m`, `ruin = 0.06 m` (g)) applied to visual roof/eaves vertices (keeping flat walking floors untouched!).
- **Try it in 1 hour:** Add a 3 cm downward mid-span sag to the trial `house` roof ridge and eaves, plus protruding quoins on one brick corner, and compare silhouettes.

## 7. *Burnout*-Style "Pre-Crumpled Morph Target" (Racing Games — The 1-Hour Metal Bend Fake)
- **The trick:** Real soft-body metal crumpling is huge work. Classic arcade crash games (*Burnout*, *GTA IV*) cheat it brilliantly: store **one static "crushed inward" offset per vertex** on the front hood, bumper, and cab of a vehicle (computed offline by pushing the front inward 20–35 cm with crumpled folds (g)). When a hard hit lands at `(place, energy)`, blend vertices within `radius` smoothly toward the crushed shape and turn on a scraped-metal coat!
- **What it gives:** ~70% of the visceral joy of two trucks crumpling into each other, deterministic from a 24-byte hit note, **zero** soft-body physics!
- **What it costs:** One extra vertex offset attribute on vehicle exterior panels (~50 KB per truck (g)) and ~15 lines of impact blending.
- **Try it in 1 hour:** Take any free CC0 truck hood/cab `.glb`, generate a crumpled copy with a 20-line noise-squash script, blend 0% → 60% → 100% inside a front impact sphere, and render 3 frames.

## 8. Stop-Motion "Swap-In Guts Pocket" (Miniature VFX & *Teardown*)
- **The trick:** For walls with hidden insides (castle rubble core, concrete rebar, clay-hut wattle sticks), **do NOT place thousands of hidden sticks or rubble lumps inside the untouched model at all.** Store a 1-line `guts` rule on the wall. The exact moment a hole opens, procedurally drop a shallow **guts pocket** (3–5 rough rubble stones, or 4 bent rebar rods, or 5 snapped wooden wattle sticks) *strictly across the open hole*.
- **What it gives:** Zero overlap conflicts with `MODELS.md`'s 10% overlap rule (m), zero wasted memory/pieces on untouched walls, and dramatic exposed rebar/wattle/rubble right where players look!
- **What it costs:** ~80 lines of procedural pocket-filler triggered only on hole creation (`BREAKING.md` opening event).
- **Try it in 1 hour:** Punch a 1 m hole in the trial's `concrete frame` slab and run a 30-line script that spans 6 bent grey steel rods across the hole edges; inspect close up.

## 9. LEGO "10-Piece Village Kit" (Modular Kitbashing & *Townscaper*)
- **The trick:** Instead of authoring 12 separate house recipes (or complex multi-room grammars), copy LEGO: build **8 to 10 snap-together bays** on one shared grid (plain bay, window bay, door bay, shop bay, corner, gable, dormer, porch, chimney). Each bay is already checked, textured, and breakable. Filling a village street becomes a tiny 10-line list of which bays snap together + colour/age seeds.
- **What it gives:** 12 completely distinct village houses in 10 minutes with guaranteed aligned floors, zero corner bugs, and reusable shelf parts!
- **What it costs:** Authoring 8–10 clean 3 m wide wall/roof bay modules once (reuse across every town/port game).
- **Try it in 1 hour:** Take the trial `house` wall, split it into 3 reusable 2.5 m modules (blank, window, door), snap 6 random combinations side-by-side with different tints/heights, and render a street row.

## 10. Hero Break Zones — "Bottom 3 Metres Fine, Top Coarse" (Siege & FPS Level Design)
- **The trick:** Players walk, drive trucks, and fire mostly within **0 to 4 metres of ground or deck level** (g). High upper storeys and steep roofs rarely get picked apart brick-by-brick. Automatically build the lower/reachable zone with real brick/plank scale, and scale piece size **2× to 3× larger** (macro-clusters with normal-mapped fine seams) above 4 m or on unseen rear walls!
- **What it gives:** Cuts piece counts by **40 to 60%** (g) on castles, houses, and tall towers — keeping huge structures comfortably inside `BREAKING.md`'s 2,000-piece sweep budget (m) with zero visible loss at ground level.
- **What it costs:** One height-threshold multiplier in the row builder (~10 lines of code).
- **Try it in 1 hour:** Build the trial `round stone tower` with 25 cm stones in the bottom 3 m and 50 cm 2×2 stone clusters above 3 m (same mortar texture) and check from ground eye-height whether anyone can spot the transition.

## 11. Stonemason's "10-Step Gravity Shake" at Cook Time (Organic Dry-Stone & Rubble)
- **The trick:** Procedural rough stone walls look stiff because every stone sits mathematically level. At **cook time** (offline, deterministic), spawn rough/tapered fieldstones with 3 mm wobble and step physics for just **10 frames** under gravity (takes <0.05 s (g)), then freeze their settled transforms into the static model!
- **What it gives:** Fieldstone walls, dry-stone fences, and rubble piles naturally settle, lean slightly against neighbours, and lock together with zero overlaps — looking genuinely hand-laid while costing **0 ms** at runtime!
- **What it costs:** Calling the existing headless physics step for 10 frames during cooking (~25 lines).
- **Try it in 1 hour:** Drop 60 slightly varied stone boxes in a walled chute for 10 physics steps, freeze, apply mortar behind them, and compare against a rigid grid wall.

## 12. Concept Artist's "3-Thumbnail AI Eye Test" (Animation & Art Direction)
- **The trick:** In `FROM-A-MODEL.md` and `one-code-many-things.jpg`, automated distance checks passed while planks zigzagged and walls looked like plastic dice. Concept artists catch bad models in 2 seconds using three stripped views. Have the cooker automatically output **3 small diagnostic images** for the reviewer agent on every build:
  1. **Pure black silhouette** (instantly exposes boxy cars, stiff roofs, or missing overhangs).
  2. **Grey clay + ambient occlusion** (instantly exposes flat plastic surfaces with no edge depth or mortar relief).
  3. **Piece-ID / Seam-bend heatmap** (instantly lights up jagged plank kinks and dice-noise).
- **What it gives:** AI reviewer agents catch visual flaws reliably *before* `@saaf1` ever has to look!
- **What it costs:** 3 cheap offscreen render modes in the existing headless shot tool (~40 lines (g)).
- **Try it in 1 hour:** Generate those 3 diagnostic views for the trial's `house` and `round stone tower` and ask a fresh agent (with no context) what looks wrong — see how fast it flags the open ridge notch and razor-sharp dice stones!

---

## My Best Three Picks (Highest Value for Smallest Cost)

If you only try **three** of these right now, pick these three:

1. **#2 — Model-Maker's Dark Wash & Dry-Brush** *(paired with #3 Quarry-Load Colouring)*
   - **Why:** Look at `one-code-many-things.jpg` — the structure is already impressive, and **100% of the "looks like a toy" problem is spotless razor edges + random dice colours**. Fixing wash, edge-highlight, and grouped batch shading upgrades **every single asset in every game** (recipes, free models, and image-to-3D alike) in under a day of work, with zero runtime cost.
2. **#1 — Carpenter's "Hide the Ugly Seam Under Trim"**
   - **Why:** `trial/REPORT.md` proved that seams (ridges, corners, edges) are where engineering time goes to die. Real builders solved this centuries ago with ridge caps, corner boards, fascia, and waterways. Copying real builders deletes hundreds of lines of brittle geometry code AND makes every house and ship look twice as detailed!
3. **#4 — Dual-Layer Shader Mask for Plaster Crusts** *(closely followed by #8 Swap-In Guts Pocket)*
   - **Why:** It delivers `@saaf1`'s newest wish (plaster over stone/wood flaking wider than the hole, hiding hidden stones until hit) with **zero** mesh-slicing code, zero extra physics pieces, and real triangle savings on intact buildings!
