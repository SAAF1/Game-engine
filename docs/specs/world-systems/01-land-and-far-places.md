# Land and far places

- **Status:** Proposed. Nothing here is built, tested or promised, except where a row says `Built`.
- **Belongs to:** [Milestone 6](../OUTLINE-M4-M6.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

An island of 2 by 2 km, written as a text file and cut into square tiles, with one hill, one steep slope and one dirt road (W001, W008, W009, W042, W045, W049, W050).
- A man walks and a cart rolls over the tile borders, and nothing bumps, sinks or floats.
- Seen from the hilltop and from a low flight there are no cracks, no jumps in the hills, and the frame time is written down.
- A foot on the road says "gravel" and beside it "grass", to sound, grip and marks alike.
- Change one line of the text file: only the tiles it touches are made again.

This needs no loading while you move. All of the island is in memory. Loading is [the next page](./02-coasts-and-loading.md).

## Must be built together

- **W008, W009, W030 and W042.** One tile holds the heights, the holes and what the ground is made of. Physics and pictures read the same one. Leave room for holes in the format from the first day.
- **W008 and the sea floor, W071.** Land and sea floor are one height map that happens to have water over part of it. Two formats would meet badly at every beach.
- **W049 with materials, M404.** "What is the ground here?" must answer with the same material names that walls and planks use.
- **W045 with the world recipe (W301, W303).** One text format for a world, not one for hills and one for towns.
- **Roads:** W033, W034, W035 and W038 with W308, W309 and W399. One centre line that shapes the ground, draws the road and guides carts. Gemini describes it three times.
- **W022 and W067.** The river that carves the valley is the river that carries the water.
- **W032, W091 and W449.** Craters are saved changes to a tile. One list.

## Can safely wait or be split off

- Moving the physics' zero point (W010, W011, W084). See "Wrong or risky": we probably never need it.
- Caves (W026, W028, W029, W031), after W030 and W027 work.
- Making land look naturally worn (W020, W021, W023, W025). These run before the game starts and can be tried by themselves at any time.
- Bridges (W036), after roads.
- Speed work (W006, W041, W047, W048) until something measures slow.

## Decide before starting

- **How the land is drawn:** W001 (squares that melt into finer ones), W002 (rings around the viewer), W003 (triangles that split) or W004 (small clusters). Start with W001. Fly over the test island at 150 m/s and stand on its hill: if its corners cost more than 1.5 ms on the M1, or jumps can be seen, try W004.
- **How ground materials are mixed:** W042 (two at each place), W039 (a cache of finished ground) or W041. Start with W042. If roads, wet places and marks on top cost more than the cache would, W039 wins.
- **Caves:** W027 (a hole and a tunnel) against W026, W028 and W029. Build one tunnel a cart can drive through. Only if someone must dig freely does another one win.
- **Steep faces:** separate rock models set into the ground (W019, W024), or ground that can overhang. The models exist as a first try in pull request 153.

## Wrong or risky in the research

- **Moving the physics' zero point solves a problem we don't have.** Gemini fears that physics gets inexact at 50 km. Our Jolt is built with exact places (`Cargo.toml:43`) and takes places up to 10,000 km (`vendor/oxijolt/src/limits.rs`). Only pictures need the shift, and `scene.rs` has it. First run W018 at 50 km. Moving the zero point has real costs: saved states become useless, and every remembered place must move along.
- **Tile borders are not equal to 0.0 mm,** as W008 and W086 say. Jolt rounds heights to a share of each tile's own height range. Two tiles with the same border differ by up to 1.5 mm for a range of 100 m. It hardly matters: our own test found no trouble with gaps up to 20 mm (`eng-physics/README.md`).
- **W005's rule is the wrong way round.** Looking level, errors in height count for nothing. That is when they show most.
- **W002** covers 33 km with ten rings, not 65.
- **W016 would make rock bands jump.** The bands of W019 repeat every 17.6 m, but the shift is worked out for 1.1 m.
- **W046's memory** adds up to its whole limit, not two thirds of it.
- All times are sums on paper. Nothing was measured on a Mac.

# Every idea

## Drawing the land

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W001](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w001--observer-agnostic-cdlod-quadtree-with-continuous-vertex-morphing--f64-node-origins) | Land is drawn as big squares far away and small ones nearby, and they melt into each other so you never see a jump (CDLOD). | First | ground, less far away | Our favourite of W001 to W004: old, well known and simple. 180 squares a picture is a guess. Pick squares by every viewer, not only one. |
| [W002](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w002--toroidal-gpu-geometry-clipmaps-with-incremental-l-strip-updates--1616-sub-tile-hi-z-culling) | Land is drawn as rings around the viewer, each twice as coarse as the one inside. | Test | ground, less far away | Rival of W001. Wrong sum: ten rings with 0.25 m in the middle reach 33 km across, not 65.5; it needs eleven. Each extra viewer needs its own rings. |
| [W003](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w003--gpu-concurrent-binary-trees-cbt-longest-edge-bisection-leb-terrain) | The graphics chip splits triangles by itself until the land is fine enough everywhere (CBT). | Test | ground, less far away | Rival of W001. Elegant, but untried on our chip and hard to debug. Only if W001 is too slow. |
| [W004](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w004--sparse-virtual-heightfield-meshlets-64-triangle-compute-clusters-with-error-metric-lod) | Land is cut into small clusters of 64 triangles, and the chip leaves out those you can't see. | Test | ground, less far away | Strongest rival of W001 if cliffs and models use clusters too. It wants to skip clusters that face away, but stores no direction for them. |
| [W005](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w005--anisotropic-screen-space-error-metric-curvature--horizon-silhouette-for-terrain-lod) | A rule that spends detail on ridges and cliff edges and saves it on flat fields. | Next | ground, less far away | Good aim, wrong formula: looking level, height errors count zero, and from straight above fully. Swap sine and cosine, then try it on W001. |
| [W006](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w006--cartographic-visvalingam-whyatt-horizon-ridge-skeletal-pre-extraction) | One small fixed model of all far mountain ridges, so the skyline looks right for almost nothing. | Later | ground, less far away | For flying and wide sea views. W001's coarsest squares may already do. Try it if skylines look blunt. |
| [W048](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w048--coarse-cpu-horizon-envelope-occlusion-buffer-12864-conservative-min_y-floor-boxes) | Hills hide what is behind them, so villages and trees in the next valley cost nothing. | Later | ground, less far away | Sound: it uses the lowest point of each patch, so nothing visible is lost. Needs a full world first. One rule with W004's own hiding. |

## Ground tiles

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W008](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w008--deterministic-256-m-multi-tile-heightground-mosaic-with-halo-border-sharing) | The ground is made of tiles of 256 m side by side, so the land can be as large as you like. | First | ground, loading | Checked: one map is at most 3.9 km wide, and maps side by side passed our test. Building a tile takes about 2.6 ms by our own bench, not 0.8. Borders differ by a millimetre or two. |
| [W009](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w009--dual-resolution-physicsrender-heightfield-envelope-2-mm-vertical-clamp) | What you see and what you stand on agree, so feet and wheels neither sink nor float. | First | ground | Right idea. Exactly 2 mm leaves the finer picture nothing to show. Allow a few centimetres for loose stones, and let feet and tyres hide it. |
| [W007](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w007--remote-sensing-lerc--integer-haar-lifting-bounded-error-dem-tile-compression) | Packs height maps to a fourth of their size on disk without visible loss. | Later | ground, loading, cooking | 50 km at 1 m is 5 GB, so worth it for very large worlds. It cites CLOSEST in ground.rs as height accuracy. Checked: that is the smallest grid spacing. |
| [W046](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w046--multi-observer-ring-buffer-tile-residency-manager-256-mib-uma-hard-cap) | A limit on how much memory land may take, dropping the farthest tiles first. | Same | loading | Same as W089. Wrong sum: 512 tiles of 256 by 256 with heights and slopes take 134 MB, not 45. The total then just reaches its own limit of 256 MiB. |
| [W047](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w047--zero-allocation-4-way-direct-mapped-heightquerycache-for-eng-physics--eng-env) | A small cache that makes "how high is the ground here?" faster. | Doubt | ground | Checked: HeightGround::height already reads four numbers from a list, no ray needed. Only finding the right tile is new, and belongs in W008. |
| [W050](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w050--automated-xtask-terrain-verify-continuity-watertightness--slope-budget-ci-gate) | An automatic check of a finished world: no cracks, no impossible heights, roads not too steep, holes that fit their tunnels. | First | ground, world recipe, picture tests | Cheap, and it lets agents build land without eyes. Compare the heights Jolt really holds, not only the source. Allow some millimetres. |
| [W049](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w049--unified-deterministic-world_surface_atdvec3---surfacematerialid-query-bus) | One place that answers "what is the ground here?": material, wetness and roughness, for feet, tyres, sound and tracks. | First | ground, materials, surface marks | Many systems need it. Checked: a ray today returns no material. Use M404's names. W364 asks for the same on rays: one design. |
| [W032](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w032--deterministic-append-only-crater--trench-deformation-stamp-ring-32-m-sub-tile-rebuild) | Blasts and digging leave real craters that stay, by a list of dents that is saved. | Next | ground, saving, surface marks, one blow | For Siege. Same list as W091. One dent is 41 bytes, not 32. It needs tiles of 32 m, so W008 must allow several sizes. Size of a crater: W406. |

## Far from the middle of the world

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W010](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w010--unified-worldframe-epoch--translation-only-eng-physics-rebase-bridge) | Moves the physics' zero point along with the players. | Doubt | origin, saving | Checked: physics already uses exact places and allows 10,000 km. Its list of things to shift misses kinematic movement, footing and held places. Only if W018 fails at 50 km. |
| [W011](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w011--save-safe-rebase-invariant-snapshot-normalization) | Saves games correctly although the zero point has moved. | Doubt | origin, saving | Only needed with W010. Without it, saves hold true places and stay simple. |
| [W012](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w012--multi-observer-sector-anchor-rebase-policy-adr-010-hysteresis) | Each screen gets its own zero point, and it doesn't jump to and fro at a border. | Next | origin | Checked: scene.rs already waits until 600 m off, so no flicker. What is missing is a second viewer with an own zero point. Skip the physics half. |
| [W013](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w013--camera-relative-f64-transform-extraction-rte-for-5-cm-to-50-km-jitter-free-rendering) | Draws everything relative to the eye, so small things near you never tremble. | Later | origin | Checked: scene.rs subtracts in exact numbers and stays within a kilometre, a step of 0.06 mm. W457 is the same. Go further only if a tremble is seen, for instance through a spyglass. |
| [W014](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w014--i64-light-space-texel-snapped-shadow-cascades-across-origin_step-rebases) | Shadow edges stay still when the zero point moves. | Test | origin, picture tests | Checked: scene.rs says it moves in whole kilometres for just this. A film across such a border shows whether anything is left to do. |
| [W015](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w015--rebase-synchronized-eng-audio-f64-listenersource-delta--raycast-frame-adapter) | Sounds stay where they are when the zero point moves. | Built | origin, voices | Checked: eng-audio keeps sound and listener in exact world places (player.rs:42, lib.rs:40). The extra half for physics rays falls away with W010. |
| [W016](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w016--double-single-ds64--cpu-pre-reduced-world-origin-shader-uniform-for-drift-free-procedural-strata--noise) | Rock bands and other endless patterns don't jump when the zero point moves. | Next | origin | Needed with W019. Wrong as written: the bands repeat every 17.6 m, so taking 1,000 m modulo 1.1 m makes them jump. Reduce by the full repeat, for folds too. |
| [W018](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w018--multi-distance-shifteds-precision-regression-gate-0-m-1-km-50-km-5000-km) | Runs the same scene at 0, 1, 50 and 5,000 km and checks that nothing changes. | Next | origin, picture tests | Checked: xtask shot --shift does it for pictures. Add rolling, stacking and sound. One afternoon, and it settles W010, W011 and W084. W344 is the same test with a zero point that moves. |
| [W017](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w017--velocity-aligned-heightground-tile-prefetch--sub-step-seam-guard-for-high-speed-bodies) | Fast things have the ground loaded one second ahead of them, so they never fall through. | Same | loading | Same as W075, with 1 s in place of 8 s. Keep one thing: a loose fast body also asks for ground, not only a player. |

## Rock and the shape of the land

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W019](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w019--parametric-3d-strata-lattice-geological-dipstrike-field--1d-strata-palette-lut-across-terrain--modular-cliffs) | Rock layers run on through cliffs, slopes and road cuts, tilted and folded as in real mountains. | Next | ground, materials, world recipe | One formula for ground and cliff models makes both look like one rock. Needs W016 put right. Start with tilted layers, folds later. |
| [W024](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w024--zero-seam-cliff-to-terrain-heightfield-skirt-welding--macro-normal-transfer) | Cliff models grow out of the ground without a visible edge. | Next | ground, cooking | Without it separate rocks look put down. Bake it for each placing. A cliff that is used twice then needs its blend stored apart from the model. |
| [W020](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w020--geomechanical-mohr-coulomb-talus--scree-apron-equilibrium-baker) | Piles of broken stone at the foot of cliffs. | Next | ground, world recipe | Cheap, made beforehand, and it hides W024's edge as well. Give the pile a loose-stone material, so feet and wheels slip. |
| [W021](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w021--tectonic-uplift--implicit-on-stream-power--hillslope-diffusion-macro-terrain-solver) | Rain and rivers wear the raw hills into valleys that look natural. | Next | ground, world recipe, cooking | The largest step in looks for a made-up world, a few seconds of work for 50 km. Finer valleys must be added after enlarging, or they are 25 m blobs. |
| [W022](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w022--dendritic-river-network-primitive--sketch-to-dem-authoring-compiler) | A maker draws a river or ridge line, and the land forms around it. | Next | ground, world recipe | This is what gives a person control over W021. Draw first, wear down second. The same river line feeds W067. |
| [W023](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w023--geomorphological-wave-cut-notch-sea-arch--sea-stack-coastal-cliff-sculptor) | Sea caves, arches and lone rock towers where waves eat the coast. | Later | ground, world recipe | Lovely for sailing. Wrong sum: 5% of the world is 125 km², and 250 bricks of 32 cells cover a few kilometres of cliff. Do chosen spots, not the whole coast. |
| [W025](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w025--topographic-wetness-index-twi-d-infinity-flow--solar-insolation-mask-baker) | One map that knows where land is wet, where water runs, and where the sun seldom comes. | Next | ground, plants, cooking | Tells plants, moss and mud where to be. The small size holds for one picture format only; the other takes over twice as much. |

## Holes and caves

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W030](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w030--exact-heightground-hole-mask-physicsrender-parity-u64-bitmask-per-88-vertex-block) | Holes in the ground that you can both see through and walk through. | Next | ground, openings | Foundation for W027. Checked: ground.rs refuses holes, but already uses them to fill out oblong maps. height() must answer "none" there. W328 is the same. |
| [W027](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w027--heightfield-hole-cut--modular-analytical-sdf-csg-tunnel--cavern-shells) | Tunnels and caves: a hole in the ground with a tunnel model behind it. | Next | ground, cooking | Favourite of W026 to W029. Uses only what exists plus W030. Covers road tunnels, cellars, sea caves and mines under walls. |
| [W026](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w026--sparse-hermite-dual-contouring-voxel-chunks-16-bricks-for-arbitrary-overhangs--caves) | Free cave shapes from small cubes, with sharp corners. | Test | ground, cooking | Rival of W027 for natural caves. As a tool that makes the model beforehand it may be good; as ground in the game it isn't needed. |
| [W028](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w028--layered-depth-map-ldm--multi-value-heightfield-stack-for-arches--shallow-overhangs) | Ground with several layers at one place, for arches and overhangs. | Doubt | ground | Rival of W027. A third form of ground between height map and model. Arches as rock models (W024) give the same without it. |
| [W029](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w029--sparse-8-quantized-sdf-octree-brick-map-with-marching-tetrahedra-extraction) | Ground you can dig in any direction. | Later | ground, saving, changing shape | Rival of W027. Only for a game about digging. W032 covers craters and trenches. Its triangles would be many and lumpy. |
| [W031](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w031--portal-gated-subterranean-culling--daylight-falloff-transition-volumes) | Caves cost nothing while nobody can see in, and eyes adjust when you enter. | Next | openings, rooms, less far away | A cave mouth is an opening: use M452, not a second list. The light half belongs to the rooms in eng-light. |

## Roads

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W033](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w033--civil-engineering-clothoid-euler-spiral-horizontal--parabolic-vertical-road-alignment) | Roads with smooth bends and banked curves, as engineers lay them out. | Next | roads, world recipe | W308 is the same: build one. A steering wheel notices this, a man on foot doesn't. The bank formula is right. |
| [W034](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w034--analytical-cut-and-fill-terrain-grading-with-batter-slope-rock-cuttings--retaining-walls) | The ground is cut away and filled up along a road, so it lies in the land. | Next | roads, ground | W309 is the same; W399 adds a slight hump. Build once, here. Before W001's coarser squares are made, or far roads swim. |
| [W035](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w035--depth-bias-free-conformal-road-ribbon--curb-mesh-with-exact-heightfield-stamping) | A road surface that is truly joined to the ground, with kerbs and without flicker. | Next | roads, ground | Country roads need only paint and W034. Kerbs need W030. Wrong sum: 10 km gives 90,000 triangles; 50,000 is the number of points. |
| [W036](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w036--automatic-bridge-viaduct--culvert-span-insertion-at-spline-over-valleyriver-crossings) | Bridges and culverts appear where a road crosses a valley or river. | Later | roads, world recipe | W311 is the same. Build bridges from named parts (M401), so that they can break. Place the first ones by hand. |
| [W037](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w037--authorable-sdf-flat-pad--revetment-footprint-stamps-forts-runways-towns--quays) | Flat places for forts, houses and runways, with soft edges. | Next | ground, world recipe | Same way of shaping as W034, with an area in place of a line. W309 names it as well. Small and needed by every town. |
| [W038](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w038--compact-linear-spline-bvh-for-olog-n-cpugpu-road--river-distance-queries) | Finds the nearest road or river very quickly. | Next | roads, ground | Used by W034, W049, minds and tracks. While tiles are made plain search will do. Make it fast when something asks in every step. |

## Ground materials

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W042](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w042--height-modulated-top-2-layer-splatting-with-packed-rgba8-control-map) | Each spot of ground is a mix of its two strongest materials, such as grass with some gravel. | First | ground, materials | Favourite. Cheap and plain. Material numbers can't be smoothed by the picture hardware, so blend the four neighbours by hand. Three-way corners need a look. |
| [W039](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w039--runtime-baked-sparse-virtual-texture-svt-terrain-material-cache-128128-physical-pages) | Finished ground, with roads, wetness and marks painted in, is kept in a cache of small pictures. | Test | ground, surface marks, roads | Rival of W042. Best if many layers pile up. Its table of 256 by 256 reaches only 300 m at 1 cm; a world of 50 km needs several levels. |
| [W041](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w041--visibility-buffer-deferred-terrain--cliff-material-resolve-pass) | Works out the color of each ground pixel once, after deciding what is in front. | Test | ground | Rival of W042. Our sea already does this (once.rs), so it isn't foreign. But it means a second way of drawing the land. |
| [W040](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w040--dominant-plane-stochastic-hex-tiled-triplanar-shading-zero-3-axis-fetch-blowup) | Steep rock isn't smeared, and textures don't visibly repeat. | Next | ground, materials | Goes with W042. Most pixels need two looks instead of nine. Watch the band between 35 and 55 degrees, where the two views mix. |
| [W043](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w043--atmospheric-optics-toksvig-macro-roughness--distant-albedo-energy-conservation) | Far hills keep the right shine and color instead of glittering. | Next | ground, materials | Small and sound. The formula runs away for very rough ground (0.1 gives 3.0), so limit it to 1. |
| [W044](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w044--distance-gated-4-step-secant-parallax-occlusion-mapping-012-m-for-5-cm-ground-relief) | Cobbles and gravel close to your feet look truly deep. | Later | ground | Good on foot. Wrong sum: from 1.7 m high about a third of the picture lies within 12 m, not 15%, so it costs twice as much. Measure on the M1. |

## The recipe for a world

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W045](../../research/world-systems-500/domains/01-large-worlds-terrain-cliffs-origin.md#w045--text-authored-hierarchical-world-recipe-worldron--deterministic-tile-pyramid-compiler) | A whole world is a readable text file: hills, rivers, roads, places. Tiles are made from it. | First | world recipe, ground, cooking | Fits our rule that all state is text. One format with W301. A changed road is quick; a changed mountain touches every tile that rain wears down. |
