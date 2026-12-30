# Review of `docs/specs/MAKING-THINGS.md`

*Number tags: **(m)** measured in the repo/trial, **(s)** from a cited source, **(g)** guess.*
*Read after committing `1-my-own-view.md`: `docs/specs/MAKING-THINGS.md` and `docs/research/making-things/trial/REPORT.md`.*

---

## 1. What is right (keep these)

- **"Everything starts as one lump. A piece must earn its place."** (§4) — The single best rule in the document. It stops agents from cutting car engines and distant barns into 500 pieces.
- **"No blueprint for a class until the second one is wanted."** (§7) — Kills wasted upfront architecture.
- **"The simple version comes first, always. Two honest tries, then go simpler or take the outside from elsewhere."** (§1) — Protects the 80/10 budget.
- **"Take it away in your mind: does it still stand?"** (§8) — Clear, plain test separating visual looks and fragile coats from load-bearing walls.
- **"Would anyone notice if it were wrong? If not, guess at once and don't search."** (§5) — Keeps research from turning into a PhD thesis on every farm gate.
- **Explicit example of a block and tackle** (§3) — Shows how to fake the unnoticeable part (rope rubbing over sheaves) while keeping what the player sees and feels (4:1 mechanical advantage, turning wheels).

---

## 2. What is wrong (fix these)

### 2.1 "No new system. It adds no code." (line 4) — False
The document claims it adds no code, then quietly introduces **three unbuilt code systems**:
1. A new `Coat` layer (§8) that hides stones until hit, pops off patches wider than the break, and tracks which patch sits on which stone.
2. Grouped natural variation (§8) with drawn rough edges over clean physics boxes and uneven piece strength.
3. The procedural row/surface recipe builder from `trial/REPORT.md` (~2,250–3,750 lines (g)).

Call those what they are: real engine/cooker features with their own small specs and budgets. Hiding code inside a "way of working" doc makes the real cost invisible.

### 2.2 Copper plates listed as "Pieces hung on the frame" (§8, line 89)
That directly contradicts `MODELS.md` line 128 (*"Plates become the outside of real planks, not pieces"*). The test ship alone has **610 copper plates** (m), and HMS Victory has thousands (g). Making 1 mm copper foil into separate physics pieces burns piece IDs and colliders for zero gameplay gain. Thin sheathing (copper, tar paper, wallpaper) belongs in **Look**, not **Pieces**.

### 2.3 "Thick moss" stuffed into the rigid `Coat` system (§8, line 88)
Plaster and ice are brittle shells that crack and flake off when hit. Moss is soft plant growth. Putting moss into the plaster-peeling geometry system wastes code. Keep moss purely in **Look** (world-space shader rule: damp + shaded + upward/crevice, plus optional cheap foliage cards on hero rocks).

### 2.4 Rule 3 of "earning a piece" (§4, line 43) breaks the whole rule
Line 43 says a part becomes its own piece if *"One sees it, walks in it or uses it by itself."*
Players *see* every roof tile, window pane bar, copper sheet, stair spindle, and decorative moulding. Taken literally, rule 3 turns a simple roof into 3,000 pieces even when nobody hits it.
**Fix:** Being seen earns drawn geometry or texture, **never** a physics piece. A part earns a physics piece ONLY if (1) it moves, or (2) it comes off/breaks noticeably by itself, or (3) a player walks/stands on a surface that changes when broken.

### 2.5 The 4-level ladder (§4) mixes two unrelated axes
The table stacks `0. Prop → 1. Comes apart → 2. Works → 3. Built like the real one` as one ladder.
Real things don't sit on one ladder:
- A **block and tackle** *works* (moving rope + sheaves) without breaking into 25 wooden pieces.
- A **castle wall** is *built like the real one* (1,000 stones) with **zero** moving parts.

Replace the ladder with **two independent switches**:
- **Break depth:** `None` (shell) / `Simple` (rough-cut lump or 5–40 parts) / `Full` (hundreds/thousands of structural pieces).
- **Moves:** `Still` / `Joints` (door, wheel, lid) / `Machine` (winch, crane, tackle).

### 2.6 The screening table (§1) misses "dull alone, seen 400 times" and "first hero look"
- Line 12 calls a barrel "Low" if far off, without explicitly multiplying **closeness × count**. One wooden crate or barrel reused 400 times across docks, ships, and streets is **high worth** and deserves one great reusable recipe.
- Line 18 says *"Worth a lot + Easy → Just make it, well"* without asking `@saaf1`. Look at `one-code-many-things.jpg`: a brick wall and stone tower are geometrically "easy", yet came out looking like spotless plastic LEGO. On the **first** hero asset of a new style, show a picture to `@saaf1` before building 20 more!

---

## 3. What is overbuilt — throw these away

1. **Throw away the 14-question table (§10).**
   Saying *"these are a menu, not a form"* does not work with AI agents. Give an agent a 14-row numbered table and it will dutifully fill out 14 sections for a wooden bench.
   - Delete **Question 9 ("Order: what was built first")** for normal work — `trial/REPORT.md` line 42 already proved that *real build order differs from recipe order* (a clinker boat is planked before its ribs).
   - Delete **Question 13 ("research on three or more")** — it directly contradicts §7 (*"no blueprint until the second one is wanted"*).
   - Replace all 14 rows with **5 short checks**: (1) What does the player do with it? (2) Shape, size & source (recipe / free / image-to-3D)? (3) What moves or breaks first? (4) Materials, craft & age (from shelf)? (5) Expected piece count & weight?
2. **Throw away storing variation inside every material file (§8, line 76).**
   Variation belongs mostly to **Craft (`machine`, `trade`, `rough`) + Age (`new`, `used`, `weathered`, `ruin`)**, not duplicated inside `oak.ron`, `pine.ron`, `spruce.ron`, `elm.ron`. One piece of oak can be a 0.5 mm cabinet joint or a 15 mm rough barn beam (g).
3. **Throw away the `Level 0/1/2/3` single ladder** (see §2.5 above) and replace it with the two plain switches (**Break depth** + **Moves**).

---

## 4. What is missing

1. **How mixed sources look like one game.** §2 allows mixing recipes, free models, and image-to-3D in one object or scene, but says **nothing** about visual matching. Without a mandatory rule — *strip foreign textures, re-dress everything in our shared `surface:*` library and world-weather shader* — scenes will look like a mismatched collage.
2. **Macro-pieces (chunking) for scale.** A real brick house has ~10,000–15,000 bricks (g); a slate roof has ~3,000 slates (g); `BREAKING.md`'s gravity sweep hits 1.3 ms at 2,000 pieces and 35 ms at 20,000 (m). The spec needs an explicit rule: **draw individual brick/tile seams in the surface, while grouping 2×2 bricks or 6–12 roof tiles into one physics piece** whenever real piece counts exceed the budget.
3. **How hidden skeletons inside solids survive `MODELS.md`'s overlap check.** §8 line 93 says *"mud on woven sticks, steel in concrete — the hidden part gets its own strength."* Today `MODELS.md` §3 refuses any two pieces overlapping by >10% (m). The spec must say how hidden bars/sticks work without triggering overlaps or wasting physics bodies when untouched (store as a lightweight hidden-bar rule on the block, spawned only when a chunk breaks away).
4. **Expected counts in §6 ("When is it enough?").** `trial/REPORT.md` line 173 found that a bug silently deleted **81 of 129 deck beams** (m) while every single geometric check passed! Only checking expected counts caught it. Add *"laid count matches expected count"* to §6.
5. **A cheap fake for bending metal (§10 line 126).** Simply saying *"trucks won't crumple until a later step"* leaves a glaring gap. Note the cheap 10% fake right there: on heavy impact, swap a creased normal/vertex-dented panel + pop off hood/bumper/doors/wheels + emit steam/sparks. Not BeamNG, yet 70% of the visual story for almost zero physics code.
6. **An automated check against the "dice look" and "plastic edge look".** In `one-code-many-things.jpg`, every stone tower and brick wall passed geometry checks while looking artificial. Add two visual review questions to §6: *"Do neighbouring pieces look like rolled dice instead of grouped batches/weather? Are edges too razor-sharp for the craft and age?"*
