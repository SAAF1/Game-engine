# Marks, tracks and effects

- **Status:** Proposed. Smoke, splashes, rain and simple shot holes exist. The rest isn't built, tested or promised.
- **Belongs to:** Marks and chips go with bricks 3 and 4 of the [engine plan](../ENGINE-PLAN.md), Milestone 5. Ground tracks need the land of [Milestone 6](../OUTLINE-M4-M6.md). Water and smoke are parked, so nothing here changes them.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

In the land sandbox and on one moving ship. IDs: W402, W404, W417, W418, W447.
- **Wall:** 1,000 shots at a house and a hull. The marks stay in place while the hull rolls, and the picture hardly gets slower.
- **Hit:** one hit throws chips and dust. Stone, wood and soil differ, with no weapon named.
- **Twice the same:** play to second five, or jump straight to it. Both pictures must match.
- **Save:** save after 500 shots and load. The same marks are there.

Then tracks: walk a loop, leave, come back. The footprints are still there.

## Must be built together

- **W404 with M403, M404, W448 and W364:** one hit, one material file, one record of the mark.
- **W404 with M409, M421 and M456:** marks follow parts that move or break off, and are saved with them.
- **W432 or W433 with W108, W109, W366 and W444:** one record of pressed ground in the simulation. Every picture of it can be made again from that record.
- **W412 with W110, W363 and M459:** one wetness, owned by the simulation.
- **W409 with W131, W132, M468 and M481:** one layout for burnt, wet and broken.
- **W450 with W120, W199, M287 and M447:** one blast for push, dust, plants and sound.

## Can safely wait or be split off

Craters (W406, W407), snow and ash (W437, W439), wheel spray (W408, W428), swirls (W427), ribbons (W431), cloud tricks (W415, W423, W426), far tracks seen from the air (W435, W449).

What must stay possible: a mark knows its object and part, a hit carries speed, size and energy, and a track has a width, a depth and a time.

## Decide before starting

- **Bits without memory, or W413's store of living bits.** This rival is missing from the research. Our smoke, splashes and rain work out each bit's place from its birth and the time, so a moment looks the same however you got there. That keeps test pictures and replays honest. W413 remembers bits from picture to picture, and W425, W429 and W431 build on that. Our favourite is W418 with worked-out flight. It loses if bouncing chips or long trails look wrong without memory.
- **W402, W401 or W403 for marks on things.** Flat pieces laid on the surface, marks projected onto it, or a small picture for each object. Test 32 and 1,000 hits on a rolling hull. Flat pieces lose if they float, flicker or cost more than 0.3 ms.
- **W432, W433, W434 or W435 for drawing tracks.** Test one walk of 2 km away and back. Any that loses the tracks is out.
- **W415 or W414 for thick dust.** Only after W447 shows that dust is too slow.

## Wrong or risky in the research

- **W432:** clears new ground at its edge, so tracks vanish when you walk away and never return. It needs refilling from the saved record.
- **W437:** its formula adds snow to depth, so a 10 cm rut under 3 cm of snow becomes 13 cm. If it means height instead, the rut fills and then grows into a ridge. Either way it needs a stop at level ground.
- **W409:** its formula says how deep heat goes into wood, not how wide a burn is. A 30 cm mark would take 42 hours.
- **W450:** has a huge pressure before the blast arrives. It must be zero until then.
- **W403:** gives 23 cm for each dot on a 30 m hull, too coarse for a musket ball.
- **W442:** its four tiles cover 256 square metres. A deck of 40 by 10 m is 400.
- **W422 and W427:** divide by zero when a bit is at rest, or in the middle of a swirl.
- **W402:** says 1,000 holes cost 1,000 draws. They share one shape and one material, and Bevy draws such copies together. What they do cost is 1,000 objects and their shadows.
- **W440 and W407** make depth you can see but not step in. M409 and W032 must say when a mark becomes real.

**Checked and true:** marks are small objects with no upper limit, attached to what they hit, and may sit up to 15 cm off (`crates/eng-bevy/src/marks.rs`). They also go into the shadow maps, which they needn't. Only pictures know what is wet (`crates/eng-bevy/src/surface/wet.rs`). Our card pays 3 ms for long picture lists, so those are switched off (`crates/eng-bevy/src/lib.rs`).

# Every idea

## Marks on things

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W401](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w401--forward-clustered-obb-decal-evaluation-via-standalone-frustum-grid-compute-pass) | Marks are projected onto whatever is there, so they wrap around corners and rough stone. | Test | surface marks, less far away | Rival of W402 and W403. Checked: Bevy's own version needs the long picture lists we switched off, and is off on Macs anyway. Ours would be new work in every surface shader. |
| [W402](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w402--single-draw-instanced-surface-snapped-decal-mesh-pool-direct-marksrs-replacement) | All small marks are kept in one list and drawn in one go, with an upper limit. | First | surface marks, less far away | Smallest step from `marks.rs`. Its claim of 1,000 draws is wrong: copies with one shape and material are drawn together. The 1,000 objects are true. Leave marks out of the shadow maps. |
| [W403](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w403--demand-allocated-object-space-damage--weathering-atlas-for-dynamic-bodies) | Each large object gets its own small picture of its damage, painted as it is hit. | Test | surface marks, materials, saving | Sum wrong for ships: 128 dots over 30 m is 23 cm each. Good for soot and wet, not for holes. Choose together with M481. |
| [W404](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w404--deterministic-body-local-surfacemark-ring-buffer-in-eng-sim-bit-packed-48-b) | The simulation keeps a short, saved list of marks with place, size, kind and time. | First | surface marks, saving, one blow | Sum right: 48 bytes each. Needs the part's lasting name (M401), so marks go with a broken plank. The list drops the oldest first. |
| [W405](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w405--screen-space-derivative-normal-clipped-decal-projection-anti-stretch--open-port-fix) | Marks stop at corners and don't hang in the air across an open gun port. | Next | surface marks, openings | Today's holes already skip open ports, with a test in `marks.rs`. Only needed if W401 wins. |
| [W406](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w406--ballistic-cratering-pi-group-scaling-law-for-impact-craters--scars) | The size of a crater follows from the energy of the hit and the kind of ground. | Later | ground, materials, one blow | M413 to M415 already decide depth in wood and stone. Use this for soil only, together with W032. |
| [W407](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w407--tangent-space-parallax-occlusion-mapped-pom-crater--gouge-decals) | Small craters look deep when seen from the side, without real depth. | Later | surface marks, materials | Same trick as M409's groove shader: build one. A real opening is M415's job. |
| [W408](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w408--tribological-flash-temperature-rubber-skidmark--tire-smoke-coupling) | Locked or sliding tyres leave dark strips and smoke as they heat up. | Later | vehicle, surface marks, roads | Needs W357 and W358 for heat and slip. The strip itself can use the same tracks as W111. |
| [W409](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w409--semi-infinite-solid-heat-conduction-scorch--char-halo-model) | A burn has a black middle and a soft brown edge that grows while the fire lasts. | Next | surface marks, materials, saving | Sum wrong: that formula gives depth into wood, 6 mm in a minute. Width must come from the reach of the flame. Depth belongs to M468. |
| [W410](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w410--single-texture_2d_array-astc-66--bc7-decal-mega-atlas-one_sky-safe) | All pictures of marks sit in one stack, so any mix can be drawn together. | Next | surface marks, materials, loading | Sum right: about 40 MB for 32 kinds, 20 for 16. Start with 8 and a smaller size. Respects our 3 ms finding. |
| [W411](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w411--importance-weighted-o1-bucketed-decal-eviction-with-smooth-alpha-attenuation) | When there are too many marks, small, old and far ones fade first. | Next | surface marks, less far away | Fine for what is drawn. The simulation's own list must never depend on where someone looks. |
| [W412](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w412--cumulative-rain-weather-erosion--wet-darkening-of-active-decals) | Rain slowly washes off soot, dust and blood, faster on open and steep faces. | Next | surface marks, materials, saving | One total for all rain is wrong here: our rain differs by place. The simulation needs its own wetness first (M459). |

## Bits, dust and sparks

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W413](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w413--unified-soa-indirect-compute-gpu-particle-pool-000-ms-idle-fast-path) | The graphics card stores and moves 65,000 bits of dust, sparks and chips. | Test | particles, less far away | Sum right: 3 MB. But it remembers, so a moment depends on how you got there. Rival: worked-out flight, as in our smoke. |
| [W414](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w414--quarter-res--half-res-nearest-depth-bilateral-upsampled-soft-particles) | Dust is drawn at half size and laid softly over the picture. | Built | particles, less far away | `smoke/draw.rs` and `smoke.wesl` do this for smoke, soft edges included. Let dust join that pass instead of adding another. |
| [W415](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w415--compute-1616-tile-binned-front-to-back-particle-compositor-packed-u32-indices) | A compute program mixes thick dust tile by tile and stops once nothing shows through. | Test | particles, less far away | Rival of W414. Only try it if W447 shows thick dust breaking the frame. Memory sum is right. |
| [W416](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w416--offline-tight-convex-hull-cutout-meshes-68-gon-for-particle-flipbooks) | Cards for bits are trimmed to their picture, so less empty space is drawn. | Same | particles, plants | W137 and W258 are the same tool step. Smoke cards are a rounder fit already, so gain there is small. |
| [W417](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w417--opaque--early-z-instanced-micro-mesh-pool-for-solid-clods-gravel--debris) | Chips, clods and splinters are tiny solid shapes, not see-through cards. | First | particles, materials, plants | Suits our card. The small bits beside M416's two to four real pieces. Let them end on the ground, not pop away. |
| [W418](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w418--stateless-sim-to-gpu-emitter-descriptors-vfxburst--vfxstream) | Any hit, wheel, fire or cook pot asks for a burst or a steady stream with one plain record. | First | particles, events, materials | Smoke already has such a record (`eng_sim::Blown`). Sum slip: a stream needs about 90 bytes, not 64. Contains place, direction, speed, amount and time. |
| [W419](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w419--per-particle-single-fetch-eng-light-probe--smokeflashes-lighting-cache) | Light is worked out once for each bit, not for each dot of it. | Next | particles | Our smoke does this for sky and flashes at the card's corners, so copy that. Large puffs still need several points. |
| [W420](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w420--6-way-directional-lightmap-sprite-shading-for-dust-smoke--plumes) | Dust and smoke cards are lit properly from any side. | Built | particles, materials | `smoke.wesl` already shows stored pictures lit from six sides. Dust needs only its own pictures. |
| [W421](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w421--aeolian-saltation--suspension-dust-emission-model-bagnold--shao-friction-velocity) | Wheels, feet, gusts and rotors raise dust only where the ground is dry and loose. | Next | particles, ground, wind | Good rule: one speed of air at the ground, whatever makes it. Needs wetness (M459) and one material file. |
| [W422](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w422--multiphase-schiller-naumann-drag--stokes-relaxation-in-gpu-particle-compute) | Light bits slow down and drift, heavy ones fly on. | Next | particles, wind | Sum trap: it divides by zero at rest. For slow bits there is an exact formula, which suits worked-out flight. |
| [W423](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w423--double-henyey-greenstein-atmospheric-aerosol-mie-phase-shading) | Mist and dust shine when the sun is behind them. | Later | particles | Smoke already lets sun through. Compare pictures first; it may only need a different number. |
| [W424](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w424--energy-conserving-velocity-stretched-motion-blur-sparks--splashes) | Sparks are drawn as short streaks along their path. | Next | particles, one blow | Also gives W389's sparks under a scraping car. The streak's length must follow a fixed time, not how fast we draw. |
| [W425](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w425--screen-space-depth-buffer-particle-collision--restitution-bounce-origin-rebase-safe) | Bits bounce off what is visible on the screen, without physics. | Doubt | particles, camera rig | What happens depends on where you look: turn away and chips fall through the floor. Asking physics once for a landing place is steadier. |
| [W426](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w426--hard-per-tile-overdraw-budget-clamping-k--8-with-transmittance-compensation) | At most eight layers of dust are drawn in any one spot. | Later | particles, less far away | Sum right. A useful ceiling against a bad moment, but it needs W415 or a similar sorting step. |
| [W427](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w427--analytic-vortex-ring--horseshoe-wake-rotorvehicle-advection-field) | Rotors, blasts and trucks swirl the dust around them. | Later | particles, wind, vehicle | Sum trap: divides by zero in the middle of a swirl. Swirls should be sources in the wind (M286, M287), so grass feels them too. |
| [W428](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w428--terramechanics-wheel-slip-roostertail-trajectory--mass-flux-model) | Spinning wheels throw fans of mud, sand or water. | Later | particles, vehicle, ground | Needs slip and sinking from W357 and W361. Works through W418, so nothing special is needed now. |
| [W429](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w429--atomic-single-pass-compute-floating-origin-rebasing-for-live-gpu-vfx-buffers) | Living bits move along when the world's zero point shifts. | Later | origin, particles | Right, but needed only if W413 wins. Worked-out bits start from a world place and are safe by themselves. |
| [W430](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w430--sub-frame-stratified-emitter-interpolation-anti-beading-at-high-speeds) | Fast things leave an even trail instead of a row of dots. | Next | particles, vehicle | Spread births over the time between two steps. Works with or without W413. |
| [W431](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w431--gpu-ring-buffered-camera-facing-ribbon--trail-strip-generator) | Long trails behind wings, balls or rockets are one ribbon instead of hundreds of cards. | Later | particles, less far away | Good for Flight. Draw it from the saved path of the thing that flew, so it needs no memory of its own. |

## Tracks in the ground

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W432](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w432--toroidal-3-ring-nested-trail--deformation-clipmap-32-m--128-m--512-m) | Three square maps around the viewer hold footprints and ruts, fine close by and coarse farther away. | Test | ground, surface marks, less far away | Same job as W109. As written, tracks vanish once you leave. Dots are 25 cm beyond 16 m, wider than most tyres. Must refill from the simulation. |
| [W433](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w433--sparse-virtual-trail-tile-cache-64-pages-in-2048-2d-atlas-or-raised-layer-limit) | Track maps exist only for the tiles that someone walked on. | Test | ground, surface marks, loading | Sum right: 16 MB. Fits W108's stored tiles best, since both keep only what was touched. |
| [W434](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w434--gpu-spatial-hashed-analytical-capsule-ribbon-trail-buffer) | Tracks are kept as strips and drawn sharp at any distance. | Test | surface marks, ground | Same as W111. Its limit of eight strips in a tile is full before one car has crossed it. |
| [W435](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w435--hybrid-near-clipmap-deformation--far-spline-macro-track-architecture) | A fine map close by, and simple strips for tracks seen from a hill or an aircraft. | Test | ground, surface marks, less far away | Likely the best mix in the end. Memory sum is right. Begin with the near half. |
| [W436](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w436--bekker-wong-terramechanics-sinkage--volume-conserving-berm-stamp-kernel) | Heavy things sink deeper in soft ground and push up a small bank beside the rut. | Same | ground, vehicle, materials | W361 and W362 decide the depth. Sum slip: the bank keeps the soil only if it is 2.9 times as wide as the rut. Some soil just packs. |
| [W437](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w437--snowpack-metamorphism-sintering--wind-drift-rut-infilling-saved-eng-sim-integrals) | Snow, sand and wind slowly fill old tracks. | Later | ground, wind, surface marks | Sum wrong: snow makes the rut deeper, or turns it into a ridge. It must fill and stop at level ground. Our weather has no snow yet. |
| [W438](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w438--batched-compute-oriented-brush-stamp-queue-for-footprints-treads--hulls) | All prints of one step are painted in one batch, each with its own shape. | Next | ground, surface marks | A detail of W432 or W433. Its limit is 2,048 prints a picture, so loading 10,000 takes at least five. |
| [W439](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w439--unified-world--deck-surface-accumulation-layer-snow--ash--sand--mud) | Snow, ash or sand settles on flat tops, stays off covered floors and is missing where people walked. | Later | materials, ground, surface marks | Big change of look for few parts. Keep a free place for a covering layer in M481. Needs snow in the weather. |
| [W440](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w440--tessellation-free-4-tap-central-difference--2-step-parallax-trail-shading) | Ruts look deep and shaded, only where there are tracks. | Next | surface marks, ground | Same shader job as W114. Leave the depth trick out first; the slope and shade may be enough. |
| [W441](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w441--multi-observer-observeranchor-trail-cache-priority--split-screen-support) | Tracks work around several people or cameras at once. | Next | ground, less far away, camera rig | Share one list of places with W046 and W078. Not a player's camera: anything that matters can be on the list. |
| [W442](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w442--carrier-local-2d-deck-space-trail-tiles-for-pitching-vessels--mobile-platforms) | Wet or bloody footprints stay on a moving deck, wagon or train. | Later | surface marks, saving | Sum wrong: four tiles are 256 square metres, a deck may be 400. W403 or W404's marks can do it in the object's own space. |
| [W443](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w443--hierarchical-dirty-tile-bitmask-early-out-000-ms-pristine-terrain-fast-path) | Clean ground skips all track work through one quick check. | Next | ground, less far away | Sums right. Add it with the first track map, since most ground is clean. |
| [W444](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w444--ron-serializable-deterministic-trail--mark-delta-save-format) | Marks and tracks are saved as short text and painted again after loading. | Next | saving, surface marks, ground | Part of M456. Needs a save function in `eng-sim`, which doesn't exist. 10,000 prints need five batches or more, not one. |

## Splashes, blasts and tools

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W445](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w445--multi-regime-worthington-jet--rayleigh-plateau-mudwater-splash-synthesizer) | A step or a ball in mud or a puddle throws a small crown and drops. | Later | particles, materials, ground | Rain already makes rings and drops, and the sea has its own splashes. Needs puddles (W363) first. Water is parked. |
| [W446](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w446--analytic-particle-motion-vector-output-for-taa--upscaler-stability-1707960--25601440) | Fast chips and sparks tell the smoothing step how they move, so they don't smear. | Next | particles, less far away | True need: we do smooth over time. The place a moment earlier is easy to work out with worked-out flight. |
| [W447](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w447--deterministic-xtask-shot-vfx-stress-overdraw-heatmap--lavapipe-ci-gate) | One heavy test scene with everything at once, a picture of what is drawn too often, and figures. | First | picture tests, particles | Build this before any rival. `gputime.rs` has no separate part for effects, so add one. |
| [W448](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w448--data-driven-impactor-target-energy-impact-vfx-matrix-in-materialron) | A text table says which mark, dust, chips and sound belong to a hit on each material. | Next | materials, one blow, particles | Let energy, sharpness and size choose, not a kind of attacker: M403 has no weapon names. One material file with M404 and W364. |
| [W449](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w449--persistent-world-scar-sidecar-tiles-streamed-alongside-heightground) | A battlefield seen from the air keeps its scars at every distance. | Later | surface marks, ground, less far away | Same record as W032 and W404, drawn coarser. Good for Flight; worthless before large land exists. |
| [W450](../../research/world-systems-500/domains/09-unified-secondary-vfx-decals-trails.md#w450--friedlander-blast-overpressure-shock-front-dust--snow-re-suspension-wave) | A large blast flattens grass and sends out a ring of dust. | Later | particles, wind, events | M287 and M447 own the blast. Sum wrong: pressure must be zero before the wave arrives, or it is enormous earlier. |
