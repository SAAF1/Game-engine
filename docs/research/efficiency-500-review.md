# Review of the "500 efficiency ideas" proposal (PR #155)

**A first pass, not the last word:** all 500 index rows were read, but only about 35 full entries. E251, E228 and the first item of section 4 have been built since, and `cloud_shade` already kept its last answer. The answer to the author is a comment on the PR.

Checked by reading only, against the work tree (19f80822), Bevy 0.20.1's source and the Mac logs up to job 101. Nothing was built, run or rendered.
the work tree had uncommitted changes by someone else while I read (fog, smoke, rooms). Line numbers are those of the files as they lay there; job 101 measured 19f80822 or older, without them.
**Every gain below is my guess unless it says "measured".** Paths are inside `crates/eng-bevy/src/` unless they start with a crate name. "Card" is the graphics card's time, "frame" the whole picture's.

## 1. In short

- Don't merge it. Fold the ten lines of section 4 into `docs/SPEED-IDEAS.md`.
- Its code reading is often right. Its millisecond numbers are not usable.
- Two of our own job 101 numbers mislead, and both concern the largest costs. Fix the test before building for room light (section 2).
- **The shortlist alone does not reach 60 below deck.** With room light, beams, fog, cloud shadows, lamps and rain all off, below deck still takes 17.5 ms card / 17.1 frame, and the deck at night 18.2 / 18.2 (measured, job 101). That is already over 16.7. The plain picture needs to get cheaper too: about 9.5–10.5 ms in the main pass and about 3 in the end steps.

## 2. Two measurements that mislead

**"Without light for rooms" below deck (16.8/16.0) switches off more than room light.**
- `bench/extra.rs:521` sets `IndoorLight::Off`. The eye then no longer opens up indoors, and the dust goes to 0 (`indoors/mod.rs`, `open_eyes`).
- With the eye at its daylight setting, `lamps.rs` `only_what_shows` hides every lamp whose light on a wall is below `FAINTEST` (0.005). By my arithmetic the 90 and 300 lumen lamps give 0.0006 and 0.002, so they all go.
- The times agree: the main pass is 9.79 ms without rooms and 9.54 without everything. Taken singly, rooms, lamps and beams save 14.2 + 7.1 + 5.0 = 26 ms, of only 14.5 there are.
- Room light alone is therefore probably **2–5 ms** below deck. The clean number is the deck at night, where lamps stay on: **4.99 card / 4.87 frame** (measured).
- Not explained: the shadow column stayed at 4.48 ms, as if the lamps' maps were still drawn. One look at a log or picture of that line settles it.

**"Without shadows" (16.1/16.4 below, 22.9/6.1 on deck) is inflated.** The scene gets heavier after about 75 s, and the last "everything" line of each round has a broadside with 39,000 loose pieces in it (53.9 and 61.2 ms). Against the line just before it, shadows cost about **10.6 ms card below and 10.5 on deck**. "Without rain" being *slower* by 5.5 ms is the same drift.

**Fix (test code only, about 20 lines):** a switch that turns room light off but keeps the eye, dust and lamps as they are; and the test should stop before the broadside or repeat the same seconds.

## 3. Real bugs, quick to fix

| What | Where | Size | Worth |
|---|---|---|---|
| **Overcast keeps detail levels alive for shadow maps that don't exist** (E251, true). It asks for each sun's `CascadeShadowConfig` but never whether its shadows are on | `models.rs:411` and the fold over `suns` in `choose_levels`; the light is made without maps in `cinema/mod.rs` (`shadow_maps_enabled: ... !(above && ...)`) | ~5 lines and a test | The huge battle is overcast. Guess 0.5–2 ms of the processor there. Read the flag each picture: below deck the maps come back on |
| **Dust looks on behind the wall** (E228, true). Once past the wall it says `continue`, so all 36 cells are hashed for every pixel | `cinema/beams.wesl:193-208` | 1–3 lines. Leave one cell spare, because specks wander inside their cell | Guess 0.3–1 ms below deck. Same picture |
| **`Foley::listen` compares everybody with everybody** (E458, true): `people.contains(id)` and `people[..i].contains(person)` | `crates/eng-audio/src/foley.rs:124-127` | ~5 lines | Nothing today: the only caller I found is `sandboxes/land/src/lib.rs:63`, so not the battle benchmark. Fix before crowds make sounds |
| **`Low` draws more pixels than `Medium`** (E351, true): 100% against 44% | `cinema/mod.rs:535`, `fewer = smoothing == Frames && ...`; `Low` has `smoothing: Edges` in `assets/looks/sea.look.ron` | Not one line: the enlarging step belongs to `Frames` | Nothing for this goal (best quality on M1 Pro). `Low` also leaves out beams and lamp shadows, so whether it is slower overall is unknown |

**"Bugs" in its top list that are not worth a fix:**
- **E201** (flashes' spare number): was true, already fixed in 8cb6b330 (`smoke/flashes.rs`, `extend(f.spare)`).
- **E252** (Macs get BC7, not ASTC): true but harmless. M1 reads BC7, and both are one byte per pixel.
- **E451** (the simulation only runs ahead for playback): true, and on purpose. `ahead.rs` says a steered game can't use it. A later task, not a bug.
- **E052** (85% empty rows in the room light's 3D picture): true (`crates/eng-light/src/lit.rs`, `packed()`), but it is memory, not more reads.

## 4. Build these, in this order

**1. Ask for a lamp's shadow only where its light can arrive.** *(near E078, which covers only the sea)*
- Bevy asks for the shadow of every lamp in the cell before it checks distance or facing (`pbr_functions.wesl:478-481`), and ours has no early way out either (`cinema/shadows.wesl:21-72`). With `Temporal` that is 8 reads of the cube per lamp and pixel.
- Return early if the place is beyond the lamp's reach or the surface clearly faces away. Then try 4 reads instead of 8, since pictures are added up anyway.
- Attacks: lamps' 7.1 ms in the main pass below deck. Guess: **1–3 ms** card. Size: ~10 lines, 1 file.
- Risk: low. Leave a margin for bumpy surfaces, and check sails and skin, which let light through. 4 reads may look grainy on moving men.
- Mac test: below and deck, before/after, shader only.

**2. Draw the lamps' shadow maps less.** *(E079 stage 2; E092 is the large version)*
- `lamps/turns.rs` draws a whole cube, six sides, for one lamp in two of three pictures, even if nothing moved. `PointLightShadowMap` is never set, so each side is 1024² (Bevy's default), not the 512² the proposal assumes.
- Steps: (a) 512 instead of 1024; (b) redraw only if something near the lamp moved, else rarely; (c) leave out what is in other closed rooms.
- Attacks: the 4.3 ms of card time that shadow drawing falls by without lamps, on deck and below, and part of the render thread's work. Guess: **1.5–3 ms** card. Size: (a) 1 line; (b)+(c) 100–200 lines in 2–3 files.
- Risk: softer edges from (a); from (b), a shadow that stays put when someone walks by.
- Mac test first: 1024, 512 and 256. If they take the same time, pixels are not the problem, so skip (a).

**3. Work out the shade of clouds once per pixel.** *(part of E107)*
- `cloud_shade` is worked out again for the same place by the sun's shadow and by `under_clouds` in `indoors/volume.wesl`. The sea asks for the sun's shadow at four places in its shader (`water/water.wesl:2133, 2669, 2684, 3165`), two of them with identical arguments.
- Remember the last answer, as `spot_at` in `volume.wesl` already does.
- Attacks: cloud shadows 1.4–2.0 and some of the sea's 5.2. Guess: **0.3–1 ms**. Size: ~15 lines, 1–2 files. Risk: none, same picture.
- Mac test: storm outside, and deck.

**4. Dust as small drawn specks instead of a search in every pixel.** *(E222)*
- Only if beams still cost over 2 ms after the fix in section 3. About 6,000 places near the eye, drawn as tiny triangles.
- Attacks: beams and dust, 6.2/5.7 below. How much of that is dust is not measured. Guess: **0.5–2 ms**. Size: ~200 lines, 2–3 files. Risk: low; compare a short film.
- Mac test first: beams on, dust 0.

**5. Room light: ask less often.** *(E004, E056)* After the test fix.
- (a) The fog box asks for rooms twice per cell, for up and for down (`cinema/box_fill.wesl:53`); the place is looked up again each time. **Watch out:** the uncommitted fog change there adds `openness()`, five more questions about the open per cell with fog, 3 reads or more each, and behind walls sometimes twice. Measure the fog line again after it.
- (b) In `volume.wesl`, the second `from_sides` and the depth search `taken_close_by` (6 steps, not the claimed 18) run for every pixel indoors. Try each without.
- (c) Skip `under_clouds`' extra sky reads where the sun doesn't reach.
- Attacks: 4.99/4.87 on deck, of which ~1 ms is in the column that holds the fog box. Guess: **1–2 ms**. Size: 30–80 lines, 2 files.
- Risk: medium. These steps are what keeps light from leaking at walls. Check a closed room, a doorway and a hatch.
- Mac test: swap the shader with `ENG_SHADERS`, one part off at a time, no new build.

**6. Write down what the battle's simulation spends its time on.** *(not in the proposal; `docs/LATER.md` already asks for it)*
- Per step: men, hulls, loose water, Jolt, how many men are awake. Everything for the huge battle depends on it. ~40 lines, no risk.

**7. Cheaper footing for men who walk.** *(E402, true)*
- Each walking man makes a new Jolt capsule and collects every hit, each step (`crates/eng-physics/src/character.rs:558` and `touchdown`, 787-813). Keep the shapes, and skip the check when he plainly stands.
- Guess: 10–20% of the men's time. Size: ~60 lines, 1–2 files. Risk: feet on stairs and crests. Keeping the shapes changes nothing; skipping the check needs tests.
- Mac test: the battle with 6's log.

**8. Walking men on several cores.** *(E406, needs E416)* Only if 6 says men lead.
- True: they go one after another (`crates/eng-physics/src/world.rs:437-448`). Our notes measured about 0.02 ms each and already name this as the next step.
- Guess: the men's part 2–3 times faster, the largest gain for the huge battle. Size: 300+ lines and a change to our copy of `oxijolt`, so ask first (ADR-012). Risk to the look: none. Risk to repeatable runs: real.

**9. Release build settings.** *(E455, true: `Cargo.toml` has only `[profile.dev]`)*
- `lto = "thin"`, `codegen-units = 1`, perhaps another allocator. 3 lines. Guess: 2–8% of processor time, nothing for the card. Longer builds; check that saved runs still end the same.
- Mac test: huge battle, two builds.

**10. Loose water beside Jolt instead of after it.** *(E405, true: `crates/eng-sim/src/sim.rs:878-880`)*
- Guess: 1–2 ms a step with several flooded ships, if 6 shows that much. Size: ~80 lines. Risk: water one step late, and all recorded runs change once.

**My sum for the card below deck: 4–10 ms of 37.5.** So roughly 28–34 ms, not 16.7. Overlaps are likely.

## 5. Tempting, but refuse

- **E355, MetalFX:** known (idea 1 in `SPEED-IDEAS.md`). Our own enlarging exists. Needs a private way into Metal.
- **E092, E068, new lamp-shadow systems:** large. Try 1 and 2 first.
- **E151, loose water at a third of the size:** built; job 101 measured 0.56/0.39 ms.
- **E077, less in the sun's shadow maps:** built (`LessInShadows`); measured, saves nothing.
- **E071, sun's shadow maps in turns:** measured, next to nothing.
- **E054, corners at half size:** already idea 5 in our list. Corners cost 1.0 card / -0.1 frame on deck. Later, for below deck.
- **E365/E368, end steps in one:** tried in jobs 17 and 22, dropped.
- **E404, one wave sum per column:** true (`crates/eng-ocean/src/buoyancy.rs:30-43` asks three times), but hulls already run side by side, so the step gains only a part. Wait for 6.
- **E103, the sea's own light formula:** changes the look of the sea for a guessed 1 ms. Do 3 first.
- **E353/E354, depth without normals or motion:** the sea, corners and enlarging all read them. A rebuild.
- **E468, threads kept alive:** true, 0.2–0.45 ms by its own claim. Take it along with 8.
- **E096/E097, new live bounce light:** rays each picture are already refused in `LIGHT-PLAN.md`.
- **E297, visibility buffer; E047, neural clouds; E449, Koopman:** research projects.
- **E385–E387, E206 and similar, detail taken away when nobody should notice:** against "best quality".
- **E481–E500, small sound savings:** hundredths of a millisecond.

## 6. What it misses

- **The faulty room-light test** and the shadow drift. It builds on job 97 (0.94–0.98 ms), which is one small dark room. On our ship it is five times that.
- **Lamps' shadows asked for on solid surfaces out of reach or facing away** (item 1). It noticed this for the sea only.
- **Lamp maps are 1024², not 512².**
- **Why does room light cost about ten times more per pixel on the ship** than in job 97's room (0.95 ms for 3.7 M pixels, 4.4 ms for 1.6 M)? Not known. Possible: the ship's 3D picture is about 33 MB (100×88×464, 8 bytes each) and misses the card's cache; code added since; the large shader running out of fast memory. A cheap test: the same view with a coarser grid. If size is the reason, E052 and E084 become worth a second look.
- **The plain picture costs more than 16.7 ms by itself** (section 1). Test a smaller share of pixels, e.g. 0.6 a side instead of 0.667 (19% fewer), and compare pictures before giving up more features. That is a decision about looks, for `@saaf1`.

## 7. Verdict on the document

- **Numbers: unreliable.** It labels its own figures: 761 `[G]` guesses, 534 `[P]` and 439 `[M]` measured, by a count of the tags. Where I looked, `[M]` marked the *cost today*, while the saving was a guess. Nearly every row claims 0.2–2 ms; added up they exceed the whole picture many times over. "100% machine-verified" on its first page refers to its counting.
- **Code reading: good.** Of the claims I opened, most were true at its commit. They are often small, on a thread that isn't the slow one, or already done.
- **Padding: heavy.** 290,000 words and exactly 50 ideas for each of 10 areas. Several entries are rivals for the same cost: five for smoke shading itself, five for smoothing loose water, six for fog cells, four for cloud maps. Others say "0 ms today".
- **Against our decisions:** it marks 17 itself. More clash in spirit: changed Bevy/wgpu, private Metal, live bounce light, taking detail away.
- **Merge? No.** It would be a second source of truth beside `SPEED-IDEAS.md`, already out of date, and every later agent would pay to read it. Put section 4 and the refusals into `SPEED-IDEAS.md`, close the PR and link it from there.

## 8. Not checked

- No gain was measured. All sizes in lines are estimates.
- I read all 500 index rows, the top 50 list and about 25 full entries, not the other full entries. The README was skimmed, and of the graveyard and ADR-challenge files only the start and headings. The list of alternatives was not read.
- Opened in our code: about 25 claims. **Not** checked: smoke (E202, E203), rain (E001), the sea's grid (E101, E108), crowds as stored poses (E301, E302), `wet.rs` uploads beyond seeing that the buffer is replaced when it changes (E181, E452), start-up and memory ideas.
- The hidden-lamps finding is arithmetic plus matching times, not a picture.
- Whether wgpu/Metal handles the early way out in item 1 as cheaply as hoped is unknown until the Mac runs it.
