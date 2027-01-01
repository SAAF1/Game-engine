# Water Revisit Assessment: Current System Critique & `three-waterworks`

- **Date:** 2026-12-30
- **Status:** Reference note for when we revisit water ([`LATER.md`](../LATER.md#water-and-smoke-again-with-a-much-better-model)). Water stays paused for now.
- **Related:** [`docs/OCEAN.md`](../OCEAN.md), [`docs/specs/WATER-ABOARD.md`](../specs/WATER-ABOARD.md), [`docs/RESOURCES.md`](../RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint)

---

## 1. `@saaf1`’s Complaints About Current Water (2026-12-30)

1. **Wave-over-ship feels detached ("happening over the ship, not to it"):** When a large wave sweeps up and over ship walls — pouring through gunports, then over the railing, across the deck, and down into the open hold — it looks awkward and clunky rather than physically slamming into the vessel.
2. **Missing reaction to structures:** Water does not react convincingly to masts, railings, bulwarks, or gun carriages with directional spray and deflected movement.
3. **No natural fall through mesh decks / open holds:** Water on a mesh deck does not fall through cleanly or pour naturally down into an open hold below.
4. **No sense of momentum or weight:** Deck water lacks horizontal carry-through and impact force.
5. **Rough shore and cliff crashes:** Waves breaking against shores and cliffs look rough (and storm shore is currently the slowest view on M1 Pro: 31.1 ms total, ~10 ms for the sea alone per [`OCEAN.md`](../OCEAN.md)).
6. **FPS & time cost:** Water has already consumed heavy iteration time and GPU budget, so further work is paused until a smarter model revisits it with a cleaner plan.

---

## 2. Critique of Our Current Architecture (`crates/eng-bevy/src/water/`)

### Verdict: The underlying architecture has legs — do NOT throw it away
Our current design — spectral ocean outside (`sea.rs`), ship-local 2D shallow-water deck simulation (`aboard.rs`, `floors.rs`, `held.rs`, `kept.rs`), pouring sheets/spouts (`crossed.rs`, `spouts.rs`), and splash/spray particles (`splash.rs`, `spray.rs`) — is **the only real-time architecture that can run at 60 fps on an M1 Pro**. There is no hidden magic GPU fluid solver that pours full 3D particle water over a pitching multi-deck ship at 60 fps on laptop hardware (even AAA pirate games fake green-water deck wash with layered splashes, foam, and waterfall meshes).

### Suspected Root Causes (to verify first when revisiting)
The awkward feel is almost certainly a **seam, momentum-coupling, and patch-debt problem**, not a dead-end architecture:

1. **Weak momentum handoff across the three transitions:**
   - *Ocean → gunport / railing:* An open-sea 2D heightfield cannot exist both on deck and below deck at the same `(x, z)`. If the outer wave clips the hull or feeds the deck grid without transferring real horizontal wave orbital velocity + ship roll momentum into a thick, curved 3D pouring curtain, the eye reads it as a projected/clunky overlay.
   - *Deck → open hatch → lower hold:* A single 2D grid cannot pour vertically through an opening on its own. Water reaching an open hatch lip (or mesh grating) must explicitly drain out of the upper deck grid, spawn a gravity-driven falling curtain/spout + splash particles, and inject volume and velocity into a separate lower-hold shallow-water grid.
2. **Insufficient obstacle-impact feedback:** A 2D shallow-water grid naturally moves like smooth syrup. Without spawning directional bursts of spray, fine mist, and foam scaled by impact velocity wherever fast water hits a bulwark, mast, rail, or cannon carriage, water looks like a sliding blanket instead of heavy liquid colliding with timber.
3. **Accumulated patch complexity:** `crates/eng-bevy/src/water/` has grown to ~40 files and a ~171 KB `water.wesl`. Incremental patches leave interacting artifacts (white clumps, dry strip beside hatches, painted-looking foam noted in [`LATER.md`](../LATER.md#water-and-smoke-again-with-a-much-better-model)) that break immersion even when individual pieces work.

---

## 3. Assessment of `voyager-so/three-waterworks`

- **Repo:** <https://github.com/voyager-so/three-waterworks> (**MIT / Apache-2.0**, TypeScript + Three.js WebGPU, from the same team as `Physika`).
- **Measured baseline (`docs/PROFILE.md`):** 28 scenes at 1080p High on an **Apple M5 Max** (Chrome WebGPU): 3.6–14.9 ms p95 (`galleon`: **7.64 ms p50 / 14.70 ms p95**; `coast`: **11.70 ms p50 / 13.80 ms p95**).

### Where `three-waterworks` IS better than what we have (cherry-pick these)
1. **Shore, beach, and cliff crashes (`docs/COAST.md`, `docs/TIDES.md`, `docs/SURF.md`):** Breaking surf rollers, swash foam, wet sand, and the `beacon` lighthouse wave-impact demo directly address our rough shore/cliff crashes.
2. **Obstacle-impact spray & particles (`beacon`, `flume`, `docs/PARTICLES.md`):** Strong reference for directional spray bursting off solid structures.
3. **Underwater & split waterline across the lens (`docs/DIVE.md`):** Directly addresses our open hole in [`OUTLINE-M4-M6.md`](../specs/OUTLINE-M4-M6.md#holes-found) (*"no fog, muffled sound or waterline across the lens"*).
4. **Clean sea-state vs. quality-tier decoupling (`docs/OCEAN.md`, `docs/PROFILE.md`):** Clean architecture for foam history, moving boat wake windows, and scaling cost without changing wave physics.

### Where `three-waterworks` does NOT help
- **Multi-deck pitching-ship water (`ocean → gunport/rail → deck → open hold`):** It has no multi-deck rolling-ship ocean-to-hold solver. Our `WATER-ABOARD` design must stay as the deck/hold layer.
- **Not a 2-hour mechanical port:** AI can translate the math and WGSL quickly, but wiring Bevy 0.20 `RenderGraph` passes, bind groups, `eng-light`/`cinema`/`fog` integration, coordinate/UV debugging, and M1 Pro profiling is still a focused multi-day engineering job.

### Estimated Cost on M1 Pro (16-core GPU)

| Mode | 1080p (est.) | 1440p (est.) | What you get / lose |
|---|---|---|---|
| **"Whole hog" High** (3×256² FFT, 8 cells/m, planar reflections, wave shadows, full spray) | ~20–28 ms (~35–45 ms p95) | ~30–45 ms (~20–30 fps) | Way over 16.7 ms total frame budget on M1 Pro; target for desktop 4090/5090 Ultra tier |
| **Tuned M1 Pro tier** (2×128²–256² FFT, 4 cells/m, half-res/off planar reflections, no wave shadows, capped spray) | ~4–6 ms | **~6–9 ms** | Keeps ~85–90% of the look (same big swells, whitecaps, wake, foam, sky reflection, bow splash); trades away crisp mirror ship reflections on calm water, tiny close-up ripples, wave-on-wave shadows, dense mist, and above-water refraction |

---

## 4. Making Medium Feel "Whole Hog" (Dynamic Visual Scaling)

When revisiting water, design every expensive visual pass with a continuous **`0.0–1.0` quality/fade knob** instead of a hard on/off switch:

1. **Condition-driven scaling (smooth, zero popping):**
   - *Calm sea:* Spray, rain, and heavy foam are cheap → spend the free GPU budget on **crisp planar ship reflections and fine close-up ripples** (where the player actually sees them).
   - *Heavy storm:* Choppy waves scramble mirror reflections anyway → **smoothly fade planar ship reflections out as wind/chop rises**, redirecting those 3–4 ms into storm spray, foam, and swells.
   - *Underwater:* Only run underwater scattering and shafts when the camera is near or below the waterline.
2. **Load-driven scaling (absorbs spikes like a ship breaking apart):**
   - Track smoothed GPU frame time (15–30 frames + hysteresis) and dial continuous knobs first: **dynamic resolution scaling (100% → 85–90%, saving 20–30% GPU)**, reflection scale, spray/splinter spawn rate, and distant crew/shadow update rates. Fade over 0.5–1 s; never hard-snap in 1 frame.
3. **Engine guardrails:**
   - **Visuals only:** Never alter physics, buoyancy, or deck-water simulation steps (keeps replays/multiplayer deterministic per [`ADR-010`](../decisions/ADR-010-keep-multiplayer-possible.md)).
   - **Fixed-quality flag:** Benchmarks and `cargo xtask compare` always lock quality for apples-to-apples numbers.
