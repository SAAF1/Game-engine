# Fast AI feedback loops (10 ms instead of seconds)

Notes from the post *"We made our AI's 3D feedback loop 40 times faster"* (read 2026-12-30; no public repo/source linked).

## Core idea
AI iterates fast on code because it can run a check and read the error in milliseconds. For 3D props, animations, combat tuning and effects, the bottleneck is almost never the AI's art skill — it is waiting seconds for a cold tool start and getting back a picture with no measurements.

## Six patterns worth taking
1. **Numbers first, picture second.** Return a few lines of text after every edit (dimensions, triangle count, which part changed, and structural problems like `PROBLEM sign: 1 of 4 shapes float`). Text is cheaper than images and catches floating parts, gaps and wrong sizes that vision models miss. Render fixed-angle turnaround shots only when judging how something looks.
2. **Keep the tool open and rebuild incrementally.** Cold-starting Blender (2–4 s) or a headless Bevy process dominates the loop. Keeping a persistent process alive, rebuilding only the changed part, and skipping unused outputs dropped one model edit from ~650 ms to 11–16 ms.
3. **Co-locate rules with the asset.** Put semantic invariants in the same text file as the asset (e.g. *"bucket fits down the well"*, *"door clears a 1.85 m person"*, *"brace touches both post and beam"*). Later edits can't silently break intent.
4. **Separate critic pass, and fix the instructions when an AI guesses wrong.** When two fresh agents both put roof braces on backwards because the help page omitted rotation sign conventions, fixing the doc + adding one worked example prevented future agents from repeating the error.
5. **Parametric sweep + contact sheet.** Let a fast tool generate 100–200 variants across a parameter range, discard the ones that fail rules, and present the best 9 in one image for a person to pick from.
6. **Headless micro-sim for behavior, animation and combat.** Run a short scenario hundreds of times without rendering (sub-millisecond per fight) and report numbers (hit rate, stuck rate, foot slide, joint limits, contact timing) before opening a viewer.
7. **Beauty + Clay pairs for visual debugging.** When a screenshot (`cargo xtask shot` / `compare`) looks wrong, render the exact same camera as a plain gray-clay pass beside the lit "Beauty" shot (idea noted from `symplect3d`). That immediately separates **geometry/silhouette/clipping bugs** from **lighting/material/shader bugs** instead of guessing between the two.

## Where it fits — and where it doesn't
- **Fits well:** modular props, structures, deck fittings, parametric blockouts (off-the-shelf MIT option already verified on Bevy 0.20.1: [Bob](../RESOURCES.md#bob-125-mb-mit-parametric-3d-engine-for-blockouts-and-props)); asset QA in [`tools/cooker`](../../tools/cooker/README.md); pose/motion checks in [`G5 Animation`](../specs/SPEC-M3-any-game.md#jobs) (see [Neko Animator](../RESOURCES.md#notes-by-gemini-skies-ground-people-checking-models-breaking)); and headless combat/AI/VFX-timing loops on `eng-sim` / `eng-physics` (which already have no Bevy dependency).
- **Doesn't fit:** faces, hands, hair, cloth, and weathered hero hulls (keep those in [`tools/characters`](../../tools/characters/README.md), Blender, or photo-scans). Checks catch what is broken, never what is charming or fun — a person still looks, plays and decides.
