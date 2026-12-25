# C1: Character workshop, one man

- **Status:** OPEN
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
- [ ] One command rebuilds the same man from his recipe
- [ ] A second recipe gives a clearly different man without code changes
- [ ] In flat white light the skin color shows no shadow or highlight
- [ ] No cloth edge looks paper-thin in a close-up
- [ ] Five clips play without cloth or skin tearing: walk, run, climb, sponge, sit
- [ ] Triangles and texture memory reported, with three detail levels. Aim for about 55 MB of compressed textures at full detail
- [ ] Every input is in `assets/CREDITS.md` with its license
- [ ] A second man, made only from public parts, is in `assets/cooked/public_man/` for CI, each file under 10 MB

## Known facts
- **The photos and the sailor are private and this repo is public.** Never put the photos, his textures, his model or any picture of him in a commit, PR, CI artifact or message file. PR evidence shows only the public man. Attach `SAAF1/Abraham` (`gemini/`, branch `gemini-photos`), work outside this checkout and don't change that repo. The recipe format, the scripts and the public man live here.
- The target skeleton and clips are `export/sailors/clips.glb` in the game's repo, branch `claude/abraham-sailors`, commit ada2ac0: 60 joints, 139 clips. Checked: they play in Bevy 0.20.1 on another file with the same skeleton. A few clips have arms that jump for a frame; the game thread has the list.
- Clothing descriptions are being written by the game's thread. `men.json` beside the clips lists 52 men.
- `bpy` installs from pip. Put it in its own environment under `tools/characters/`. Use Cycles on the CPU for quick looks, but judge him in Bevy.
- **Colab needs `@saaf1` to press Run All, and credits are limited.** Batch the work into one notebook with its inputs ready, say what it will cost, and keep the results in their Drive. Carry on with other steps meanwhile. TRELLIS.2 needs a GPU with 24 GB.
- Faults of the old sailor to beat, worst first: hair in flat strips, painted beard, smooth generic face, no pores and uneven shine, puffy blurry clothes. Also lids that go black in a blink, and the mouth lining showing through the cheeks.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
