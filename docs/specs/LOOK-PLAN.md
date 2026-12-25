# The look: where we are, where we want to be, and how we get there

- **Status:** Proposed. Written 2026-12-25 for `@saaf1`, to be reviewed by `@gemini`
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

| | M1 MacBook Pro | RTX 4090 |
|---|---|---|
| Graphics power | 2.6 (M1), about 5.2 (Pro), 10.4 (Max) TFLOPS | 82.6 TFLOPS: 8 to 32 times more |
| Real games | Resident Evil 4: 36 to 46 fps at 1080p with upscaling on an M1 Air. Assassin's Creed Shadows asks for an **M1 Max for 720p at 30 fps** | Nearly everything at 4K with upscaling |
| Unreal 5 | Nanite needs an **M2 or later**. Software Lumen is listed for the M1 | Everything |
| Our target | The best of the PlayStation 4 generation, such as Ghost of Tsushima, with today's materials and upscaling, on **narrow scenes we tune hard** | The same scenes with ray-traced light, longer views, denser geometry and strand hair |

- **"Holy cow" on an M1 is possible, but not by copying Unreal 5.** Its headline features don't run there. It comes from art direction, light, materials and focus.
- **We will not match Unreal 5 at everything.** Our research found no small team that has reached that realism across a broad game. Teardown, Tiny Glade and The Witness each won with a narrow scope, excellent light and one consistent style.
- **The sea is our best chance.** The techniques are published, the simulation is cheap, and sky and water dominate the picture.
- **People are the riskiest promise.** Good shaders aren't enough. Scan-quality input and animation matter more.

## How we get there
1. **Beauty comes first and has a gate.** One small scene, judged against photos, before more features.
2. **Light before detail.** In order: sky and clouds, bounced light, reflections, shadows, materials, then geometry.
3. **Two ways to light the same world.** M1: precomputed sky visibility, relit by the live sky, as in Ghost of Tsushima. That keeps a moving sun and changing weather without baking every hour. RTX: optional ray tracing. Models, materials and scenes are shared.
4. **Draw fewer pixels, show more.** MetalFX on Macs, DLSS on NVIDIA. FSR 3.1 made an Apple chip *slower* in the only test we found, so it is not our Mac answer.
5. **Every effect is a ladder** with a price in milliseconds per step. A governor lowers resolution first, then steps, to hold the frame rate.
6. **Real inputs.** CC0 scans (Poly Haven, ambientCG) and measured photo references, never eyeballed colors.
7. **Judge like an audience.** A fresh reviewer who hasn't seen the work compares it blind with photos. Then `@saaf1` decides. Agents don't declare their own pictures beautiful.

## Starting budgets
Planning numbers for 60 fps, **not measured**. Replace them after the first run on a real M1.

| Milliseconds | M1 Pro, 60 fps | Base M1, 30 fps | RTX 4090, 4K 60 fps |
|---|---|---|---|
| Geometry | 3 | 6 | 3 |
| Shadows | 2 | 4 | 1.5 |
| Light, bounce, occlusion | 2.5 | 5 | 5, ray traced |
| Sea | 2.5 | 5 | 1.5 |
| Sky, clouds, haze | 1.5 | 2.5 | 1 |
| People, spray | 1 | 3 | 2 |
| Upscaling, post, UI | 2 | 3 | 2 |
| **Total** | **14.5** | **28.5** | **16** |
| Drawn at, shown at | 900p, 1440p | 720p, 1440p | 1440p, 4K |

## The honest way out
Bevy lacks clouds, bounced light for the M1, an upscaler for the Mac, skin, hair, texture streaming and terrain. We write those, or adopt a crate. Its ray tracing doesn't yet see our water or moving people.

**Decision point 1**, about 55 jobs into Milestone 2: sky, light, sea and materials stand together in one picture for the first time. If `@saaf1` isn't impressed, and the reviewer can't name fixes that would take less than about 20 more jobs, we build the same scene from the same assets in Unreal 5 and compare on both machines. The simulation, ships, people and scenarios don't depend on Bevy, so they can come along. What we would lose: agents that see and test everything without an editor or GPU, and all engine code in one text-based language.

We keep Bevy for now because our bottleneck is light, materials and art, which any engine would need, and because Unreal's biggest advantages don't run on an M1.

## Roadmap: two tracks side by side
Six lanes can't all work on the renderer without blocking each other, so the look and the systems run at the same time.

| | Look track | Systems track |
|---|---|---|
| Now | Milestone 1 finishes | Milestone 1 finishes |
| Next | **[2. One breathtaking scene](./SPEC-M2-one-breathtaking-scene.md)**, about 130 jobs | **[3. Any game](./SPEC-M3-any-game.md)**, about 26 jobs |
| Then | **[4. Living wind and sea](./OUTLINE-M4-M6.md#4-living-wind-and-sea)**, 30 to 40 | **[5. Breaking things and crew](./OUTLINE-M4-M6.md#5-breaking-things-and-crew)**, 35 to 50 |
| After | **[6. A world](./OUTLINE-M4-M6.md#6-a-world)**, 40 to 60 | with the above |

Altogether about **260 to 310 jobs**. A job is about one agent-hour plus review, the rate Milestone 1 ran at. With six lanes busy that is two to three days of machine time, plus waiting for checks, usage limits and `@saaf1`'s eye. The look work is the least certain, because "is it gorgeous yet?" takes rounds.

## What can be planned now

| Ready to build once approved | Needs a result first | Waits for |
|---|---|---|
| M3 almost whole: optional sea, input, saving, crouch and climb, sound, menus, land scene, wind core | Forward or deferred drawing | Test in M2, stage A |
| M2 stage A: measuring, quick wins, upscaling | Final budgets and quality steps | One run on a real M1, one on a 4090 |
| Spectral sea, clouds, materials, probe light | How far to push ray tracing | The Solari trial |
| | Breaking ships, crew paths | Final ship models and decks |
| | Many people | `@saaf1`'s yes to the first man |
| | Terrain and streaming | Memory numbers from M2, and what the next game is |

## What only `@saaf1` can do
- Say **which M1**: plain, Pro or Max. It changes the budget up to four times.
- Run the ready-made benchmark **once** on that Mac, and once on the 4090. One double-click, one file to paste back. Everything else continues meanwhile, but no speed claim counts without it.
- Pick 5 to 10 pictures or games that look right. "This light", "this water".

## Sources and limits
Bevy facts were read in the pinned source. Web facts come mostly from search extracts, because direct page access was blocked, so check a source before building on its number.
[RE4 on M1](https://www.macgamerhq.com/games/resident-evil-4-mac/) · [AC Shadows requirements](https://apps.apple.com/app/id6497794841) · [Nanite on Macs](https://www.unrealengine.com/tech-blog/bringing-unreal-engine-on-macos-up-to-feature-parity-with-windowsprogress-report) · [Unreal macOS requirements](https://dev.epicgames.com/documentation/en-us/unreal-engine/macos-development-requirements-for-unreal-engine) · [M1 Pro and Max power](https://appleinsider.com/articles/21/10/19/m1-pro-and-m1-max-gpu-performance-versus-nvidia-and-amd) · [4090](https://tomshardware.com/reviews/nvidia-geforce-rtx-4090-review) · [Ghost of Tsushima light](https://advances.realtimerendering.com/s2021/jpatry_advances2021.pdf) · [Sea of Thieves water](https://history.siggraph.org/wp-content/uploads/2022/09/2018-Talks-Ang_The-Technical-Art-of-Sea-of-Thieves.pdf) · [Atlas water](https://gpuopen.com/gdc-presentations/2019/gdc-2019-agtd6-interactive-water-simulation-in-atlas.pdf) · [Horizon clouds, about 2 ms on PS4](https://advances.realtimerendering.com/s2017/Nubis%20-%20Authoring%20Realtime%20Volumetric%20Cloudscapes%20with%20the%20Decima%20Engine%20-%20Final%20.pdf) · [Skin scattering cost](https://www.cg.tuwien.ac.at/research/publications/2015/Jimenez_SSS_2015/) · [`bevy_metalfx`](https://crates.io/crates/bevy_metalfx) · [FSR on Apple test](https://github.com/01-ws/bevy-render-targets) · [Poly Haven licence](https://polyhaven.com/license) · [ambientCG licence](https://docs.ambientcg.com/license/)
