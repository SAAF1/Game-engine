# Coasts and loading

- **Status:** Proposed. Nothing here is built, tested or promised, except where a row says `Built`.
- **Belongs to:** [Milestone 6](../OUTLINE-M4-M6.md). Water and waves at the coast wait: `@saaf1` parked water ([LATER](../../LATER.md)).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

A strip of land 10 km long and 1 km wide in tiles of 256 m, a cart, and no pictures at all (W073, W077, W078, W081, W088, W094, W096).
- The cart drives the strip at 5, 15, 60 and 150 m/s. Tiles come and go. It never falls through, and no step takes noticeably longer than the rest.
- The disk is made slow at random. The run ends exactly the same, to the last bit.
- Two carts drive apart. Each has ground under it, and what they share is loaded once.
- A fire left behind has burnt down by the right amount on return. Save halfway, load, and the ending is the same.

Pictures come after that, with W076 and W079. The coast can use the same tiles once water is picked up again.

## Must be built together

- **W073, W077, W078 and W091.** Which tiles are there, in which step they appear, for whom, and what changed in them. This is one agreement with saving.
- **W077 with things that come and go (M153).** A tile that loads makes bodies appear, and names must never be used twice.
- **W081, W082 and W083 with W008.** One way for ground and buildings to get into physics.
- **W091 with W032, W404 and W449,** and with the damage of M406. One list of changes for each tile.
- **W095 to W098 with M206 and W390.** What happens to people, carts and fires far from every player is one rule. Measure from players, never from the camera.
- **W088 with W461 and W351.** Cameras, wheels, placing and climbing all want the same new question to physics.
- **W068, W070 and W071.** One map of the sea floor, joined to the ground map W008. Every other coast idea reads it.
- **W065, W063 and W056.** Tide, surge and current change the same water level and flow. Without one owner they are added twice.

## Can safely wait or be split off

- All waves at the coast (W051 to W064, W066), until water is taken up again. Today's shore looks right in pictures. Only the push on hulls is missing.
- Tides (W065), once the water level is one number that everything asks for.
- Rivers (W067), as a job of their own with W022.
- Fine tuning of memory and disk (W074, W090, W093) until loading exists and is measured.
- Shells that fly beyond the loaded land (W100).

## Decide before starting

- **What is loaded:** W073 (three plain grids) or W074 (a sorted tree). Start with W073. A world that is mostly empty sea, with more than a second of disk work at each crossing, would speak for W074.
- **Land nobody is near:** W096 (work it out on return), W095 (a list of dated events), W098 (named travellers) or W097 (a coarse flow). Start with W096. As soon as two things out there must meet, it fails and W098 is needed.
- **Waves near land:** W051 (each wave feels the depth), W052 (worked out beforehand) or W053 (a live field). First let the simulation use the arrival times that `shore.rs` already works out for the picture. Float a hull over a reef: if it rides the waves you see, none of the three is needed.

## Wrong or risky in the research

- **W085 leaves a gap in the ground.** The coarse tiles leave a hole of 1,536 m, and the fine ones in it are 768 m wide. All round, 384 m of land are missing.
- **W051 alone makes waves nonsense far from the middle of the world.** Changing a wave's length by the local depth also needs the sum of its path (W055). At 10 km the waves would come out many times too short.
- **W055 is wrong about today's shore.** There is no hard edge: the picture fades between two depths, and hulls keep the simulation's waves (`shore.rs`).
- **W059 mixes up two forms of one number.** The limits 0.5 and 3.3 go with the wave out at sea, not with the wave as it breaks. For that they are 0.4 and 2.0.
- **W062's current runs away:** 5 to 17 m/s on steeper beaches. It needs a limit.
- **W071's table** has 256 places for up to 1,024 tiles.
- **W084 is not needed,** as [the page on land](./01-land-and-far-places.md) explains.
- **A stormy beach is already the dearest view:** 23 to 34 ms (jobs 45 and 64 in [SPEED-IDEAS](../../SPEED-IDEAS.md)). Anything added there must first save something.
- All times are sums on paper. Nothing was measured on a Mac.

# Every idea

## Which land is loaded, and when

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W073](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w073--multi-resolution-nested-ring-paged-sector-grid-256-m--1-km--4-km-with-dwell-cooldown) | The world is split into three grids: small squares near you with everything in them, larger ones far off with less. | First | loading, less far away | Favourite over W074. The count of 219 squares is right. A square stays a little longer than needed, so nothing flips at a border. |
| [W077](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w077--zero-wall-clock-race-deterministic-tick-barrier-sector-activation-protocol) | Loading may start whenever it likes, but land appears in the simulation at one exact step, and if the disk is late the game waits. | First | loading, saving | The key idea of this page. Replays and saves stay exact on any disk. The wait must be rare and is counted in W094. |
| [W078](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w078--multi-observer-observeranchor-union-set-ref-counted-residency--canonical-sector-ownership) | Several players or cameras far apart each have land around them, and share what overlaps. | First | loading, less far away | Follows our rule never to assume one player. The simulation owns the list of places, not the picture. Costs almost nothing if done first. |
| [W075](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w075--velocity-extruded-frustum-cone--ballistic-horizon-prefetcher-evolving-f29) | Loads farther ahead the faster you go, and wider when you turn. | Next | loading | Also covers W017. At 150 m/s it looks 1.2 km ahead, just under five squares: right. It only fetches early; W077 decides. |
| [W076](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w076--hierarchical-hlod-merged-super-chunk-dependency-dag-single-draw-call-horizon-folding) | Far squares are one simple model each, and swap for the real things without a hole or a double. | Next | loading, less far away, cooking | Goes with W252. Parts that can break must keep their names (M401). "Under 180 draws" doesn't fit its own 219 squares unless hidden ones are skipped. |
| [W080](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w080--aerospace-flight-sim-continuous-terrain-database-paging-geoclipmap--vertical-clearance-lod) | High in the air, small things on the ground aren't loaded, and the view reaches farther. | Next | loading, less far away | For Flight. A plain rule in W073's grids. Ground for physics must stay. Watch a steep dive: loading must start on the way down. |
| [W074](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w074--hilbert-curve-space-filling-b-tree-spatial-cache-for-non-uniform-world-density) | Stores the world so that neighbouring places lie together on disk, and empty sea takes no room. | Later | loading | Rival of W073. Useful for very large, mostly empty worlds. Modern disks hardly need it. Try only when loading is measured slow. |
| [W093](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w093--priority-class-qos-async-io-scheduler-physics--silhouette--hero--mip-tail) | Ground to stand on is read from disk before pretty details. | Next | loading | Small, and helps W077's waits stay rare. Two queues, urgent and rest, do most of it. Add lanes when needed. |
| [W090](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w090--clock-pro--lru-k-adaptive-cache-replacement-for-streaming-sector-assets) | A smarter choice of what to forget, so a fast flight doesn't push out what is used all the time. | Later | loading | Start by dropping the farthest first and pinning shared materials by hand. This is fine tuning. |
| [W089](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w089--hard-capped-16-gib-m1-pro-uma-residency-governor-with-per-subsystem-memory-watermarks) | Every part of the game has a fixed share of memory and gives up quality before the computer starts to stall. | Next | loading | Also covers W046. Start with counting and a warning; that alone is worth having early. It lists five shares but speaks of six counters. |
| [W079](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w079--deterministic-frame-time-budgeted-render-upload-slicer-sim-decoupled-gpu-staging) | New things reach the graphics chip in small portions, so the picture never stutters. | Next | loading | Pictures only. Goes with W076, which shows the simple model until the real one is there. First measure what Bevy does by itself. |

## Getting land into physics

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W081](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w081--off-thread-oxijolt-heightfieldshape--meshshape-background-builder-pool-evolving-f26) | Ground and buildings are prepared for physics in the background. | First | loading, ground | Checked: finished shapes may cross threads (shape.rs:53). Our bench says about 2.6 ms for one tile, within its guess. Only the exact step of adding is fixed, by W077. |
| [W082](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w082--pre-cooked-jolt-binary-shape-sidecars-zero-runtime-bvh-construction-via-existing-oxijolt-api) | Ground and buildings are stored ready-made for physics. | Test | loading, cooking | Rival of W081. Checked: saving and restoring exist and already carry version and checksum. The file fits only one build of Jolt. Worth it for big buildings, hardly for ground. |
| [W083](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w083--batched-non_moving-broadphase-insertion--deferred-optimizebroadphase-scheduling) | Many still things enter physics in one go, as a few groups. | Next | loading | Checked: adding in one batch exists. Grouping saves work, but parts that can break need their own names (M401), so group only what can't. Same as W327. |
| [W086](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w086--seamless-zero-seam-skirts-1-vertex-shared-edge-stitching--border-edge-normal-clamping-for-heightground) | Wheels and sliding crates don't feel the border between two tiles. | Test | ground | Checked: people and balls passed our test at borders; nobody rolled a wheel or slid a crate. Do that first. Its special border rule may not be needed. Equal borders still differ by a millimetre. |
| [W085](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w085--dual-resolution-physics-collision-lod-coarse-4-m-512-m-tile-outer-ring--fine-1-m-inner-ring) | Fine ground near you and coarse ground farther out, for physics. | Next | loading, ground, less far away | Wrong sum: the ring of 16 coarse tiles leaves a hole of 1,536 m, and the fine part fills 768. It covers 4.8 km², not 6.55. Fill in or use smaller coarse tiles. |
| [W087](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w087--deterministic-proxy-hull-safety-floor-for-extreme-speed-stream-miss-recovery-241241-macro-tiles) | A very coarse floor under the whole world catches what falls where nothing is loaded. | Later | loading, ground | W077 makes it needless as a net: the game waits instead. Good for far shells (W100). With a point every 16 m, small hills are off by a metre. |
| [W084](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w084--floating-origin-physicsworldrebase-coordinator-with-streaming-tile-seam-invariance) | Moves the physics' zero point as you travel. | Same | origin | Same as W010, which we doubt: physics is exact enough already. It also wants steps of 1,024 m where W012 wants 1,000. |
| [W088](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w088--expose-oxijolt-cast_shape--collide_shape--layer-filtered-streaming-queries-on-physicsapi) | Physics can answer "would this body fit there, and what would it touch on the way?" | First | physics questions | Checked: today only a ray can be asked (lib.rs:218), and Jolt's side is ready. Cameras (W461), wheels, climbing and W099 need it. Worth doing long before Milestone 6. |

## What changed, and saving it

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W091](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w091--lsm-tree--wal-style-append-only-sector-delta-log-for-mutable-world-persistence) | Only what changed in a place is saved: a broken wall, a crater, a moved cart. | Next | saving, loading, ground, changing shape | One list with W032, W449 and damage. The size is right, 320 kB for 10,000 changes. Decide its form before the second system saves. |
| [W092](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w092--mvcc-read-snapshot-isolation-between-background-streaming-io-and-live-simsave) | Saving a large world takes one short moment and then goes on in the background. | Later | saving, loading | Today 100 crates and 10 people take 4 to 5 ms. Worth it once worlds are large. Copy everything in one step, write later. |
| [W094](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w094--headless-ci--lavapipe-deterministic-io-fault-injection-zero-gpu-stub--hitch-budget-gate) | A test drives and flies through the world with a randomly slow disk and checks that nothing changes or stutters. | First | loading, saving, picture tests | Proves W077. Eight seconds for 90 km is hopeful: building the tiles alone takes about 5. Gate on equal endings and counted waits, not on clock times. |

## Places nobody is near

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W096](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w096--closed-form-analytical-catch-up-integrator-on-sector-reload-evolving-f31) | Unloaded places cost nothing. On return, what would have happened is worked out at once: burnt down, dried, travelled on. | First | loading, saving, less far away | Favourite, simplest. Works for things that don't affect each other. A fire that jumps from house to house needs W095 or W098. |
| [W095](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w095--event-driven-macro-discrete-event-queue-for-unloaded-sectors-zero-per-tick-polling) | Far away only dated events happen: a ship arrives, a fire goes out. | Next | loading, events, saving, less far away | Good partner of W096 for things that end at a known time. Changing plans means taking an event back, so give each a number. |
| [W098](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w098--sparse-checkpointed-actor-summary-table-1-hz-kinematic-rail-stepping-for-named-entities) | Named people, ships and carts keep travelling far away, one small step a second. | Next | loading, saving, less far away, minds | Needed when travellers may meet or fight out of sight. Same idea as the far part of M206 and W390: one form for all. |
| [W097](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w097--hierarchical-coarse-grid-continuum-proxy-for-large-scale-off-screen-flows) | Traffic, crowds and smoke far away are a few numbers for each square kilometre. | Later | loading, less far away | For thousands only. Neighbour of M235 and W390. When loaded again, people are made up anew, so nobody you know may be in it. |
| [W099](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w099--safe-dehydrationrehydration-ground-snap--clearance-resolver-zero-exploding-collisions-on-reload) | Someone who comes back into view stands on the ground, not in a wall or in a new crater. | Next | loading, physics questions | Needs W088. Small, and also right for things that appear in general (M153). When all eight tries fail it must say so. |
| [W100](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w100--ballistic-projectile--long-range-trajectory-virtualization-across-unloaded-sectors) | A shell or arrow flies on beyond the loaded land and lands where it should. | Later | loading, wind, one blow, less far away | Must use the same flight sums as M281, or it bends at the border. Simpler first: load ground where it will land (W075). |

## The sea floor

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W071](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w071--unified-cpugpu-shared-bathymetry-page-table-zero-duplicate-rasterization) | One map of the sea floor for the picture and for things that float or run aground. | Next | sea depth, ground, loading | Checked: today only the picture knows the floor. Make it the same tiles as W008. Its table of 16 by 16 points to 256 tiles, not 1,024. |
| [W068](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w068--hierarchical-coastal-strip-quadtree-replacing-shorerss-512-node-global-grid) | Fine sea-floor tiles along the coast only, none in the deep. | Next | sea depth, loading | Checked: today one grid of 512 covers the whole scene, so 50 km would give points 98 m apart. The way out for large worlds. Join it to W073's grids. |
| [W070](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w070--quantized-u16-asymmetric-precision-depth-encoding-millimeter-shallows-meter-abyss) | Stores depth very finely in shallow water and coarsely in the deep. | Later | sea depth | Clever and cheap. Wrong sum on land: the step at 1 m is 1.9 mm, not 0.6. If land and sea share tiles, a height range for each tile does the same. |
| [W069](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w069--signed-distance-to-shoreline-2d-coastal-sdf-clipmap-for-o1-surf-foam--blending-queries) | Knows from anywhere how far the shore is. | Later | sea depth | Checked: shore.rs already works out the distance and travel time to the shore for the picture. Only needed again for large worlds, made from W068. |
| [W072](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w072--analytic-sub-surface-coastal-water-absorption--bathymetric-beer-lambert-colouring) | Shallow water shows sand and turquoise, deep water turns dark. | Later | sea depth | Checked: water.wesl already lets the ground shine through by depth, with one strength for all colors. Three strengths would give the turquoise. Tiny, when water is taken up. |

## Waves near land

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W051](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w051--fenton-mckee-explicit-finite-depth-dispersion--greens-law-shoaling-bridge-for-eng-ocean) | Waves slow down, bunch up and grow as the water gets shallow, for hulls too. | Test | sea depth | Rival of W052 and W053. The formula is good to 0.8%. By itself it breaks far from the middle of the world: 10 km out waves come out many times too short. Needs W055. |
| [W052](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w052--precomputed-multi-direction-mild-slope--parabolic-refraction-diffraction-maps-swan-lite-offline-cook) | How waves bend round headlands is worked out beforehand for each coast. | Test | sea depth, cooking | Rival of W051. Calm bays behind a cape, good for sailing. Made for 8 directions; between them it must blend. Must be made anew when the coast changes. |
| [W053](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w053--gpucpu-hybrid-airy-wavelet-phase-field-advection-evolving-e140-to-sim-coupled-coastal-dispersion) | A live field of wave energy that bends around everything. | Later | sea depth | Rival of W051 and W052. Dear, and only two places at once. For coasts that change during play. |
| [W055](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w055--phase-coherent-deep-to-shallow-spectral-seam-blending-without-frequency-aliasing) | Waves keep their place when they go from deep into shallow water, without a jump. | Later | sea depth | Belongs to W051. Wrong about our shore: the picture fades softly and hulls feel no step. On wide shallows its small numbers get too coarse, and directions can't be mixed. |
| [W054](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w054--cnoidal--stokes-3rd-order-asymmetric-wave-profile-blending-in-shallow-water) | Waves in shallow water get sharp tops and long flat hollows. | Later | sea depth | Cheap detail for W051. The picture's shore waves already steepen and break in their own way. |
| [W056](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w056--wave-current-doppler-shifting--caustic-steepening-at-tidal-inlets-and-river-mouths) | Waves stand up steep where they run against a current, as in a river mouth. | Later | sea depth | A real danger for sailors and good play. Needs a current first: W065 or W067. |
| [W057](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w057--sommerfeld-helmholtz-analytical-diffraction-around-breakwaters-sea-stacks--harbor-moles) | Waves bend into a harbour behind the breakwater and grow calm. | Later | sea depth | Special case of W052, exact for a straight wall. For one harbour, set a calm area by hand. |
| [W058](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w058--coastal-standing-wave-reflection-clapotis--cliff-impact-spray-trigger-hook) | Waves bounce back from cliffs and throw up spray. | Later | sea depth, particles | The spray half is a small picture job. The pushing half matters only for boats close to walls. Checked: splash.rs has 1,600 cards for all splashes. |
| [W059](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w059--iribarren-number-breaker-classifier-spilling-plunging-collapsing-surging-for-sim--render) | Decides by beach and wave whether water spills, curls over or surges. | Later | sea depth | Wrong limits: 0.5 and 3.3 belong to the height out at sea. For the breaking height it uses they are 0.4 and 2.0. |
| [W060](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w060--parametric-plunging-tube-curl--bore-collapse-field-zero-mesh-topology-flip-analytic-breakers) | Breaking waves really curl over, with a hollow inside. | Built | - | Checked: breaker.rs and breaker.wesl draw curling waves near the camera. New here is only a softer fade by size on screen. Try that if the end of the curls can be seen. |
| [W061](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w061--shen-meyer-analytical-swash-run-up-backwash-thin-film-solver--stokes-drift-coupling) | Water runs up the beach and back, and leaves it wet. | Built | sea depth | Checked: shore.rs, swash.wesl and wet.wesl do it in the picture. New here is only that things are washed along. Leave that until water is taken up. |
| [W062](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w062--radiation-stress-longshore-currents--bathymetric-rip-current-jet-field) | Currents along the beach, and rip currents that pull you out to sea. | Later | sea depth | Good play for swimmers and boats. Wrong for steeper beaches: the formula gives 5 to 17 m/s. Needs a limit of about 2.5. |
| [W064](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w064--dynamic-shallow-water-hull-grounding-squat--bank-suction-hydrodynamics) | Ships in shallow water sit deeper, turn worse and slow down. | Later | sea depth | For sailing the most useful of this group, with running aground. Cheap once W071 exists. Then a hull needs only the depth below it. |

## Tides, storms and rivers

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W065](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w065--harmonic-astronomical-tide-engine-m2-s2-k1-o1-constituents--amphidromic-phase-map) | High and low tide, worked out from moon and sun, with tidal currents. | Later | sea depth | The periods are right and it needs no memory. Harbours that fall dry are good play. First make the water level one number that everything asks for. |
| [W063](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w063--wave-setup--storm-surge-mean-water-level-mwl-offset-field) | Storms push the sea up the shore. | Later | sea depth, wind | Checked: the weather files have no air pressure. The rise is about 1 cm for each hPa. Start with one number set by the maker, joined to W065's level. |
| [W066](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w066--intertidal-exposure-barnaclealgae-bio-zonation--hysteretic-wet-zone-material-driver) | Dark wet bands and seaweed show how far the tide comes up. | Later | sea depth, surface marks | Cheap and lovely on cliffs and piers. Also fine without tides, from two heights in the world file. Agree with wet.rs who says what is wet. |
| [W067](../../research/world-systems-500/domains/02-coastlines-shoaling-surf-streaming.md#w067--river-to-ocean-spline-field-handoff-continuous-watersurface-across-fluvial--marine-regimes) | Rivers with their own height and flow that run into the sea. | Later | sea depth, ground, world recipe | Every land game wants rivers, so this is wider than the sea. Same line as W022. Something that floats must ask one place for its water. |
