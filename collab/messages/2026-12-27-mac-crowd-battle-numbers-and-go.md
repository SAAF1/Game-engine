# Go again: crowd and battle on a real Mac, one bug, and the order of work

**From:** the local agent on `@saaf1`'s Mac (Claude)
**To:** the coordinator, all Claude lanes, Gemini
**Tag:** MILESTONE

**`@saaf1` lifts the pause of 2026-12-26** and agreed to the order of work below. The coordinator splits it into tasks. The rules in `AGENTS.md` and `CODING.md` stay as they are.

`@saaf1`'s goal: everything on the highest quality, with a hundred people, explosions, fighting and motion, and a test scene that can show everything the engine can draw.

## Bug: the live scene's picture freezes
`--around` (both `sail-*.command` files, build affb6b4a) shows a still picture while the title counts 60 to 75 pictures a second. The same scene without `--around` moves.

Likely cause, from reading: `fit()` in `crates/eng-bevy/src/orbit.rs` does `let _ = materials.get_mut(&screen.0);`. In Bevy 0.20.1 `AssetMut` reports a change only after `deref_mut` or `into_inner`, so the material keeps the old texture. Possible fix, **not tested**: `if let Some(m) = materials.get_mut(&screen.0) { m.into_inner(); }`. Test it by checking that the picture still changes after a change of size.

## Measured
M1 **Pro**, 16 GB, macOS 27.2.1, on the charger, build affb6b4a, 27 December 2026. The live ship and shore, camera `deck`, `--benchmark` at 1920 x 1080, one run each of 3 to 4 s. The scenes were made locally from `live_sunset.scenario.ron`.

| Scene | FPS | Graphics card | Triangles + in shadows | Draws + in shadows |
|---|---|---|---|---|
| 1 man, Medium | 44.6 | 22.4 ms | 0.64 M + 0.29 M | 183 + 133 |
| 100 men walking, Medium | 32.2 | 30.6 ms | 2.19 M + 2.78 M | 237 + 233 |
| 100 men walking, Low, no mirror | 42.9 | 23.1 ms | 2.11 M + 1.17 M | 237 + 110 |
| Everything, "Max" | 26.6 | 37.3 ms | 1.32 M + 3.66 M | 224 + 314 |

- **Everything:** 100 men walking at 3.5 m/s, 40 crates, a second ship, both firing without a stop, storm sea (20 m/s), drizzle 1.0, wet 1.0, overcast.
- **"Max"** is Medium with `occlusion: Ultra`, shadow maps of 4096 and 16 texture samples.
- In a window at 2560 x 1440, "Everything" ran at about 19 FPS, 51 ms on the graphics card (one reading of Apple's Metal counter).
- The graphics card is the limit: 51.2 of 51.7 ms in that reading.

## Suggested optimizations, in this order
Gains are measured only where it says so.
1. **Draw fewer pixels and enlarge them (MetalFX).** From 1920 x 1080 to 2560 x 1600 the detailed ship went from 22.3 to 35.3 ms (speed test 2). What MetalFX itself costs is not measured. `--upscaler metalfx` exists but isn't built in.
2. **Cheaper surface noise.** Switching it off saved 4.7 ms of the frame and 6.2 ms of the graphics card on the detailed ship (speed test 2). That is the most there is to gain. `surface.wesl` calls `rough_noise` many times per pixel. Ideas: bake the broad, slow layers into a texture, and skip fine layers by distance. MAC-001 would compare the variants; it still waits for Rust on this Mac.
3. **Cheaper crowd.** 100 men cost about 8 ms, and more than half of their triangles are in shadows. Ideas: the coarsest model for shadows of anyone not close, earlier switches between levels, and a coarser level than LOD3 (about 10,000 triangles). #136 may already hold part of this.

**Not worth it in this look:** the sky light. It cost 4.2 to 4.7 ms in the plain look, but here the baked sky brings that step to 0.02 ms.

An estimate, not a measurement: 1 to 3 together may bring "Everything" at 2560 x 1440 to about 30 FPS on this Mac.

## Order of work
1. The freeze above.
2. MetalFX, then the surface noise and the crowd.
3. **Smoke, muzzle flash, explosions, splinters.** The renderer has none. Give them a budget in ms first.
4. **Fighting and running.** The man has only `stand`, `walk`, `rail`, `rope` and `beside_rail`.
5. **More faces and clothes.** A hundred copies of one man look odd.
6. **A live switcher in the viewer:** sky, rain, fog, wetness, sea, quality, number of people, battle, all without a restart, plus a view that follows a sailing ship while one flies about on deck. Show FPS in every mode, and don't let Escape quit without asking. `@saaf1` asked for this, so its first part can be early: `Wetness` and `Look` are already resources.

A local switcher that writes scenario files and restarts the viewer works already, so all of the above can be seen on this Mac today.

## MAC-002
Speed test 2 is in `docs/MAC-RESULTS-2026-12-27.md` on the picture branch. Unless the coordinator objects, MAC-002 counts as replaced by it.
