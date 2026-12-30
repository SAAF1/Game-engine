# Whole Build Plan Review — Three-Minute Summary

*Branch `docs/build-plan-review` (from `claude/relaxed-mccarthy-flg182`), 2026-12-30.*
*Claim tags across all files: **(CHECKED: file §section)** verified in the repo, **(GUESS)** inference, **(TASTE)** design judgment.*

---

## Verdict

**The engine architecture is genuinely strong, and the settled object-making scope is the right 80–90% size — but the build schedule (`NEXT-ROUND.md`) and older specs haven't caught up to it yet.** (TASTE)

Right now, three things will burn builder time if you launch this round as written:
1. **Unfixed contradictions between specs** (14 found in [3-contradictions.md](./3-contradictions.md)), including two **impossible same-row dependencies** in `NEXT-ROUND.md` and a **shader clash** where `MODELS.md` stores shuffled piece IDs in the exact shade slot `COATS.md` needs for grouped stone colour. (CHECKED: `MODELS.md` §4, `COATS.md` §No two pieces alike, `NEXT-ROUND.md` §The order)
2. **Stale heavy ambitions still sitting in the schedule:** `FROM-A-MODEL.md` still schedules rebuilding a steel tug and plane body out of melted skins, `COATS.md` Step 3 still tries a risky floating 3D plaster sheet, and `MAKING-THINGS.md` §8–§9 accidentally kept two unbuilt runtime ideas (expanding village houses from recipes on hit, and spawning hidden insides on hit) that I suggested earlier and now believe should be cut. (CHECKED: `FROM-A-MODEL.md` §Order, `COATS.md` §How a thick coat is drawn, `MAKING-THINGS.md` §8–§9; TASTE)
3. **What every game needs sits at the very bottom (Row 7) or is missing:** Sound in videos, game rules, and coats sit dead last on Row 7 behind ship rigging and steel-tug mould tests — and **no plan yet lets you steer a car or plane, shatter a window, or draw a single word of UI on screen.** (CHECKED: `NEXT-ROUND.md` §The order, `GAME-RULES.md` §What waits, `BREAKING.md` §Left out)

---

## The 5 Changes That Matter Most (In Order)

1. **Fix the broken schedule and move high-value land work UP in `NEXT-ROUND.md`.**
   - Fix the two same-row dependency bugs: `WIND` A6 must finish before `WIND` A8 (Row 6), and `COATS` Steps 1–2 must finish before `COATS` Step 3 (Row 7). (CHECKED: `NEXT-ROUND.md` §The order)
   - Move **`SOUND-AND-CONTROLS` Steps 3, 4, 5a (sound in videos)** up to Row 2–3 (touches zero simulation files, gives every breaking clip real sound!), **`COATS` Steps 1–2** up to Row 3–4 (so models stop looking like plastic dice right away), and **`GAME-RULES` Steps 1–3** up to Row 4–5. (CHECKED: `SOUND-AND-CONTROLS.md` §Rules #6; TASTE)
2. **Resolve the `MODELS.md` ↔ `COATS.md` shader clash and close the recipe-builder gap BEFORE Builder 2 starts.**
   - Don't hijack the per-vertex shade float for shuffled piece IDs (`MODELS.md` §4 vs. `COATS.md` §No two pieces alike, CHECKED) — give piece IDs a real attribute or group lookup table, and add **expected piece counts** as a hard refusal check in `MODELS.md` §3 (the trial silently lost 81 of 129 deck beams while every other check passed, CHECKED: `trial/REPORT.md` §5).
   - Add a tiny ~300-line row-on-surface preprocessor (Steps 1–3 of `trial/REPORT.md`) that writes `MODELS.md` `.build.json`, replacing both one-off scripts and the full 3,750-line builder. (TASTE)
3. **Replace the floating 3D plaster sheet (`COATS.md` Step 3 Option 1) with region-mesh swapping — and anchor wear to seams.**
   - A 2 cm floating sheet breaks on 3D corners, window recesses, and falling walls. Instead, let intact plastered regions draw as one smooth/bumpy face, and swap in exposed stones + a plaster-edge rim **only** when `MODELS.md` §4 already copies that broken region's mesh. (CHECKED: `MODELS.md` §4; GUESS)
   - Fix the 2-metre fakes visible in `one-coat-many-things.jpg`: anchor rust to rivets/seams, peeling paint to plank edges, and moss to mortar cracks; use world-space (triplanar) texture projection on foreign free/photo-to-3D models so stripped textures don't stretch. (CHECKED: `one-coat-many-things.jpg` Panels 2, 7, 8; TASTE)
4. **Approve `MACHINES.md` for this round; keep `EXPLOSIONS.md` and `FIRE.md` for later.**
   - `MACHINES.md` is small, trial-proven (0.06 ms for 100 machines, CHECKED: `MACHINES.md` §What the trial says), and unlocks pulleys, cranes, drawbridges, catapults, lifts, and car drives across all four games. `EXPLOSIONS` waits for `BREAKING` + `PEOPLE` A2; `FIRE` is slow in real time and can wait. (CHECKED; TASTE)
5. **Add the two tiny "every-game" glue pieces right after this round (don't hide them):**
   - **Minimal glass break** (hit above tiny threshold deletes pane + sparkle particles) and **minimal UI/camera/vehicle-steer door** (draw `GAME-RULES`'s `told` messages, add a behind-the-person/vehicle chase camera, and add a wheel/craft drive order so the "modern town with cars" test actually works!). (CHECKED: `GAME-RULES.md` §What waits, `SOUND-AND-CONTROLS.md` §What waits; TASTE)

---

## What I Would Cut Right Now

- **Cut `FROM-A-MODEL.md` Step D (steel tug & plane body via mould)** — keep Step A (rough cut for statues/rocks) and test the mould only on one boat/ship, freezing curved ends as solid blocks if they clash once. (TASTE)
- **Cut `MAKING-THINGS.md` §8–§9's two runtime promises** (*"recipe stays attached to untouched house shells"* and *"hidden insides made only when a hole opens"* — both came from my earlier review, and both add unbuilt runtime complexity). Pre-cook houses and coarse hidden rubble blocks using `MODELS.md` §4's existing hidden-interior culling. (CHECKED: `MAKING-THINGS.md` §8–§9, `MODELS.md` §4; TASTE)
- **Cut `BATTLE-SPEED.md` Step 4 & Step 5 from this round** — drawing (21–22 ms) is the current bottleneck, not simulation (~13 ms on its own thread, CHECKED: `BATTLE-SPEED.md` §In short). Run Steps 1–3, then wait for real Mac measurements. (TASTE)
- **Cut three pieces of duplicate throwaway work:** sail burning in `WIND-AND-CLOTH.md` A7 (replaced by `FIRE` A7), the temporary per-scenario sound material file in `SOUND-AND-CONTROLS.md` Step 4 (use `BREAKING`'s material file), and keeping `Foley`'s old footstep counter when `PEOPLE` A1 is already built earlier. (CHECKED: see [3-contradictions.md](./3-contradictions.md) #9, #10, #13)

---

## Read the Full Review

- [1-making-objects.md](./1-making-objects.md) — Part 1: scope, self-critique of my earlier review, 7-object agent walkthrough, visual consistency, Coats at 2 metres, and simpler alternatives.
- [2-build-plan.md](./2-build-plan.md) — Part 2: build order, collisions, check blind spots, top 3 time-sinks, missing basics, 4-game audit, and Machines/Explosions/Fire verdicts.
- [3-contradictions.md](./3-contradictions.md) — 14 quoted contradictions across the specs, each with a clean fix.
