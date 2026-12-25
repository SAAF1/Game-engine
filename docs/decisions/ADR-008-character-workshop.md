# ADR-008: A character workshop beside the engine

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** `@saaf1`

## Summary
People are built by a repeatable, free toolchain that lives beside the engine. The engine only draws and moves finished characters. We prove it on one man before making more.

## Context
`@saaf1` wants people who look like photographs and hold up under any light. The browser game's sailors, shaped from single AI photos, never got there: light baked into the skin, a painted beard, hair in flat strips and paper-thin cloth. We don't buy assets, scan people or use Unreal and MetaHuman. Our machines have no GPU. `@saaf1` has a small budget of Google Colab credits.

## Decision
1. **Split the work three ways.**
   - `eng-bevy` draws skin, eyes, hair and cloth, and plays faces and clothing motion. Any game can use that.
   - `tools/characters` builds people from a text recipe: face, build, clothes, hair, dirt, age.
   - The game repo holds its own recipes and photos.
2. **Reliable parts, not one generated man.** A photo guides his look. It is not his geometry.

| Part | Starting point | License | Runs on |
|---|---|---|---|
| Head, eyes, teeth, lashes, 53 expressions | [ICT-FaceKit](https://github.com/USC-ICT/ICT-FaceKit), based on light-stage scans | MIT | CPU |
| Body | [MPFB](https://github.com/makehumancommunity/mpfb2) in Blender | Assets CC0, tool GPLv3 | CPU |
| Skin color | Photos from several angles with the light removed, for example with [Marigold](https://huggingface.co/prs-eth/marigold-iid-appearance-v1-1) | OpenRAIL++ | Colab |
| Pores and fine wrinkles | Separate tiling detail, made by us or CC0 | – | CPU |
| Clothes | Sewing patterns draped in Blender, then given hems, seams and thickness. Scanned CC0 fabrics | – | CPU |
| Hair and beard | Strands grown in Blender, turned into fine cards | – | CPU |

3. **One man first.** `@saaf1` decides from pictures whether the workshop goes on.

## Not used
- **GarmentCode's draping simulator:** its license is non-commercial. Its pattern code is MIT and fine.
- **DiffLocks** (photo to hair): non-commercial.
- **TRELLIS.2 for people:** it fuses clothes and hair to the body and loses pores. Useful as a guide for folds.

## Risks
- ICT-FaceKit's free version has shape but **no skin color or pores**. Skin decides whether this works.
- An earlier attempt at simulated shirts failed in the browser game. Rerunning the same method isn't a plan.
- Nothing here has been tried end to end yet. A close-up that passes for a photo isn't promised.

## When to revisit
After the one-man test.
