# Holes, flooding, fire and smoke

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Brick 5 of the [engine plan](../ENGINE-PLAN.md), then [Milestone 5](../OUTLINE-M4-M6.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

A small wooden shed with one stone wall, on land. Light one corner, then knock a hole.
- Fire: M454, M457, M469, and only the first half of M490 (whole parts heat their neighbours).
- Consequences: M451, M452. Plus M456, M461.
- You'd see: fire goes from part to part. Wood burns, stone doesn't. The hole is on the list with its true place and size. Saving mid-fire gives the same ending.

**Do the hole first, without fire.** It is brick 5. Second trial: the same hole under water (M453, M455).

## Must be built together

- **M451, M452, M203, M208 with breaking (brick 4):** the hit makes the hole and writes it down once.
- **M453, M455, M475, and M460 for the weight:** water in rooms, else it is counted twice or weighs nothing.
- **M454 with brick 3:** one text file for each material.
- **M464 and M468 with M438:** fire weakens, breaking decides.
- **M459, M481, M409 and M326:** one owner for wet, burnt and broken surfaces.
- **M480, M477, M489:** smoke height, seeing and breathing. M479 is the bigger form of M480.
- **M466, M473:** everything in the thing's own space.

## Can wait or be split off

- **Consequences, flooding, fire and smoke are four milestones,** in that order. Fire and flooding don't need each other.
- Smoke drawing is parked: M471, M483, M498, M500.
- M465, M470, M479, M491, M492, M494 to M497.
- Echo (M487) and sound through doors (M474) can be done any time after M452.

## Decide before starting

- **Whole parts (M490), small cells (M458) or a running front (M495)?** Burn the shed by parts. Try cells only if it looks jumpy.
- **Room levels (M455, M472) or the detailed water (M493)?** Same hole, both ways.
- **M481 or the scars of M409?** Test one plank that is wet, burnt and cut, then saved.
- **M460: change the physics library?** `set_shape` already accepts a new weight (`structure.rs:235`), but refuses moving things with joints. See M422, M354.
- **How fast does wood burn?** Real beams take an hour. The owner should choose the time scale.

## Wrong or risky in the research

- **The biggest:** M452 says not to build a shared room crate. Eleven other ideas still name one: M455, M458, M459, M462, M466, M470, M474, M479, M480, M492, M500. Read "eng-topology" as the list of openings only.
- M467 and M494 cut water and sunbeams with light's rooms.
- M455 doesn't keep the amount of water exact and forgets trapped air. M453's limit deletes water trapped high in a ship.
- M487: its stone hall would echo about ten seconds, not 2.8.
- M496 stores whole millimetres but needs parts of one.
- M484 uses the limit for pain. Wood needs about three times that heat.
- M463 solves a stutter that light doesn't have: it runs in the background already (`indoors/mod.rs:560`).
- Budgets are guesses.

# Every idea

## One list of consequences

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M451](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m451--brick-5-canonical-deterministic-consequence-event-bus-openingchanged--partdetached--masschanged) | Every hole, lost part, change of weight or fire goes on one sorted list. Water, light, sound and minds read it. | First | events, openings, saving | Heart of brick 5. One list with M203 and M403. What follows from an event comes a step later, so nothing loops. |
| [M452](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m452--simulation-owned-walls--fixed-step-exact-geometric-opening-list-deferred-compartment-graph) | The simulation keeps the walls and a list of openings: where, which way, how big, how high. The hit writes it. | First | openings, events, saving | As agreed. But many ideas here treat this as a shared room crate, which it says itself not to build yet. |
| [M462](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m462--incremental-dirty-aabb-solidwalls-cached-partid-solids--local-union-find-portal-diffing) | After a hit, redo only the walls near the hole, not the whole building. | Next | openings, changing shape | Measure the full rebuild first. Uses rooms from a crate that doesn't exist; each system updates its own. |
| [M466](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m466--unified-static-building--moving-carrier-enclosureid-coordinate-frame) | A house and a moving ship use the same indoor code, always in the building's own space. | Next | rooms, openings | Take that rule from the start. Links between two touching buildings can wait. Same idea as M225 for walking. |

## Water coming in

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M453](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m453--zero-double-count-buoyancy-flooding-partition-hullfloat--internal-flood-weight) | Count water that has come in once: either as weight inside the hull or as lost lift, never both. | Next | rooms, saving | Before M455 or M493. loose.rs already has such a rule. The limit at the outside waterline would delete water trapped higher up. |
| [M455](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m455--directed-compartment-portal-orifice-flow-linearized-dae-flooding-ruponenlee--regularized-m-matrix-laplacian) | Each room has one water level, and water runs through the openings by height difference. | Next | openings, rooms, saving | Simplest of M455, M472, M493. Move water by flow through openings, else it doesn't add up. Trapped air is missing. |
| [M467](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m467--dynamic-runtime-interior_mask-carve-belongs-clipped-floodplane--underwater-lensfog-waterline-trigger) | Draw the rising water inside a room, cut to its shape, and change the view when the camera goes under. | Next | rooms, openings | After M455. It cuts with light's room numbers, which aren't the flood's rooms. Water drawing is parked, so keep it plain. |
| [M472](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m472--hybrid-two-tier-flooding-compartment-graph-mass--ray-clipped-ballistic-breach-jet-streams) | Add a visible jet through the hole to the simple room levels, stopping at the first thing it hits. | Next | openings, events | M455 with a picture, so build right after it. Rival of M493. |
| [M475](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m475--analytical-free-surface-moment-i_fs-clipped-wedge-centroid--pendulum-slosh-dynamic-delta-gm) | Water sloshing to the low side makes a ship or tanker tip further. | Next | rooms, saving | After M455 and M453. Small, and one big reason why flooded ships capsize. |
| [M486](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m486--coupled-floodwater-extinguishing-floating-oil--semi-implicit-hydrodynamic-immersion-drag) | Rising water puts out fires, slows wading people and carries loose things. Burning oil floats on top. | Next | events, strength, rooms | After M455. Its gentle way of braking light things is worth keeping. Swimming belongs to domain 01. |
| [M493](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m493--live-incremental-breach-door-punching-in-eng-simsrcloosers-tank) | Open a hole in the detailed sloshing water that is already on deck. | Test | openings, rooms, saving | Rival of M455 and M472, much heavier. At most one or two ships. Never the same room twice (M453). |

## Catching fire and spreading

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M454](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m454--data-driven-materialron-combustion--pyrolysis-property-cards) | How each material burns, chars, smokes and dampens sound stands in its text file. | First | materials | Extends brick 3's file. Start with four or five numbers, not all seventeen. |
| [M457](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m457--zero-cost-untouched-fuel-ledger--lazy-sparse-thermal-chunks) | Things that never got warm cost nothing and save nothing. Heat is stored only for parts a fire has reached. | First | less far away, saving, changing shape | Needs part numbers that don't change when another part is removed. |
| [M458](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m458--sparse-active-frontier-u64-bitboard-wind-advected-fire-ca-interior-coal-coarsened) | Fire creeps through small cells of a burning thing, faster with the wind and upwards. | Test | wind, materials, changing shape | Rival of M495 and of plain burning by parts in M490. Only for things seen close. Wants stable cells after breaking. |
| [M459](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m459--unified-wetness-latent-heat-quenching-rain-spray--loose-water-suppression) | Rain, waves and buckets wet a surface, and that water must boil off before it can burn. | Next | materials, saving, events | No surface wetness found in eng-sim; the simulation must own it. One wetness with wet cloth (M326). Its rain figure is right. |
| [M468](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m468--eurocode-5-charring-depth--smooth-ramped-insulating-char-layer-ode) | Wood chars slowly from outside in, and the black layer protects the rest, so thick beams last longer. | Next | materials, saving | After M469. Feeds M464. Real speed is under a millimetre a minute, so a game needs a time scale. |
| [M469](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m469--lumped-capacitance-arrhenius-thermal-ignition-integrator-biot-regime--22-implicit-rc-network) | A surface warms up, stores heat and catches fire when hot enough, so cloth lights fast and thick oak slowly. | First | materials, saving, one blow | Core of every fire variant. Start with one or two temperatures for each part. Leave lightning and sparks for later. |
| [M473](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m473--moving-carrier-local-space-fire-grid-with-world-wind-transform--damköhler-blow-off) | Fire on a cart or ship stays in that thing's own space and feels its own headwind, which can blow it out. | Next | wind, saving | Same rule as M466. Keep it from the start, though the land trial stands still. |
| [M478](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m478--deterministic-ballistic-firebrand--ember-spotting-transport-albinikoo-full-chord-raycast) | A few glowing embers fly with the wind and can light dry things further away. | Next | wind, materials, saving | After spreading works. Strong effect for little work. Most sparks stay pure picture. |
| [M481](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m481--multi-floor-generalized-4-channel-surface-state-atlas-wet-char-soot-breached--uv2-qa-fallback) | One set of small pictures stores where each surface is wet, charred, sooty or broken. | Test | saving, changing shape, less far away | Rival of today's painted marks and M409's scars. Decide with breaking on one record. Copies share picture places, so it needs a fallback. |
| [M484](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m484--sparse-staggered-radiative-view-factor-kernel-stefan-boltzmann-disk-air-gap-ignition) | A big fire heats things a few metres away unless something stands between them. | Next | materials, less far away | After M469. Its limit is about pain; wood needs roughly three times as much heat to catch fire. |
| [M485](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m485--wind-tilted-convective-flame-envelope-kilowatts-heskestad--ceilingoverhang-impingement) | Flames lean with the wind and light what hangs above or behind them. | Next | wind, materials | After M469. Its flame height rule needs kilowatts, not watts. Together with M484 it may replace small cells. |
| [M490](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m490--dual-scale-macro-part--micro-cell-sim-invariant-lazy-fire-promotion) | Burn whole parts first, and use small cells only where a part carries weight or has holes. | First | changing shape, less far away, saving | Build only its first half: parts heating their neighbours. That is the simplest fire. Small cells (M458) must win a trial. |
| [M495](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m495--elliptical-huygens-rothermel-dynamic-progress-surface-graph-fire-front-tracking) | Fire over open land runs as a front, longer with the wind and uphill (Rothermel). | Test | wind, materials, less far away | Rival of M458, for grass and forest. Not needed for one house. |
| [M496](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m496--mass-conserving-gravity-drained-liquid-fuel-pool-spreading--slope-advected-fire-trails) | Spilled oil runs downhill as a thin film and burns where it flows. | Later | materials, saving | Stores depth in whole millimetres, but needs parts of one. Loose water exists already, so look there first. |
| [M497](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m497--pressurizedenergetic-vessel-thermal-cook-off--bleve-style-blow-coupling) | A closed barrel in a fire builds up pressure, hisses and bursts. | Later | materials, one blow, events | After bricks 3 and 4. The blast itself is one blow, as in domain 09 (M447). |

## Saving, tests and speed

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M456](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m456--unified-brick-5-delta-compressed-bit-exact-savereplay-snapshot--32-kb) | Save only what differs from the untouched scene: fire, water levels, openings, wetness, weights and waiting work. | First | saving | From day one, item by item, one format with M408. Saving refuses worlds with joints today, so fix that first. |
| [M461](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m461--one-enclosure-four-disasters-analytical-oracle-land-first-validation-suite) | One small room with four known answers: fire, smoke, water, and light and sound through a hole. Tests compare with them. | First | - | Begin with the fire and hole parts. Check the expected numbers first: those for echo in M487 are wrong. |
| [M465](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m465--deterministic-frame-budget-consequence-priority-queue-zero-spike-freeze) | When many holes appear at once, urgent things happen now and the slower ones over the next few steps. | Later | events, saving | Only when measured spikes ask for it. Light isn't simulation, so it needs no repeatable queue. |
| [M491](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m491--simd-soa-64-cell-thermal-brick-diffusion--branchless-non-fma-burn-kernel) | Work out many small fire cells at once with the processor's wide instructions. | Later | less far away, saving | Only a speed-up for M458, if that wins. Rust doesn't merge the sums by itself, so that danger is overstated. |

## Weight and strength

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M460](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m460--parallel-axis-mass-com--inertia-tensor-delta-updater-burn-detach--flood) | When a part burns, falls off or fills with water, weight and balance change at once without rebuilding the body. | Next | changing shape, joints, saving | Checked: sim.rs:541 uses the scenario's fixed weight. set_shape already takes a new weight, but refuses moving things with joints. Same patch as M422, so decide once (ADR-012). |
| [M464](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m464--decoupled-thermalweakening-event-emitter-eurocode-woodsteelcloth-degradation) | Fire only reports how much weaker a beam, rope or sail has become. Breaking decides when it fails. | Next | materials, events, changing shape, joints | Good border between fire and breaking. M438 is the breaking side of it. After bricks 2 and 4. |

## Light and sound through openings

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M463](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m463--local-portal-graph-incremental-eng-lightrooms--solver-re-flood-zero-full-grid-sort--in-place-bvh-refit) | Daylight through a new hole is worked out only near the hole. | Next | openings, less far away | Checked: light already runs in the background (indoors/mod.rs:560), so a slow update means late light, not a stutter. Measure before touching it. |
| [M474](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m474--portal-graph-acoustic-diffraction-cached-single-source-dijkstra--utdmaekawa-replacing-9-ray-spacers) | Sound finds its way through doors and holes, and seems to come from the opening. | Next | openings, rooms, materials | Checked: space.rs shoots up to nine rays a sound and gives no direction. Share the rule with M238. |
| [M482](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m482--clustered-blackbody-firelight-proxies-with-gpu-kolmogorov-flicker--2-hz-room-gi-injection) | Many flames together shine as at most sixteen flickering lamps. | Next | less far away | Lamps without shadows shine through walls, a known limit in LATER.md. Flicker only in drawing. |
| [M487](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m487--live-sabine-eyring-enclosure-rt60--4-line-hadamard-fdn-reverb-on-roofwallwindow-breach) | A stone hall echoes, and stops echoing when its roof falls in. | Next | rooms, openings, materials | Checked: no echo in eng-audio at all. Its test numbers are wrong: this hall rings about ten seconds, not three. |
| [M488](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m488--orifice-flow-hydro-acoustic-synthesis-endless-stream-slots--submergence-low-pass-muffling) | Hear water rush through a hole, louder when bigger, and everything dull under water. Sounds move with their ship. | Next | openings, events | Moving sounds and the dull underwater sound are useful without flooding. The water sound comes after M455. |
| [M494](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m494--dynamic-breach-aperture-area-light-belongs-masked--analytic-sun-shaft-portal-injection) | Sun through a new hole draws a visible beam and lights the floor. | Later | openings, rooms | Cuts with light's room numbers. The light plan and fog may give this without extra lamps. |

## Smoke and air

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M470](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m470--compartment-oxygen-depletion-ventilation-factor-a_osqrth_o--backdraft-trigger) | A closed room runs out of air and the fire dies down. Opening the door can make it flare out. | Later | rooms, openings, events | Fire going out without air is the cheap half. The burst comes after M479 and needs clear warning. |
| [M471](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m471--multi-layer-lagrangian-smoke-parcels--ceiling-jet-proxy-quarter-res-bilateral--dual-species-sootsteam) | Smoke is a limited number of soft puffs that rise, drift and carry soot or steam. | Test | wind, less far away, saving | Rival of M498. Smoke drawing is parked in LATER.md. The amounts of smoke are still needed for M477. |
| [M479](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m479--two-zone-lumped-compartment-enclosure-fire-model-cfastquintiere-dual-regime-entrainment) | A burning room has a hot layer above and cool air below, until everything in it catches fire (two-zone model). | Later | rooms, openings, materials | Full form of M480, with the same layer, so plan both as one. After outdoor fire. Needs rooms of its own. |
| [M480](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m480--alpert-two-region-ceiling-jet--stratified-two-layer-smoke-interface-descent) | Smoke gathers under the ceiling, sinks, and flows out through the top of the door. | Next | rooms, openings | Can come without M479 in a simple form. Makes crouching useful, with M477 and M489. |
| [M483](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m483--symmetric-carrier-local--world-space-smoke-handoff-across-breached-portals) | Smoke inside a moving ship moves with it, and drifts freely once it is out. | Later | openings, rooms, wind | Only with M471. Smoke is parked. |
| [M492](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m492--unified-multi-zone-contam-cross-draft--buoyancy-stack-effect-ventilation-network) | Wind and warm air blow through a building, so an open roof makes it draw like a chimney. | Later | wind, rooms, openings | After M479 and M480. A simple draught between two openings gives most of it. Decide with M266. |
| [M498](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m498--sparse-active-brick-volumetric-froxel-smoke-raymarching-1287248-m1-pro--1609064-4090) | Draw smoke as a volume in the camera's view, so beams of light show in it (froxels). | Later | less far away | Rival of M471. Smoke drawing is parked. Only drawing, so it can be swapped at any time. |
| [M499](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m499--buoyant-thermal-updraft-columns-verified-heskestadg981-published-to-eng-aero-d06) | Large fires make rising air that lifts birds, sails and embers. | Next | wind, events | Small once there is one wind that all ask (M253). Its corrected formula adds up. |
| [M500](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m500--obstacle-slip-smoke-deflection-via-eng-topology-width-gradient--shut-face-crossing-projection) | Smoke slides along walls and round corners, not through them. | Later | rooms, openings | A known limit in LATER.md. Reads light's room grid, which the simulation may not use. |

## Harm and what minds are told

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M476](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m476--event-driven-navportaldelta--hazard-cost-broadcaster-to-moving-frame-navmesh-d05) | Tell the walking map about new openings and about rooms that became dangerous. | Same | openings, events, minds | Same as M208 for openings and M224 for dangers. Keep its rule against sending changes too often. |
| [M477](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m477--beer-lambert-smoke-optical-depth--deterministic-sightline-occlusion-facts-for-ai-d05) | How well one can see through smoke is worked out by the simulation, so minds are blinded as players are. | Next | minds, rooms | Needs smoke amounts from M471 or M480. Goes with M220 and M248. |
| [M489](../../research/next-systems-500/domains/10-fire-heat-consequence-coupling.md#m489--iso-13571-fractional-effective-dose-fed-toxic-smoke--radiant-heat-hazard-volumes) | Say how much heat and smoke reach a person's head, as plain numbers. The game decides what that does. | Next | strength, minds, events | Crouching helps only with M480. Same names as the injury numbers in domains 02 and 03. |
