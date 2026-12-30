# Fresh-Eyes Review: How Should an AI Make Things?

*Branch `docs/making-things-review`, started from `claude/relaxed-mccarthy-flg182`, 2026-12-30.*
*Number tags: **(m)** measured in the repo/trial, **(s)** from a cited source, **(g)** guess.*

---

## My Recommendation

**Stop treating "making things look real" and "making things break apart" as one job.**

Your own trial (`one-code-many-things.jpg`) proved that one small recipe tool can already lay real planks, ribs, bricks, and trusses. Yet everything in that picture still looks like clean plastic toys — and trying to make recipes sculpt statues, curved truck cabs, and intricate bows will turn this into a gigantic project.

Instead, run a **film-set pipeline**:

1. **Start from the player, not from a shipyard.** Everything begins as **one solid lump**. A part earns its own physics piece **only** if it moves (wheel, door, pulley) or breaks off noticeably on its own (wall stone, hull plank, bumper). Being *seen* earns paint or shape, never a physics piece.
2. **Use three shape sources, dressed in ONE material library.**
   - **Our recipes** for straight, round, repeated things that must break along real seams (walls, timber houses, ship hulls, bridges, carts, pulleys).
   - **Finished free CC0 models** for curved or common shapes (trucks, tools, furniture, rocks).
   - **Image-to-3D** for unique sculpted one-offs (a statue, a figurehead).
   - **The glue:** Strip foreign textures off free models and image-to-3D meshes and dress *everything* in the engine's own `surface:*` library and world-weather shader, so all three look like one game.
3. **Cover every surface layer with just three ideas (not seven):**
   - **Coat** (shader only, 0 pieces): paint, limewash, tar, rust, grime, **moss**, and **copper sheathing**.
   - **Crust** (peelable fragile shell, carries no weight): plaster, render, ice. Hide the stones behind plaster until a hit knocks a ragged patch off via a cheap shader mask.
   - **Real Part** (carries weight): bricks, planks, solid clay/concrete bays — with hidden rebar, rubble, or wattle sticks spawned **only inside a broken hole** ("guts pocket").
4. **Drive variation with two dials, not spreadsheets:** `craft` (`machine`, `trade`, `rough`) and `age` (`new`, `used`, `weathered`, `ruin`), applied in **groups** (quarry bands, repair patches, rain/mud gradients) — never independent per-brick dice rolls.

---

## The Three Things I Would Change First

1. **Trim `MAKING-THINGS.md` right now.**
   - Throw away the **14-question table** (replace with 5 plain checks) and the rigid **0/1/2/3 ladder** (split **Break depth** from **Moves**, because a castle wall has 900 pieces and 0 moving parts while a pulley has 4 pieces and moves).
   - Fix **three real contradictions**: (a) stop calling `Coat` and variation "no code" — give them small explicit specs; (b) keep copper sheathing and moss in **Coat** (shader), never physics pieces or rigid plaster; (c) fix rule 3 so "seen by itself" never creates thousands of roof-tile physics pieces.
   - Add **expected piece counts** to §6 (the trial silently lost 81 of 129 deck beams (m) while every other check passed).
2. **Kill the plastic LEGO look before building more shapes.**
   - Add **dark wash in cracks + dry-brush on outer edges** and **quarry-band + repair-patch colouring** (1 day of cooker/shader work (g)). That upgrades every wall, boat, house, and statue in the engine at once, at zero runtime cost.
3. **Copy real carpenters on seams, and simplify small things.**
   - Put **ridge caps, corner boards, and waterways** over ugly seams instead of writing 400 lines (g) of 3D miter-cut math.
   - Keep simple props light: a **farm cart** drops from ~60 pieces (m) to **16–22 pieces** (g) by making each spoked wheel 1 physics piece; a **car engine** stays **1 heavy block** unless the game is about fixing engines; a **village street of 12 houses** stays cheap outer shells until a house is actually hit.

---

## The Biggest Risk

**Silent scope creep into building a universal CAD + destruction simulator — OR shipping a mixed-source world that looks like a mismatched collage.**

Specifically:
- **Engineering creep:** In the trial, 12 objects forced 7 new seam fixes (m), and bow/stern curves still produced 615 clashes on the big ship (m). If agents keep chasing perfect edge-case geometry instead of capping seams with trim or falling back to simple blocks/free models after two tries, you will spend months on the last 10%.
- **Visual mismatch:** Mixing recipe buildings, free CC0 trucks, and image-to-3D statues without forcing them through one shared surface/weather pass — and without a cheap 10% dent fake on crashing vehicles — will immediately break immersion for a designer's eye.

---

## Files in This Review

1. [1-my-own-view.md](./1-my-own-view.md) — Written and committed **blind**, before reading `MAKING-THINGS.md` (untouched afterwards).
2. [2-your-answer-reviewed.md](./2-your-answer-reviewed.md) — Blunt review of `MAKING-THINGS.md`: what to keep, fix, throw away, and add.
3. [3-nine-things.md](./3-nine-things.md) — Both answers tested on all nine items from `BRIEF.md` part 8 (including cutting the farm cart from 60 pieces to 16–22).
4. [4-wild-ideas.md](./4-wild-ideas.md) — 12 practical tricks from film sets, theatre, model makers, masons, LEGO, and games — each testable in 1 hour — plus my top 3 picks.
