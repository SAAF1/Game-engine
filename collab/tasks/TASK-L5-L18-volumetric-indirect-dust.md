# TASK: Volumetric lighting, interior indirect bounce, and dust in suspension (assessment)

- **Status:** PROPOSED — TO ASSESS (not committed). Raised by `@saaf1` on 2026-12-28 as a lighting direction to discuss and evaluate—**not a given** that we will implement all or any of it, or when.
- **Owner:** Unassigned (Render lane, if accepted)
- **Milestone / gate:** Milestone 2, after the decision point — touches **L5 (Bounced light)** in Part 2 and **L18 (Lamps, fog and night)** / interiors in "Later" ([SPEC-M2](../../docs/specs/SPEC-M2-one-breathtaking-scene.md)).
- **Crates touched (if accepted):** `eng-bevy` (`cinema/`, lighting/probes/volumetrics/particles), and potentially `eng-irradiance` / `eng-optics` if those open PRs are accepted.

## What `@saaf1` asked us to evaluate
> "Continuing to implement the various tech that makes the simulation more believable. Volumetric and indirect lighting. So now you can see the dust in suspension."

Based on the two interior lighting reference photos shared in chat on 2026-12-28 *(not committed to this public repo because their redistribution license is unknown; see [SPEC-M2 working rules](../../docs/specs/SPEC-M2-one-breathtaking-scene.md#working-rules))*, the target look has three linked pieces:

1. **Indirect / bounced light in interiors and enclosed spaces:** warm sunlight hitting a floor, rug, or deck and bouncing upward onto ceilings, cabinets, and dark walls, paired with crevice occlusion and local practical lights (lamps, lanterns, glowing screens).
2. **Volumetric sunbeams through apertures:** directional sunlight sliced by windows, blinds, gun ports, deck gratings, or rigging into visible forward-scattered light shafts.
3. **Visible dust in suspension:** subtle animated haze density variation inside the shafts plus fine drifting dust motes that only catch the light where direct sunbeams hit them.

## Where this sits relative to the current plan
- **Nothing changes before the Milestone 2 Decision Point.** View A (ship from the water) remains the gate ([LOOK-PLAN](../../docs/specs/LOOK-PLAN.md#the-decision-point), [ADR-009](../../docs/decisions/ADR-009-the-look-comes-first.md)).
- **What exists in `main` today:**
  - [`crates/eng-bevy/src/cinema/mod.rs`](../../crates/eng-bevy/src/cinema/mod.rs) and [`look.rs`](../../crates/eng-bevy/src/look.rs) provide one directional sun with cascaded shadow maps, scanned HDRI sky IBL (`EnvironmentMapLight`), SSAO, distance haze ([`cinema/haze.rs`](../../crates/eng-bevy/src/cinema/haze.rs)), TAA, bloom, and grading.
  - There is currently **no indirect bounce**, **no volumetric fog/shafts**, **no local point/spot lights**, and **no suspended dust**. As noted in [`crates/eng-bevy/src/cinema/file.rs`](../../crates/eng-bevy/src/cinema/file.rs), sky light is not occluded by roofs or walls yet, so interiors are currently as bright as open decks.
- **How it relates to planned jobs:**
  - **L5 (Bounced light, M2 Part 2)** currently focuses on precomputed sky-visibility probes relit live + moving sail occlusion + captured reflections. Extending L5 to handle **sky occlusion + sunlit-surface 1st-bounce + local practical lights** would cover both decks and enclosed interiors (ship cabins, gun decks, boathouse, and buildings in non-ship games from M3+).
  - **L18 (Lamps, fog and night, M2 "Later")** currently covers outdoor sea fog banks, lanterns, moon and stars (plates 4 and 8 of [LOOKDEV_BRIG_SUBSYSTEMS.md](../../docs/LOOKDEV_BRIG_SUBSYSTEMS.md)). Interior/aperture sun shafts and dust in suspension are **not** currently listed in L18.
  - **Smoke & fire are separate:** billowing cannon smoke lit from inside, muzzle flashes, and fire live in **Milestone 5** ([OUTLINE-M4-M6.md](../../docs/specs/OUTLINE-M4-M6.md#5-breaking-things-and-crew), plate 5).

## Cross-references to existing docs and unmerged PRs
- **Plan & decisions:**
  - [LOOK-PLAN.md](../../docs/specs/LOOK-PLAN.md) — starting budgets (plain M1 Beautiful 30 fps / Smooth 60 fps, RTX 4090 4K 60 fps) and "one world on every machine".
  - [SPEC-M2-one-breathtaking-scene.md](../../docs/specs/SPEC-M2-one-breathtaking-scene.md) — L5, L18, and "Later" boathouse interior.
  - [ADR-009](../../docs/decisions/ADR-009-the-look-comes-first.md) — Forward+ rendering, no ray-tracing requirement (Bevy 0.20.1 Solari skips water, wet hulls, skin, hair, and local lights).
  - [ADR-004](../../docs/decisions/ADR-004-gpu-less-dev-and-fidelity-tiers.md) — all M1 timings are estimates until measured on real hardware.
  - [LOOKDEV_BRIG_SUBSYSTEMS.md](../../docs/LOOKDEV_BRIG_SUBSYSTEMS.md) — notes Bevy `VolumetricFog` + `VolumetricLight` + `FogVolume` for plates 1 and 4.
- **Unmerged / unreviewed PRs worth cross-referencing before building:**
  - **PR #61 (`gemini/m2-eng-irradiance`):** standalone Bevy-free `crates/eng-irradiance` with SH9 irradiance, CPU BVH sky-visibility + 1st-bounce surface transfer baking, live relighting (reported ~0.1 ms CPU for 256 probes), and local point lights—already tested on closed rooms and warm alcove bounce. *Unreviewed and not wired into `eng-bevy`.*
  - **PR #55 (`gemini/m4-eng-optics`):** standalone `crates/eng-optics` with Koschmieder fog extinction and Henyey-Greenstein scattering parameters. *Unreviewed.*
  - **PR #109 (`gemini/props-interior`):** 8 circa-1800 interior/architectural props (tables, benches, shutters, doors, hearth) useful if we test an interior scene. *Unreviewed.*

## Candidate Bevy 0.20.1 approach (M1 → RTX 4090, Forward+, no RT required)
1. **Indirect / bounced light (L5 scope):** precomputed room-local or ship-local irradiance/transfer probes relit live from the current sun direction (plus local point lights and SSAO). On moving/rolling ships, probes must stay in **ship-local coordinates** and relight dynamically as the hull turns relative to the sun (matching the 2-job trial already planned at the start of L5).
2. **Volumetric sunbeams (L18 / interior scope):** Bevy 0.20.1 `VolumetricFog` + `VolumetricLight` on the sun + tight `FogVolume` regions around windows, cabins, gun ports, or fog banks, stabilized by TAA.
3. **Dust in suspension:** lightweight camera-local drifting sprites (e.g., 500–2,000 motes) tested against the sun shadow map so motes only catch light inside sunlit shafts, paired with subtle 3D density noise inside `FogVolume`.
4. **Aperture shadows:** reuses existing cascaded shadow maps, with tight near-cascade reach indoors so fine occluders (blinds, mullions, gratings) slice both surface shadows and volumetric shafts cleanly.

## Rough performance estimates (not measured on real hardware)
Compared against [LOOK-PLAN.md starting budgets](../../docs/specs/LOOK-PLAN.md#starting-budgets) (M1 Beautiful: `33.3 ms` @ 30 fps at 1280×800; M1 Smooth: `16.7 ms` @ 60 fps at ~1024×640; RTX 4090: `16.7 ms` @ 4K 60 fps):

| Piece | Est. M1 Beautiful | Est. M1 Smooth | Est. RTX 4090 | Risk / Note |
|---|---|---|---|---|
| Indirect probes + SSAO | ~1.5–3.0 ms | ~0.8–1.5 ms | ~0.5–1.5 ms | Fits inside existing `4.5 ms` "Light, bounce, occlusion" line if probe-based. Real-time SSGI/RTGI would blow M1 budget. |
| Volumetric sunbeams (`VolumetricFog` + `FogVolume`) | ~1.5–3.5 ms (16–32 jittered steps) | Off or ~0.5–1.0 ms (tight interior volume) | ~0.5–1.0 ms (64 steps) | **Watch closely on M1:** Bevy 0.20.1 marches rays per pixel (not froxel-cached), so full-screen/high-step fog can spike to 5+ ms. Bounded volumes and step-count tuning are essential. |
| Dust motes in suspension | ~0.2–0.5 ms | ~0.1–0.2 ms (or off) | < 0.1 ms | Very cheap; high visual payoff indoors and in backlit haze. |
| Aperture shadows | ~0 ms extra | ~0 ms extra | ~0 ms extra | Reuses budgeted shadow cascades (`3.5 ms` M1 Beautiful). |

**Indoor vs. outdoor M1 note:** Indoors (boathouse, ship cabins/gun decks, land buildings), the sea (`4.5 ms`) and planar ship mirror (`3 ms`) are not drawn—freeing ~7.5 ms on M1, so all three pieces should fit comfortably. Outdoors with ship + sea + mirror + clouds all on screen, M1 Beautiful is already near `27.5 / 33.3 ms`, so outdoor volumetrics must stay bounded/optional under the quality governor (L14).

## Open questions to assess before committing
1. **Worth doing?** After the Milestone 2 decision point, do we want interior sun-bounce + window/hatch volumetric shafts + suspended dust as an official engine goal?
2. **Placement in the schedule:** Keep volumetric shafts & dust in **M2 "Later"** alongside L18 and the boathouse interior, or pull a small shafts+dust slice forward right beside **L5** in M2 Part 2?
3. **Reuse PR #61 (`eng-irradiance`) or start smaller?** Review PR #61 before writing L5 to see whether its 1st-bounce transfer & local-light solver fits our moving-ship + interior needs cleanly.
4. **M1 outdoor volumetrics cutoff:** Should volumetric sunbeams be interior/bounded-volume only on plain M1 (and full-scene on 4090), or do we test a custom half-res / froxel pass if Bevy's per-pixel `VolumetricFog` is too heavy on real M1 numbers?
5. **Reference licensing:** If we want visual reference plates in the repo for this look, supply licensed/CC0 photos or original look-dev renders (never unlicensed screenshots).
