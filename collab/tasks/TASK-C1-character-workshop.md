# C1: Character workshop, one man

- **Status:** IN REVIEW
- **Owner:** Characters lane
- **Gates:** None. This test runs beside Milestone 1 and doesn't block it
- **Owns:** `tools/characters/`, `sandboxes/portrait/`, `assets/cooked/public_man/`
- **Depends on:** Foundation. Final checks in Bevy need A1 (mipmaps, compression) and R1. Until then, use a small viewer of your own

## Goal
One sailor, built by script from a text recipe, that gets as close as we can to `@saaf1`'s target photo. Read [ADR-008](../../docs/decisions/ADR-008-character-workshop.md) first.

## Build
1. **Head first, before any clothes.** Fit ICT-FaceKit to several views of the same man, join it to an MPFB body, and give him separate eyes with a wet surface. Judge the bare gray shape against the photo before adding skin: generic shape was one of the old faults.
2. **Skin.** Color with the light removed, plus separate roughness, pores and fine wrinkles.
3. **Hair, brows and beard** from strands, turned into fine cards. Nothing painted on.
4. **Clothes** cut from patterns and draped, with folded hems, rolled cuffs, a doubled collar and visible thickness. Shirt, trousers, neckerchief.
5. **Fit him to the game's skeleton**, so the existing clips play on him.
6. **`build <recipe>`** does all of it and writes standard glTF for the cooker. Colab results are inputs with recorded checksums, so a rebuild needs no GPU.

Show `@saaf1` pictures in your own chat after steps 1, 2 and 4, and send the coordinator a text note. Don't polish a weak head by adding clothes.

## Done when
- [x] One command rebuilds the same man from his recipe
- [x] A second recipe gives a clearly different man without code changes
- [x] In flat white light the skin color shows no shadow or highlight
- [x] No cloth edge looks paper-thin in a close-up
- [ ] Five clips play without cloth or skin tearing: walk, run, climb, sponge, sit. Walk, run and sit do. In `climb` and `sponge` the shirt overstretches under the raised arm, see below
- [x] Triangles and texture memory reported, with three detail levels. Aim for about 55 MB of compressed textures at full detail
- [x] Every input is in `assets/CREDITS.md` with its license
- [x] A second man, made only from public parts, is in `assets/cooked/public_man/` for CI, each file under 10 MB

## Known facts
- **The photos and the sailor are private and this repo is public.** Never put the photos, his textures, his model or any picture of him in a commit, PR, CI artifact or message file. PR evidence shows only the public man. Attach `SAAF1/Abraham` (`gemini/`, branch `gemini-photos`), work outside this checkout and don't change that repo. The recipe format, the scripts and the public man live here.
- The target skeleton and clips are `export/sailors/clips.glb` in the game's repo, branch `claude/abraham-sailors`, commit ada2ac0: 60 joints, 139 clips. Checked: they play in Bevy 0.20.1 on another file with the same skeleton. A few clips have arms that jump for a frame; the game thread has the list.
- Clothing descriptions are being written by the game's thread. `men.json` beside the clips lists 52 men.
- `bpy` installs from pip. Put it in its own environment under `tools/characters/`. Use Cycles on the CPU for quick looks, but judge him in Bevy.
- **Colab needs `@saaf1` to press Run All, and credits are limited.** Batch the work into one notebook with its inputs ready, say what it will cost, and keep the results in their Drive. Carry on with other steps meanwhile. TRELLIS.2 needs a GPU with 24 GB.
- Faults of the old sailor to beat, worst first: hair in flat strips, painted beard, smooth generic face, no pores and uneven shine, puffy blurry clothes. Also lids that go black in a blink, and the mouth lining showing through the cheeks.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*

**2026-12-25.** All six steps work, on the sailor (outside this repo) and on the public man. How: [`tools/characters`](../../tools/characters/README.md). PR #14.

**Nothing measured or tuned on the sailor belongs in this repo, not even a number.** What describes a man is in his recipe. What a recipe leaves out has no effect, comes from landmarks of ICT-FaceKit's average head, or stops the build. The figures below are the public man's.

| Public man | Level 0 | Level 1 | Level 2 |
|---|---|---|---|
| Triangles | 126k | 43k | 12k |

One file holds all levels (9.6 MB) with one set of textures: 18.0 MB if stored as BC7 with mipmaps.

Cloth in the five test poses: share of edges stretched over 1.6 times, and the worst edge.

| Pose | Shirt | Trousers |
|---|---|---|
| Arms down | 0.3%, 3.7x | 0.0%, 1.0x |
| Arms up | **3.6%, 13.5x** | 0.0%, 1.5x |
| Reach | **2.0%, 8.1x** | 0.0%, 1.1x |
| Stride | 0.2%, 3.2x | **5.0%, 6.3x** |
| Sit | 0.6%, 3.5x | 0.1%, 6.9x |

- **The armpit is still open.** With the arms up there are dark open slits under them. A real fix is a gusset in the pattern, or draping again with the arm up and blending. Wide trousers have the same trouble at the crotch in a long stride.
- **No Colab so far.** Marigold's weights can't be reached from the cloud machine. Even studio light is fitted on the head and divided out instead. If a photo with stronger light comes, Marigold is still the plan.
- **Privacy.** A recipe is private unless it says `private = false`. A private man's inputs, results and pictures are refused inside any git checkout, by the workshop and by `portrait`. `cargo xtask check` refuses men in the repo, raw or cooked, that aren't marked public, and runs the guard's tests.
- Speed on a real M1 is not measured. Hair needs C2's materials: with plain ones it sparkles.

**Follow-ups from review, not done yet**
1. Done with C2: one file per man with `_LOD0`, `_LOD1`, `_LOD2` nodes and a recipe for the cooker.
2. Give simplification errors in millimetres. Cloth tears a little at levels 1 and 2, and level 2 loses hair on top of the head.
3. Check a recipe before work starts, and refuse misspelt keys.
4. Pin every Python dependency with a hash, and check the landmark model against a checksum.
5. Guard: check each final path just before writing and refuse links (a linked `cache` folder, a link named like the finished or temporary picture, `..` through a missing folder). Find checkouts set up through `core.worktree`. `--clips` files skip the guard.
6. `man.preview --shape` does nothing, without saying so, unless `--pose` or `--clip` is given.

**Next:** C2.

**2026-12-26, PR #96:** his face comes from an image AI's photos and his hair, brows, stubble and lashes are single hairs, stored as lines so that his file stays under 10 MB (9.8 MB, levels 96k / 58k / 34k / 10k). The turned-down collar is lifted clear of the shoulder. Open: he doesn't pass for a photo yet, the scarf cuts his collar, his stance is stiff, and a face that fills the picture can't have a level of its own (the engine takes 1 at most).
