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
- [ ] Five clips play without cloth or skin tearing: walk, run, climb, sponge, sit. Four do. In `climb` the shirt's armpit overstretches, see below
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

**2026-12-25.** All six steps work, on the sailor (outside this repo) and on the public man. How: [`tools/characters`](../../tools/characters/README.md).

| | Sailor | Public man |
|---|---|---|
| Triangles at the three levels | 292k, 110k, 27k | 169k, 62k, 15k |
| Textures if stored as BC7 with mipmaps | 55.8, 13.9, 0.9 MB | 16.6, 4.1, 0.3 MB |
| Build time, first and repeated | about 3 min, about 1 min | about 35 s, about 20 s |

- **Fit to the photos:** landmarks are off by 0.7 mm in front, about 1 mm at three quarters, 1.5 to 2 mm in profile.
- **No Colab needed so far.** Marigold's weights can't be reached from the cloud machine. The photos are evenly lit, so the light is fitted on the head and divided out instead. If a photo with stronger light comes, Marigold is still the plan.
- **Movement,** measured over 12 moments of each clip. In `climb`, 3.4% of the shirt's edges stretch over 1.6 times, the worst 10 times, all under the raised arm. In the other four it is under 1%. No visible hole, but the check is pulled there. Trousers: at most 2.7%.
- **Half of the triangles are hair.** That is the first place to save if the Mac is slow. Not measured on a real M1.
- Checked in Bevy with plain materials. Hair sparkles, because these files have no mipmaps yet (A1 cooks them).

**Next:** C2, then finer hair near the parting and a better armpit.
