# The look: where we are, where we want to be, and how we get there

- **Status:** Accepted by `@saaf1` on 2026-12-25. Written 2026-12-25 for `@saaf1`, revised after [`@gemini`'s review](../../collab/messages/2026-12-25-claude-gemini-review-of-the-look-plan.md)
- **Decisions in it:** [ADR-009](../decisions/ADR-009-the-look-comes-first.md). **First work:** [Milestone 2](./SPEC-M2-one-breathtaking-scene.md)

## The goal, in `@saaf1`'s words
"Flat out gorgeous", photoreal, "not 2010". Able to scale up or down with the machine, from an M1 MacBook Pro to an RTX 4090, and "ideally M1 should still have holy cow level graphics".

## Is the current plan heading there?
**No.** Milestone 1 builds the right groundwork, but:

| Gap | Evidence |
|---|---|
| Nothing asks whether it is beautiful | Eleven gates, none about the look |
| Light is basic | Sky light and sun only. Nothing bounces: a shaded deck gets no light from the lit sails and planks around it |
| Surfaces are flat colors | No scanned materials, wear, wetness or fine detail |
| The picture isn't rebuilt from several frames | We draw every pixel with simple edge smoothing. Modern games don't |
| Speed is unknown | No real M1 or RTX has run it, and **Bevy can't time the GPU on a Mac** (`bevy_render/src/diagnostic/mod.rs:62`) |
| Look work comes late | Clouds were in Milestone 6 |

What is worth keeping: the simulation, the tools that make pictures quickly, the review process, and a sea that matches its physics.

## What is realistic

`@saaf1`'s Mac is the **plain M1**, the weakest Apple chip we could be aiming at (confirmed 2026-12-25).

| | Plain M1 MacBook Pro | RTX 4090 |
|---|---|---|
| Graphics power | 2.6 TFLOPS, about 68 GB/s of memory speed shared with everything else | 82.6 TFLOPS: about 32 times more |
| Real games | Resident Evil 4: 36 to 46 fps at 1080p with upscaling on an M1 Air. Assassin's Creed Shadows asks for an **M1 Max for 720p at 30 fps** | Nearly everything at 4K with upscaling |
| Unreal 5 | Nanite needs an **M2 or later**. Software Lumen is listed for the M1 | Everything |
| Our target | The best of the PlayStation 4 generation, such as Ghost of Tsushima, with today's materials and upscaling, on **narrow scenes we tune hard** | The same scenes with ordinary drawing at higher quality, plus DLSS. Ray tracing only if a later trial earns it |

- **"Holy cow" on an M1 is possible, but not by copying Unreal 5.** Its headline features don't run there. It comes from art direction, light, materials and focus. On a plain M1 it also means 30 fps for the best picture, as many console games choose.
- **We will not match Unreal 5 at everything.** Our research found no small team that has reached that realism across a broad game. Teardown, Tiny Glade and The Witness each won with a narrow scope, excellent light and one consistent style.
- **The sea is our best chance.** The techniques are published, the simulation is cheap, and sky and water dominate the picture.
- **People are the riskiest promise.** Good shaders aren't enough. Scan-quality input and animation matter more.
- **Stricter goal, set by `@saaf1` on 2026-12-25:** about **five people close to the player, all with the good face**, on the M1 with 16 GB. Detail goes by size on screen, so people farther off cost less. A small stock is mixed for variety: about ten base skins and hairstyles, faces and clothes swapped. Not measured yet; the budget is 2.5 ms for people and spray together. This is for after Milestone 2's first slice, whose sailor stays at mid-distance.

## What the look experiment showed
On 2026-12-25 we spent about half an hour seeing how far Bevy gets with nothing held back: [pictures and sources](https://github.com/SAAF1/Game-engine/tree/m1/evidence/render/look-spike). They are slow stills from software rendering, so they say nothing about speed or about Macs.

- **Content beats effects by far.** The plain ship with every effect on looks 20 years old. A detailed ship with only today's lighting already looks good.
- **Still fake, worst first:** the sea, the empty sky, the hull (a smooth shell with pictures on it), flat light in the shade, stiff sails with no crew.
- **Memory is a hard limit.** That ship used 1.35 GB of uncompressed textures. Compressed to about a quarter, it still takes most of the M1's 384 MB. Shared, compressed materials are a requirement.

## How we get there
1. **Beauty comes first and has a gate.** One small scene, judged against photos, before more features.
2. **Models, materials and sky before effects.** Then the sea and its reflections, then bounced light, then polish.
3. **One world on every machine.** The same scene, materials and waves. Precomputed sky visibility, relit live, gives bounced light without ray tracing. Nothing may depend on ray tracing.
4. **Draw fewer pixels, show more.** MetalFX on Macs, DLSS on NVIDIA.
5. **Every effect is a ladder** with a cost per step. A governor goes down them to hold the frame rate, in the order [the budgets](#starting-budgets) give.
6. **Real inputs.** CC0 scans and measured photo references, never eyeballed colors.
7. **Judge like an audience.** A fresh reviewer compares it blind with photos. Then `@saaf1` decides. Agents don't declare their own pictures beautiful.

## The decision point
After at most **30 jobs** we judge whatever stands in one picture. The aim is sky, sea, reflection, materials, one detailed corner of the ship and the camera look together. That is before the expensive parts: bounced light, volumetric clouds and people.

- **`@saaf1` is impressed, or can see it getting there:** we go on.
- **Not impressed,** and the reviewer can't name fixes worth about 10 more jobs: we build the same view from the same assets in Unreal 5 and compare on both machines. No Unreal work happens before that. The simulation, ships, people and scenarios don't depend on Bevy, so they can come along. We would lose agents that see and test everything without an editor or GPU.

We start on Bevy because our bottleneck is models, materials and light, which any engine would need, and because Unreal's biggest advantages don't run on a plain M1.

## Starting budgets
Planning numbers, **not measured**, replaced after the first run on the real M1. The player chooses between **Beautiful** at 30 fps, which we design for, and **Smooth** at 60 fps.

| Milliseconds | M1, Beautiful | M1, Smooth | RTX 4090, 4K 60 fps |
|---|---|---|---|
| Geometry | 5.5 | 3.5 | 3 |
| Shadows | 3.5 | 2 | 2 |
| Light, bounce, occlusion | 4.5 | 2 | 3 |
| Sea | 4.5 | 2.5 | 1.5 |
| **Ship mirrored in the sea** | 3 | 0 | 1 |
| Sky picture, haze | 1 | 0.5 | 0.5 |
| People, spray | 2.5 | 1 | 2 |
| Upscaling, post, UI | 3 | 2 | 2 |
| **Total** | **27.5** of 33.3 | **13.5** of 16.7 | **15** of 16.7 |
| Clouds, if they come later | 2 | 1 | 1 |
| Drawn at, shown at | 1280 × 800, 2560 × 1600 | about 1024 × 640, 2560 × 1600 | 1440p, 4K |

- **The mirror draws the ship a second time.** To fit 3 ms it is half size, uses the simple version of the ship and has no shadows of its own. Smooth mirrors only the sky and a captured picture.
- **What gives way, in this order:** mirror resolution, shadow distance, then the resolution of the whole picture. Never the waves.
- **Clouds must fit 2 ms** or stay a sky picture on the M1. `@gemini` expects 1 to 2.5.
- **Memory:** the Mac has 16 GB, shared by everything. Keep to about 384 MB of textures until the benchmark has run on it.

## Roadmap

| | Look track | Systems track |
|---|---|---|
| Now | Milestone 1 finishes | Milestone 1 finishes |
| Next | **[2. One breathtaking scene](./SPEC-M2-one-breathtaking-scene.md)**, about 60 | **[3. Any game](./SPEC-M3-any-game.md)**, about 26, at most two lanes |
| Then | Its "Later" list, about 45, plus 8 to 10 for L18, and **[4. Living wind and sea](./OUTLINE-M4-M6.md#4-living-wind-and-sea)**, 30 to 40 | **[5. Breaking things and crew](./OUTLINE-M4-M6.md#5-breaking-things-and-crew)**, 35 to 50 |
| After | **[6. A world](./OUTLINE-M4-M6.md#6-a-world)**, 40 to 60 | with the above |

That is about 270 jobs if everything works the first time. Look work usually takes 1.5 to 2.5 times as long, so **expect 350 to 500**. A job is about one agent-hour plus review.

**Under consideration (not decided yet):** interior indirect sun-bounce, volumetric light shafts through openings, and visible dust in suspension as a possible extension to L5 and L18 after the decision point. Needs discussion and assessment before committing: [TASK-L5-L18-volumetric-indirect-dust.md](../../collab/tasks/TASK-L5-L18-volumetric-indirect-dust.md).

## What only `@saaf1` can do
- Run the ready-made benchmark at three checkpoints on that Mac, and once on the 4090. One double-click, one file to paste back.
- Pick 5 to 10 pictures or games that look right. "This light", "this water".
- Say yes or no at the decision point.

## Sources and limits
Bevy facts were read in the pinned source. Web facts come mostly from search extracts, because direct page access was blocked, so check a source before building on its number. The Ghost of Tsushima timing in particular is unverified.
[RE4 on M1](https://www.macgamerhq.com/games/resident-evil-4-mac/) · [AC Shadows requirements](https://apps.apple.com/app/id6497794841) · [Nanite on Macs](https://www.unrealengine.com/tech-blog/bringing-unreal-engine-on-macos-up-to-feature-parity-with-windowsprogress-report) · [Unreal macOS requirements](https://dev.epicgames.com/documentation/en-us/unreal-engine/macos-development-requirements-for-unreal-engine) · [M1 Pro and Max power](https://appleinsider.com/articles/21/10/19/m1-pro-and-m1-max-gpu-performance-versus-nvidia-and-amd) · [4090](https://tomshardware.com/reviews/nvidia-geforce-rtx-4090-review) · [Ghost of Tsushima light](https://advances.realtimerendering.com/s2021/jpatry_advances2021.pdf) · [Sea of Thieves water](https://history.siggraph.org/wp-content/uploads/2022/09/2018-Talks-Ang_The-Technical-Art-of-Sea-of-Thieves.pdf) · [Atlas water](https://gpuopen.com/gdc-presentations/2019/gdc-2019-agtd6-interactive-water-simulation-in-atlas.pdf) · [Horizon clouds, about 2 ms on PS4](https://advances.realtimerendering.com/s2017/Nubis%20-%20Authoring%20Realtime%20Volumetric%20Cloudscapes%20with%20the%20Decima%20Engine%20-%20Final%20.pdf) · [Skin scattering cost](https://www.cg.tuwien.ac.at/research/publications/2015/Jimenez_SSS_2015/) · [`bevy_metalfx`](https://crates.io/crates/bevy_metalfx) · [FSR on Apple test](https://github.com/01-ws/bevy-render-targets) · [Poly Haven licence](https://polyhaven.com/license) · [ambientCG licence](https://docs.ambientcg.com/license/)
