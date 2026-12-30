# Contradictions Across the Build Plans

*Claim tags: **(CHECKED: file §section)** verified in the repo on `claude/relaxed-mccarthy-flg182`, **(GUESS)** reasonable inference, **(TASTE)** design judgment.*

Below are **14 real disagreements** across the current specs. Each quotes both sides and gives one clean fix.

---

## 1. Vertex piece ID vs. grouped stone colour (shader clash!)
- **`MODELS.md` §4 (`Kept apart, drawn as fast`):** *"Each corner already carries a random number for its plank, for its shade. We make it from the piece's number, shuffled so that it can be turned back: (number + ½) ÷ 65,536... No extra byte, no change to the shader."* (CHECKED: `MODELS.md` §4)
- **`COATS.md` §`No two pieces alike`:** *"Not dice for each piece, which looks like a toy (first picture)... Groups: stones of one load share a color. A repair is a patch of newer ones."* (CHECKED: `COATS.md` §No two pieces alike)
- **Why this breaks:** If the single shade slot holds a shuffled piece number so each piece can be identified back, then every stone still gets an unrelated random shade — the exact "dice" look `COATS.md` forbids. (CHECKED: `MODELS.md` §4, `COATS.md` §No two pieces alike)
- **Fix:** Stop reusing the shade slot for piece IDs. Store the piece ID in its own vertex attribute (or have the shader look up each piece's group colour from a tiny per-piece table using the piece ID). (GUESS)

## 2. Foreign model paint: keep it or throw it away?
- **`FROM-A-MODEL.md` §`The mould, step by step` (step 4):** *"Carry the look over. Each outside point takes the paint of the nearest old point... From the model: outside, openings, floors, masts, paint."* (CHECKED: `FROM-A-MODEL.md` §The mould, step by step)
- **`MAKING-THINGS.md` §2 (`Who makes the shape`):** *"One dress for all. Colors and pictures that come with a foreign model are thrown away, and it gets our own surfaces and coats. Otherwise it looks like three games in one."* (CHECKED: `MAKING-THINGS.md` §2)
- **`COATS.md` §`Does it need a picture of its own?`:** *"Never a painted picture for each object. That is what fills memory, and it makes copies look like copies. The exception is a real picture: a sign, a mural, a ship's name."* (CHECKED: `COATS.md` §Does it need a picture of its own?)
- **Fix:** Update `FROM-A-MODEL.md` step 4 so foreign models always drop their textures and receive shared engine surfaces and coats. Keep only plain paint-zone masks or real signs/murals on hero ships. (TASTE)

## 3. Farm cart piece count: 60 vs. 20
- **`MODELS.md` §`The steps` (Step 4):** *"4. A cart and a gate, about 60 and 20 pieces (d)"* (CHECKED: `MODELS.md` §The steps)
- **`MAKING-THINGS.md` §4 (`How far down to go`):** *"Simply | 2 to 40 | Statue, cart (about 20), truck"* and *"Never pieces: nuts, bolts, nails, pegs, wheel spokes, thin copper."* (CHECKED: `MAKING-THINGS.md` §4)
- **Fix:** Update `MODELS.md` Step 4 to say **about 20 pieces** for the cart (each spoked wheel is one piece for physics, with spokes drawn only). (CHECKED: `MAKING-THINGS.md` §4)

## 4. Two general ways vs. four jobs, and wood-to-steel as "only a new text"
- **`FROM-A-MODEL.md` §`The idea` & §`Order` (Step D):** *"The mould knows two general ways to build, and no kind of thing: A skin on a frame... Stacked."* And: *"A small steel tug, then a plane's body: only a new text, no changed code."* (CHECKED: `FROM-A-MODEL.md` §The idea, §Order)
- **`trial/REPORT.md` §1 (`Verdict`) & §7 (`The design I would stand behind`):** *"The claim 'two general ways cover most things' is half true. ... a skin on a frame and a stacked wall are the same job. ... Four more jobs are needed: sticks between points, one solid, putting finished things together, and surfaces made from other surfaces."* And: *"changing wood to steel is not enough. Sizes, spacing and joints change with it, so a steel boat is another recipe."* (CHECKED: `trial/REPORT.md` §1, §7)
- **Fix:** Retire the "two ways in the mould" phrasing in `FROM-A-MODEL.md`. Make the mould a thin reader that outputs the same curves/surfaces a recipe uses, and drop Step D (plane body via mould). (TASTE)

## 5. Real plans first vs. guess at once
- **`FROM-A-MODEL.md` §`How real things are made`:** *"Real plans come before guesses (`@saaf1`, 2026-12-30)."* (CHECKED: `FROM-A-MODEL.md` §How real things are made)
- **`MAKING-THINGS.md` §5 & §10:** *"Would anyone notice if it were wrong? If not, guess at once and don't search."* And: *"For things that break fully, look for the handbook of the people who made such things. For the rest, photos are enough."* (CHECKED: `MAKING-THINGS.md` §5, §10)
- **Fix:** Narrow `FROM-A-MODEL.md` so "real plans before guesses" applies only to things that break **fully**. (CHECKED: `MAKING-THINGS.md` §10)

## 6. Untouched houses as shells (runtime recipe) vs. pre-cooked pieces
- **`MAKING-THINGS.md` §9 (`Filling a place`):** *"Untouched houses are shells. Their recipe stays attached, and only the stretch that is hit is made of pieces. So every house in a street can break, and the street costs almost nothing. Not tried."* (CHECKED: `MAKING-THINGS.md` §9)
- **`MODELS.md` §`The idea` & §4 (`Kept apart, drawn as fast`):** Models are cooked ahead of time into a fixed piece list and a melted picture; resting pieces cost almost nothing in physics (`ENGINE-PLAN.md` §Not sure yet: 0.01 ms at rest). There is no runtime recipe builder anywhere in the engine or `NEXT-ROUND.md`. (CHECKED: `MODELS.md` §The idea, §4; `ENGINE-PLAN.md` §Not sure yet; `NEXT-ROUND.md` §The order)
- **Fix:** Delete "recipe stays attached" from `MAKING-THINGS.md` §9. Either pre-cook each house once (relying on `MODELS.md` resting cost + `COATS.md` hiding stones under plaster) or swap a pre-cooked shell model for a pre-cooked piece model on first hit using `COME-AND-GO`'s existing `Change` order. (GUESS)

## 7. Row 6 dependency collision: Wind A7–A8 vs. Wind A6
- **`WIND-AND-CLOTH.md` §A8 (`The rig comes down`):** *"A8. The rig comes down (needs A5 to A7, Breaking part f)"* (CHECKED: `WIND-AND-CLOTH.md` §A8)
- **`NEXT-ROUND.md` §`The order` (Row 6):** Builder 1 has *"Wind A7 and A8"* in Row 6 while Builder 3 has *"Wind A6: ropes and ties"* in the **same** Row 6. (CHECKED: `NEXT-ROUND.md` §The order)
- **Fix:** Move Wind A6 ahead of A8 (or have Builder 3 finish A6 before Builder 1 starts A8). (CHECKED: `WIND-AND-CLOTH.md` §A8, `NEXT-ROUND.md` §The order)

## 8. Row 7 dependency collision: Coats Step 3 vs. Coats Steps 1–2
- **`COATS.md` §`Steps`:** Step 1 (craft, age, bumps) and Step 2 (stains) come before Step 3 (thick coats that take their moss along). (CHECKED: `COATS.md` §Steps)
- **`NEXT-ROUND.md` §`The order` (Row 7):** Builder 1 has *"Coats step 3"* in Row 7 while Builder 2 has *"Coats steps 1 and 2"* in the **same** Row 7. (CHECKED: `NEXT-ROUND.md` §The order)
- **Fix:** Move `COATS.md` Steps 1 and 2 earlier (into Row 3 or 4 for Builder 2), so Step 3 in Row 7 actually has Steps 1 and 2 ready — and early breaking clips look good. (TASTE)

## 9. Throwaway sound material file vs. Breaking's material files
- **`SOUND-AND-CONTROLS.md` §4 (`Hearing moves into the engine`):** *"A text file gives the scenario's things their sound, and `Hearing::made_of(name, material)` does so for what comes later."* (CHECKED: `SOUND-AND-CONTROLS.md` §4)
- **`ENGINE-PLAN.md` §3 & `sound-and-controls-review/README.md` §`Clashes`:** `ENGINE-PLAN.md` §3 says *"A text file for each material: ... how it sounds."* The sound review explicitly warned: *"By the time this is built, material files exist (it comes after breaking). Then step 4's own material text file is work for the bin. Ask that plan for a sound name per material."* (CHECKED: `ENGINE-PLAN.md` §3, `sound-and-controls-review/README.md` §Clashes)
- **Fix:** Add a `sound` field to `BREAKING.md` part a's material file, and read it directly in `SOUND-AND-CONTROLS.md` Step 4 instead of building a second file format. (CHECKED: `sound-and-controls-review/README.md` §Clashes)

## 10. Footstep counter built twice: People A1 vs. Sound Step 4
- **`NEXT-ROUND.md` §`The order`:** Builder 3 builds `PEOPLE.md` A1 (which adds the simulation's step counter and footprints) in **Row 3**, and `SOUND-AND-CONTROLS.md` Step 4 in **Row 7**. (CHECKED: `NEXT-ROUND.md` §The order; `PEOPLE.md` §A1)
- **`SOUND-AND-CONTROLS.md` §4 (`Hearing moves into the engine`):** *"Footsteps keep `Foley`'s counter here. Moving to the one that makes footprints (People) changes the sound, so it is a pull request of its own."* (CHECKED: `SOUND-AND-CONTROLS.md` §4)
- **Fix:** If Sound Step 4 stays after People A1, wire `Hearing` straight to People A1's step counter once. If Sound Step 4 moves *before* People A1 (my recommendation in Part 2), keep the current sentence as written. (CHECKED: `SOUND-AND-CONTROLS.md` §4, `NEXT-ROUND.md` §The order)

## 11. Grazing hits & chips: needed by Coats, banned by Next Round
- **`COATS.md` §`How a thick coat is drawn`:** *"A graze that breaks no stone needs one more small note: where and how large. A loose stone loses its coat and keeps a stain of its color."* (CHECKED: `COATS.md` §How a thick coat is drawn)
- **`NEXT-ROUND.md` §`The order` (line 30):** *"Not in it: chips and marks..."* (CHECKED: `NEXT-ROUND.md` §The order)
- **Fix:** Either add the small graze note to `BREAKING.md`'s scar record (which already allows up to 4 scars per piece, CHECKED: `BREAKING.md` §2) or drop non-breaking grazes from `COATS.md` Step 3 until chips and marks are built. (GUESS)

## 12. Who owns exploding cargo: Fire vs. Explosions?
- **`FIRE.md` §`Rules` (#8):** *"Exploding cargo is the game's business."* (CHECKED: `FIRE.md` §Rules)
- **`EXPLOSIONS.md` §`Rules` (#6) & §`One system for one thing`:** *"A charge is data on an object: energy, size, which pressure, blow or heat sets it off... Fire's fact 'caught' can set off a charge."* (CHECKED: `EXPLOSIONS.md` §Rules, §One system for one thing)
- **Fix:** Let `EXPLOSIONS.md` own charges if approved, and update `FIRE.md` Rule 8 to say *"Fire emits 'caught'; Explosions or a game's rules decide what bursts."* (CHECKED: `FIRE.md` §Rules, `EXPLOSIONS.md` §Rules)

## 13. Burning sails built twice: Wind A7 vs. Fire A7
- **`WIND-AND-CLOTH.md` §`Rules` (#6) & §A7:** *"Fire is one plain heat input; it climbs, slower when wet... fire takes the set time."* (CHECKED: `WIND-AND-CLOTH.md` §Rules, §A7)
- **`FIRE.md` §`Part A` (Step A7):** *"A7. Cloth and ropes. Needs Wind A2, A6; replaces the burning in Wind A7."* (CHECKED: `FIRE.md` §Part A)
- **Fix:** Remove the throwaway burning code from `WIND-AND-CLOTH.md` A7 (keep cuts, shots, and rips only), so nobody builds sail burning twice. (TASTE)

## 14. Driving cars: required engine test vs. nobody builds steering
- **`ENGINE-PLAN.md` §`The test for "engine or game?"`:** *"Road: cars and trucks in a town. Wheels, crashes, trailers, glass and steel."* (CHECKED: `ENGINE-PLAN.md` §The test for "engine or game?")
- **`GAME-RULES.md` §`What waits`:** *"Cars and other things that a player steers. No order pushes a thing the way a wheel does, so a race works on foot only. That belongs to the engine, not to rules."* (CHECKED: `GAME-RULES.md` §What waits)
- **`JOINTS.md` §`What it can't do` & `MACHINES.md` §`What needs the owner's yes`:** Wheels stop at 47 rad/s (~51 km/h on a 60 cm wheel); *"We do without, until a driving game comes."* (CHECKED: `JOINTS.md` §What it can't do, `MACHINES.md` §What needs the owner's yes)
- **`SOUND-AND-CONTROLS.md` §`What waits`:** *"Steering a car or a ship instead of a person."* (CHECKED: `SOUND-AND-CONTROLS.md` §What waits)
- **Fix:** Be honest in `ENGINE-PLAN.md`: either put a small `Steer/Drive` vehicle-control plan on the roadmap (using `MACHINES.md` + `JOINTS.md` hinges), or admit that the current round supports only walking people and ships, not drivable cars or planes. (CHECKED: `GAME-RULES.md` §What waits, `SOUND-AND-CONTROLS.md` §What waits)

---

### Minor Stale Notes Worth Cleaning Up
- **`ENGINE-PLAN.md` §4 & §`Not sure yet`:** Still says *"First, by parts... Later, if wanted: cuts of any depth"* (superseded by `BREAKING.md` §3, which snaps sticks anywhere right away) and *"a moving body with a joint can't change shape"* (already solved in `JOINTS.md` §3). (CHECKED: `ENGINE-PLAN.md` §4, §Not sure yet; `BREAKING.md` §3; `JOINTS.md` §3)
- **`MAKING-THINGS.md` §10 vs. `NEXT-ROUND.md`:** `NEXT-ROUND.md` has no slot for the recipe builder estimated at 2,250–3,750 lines in `trial/REPORT.md` §7, nor for `MAKING-THINGS.md` §8's hidden insides. (CHECKED: `NEXT-ROUND.md` §The order, `trial/REPORT.md` §7, `MAKING-THINGS.md` §8)
