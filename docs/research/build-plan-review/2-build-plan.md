# Part 2: The Whole Build Plan

*Claim tags: **(CHECKED: file §section)** verified in the repo on `claude/relaxed-mccarthy-flg182`, **(GUESS)** reasonable inference, **(TASTE)** design judgment. No invented speed or time numbers.*

---

## 7. Is the order right (`NEXT-ROUND.md`)? What should move up, move down, or go?

**Verdict:** The core Builder 1 spine (`JOINTS` → `BREAKING` on land → `BREAKING` on water) is solid, **but the back half of the table (Rows 5–7) is backwards and has two impossible same-row dependencies.** (CHECKED: `NEXT-ROUND.md` §The order; TASTE)

### Move UP
1. **`SOUND-AND-CONTROLS.md` Steps 3, 4, 5a (Sound in videos) → move from Row 7 up to Row 2 or 3 (Builder 3).**
   - Why: `@saaf1` judges work mainly from videos (`sound-and-controls-review/README.md` §Too much? Too little?, CHECKED). Steps 3, 4, and 5a touch **zero** core simulation files (`SOUND-AND-CONTROLS.md` §Rules #6, CHECKED). Moving them up means every falling wall, cart crash, and snapping mast clip sent to `@saaf1` from Row 3 onward has real sound! (TASTE)
2. **`COATS.md` Steps 1 and 2 (Craft, age, bumps, thin coats) → move from Row 7 up to Row 3 or 4 (Builder 2).**
   - Why: Right now `COATS.md` Steps 1–2 sit on Row 7 *at the exact same time* as Builder 1's `COATS.md` Step 3, which depends on them! (CHECKED: `NEXT-ROUND.md` §The order, `COATS.md` §Steps) Moving Steps 1–2 up right after `MODELS.md` Step 3 also fixes the vertex piece-ID vs. shade clash *before* Builder 2 cooks carts, sheds, and boats — so early pictures don't look like plastic dice. (CHECKED: `MODELS.md` §4, `COATS.md` §No two pieces alike; TASTE)
3. **`GAME-RULES.md` Steps 1–3 → move from Row 7 up to Row 4 or 5 (Builder 3).**
   - Why: It already passed its hard review (`GAME-RULES.md` line 3, CHECKED), touches only 40 lines in `eng-sim/src/players.rs` (CHECKED: `GAME-RULES.md` §1), and unblocks real playable tests (`SOUND-AND-CONTROLS.md` Steps 1–2 depend directly on `GAME-RULES.md` Steps 1–2, CHECKED: `SOUND-AND-CONTROLS.md` §1). (TASTE)

### Move DOWN
1. **`FROM-A-MODEL.md` Step D (steel tug + plane body via mould) and Step E (whole ship via mould) → move to spare time / end of list.**
   - Why: Proving the mould on a steel tug and plane body adds high geometry risk (`trial/REPORT.md` §5 had 5.6% open steel bilge seams and 615 big-ship clashes, CHECKED) for features that `MAKING-THINGS.md` §2 already narrowed away from. (TASTE)
2. **`WIND-AND-CLOTH.md` A6–A8 (rigging & masts under sail) and `PEOPLE.md` A7 (swimming) → move behind `GAME-RULES.md` and `SOUND-AND-CONTROLS.md`.**
   - Why: Sails bringing down a ship's rig and sailors swimming are ship-heavy polish compared to sound, rules, controls, and land breaking that *every* game needs (`NEXT-ROUND.md` §Why this order: *"What any game can use comes before what only a ship can"*, CHECKED). (TASTE)

### CUT / GO
- **Drop throwaway burning from `WIND-AND-CLOTH.md` A7** (`FIRE.md` Step A7 explicitly says it *"replaces the burning in Wind A7"*, CHECKED: `FIRE.md` §Part A). Keep cuts, shots, and rips only. (TASTE)
- **Drop `SOUND-AND-CONTROLS.md` Step 4's throwaway per-scenario sound material file** once `BREAKING.md` part a adds material files (`sound-and-controls-review/README.md` §Clashes explicitly calls it *"work for the bin"*, CHECKED). (CHECKED)
- **Drop `BATTLE-SPEED.md` Step 4 (multi-core single-ship water) from the main round** until the Mac actually tests whether simulation or drawing is the bottleneck (`BATTLE-SPEED.md` §In short admits drawing already takes 21–22 ms while simulation takes ~13 ms on its own thread, CHECKED). (TASTE)

---

## 8. Broken dependencies and builder collisions

1. **Row 6 hard dependency bug (`WIND-AND-CLOTH` A8 vs. A6):** Builder 1 Row 6 has *"Wind A7 and A8"* (`NEXT-ROUND.md` §The order, CHECKED), and `WIND-AND-CLOTH.md` §A8 states *"needs A5 to A7, Breaking part f"* (CHECKED). Yet Builder 3 is building *"Wind A6"* in the **same Row 6**! (CHECKED: `NEXT-ROUND.md` §The order) Builder 1 will stall or build against missing code.
2. **Row 7 hard dependency bug (`COATS` Step 3 vs. Steps 1–2):** Builder 1 Row 7 has *"Coats step 3"* while Builder 2 Row 7 has *"Coats steps 1 and 2"* (`NEXT-ROUND.md` §The order, CHECKED). Step 3 cannot start until Steps 1 and 2 land.
3. **Row 7 `eng-bevy` file pile-up:** All three builders land inside `crates/eng-bevy/` on Row 7 — Builder 1 (`COATS` Step 3), Builder 2 (`COATS` Steps 1–2), and Builder 3 (`SOUND-AND-CONTROLS` 5a, 1, 2, 5b touching `view.rs`, `capture.rs`, `lib.rs`, `Cargo.toml`, CHECKED: `SOUND-AND-CONTROLS.md` §1, §2, §5a, §5b). `SOUND-AND-CONTROLS.md` §Rules #6 warns *"one owner at a time"* for those exact files (CHECKED), yet Row 7 schedules all three builders into `eng-bevy` simultaneously.
4. **Hidden `eng-sim` "pen" traffic jam in Rows 3, 4, and 7:** Only one builder at a time may touch `sim.rs`, `lib.rs`, and `save.rs` in `eng-sim` (`HOW-WE-BUILD.md` §Who does what, CHECKED). Builder 1 holds the pen for **all of Rows 1–5** (`JOINTS` + `BREAKING` a–h + `BATTLE-SPEED` 2–4, CHECKED: `NEXT-ROUND.md` §The order). Meanwhile Builder 3 needs the pen in Row 3 (`PEOPLE` A1 footprints), Row 4 (`WIND` A1/A2/A5), and Row 7 (`GAME-RULES` Step 1 `players.rs`). (CHECKED: `NEXT-ROUND.md` §The order, `GAME-RULES.md` §1) Every handoff waits for Builder 1 to finish a PR and clear GitHub's ~34-minute CI checks (`HOW-WE-BUILD.md` §What slows us down, CHECKED).
5. **Builder 2 waits on Builder 1 at Row 4:** Builder 2's `MODELS.md` Step 7 includes *"the check 'too weak' with the sum from Breaking e"* (`NEXT-ROUND.md` §The order Row 4, CHECKED). Because Builder 1 has 5 PRs of `JOINTS` + 5 PRs of `BREAKING` a–e in Rows 1–3, Builder 2 is likely to reach Row 4 before `BREAKING` e is merged. (GUESS)
6. **GitHub Actions CI queue bottleneck:** GitHub runs about **20 jobs at once**, and one pull request runs **12 jobs** (`HOW-WE-BUILD.md` §Checks, CHECKED). With three builders allowed up to 2 open PRs each (`HOW-WE-BUILD.md` §How one part goes through, CHECKED), 6 open PRs demand 72 jobs — queuing every merge even when builders touch different files! (CHECKED: `HOW-WE-BUILD.md` §Checks)

---

## 9. Steps that can pass EVERY check and STILL produce something bad (plus better checks)

1. **`BREAKING.md` part e (Falling by weight — Rule 5.2):**
   - *How it passes while bad:* Passes all 20 synthetic wall/tower/balcony tests under 1.5 ms (`BREAKING.md` §What the two tests showed, CHECKED), yet real buildings either drop as overly tidy rectangular blocks or hang awkwardly because a corner or roof tie isn't in the 20 test cases. (GUESS)
   - *Better check:* Add three real-world "messy collapse" tests written by a second agent — a two-storey shed losing one corner, a window wall losing its lintel, and a roof losing its centre wall — and require a fresh agent reviewing the 3-angle film clip to confirm jagged mortar break lines and secondary break-up on landing. (TASTE)
2. **`MODELS.md` Step 7 & `FROM-A-MODEL.md` Step B/C (Open boat & house):**
   - *How it passes while bad:* `trial/REPORT.md` §5 proved this exact failure: **81 of 129 deck beams silently vanished** while 0 loose pieces, 0 big clashes, and 0% open skin all passed! (CHECKED: `trial/REPORT.md` §5)
   - *Better check:* Make **expected piece count per named group** (e.g., `ribs: 16..20`, `beams: 10..12`, `planks: 40..60`) a hard refusal check in `MODELS.md` §3, plus a cutaway picture showing the interior skeleton with the outer skin hidden. (CHECKED: `MAKING-THINGS.md` §6 already notes expected counts; `MODELS.md` §3 does not yet!)
3. **`COATS.md` Step 1 & Step 3 (Variation & Plaster):**
   - *How it passes while bad:* An agent can pass *"can't find the dice"* (`COATS.md` §Steps, CHECKED) by turning variation nearly to zero (making a dead flat beige wall!). And Step 3's floating plaster sheet can look great straight-on at 5 m while showing hollow 2 cm floating paper edges at every corner and window opening! (GUESS)
   - *Better check:* Require **two oblique 30° close-up shots at 2 m** — one across an **outside corner** and one across a **window opening** — plus a brightness-spread check that refuses walls with *too little* group variation as well as checkerboard dice. (TASTE)
4. **`PEOPLE.md` A1–A3 (Feet, pushes, limp):**
   - *How it passes while bad:* Foot slide stays under 1 cm and energy never grows (`PEOPLE.md` §A1, §A3, CHECKED), yet legs snap sharply during quick turns or limp bodies fold into twisted, self-penetrating pretzels because joint angles stay inside coarse cone limits while limbs pass through the torso. (GUESS)
   - *Better check:* Add a **self-overlap check** on limp limbs (arms/legs not buried inside the chest capsule) and film a 90° sudden turn + stair descent from waist height for the visual reviewer. (TASTE)
5. **`WIND-AND-CLOTH.md` A3–A4 (The net & drawn net):**
   - *How it passes while bad:* Passes static circular-arc depth (within 10%) and calm hanging-chain curve (within 3%) (`WIND-AND-CLOTH.md` §A3, CHECKED), yet vibrates like stiff rubber or pokes through a mast during a sudden gust. (GUESS)
   - *Better check:* Add a **sudden 90° gust step** to A3's test and fail if any point enters the pole cylinder or if vertex speed oscillates wildly after the gust settles. (GUESS)
6. **`SOUND-AND-CONTROLS.md` Step 5a (Sound in videos):**
   - *How it passes while bad:* Delay timing, left/right pan, and 20 dB wall occlusion all pass (`SOUND-AND-CONTROLS.md` §5a, CHECKED), yet real scenes have machine-gun repetitive footsteps, silent sliding debris, or wind noise drowning out a falling wall (`sound-and-controls-review/README.md` §How it will sound measured wind at -9.5 dB from 31 m/s up, CHECKED!).
   - *Better check:* Add an automated mix check (nearby falling wall must be louder than moderate wind; no identical sample repeated 3 times in a row) and enforce `@saaf1`'s ear check on the very first sound video before building 5b. (CHECKED: `SOUND-AND-CONTROLS.md` §Rules #7)

---

## 10. Three steps most likely to eat time without paying off — and when to stop

1. **`FROM-A-MODEL.md` Step D & E (Steel tug, plane body, and whole ship through the mould).**
   - *Why it eats time:* `trial/REPORT.md` §5 showed that 12 new objects demanded 7 new seam fixes and the big ship still hit **615 clashes (42 big)** at bow and stern (CHECKED: `trial/REPORT.md` §5). Trying to read arbitrary melted skins back into clean internal frames fights geometry nonstop.
   - *When to stop:* Keep **Step A (rough cut)** for statues and rocks, and do **one** mould proof (the open boat OR the shed). If bow/stern clashes stay above zero after **one** repair round, freeze curved ends as solid blocks (`FROM-A-MODEL.md` §When to stop, CHECKED) and skip Step D (tug & plane via mould) completely. (TASTE)
2. **`COATS.md` Step 3 Option 1 (A separate 2 cm floating plaster sheet with ragged holes cut in 3D).**
   - *Why it eats time:* `coats.py` only tested a flat 2D wall (`COATS.md` line 5, CHECKED). Wrapping a separate offset sheet cleanly around 3D corners, window recesses, door frames, curved towers, and falling broken slabs is a classic geometry sinkhole. (GUESS)
   - *When to stop:* Test Option 1 **once** on a **2-wall corner with a window hole**, filmed from 2 m at a 30° angle. If it leaks light at the corner, hangs into the window, or shows paper-thin edges around holes after **one** try, drop Option 1 immediately and switch to region-mesh swap + painted rim (`COATS.md` Option 2 / Part 1 §6). (TASTE)
3. **`BATTLE-SPEED.md` Step 4 (Multi-core water inside one ship) and Step 5 (Multi-core people in `oxijolt`).**
   - *Why it eats time:* `BATTLE-SPEED.md` §In short confirms simulation is **not** the framerate bottleneck today (drawing is 21–22 ms; simulation is ~13 ms on its own thread, CHECKED). Step 4 risks subtle parallel determinism bugs for a single flooded ship; Step 5 requires `unsafe` Rust and a 4th patch to `vendor/oxijolt` (`BATTLE-SPEED.md` §5, CHECKED).
   - *When to stop:* Finish **Steps 1–3** (stopwatch + cheap wins + overlapping independent work) and **stop there** until the Mac test actually shows simulation exceeding 16.7 ms after Breaking is added. (CHECKED: `BATTLE-SPEED.md` §When the Mac is back; TASTE)

---

## 11. What is missing that EVERY game will need?

Looking across `ENGINE-PLAN.md` §The whole engine and `NEXT-ROUND.md`, five basic engine doors are missing from the entire build round:

1. **A way to show `told` on screen (minimal UI / prompts / pause menu).** `GAME-RULES.md` §2 emits `told` (score, messages, "game over", "start again") and says *"Showing it comes later"* (`GAME-RULES.md` §2, §What waits, CHECKED). `ENGINE-PLAN.md` §The whole engine lists Menus as *"Nothing"* (CHECKED). No player can play a game with zero text, zero "Press E" prompt, and no save/restart menu. (TASTE)
2. **A general camera beyond first-person eyes.** `SOUND-AND-CONTROLS.md` Step 2 builds only first-person eyes; *"A camera behind the person, which must stop at walls"* waits (`SOUND-AND-CONTROLS.md` §2, §What waits, CHECKED). Siege, modern town with cars, and flying games all need third-person chase or overhead cameras. (TASTE)
3. **A general vehicle steering and drive door.** Ships already have `Helm`, `Push`, and `Sails` inside the engine (`ENGINE-PLAN.md` §What is missing, CHECKED), while `GAME-RULES.md` §What waits admits *"No order pushes a thing the way a wheel does, so a race works on foot only"* (CHECKED). Without a generic drive/steer input + `MACHINES.md`, cars and planes cannot be steered at all. (CHECKED)
4. **Simple glass breaking.** Every building and vehicle has windows; leaving glass out of `BREAKING.md` (`BREAKING.md` §Left out, CHECKED) leaves a hole in almost every non-ship game. (TASTE)
5. **Lasting / continuous sounds.** `SOUND-AND-CONTROLS.md` §What waits notes that *"engines, sails, water, wheels, things that slide or creak... All of those are silent until then"* (CHECKED). A moving truck, rolling cart, burning fire, or sailing ship with only impact bangs feels oddly mute. (TASTE)

---

## 12. Four other games walked through the plan — where does it still secretly assume a ship?

| Game | What works cleanly | Where the plan still secretly assumes a ship (or breaks) |
|---|---|---|
| **1. Castle siege** | Stone walls, mortar breaks, gravity-tipping slabs (`BREAKING` d–e), gates & drawbridges (`JOINTS`), plastered mossy walls (`COATS`), soldiers walking/limp (`PEOPLE`). (CHECKED) | • `BATTLE-SPEED.md` puts almost all optimization into **four flooded ships' loose water** (13.8 of 22.5 ms, CHECKED: `BATTLE-SPEED.md` §Where a step goes), not 2,000-piece land sieges.<br>• Big castle curtain walls easily exceed `BREAKING.md`'s 2,000-piece sweep limit (35 ms at 20,000, CHECKED: `BREAKING.md` §5.6), and stone arches/vaults have no outward-thrust check.<br>• Catapults & drawbridge winches need unapproved `MACHINES.md` (CHECKED: `MACHINES.md` §Is it general?).<br>• No overhead/tactical camera (`SOUND-AND-CONTROLS.md` §What waits, CHECKED). |
| **2. Modern town with cars** *(worst fit)* | `GAME-RULES` race/lap state, `COATS` car paint/rust/plasterboard, `MODELS` simple buildings, `PEOPLE` walking/pushed. (CHECKED) | • **Cannot drive a car!** Ships have `Helm`/`Push` in the engine (`ENGINE-PLAN.md` §What is missing, CHECKED), whereas cars have no steering order (`GAME-RULES.md` §What waits, CHECKED), wheels are capped at 47 rad/s (~51 km/h on 60 cm wheels, CHECKED: `JOINTS.md` §What it can't do), and `MACHINES.md` isn't approved.<br>• **No glass breaking** for windshields and shop windows (`BREAKING.md` §Left out, CHECKED).<br>• **No metal dents** (`MAKING-THINGS.md` §What the engine can't use yet, CHECKED).<br>• **Silent engines, wheels, and tyres** (`SOUND-AND-CONTROLS.md` §What waits, CHECKED). |
| **3. Hero on foot** | `PEOPLE` A1–A6 (feet on stairs, pushes, holding gates/rails/ropes, carrying), `GAME-RULES` levers/doors, `SOUND-AND-CONTROLS` first-person walk & wall-occluded sound, `COATS` mossy ruins. (CHECKED) | • Physics collision layer still named `Hull`, and `tools/cooker/src/ship.mjs` is the only mature hollow-interior/openings cooker pipeline (`ENGINE-PLAN.md` §What is missing, CHECKED).<br>• No third-person over-the-shoulder camera (`SOUND-AND-CONTROLS.md` §What waits, CHECKED) and no on-screen prompts (`GAME-RULES.md` §What waits, CHECKED).<br>• `PEOPLE.md` §What waits leaves out **people not walking through each other**, melee fighting, and vaulting — acceptable for ship deck crowds, glaring for a hero-on-foot game (CHECKED: `PEOPLE.md` §What waits; TASTE). |
| **4. Flying game** | `WIND-AND-CLOTH` A1–A2 (relative airspeed gives glider lift & drag, CHECKED!), `SOUND-AND-CONTROLS` Step 3 (moving-listener sound travel time, CHECKED!), `COATS` Step 4 (ice on wings, CHECKED!). | • **No flight controls or chase camera** — only walking first-person controls (`SOUND-AND-CONTROLS.md` §2, §What waits, CHECKED).<br>• **Wind roars at flight speed:** from 31 m/s up, wind audio hits -9.5 dB, drowning out everything else (`sound-and-controls-review/README.md` §How it will sound, CHECKED).<br>• **No large streaming world** (`ENGINE-PLAN.md` §The whole engine: Milestone 6, CHECKED) — a fast plane crosses a ship-battle arena in seconds. (GUESS) |

---

## 13. `MACHINES.md`, `EXPLOSIONS.md`, and `FIRE.md`: now, later, or never?

| Plan | Verdict | One clear reason |
|---|---|---|
| **`MACHINES.md`** | **BUILD NOW** *(approve and slot into Rows 4–6 after `JOINTS` 1–3)* | Already trial-proven to exact physics numbers at tiny cost (0.06 ms for 100 machines, CHECKED: `MACHINES.md` §What the trial says), and it is the **single missing link** for block & tackle, cranes, drawbridges, catapults, lifts, and car drives across all four games. (CHECKED: `MACHINES.md` §Is it general?; TASTE) |
| **`EXPLOSIONS.md`** | **BUILD LATER** *(next round, after `BREAKING` a–e and `PEOPLE` A2 are merged)* | Its payoff steps (X3 shoving people and X5 smashing walls) depend directly on `PEOPLE` A2 and `BREAKING` a–b (CHECKED: `EXPLOSIONS.md` §Steps), and direct hits + falling walls already carry this round without adding a second damage pipeline to debug simultaneously. (CHECKED; TASTE) |
| **`FIRE.md`** | **BUILD LATER** *(much later — only when a game specifically needs spreading fire)* | Real fire is slow (19 minutes for a pine door, 30–90 minutes for an oak beam, CHECKED: `FIRE.md` §Real fires are slow), believable flames and charred wood need `@saaf1`'s eye anyway (CHECKED: `FIRE.md` §Part B), and building a 7-step thermal system now pulls builder time away from sound, controls, rules, and breaking. (TASTE) |
