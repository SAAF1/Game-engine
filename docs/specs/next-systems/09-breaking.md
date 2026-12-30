# Breaking, cuts and collapse

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Bricks 3 and 4 of the [engine plan](../ENGINE-PLAN.md), [Milestone 5](../OUTLINE-M4-M6.md). The wish "Things that break the way they were hit" in [LATER.md](../../LATER.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

On land. IDs: M401, M402, M403, M404, M406, M408, M410, M413.
- **Wall:** a ball knocks out the stones it hits. Those they carried fall next.
- **Plank:** one axe, ten blows. Cuts add up, then it snaps. Save at blow five, same ending.
- **On wheels:** a blow breaks a plank off a moving cart with hinged wheels. The wheels stay on.
- **Materials:** the same ball on oak, stone and steel gives different answers.

Then the tree (M426, M440), then a ball through a wall (M415).

## Must be built together

- **M401, M402, M403:** a blow without a lasting part name is useless.
- **M405, M406, M408 with M351:** one damage list, one step order.
- **M410, M353 and M407/M366:** one bond list, one set of clusters.
- **M428 with M460:** weight and balance of pieces.
- **M409, M419, M426:** a cut needs an inside.
- **M438, M384, M464:** one weakening input.
- **M415, M432 with M451, M452:** the hit makes the opening; people, light and water only read it.

## Can wait or be split off

Glass, dents, stone shear, explosions, arches, frames, buckling, creaks, splinter wounds. M435 and M437 are speed only.

## Decide before starting

- **M407:** first measure rebuilding 200, 1,000 and 5,000 parts.
- **M418, M376 or M399:** a tower on four pillars; remove three.
- **M424 with M425, or M426:** the ten-blow plank, compared by picture.
- **M412 or M427:** one plank wall, one house.
- **M429, M443 or models cut beforehand:** ten stone blocks.
- **M442 or nothing:** does a tower already lean by itself?

## Against our round 18 design

**Agrees:** one blow without weapon names, text materials, nothing stored for untouched parts, four scars plus 32 thickness values, severing at 15%, two to four real pieces, shader for shallow cuts, carved mesh for deep ones, the ten-blow test. Gemini built on our design, so this isn't independent proof.

**Conflicts:**
- Round 18 has one judge of "cut through". Gemini has three: M413, M424, M438. Keep M413.
- Eight material numbers became about 30.
- Round 18 cuts the mesh. Gemini adds a 3D grid.

**Adds:** part names, step order, support, rubble limits.

## Wrong or risky in the research

- **M414:** its corrected formula reaches 1.5 cm across and about 30 cm along the grain, but with a starting depth and a friction picked to get there. The axe trial must decide.
- **M449:** assumes 80 MPa; round 18's oak crushes at 18 across the grain.
- **M412:** wants 5 mm accuracy. Shapes may be 15 cm off today (`crates/eng-bevy/src/marks.rs:9-11`).

**Checked and true:** part names are all zero (`crates/eng-physics/src/shape.rs:49`). Removing a part shifts the rest (`vendor/oxijolt/src/shape/mutable.rs:248-261`). Contacts drop the part (`crates/eng-physics/src/contacts.rs:292-298`). Balls ignore people (`layers.rs`).

# Every idea

## Names and blows

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M401](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m401--stable-partid-via-compoundchilduser_data--lsb-subshapeid-bit-path-decoding) | Every stone, plank or panel in a body keeps one lasting name, so damage never jumps to a neighbour when a part is removed. | First | changing shape, saving, one blow | Everything here needs it. Checked: names are all zero (eng-physics/src/shape.rs:49), removal shifts later parts. Relies on the library's bit packing, so add a test that guards it. |
| [M402](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m402--rich-contact-export-preserving-partids-swept-eff_mass-pre-step-velocity--edge-geometry) | Physics reports which part was hit, how fast, how heavy and how wide the touch was, instead of only how hard. | First | one blow, changing shape | Checked: contacts.rs:292-298 throws the part away. Fast balls return early (248-252), so their mass must be read before that. Edge direction from touch points is shaky. |
| [M403](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m403--unified-geometric-blow-event-bus--zero-weapon-enum-contact-classifier) | One plain record for every hit, whether ball, axe, car or falling beam: place, direction, energy, sharpness and width, with no weapon names. | First | one blow, events | This is brick 3 and matches our round 18 design. Explosions and heat can use it later. Resting weight must never count as a blow. |
| [M404](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m404--declarative-materialron-orthotropic-fracture--interior-schema) | One text file for each material says how it breaks, dents or splits, along and across the grain, and looks inside. | First | materials | Gemini lists about 30 numbers. Start with round 18's eight; add one only when a rule reads it. Cloth tearing stays with M318. |

## Damage and saving

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M405](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m405--zero-byte-untouched-sparse-partdamage-arena-000-ms-idle-cost) | Only parts that were hit store damage; everything untouched takes no memory and no work. | Same | saving, one blow | Same piece of work as M408: one sorted list, kept and saved. Reusing freed slots can wait until a long battle shows a need. |
| [M406](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m406--deterministic-same-tick-destruction-phase-barrier-resolve--split--spawn--re-support--despawn-open-q-4) | Within one step, always the same order: collect hits, damage, find what is loose, create pieces, remove old ones, so replays match. | First | saving, events, one blow | Answers open question 4; needs brick 1. Order by our own names, never the library's. A new piece can't break before the next step. |
| [M408](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m408--compact-deterministic-damagesnapshot-saveload--exactrs-load-order-protocol) | Saves only the damage facts and removed parts, then rebuilds shapes, joints and pictures from them in a fixed order when loading. | First | saving, changing shape, joints | With M351. Children must come back in the same order or loading fails. It names eng-sim/src/save.rs, which doesn't exist; the file is eng-physics/src/save.rs. |
| [M438](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m438--scalar-tensor-continuum-damage-mechanics-kachanov-effective-area-law-unifying-impact--fire-weakening) | Blows, wear, fire and rot lower one strength that every breaking rule reads. | Later | materials, saving | Good contract: one weakening input with M384 and M464. Cuts must not count twice, here and in M413. Combining by "largest so far" loses repeated small wear. |

## Changing the solid shape

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M407](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m407--chunked-mutablecompound-spatial-sub-assemblies-with-set_shape_waking_in-open-q-1) | A large structure is solid in clusters of up to 64 parts, so a break rebuilds one cluster and wakes only what is near. | Next | changing shape, saving, less far away | Same as M366. All its times are guesses: measure 200, 1,000 and 5,000 parts first. A moving body may still re-add its whole weight. |
| [M411](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m411--pre-cooked-structural-mesh-initialsimplex-hull--adjacency-qa-gate-qa_structuremjs) | A tool checks every model before use: closed solids, no floating parts, no gaps, and lists which parts touch. | Next | changing shape, joints, materials | Engine plan wants this before brick 4 uses real models; a hand-made test wall can go first. |
| [M412](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m412--hybrid-slab-until-hit-lazy-lod0-plankpart-promotion-open-q-3) | Structures stay a few coarse blocks until hit; then only the struck area becomes its real planks or stones. | Test | changing shape, less far away, saving | Answers open question 3; rival M427. Needs blocks within 5 mm of the planks; today they may be 15 cm off (eng-bevy/src/marks.rs:9-11). |
| [M420](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m420--flattened-volumetric-approximate-convex-decomposition-coacd-pre-cooked-sub-part-colliders) | Hollow or curved parts such as arches are split beforehand into a few simple solids, so they can fall and stay hollow (CoACD). | Later | changing shape | Useful for real models. Simple stones and planks don't need it. Pieces of one part must share one name (M401). |
| [M422](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m422--pure-rust-oxijoltpatch-dynamic-set_shape_with_mass_override--notify_shape_changed-absorbed-n08-05) | Changes the physics library itself, so a jointed body can change shape without removing its joints. | Test | changing shape, joints | Rival of M354 and M423. Changes ADR-012, so the owner decides. Only if M354 visibly jerks. The needed call exists but is private (oxijolt constraint/world.rs:721). |
| [M423](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m423--breakable-zone-welded-sub-body-isolation-with-groupfiltertable-self-collision-guard) | The damaged outer part of a vehicle or ship becomes a separate body welded on, so wheels and people aboard aren't disturbed. | Test | changing shape, joints, less far away | Rival of M354 and M422. Still needs M354 once per zone. Welds sag when masses differ much. Needs M356. |
| [M432](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m432--rescued-wallsrs-sah-bvh--cow-per-entity-tlasblas-with-dirty-chunk-refit--places-eviction) | People behind a wall become visible through a fresh hole, without affecting other copies of the same building or ship. | Next | openings, rooms, less far away | Checked: walls are shared for each model file (eng-bevy/src/walls.rs:402-418), so today people would stay hidden behind a hole. Part of brick 5. |
| [M437](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m437--hierarchical-u64-morton-ordered-structural-part-grid-with-macro-cell-aabbs-o1-queries) | Sorts a structure's parts by place, so a blast or fire quickly finds the parts near it. | Later | changing shape, less far away | Speed only. A plain loop over a few hundred parts is fine until measured. Fire and blast could share it. |

## Drawing damage

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M409](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m409--two-tier-gpu-scarssbo-parallax--2-cm--pooled-carved-dynamic-mesh--2-cm-replacing-marksrs) | Shallow cuts are drawn as real-looking grooves by the shader; deep cuts and holes get a newly carved mesh. Replaces today's dark spots. | Next | less far away, one blow | Same as round 18. Start with the carved mesh, because holes matter most. The groove shader's cost and batching are unproven. |
| [M419](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m419--procedural-3d-solid-interior-cross-section-shading-clean-room-mapsynth-grainbrickrebar) | Freshly cut surfaces show pale wood rings, stone grains or bright metal, worked out in 3D so nothing stretches. | Next | materials, less far away | Owner's wish: surfaces have an inside. One flat inside colour first, rings second. Needs cut faces from M409 or M426. |
| [M421](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m421--rescued-marksrs-ray-surface-projection-refactored-into-bvh-indexed-sim-authoritative-hit-snapping) | Moves a hit from the rough collision shape onto the surface you actually see, and drops it over open ports or windows. | Next | one blow, changing shape | Rescues good code from marks.rs into the simulation. Not needed where collision matches the picture. Needs a coarse copy of the drawn surface without Bevy. |
| [M425](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m425--tikhonov-regularized-dual-contouring-local-mesh-extraction-for-sharp-edged-cut-cavities) | Turns that carved grid into a mesh with sharp edges and closes the seam to the untouched part (dual contouring). | Test | less far away, changing shape | Only with M424. Compare its picture with simply cutting wedges out of the mesh with M426. |
| [M430](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m430--interactive-orthotropic-wood-fiber-bundle-splitting-with-blunt-core-colliders-hädrich-siggraph-2020) | Snapped wood ends in long uneven fibres instead of a flat face, while the solid shape stays simple. | Test | materials, less far away | Rival: M426 with splinters stuck on the end. Big visual gain for masts and trees. |
| [M434](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m434--analytical-regularized-kelvinlets-o1-with-jacobian-normals-for-ductile-metal-denting) | Metal dents smoothly with a raised rim and right highlights, and tears when dented too much (Kelvinlets). | Later | materials, less far away, one blow | Good fit for cars and shields. Dents are only pictures: collision stays flat. Needs finely divided metal models. Gemini wants it sooner, for cars and gates. Raise it when a metal thing is planned. |
| [M435](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m435--sim-decoupled-async-visual-mesh-carving-pool-dedicated-2-thread-taskpool--stale-revision-guard) | Carves the pictures of broken parts on two background threads, so many hits at once don't make the game stutter. | Later | less far away | Safe only because pictures never feed back into the simulation. Measure a salvo first. Splinters must hide the short delay. |

## What still stands

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M410](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m410--incremental-interleaved-dual-bfs-dynamic-connectivity-graph-o1-non-tree-skip) | When something breaks, finds which parts no longer have any connection to the ground and lets them fall. | First | joints, changing shape, events | First version: plain search of the whole bond list. The clever two-sided search is speed only. Same bond list as M353. Alone, one brick can hold a tower. |
| [M418](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m418--dirty-cone-gravity--cantilever-load-path-dag-flow-oe_dirty-support-capacity--open-q-2) | Passes weight down through what still stands, so the last pillar gets crushed when the others are gone. | Test | materials, joints, changing shape | Best candidate for open question 2. Rivals M376, M399. Shares load by a guess, not real forces, so watch for walls that fall for no visible reason. |
| [M427](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m427--pre-clustered-support-graph-macro-chunk-destruction-with-lazy-activation-the-finals--embark-gdc-2024) | Buildings are prepared as wall and floor sized chunks that fall whole and shatter only when they land. | Test | changing shape, less far away, joints | Rival of M412, but may suit buildings while M412 suits planks. Known from The Finals. Settle with one house and one plank wall. |
| [M439](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m439--euler-bernoulli-column-buckling--section-modulus-i_mintextrem-asymmetric-collapse-trigger) | Tall thin columns and masts snap sideways when a notch or a lost brace makes them too slender (Euler buckling). | Later | materials, joints | Sound textbook formula, but only as good as the load it gets from M418. Notch weakness in M413 already gives most of the effect. |
| [M440](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m440--directional-felling-hinge-wood--scarf-notch-geometry-with-groupfiltertable-self-collision-guard) | A tree or mast tips on the last uncut strip of wood, so where you cut decides where it falls. | Next | joints, materials, one blow, changing shape | Brick 4's tree proof. Needs M413, M356. Same mechanism as M377. Hinge to the ground or hull, never a small stump. |
| [M442](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m442--progressive-collapse-cascade-with-non-double-counted-tipping-pivot--wave-stagger) | Undermined towers lean and topple over seconds instead of dropping straight down, with pieces released in waves. | Test | joints, less far away, changing shape | Rival: do nothing, because one body losing support on one side tips by itself. Try that first; a hidden pivot may look fake. |
| [M444](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m444--stress-preloaded-modal-vibration--creak-telegraphing-before-structural-snap) | Overloaded parts groan, drop in pitch and shed dust before they snap, so people get a warning. | Next | events, materials | Raised after Gemini's argument: a bridge that falls without warning looks like a fault, and a groan gives people a second to run. Cheap. Needs a real load figure (M376 or M418) and connected sound. One creak report with M357. |
| [M445](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m445--pre-computed-stress-tensor-influence-maps--auto-tagged-structuralrole-linear-superposition) | Works out in advance how each part reacts to weight, wind and waves, and marks which parts carry load. | Doubt | materials, wind, changing shape | Gemini agrees the stress maps aren't needed. It wants the automatic marking of what carries load, because nobody marks a hundred houses by hand. Good point: try whether M410 and M418 find it from what stands on what. If not, add a small marking step to M411. |
| [M448](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m448--1216-pass-jacobi-pcg-axialshear-truss-force-solver-over-structural-skeleton-graphs) | Bridges, cranes and siege towers made of bars pass load along the whole frame when one bar is cut. | Later | materials, joints, cloth-rope solver | A small force solver for frames only. Try M418 on a braced bridge first; build only if that looks wrong. Exact replays need care. |
| [M450](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m450--heymans-safe-theorem-3-variable-linear-thrust-line-solver-for-stone-arches-vaults--towers) | Stone arches stand while the push stays inside the stones, and fold at four points when it can't (Heyman). | Later | materials, changing shape, joints | Elegant but for arches only. Until then an arch falls when its keystone or a side stone goes, by M410 and a mark. |

## Cutting and piercing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M413](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m413--additive-multi-blow-ligament-profile-u8-32-with-v-notch-breakout--s_textremi_textrem-severing) | Remembers how much thickness is left along a part, so repeated cuts add up and it snaps when too little remains. | First | one blow, materials, saving | Round 18's profile, same 15% limit. Must be the only judge of "cut through"; M424 and M438 each bring another. Test: one plank, ten blows. |
| [M414](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m414--two-stage-griffith-g_c-plastic-bevel-entry--mode-i-along-grain-crack-run-ahead-integrator) | Works out how deep a blade bites across the grain and how far wood splits along it, from energy and material (Griffith). | Next | one blow, materials | Formula corrected, and its sums now check out: 1.5 cm across the grain, about 30 cm along it at 50 J. But the starting depth and the friction were picked to reach that answer, so only the axe trial can prove it. Its dent from a blunt spar, 0.2 mm, looks too small. |
| [M415](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m415--calibrated-poncelet-ballistic-pass-through-dt---t_hit-ray-continuation--bounce-cancellation) | A fast ball goes through thin walls, slower, and sticks in thick ones; what it loses pushes the wall (Poncelet). | Next | one blow, materials, openings, events | Round 18's formula, numbers corrected: 275 m/s after 10 cm, 179 after 30, stops near 50. Undoing the library's bounce is the hard part. Also throw splinters off the back when the ball sticks, by a simple energy rule (the effect of M449). |
| [M424](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m424--local-narrow-band-32168-05-mmlsb-sdf-brick-carving-for-arbitrary-edge-cuts--piercing) | Cuts at any place and angle by carving a small 3D grid laid over the struck area (signed distance field). | Test | changing shape, one blow, less far away | Engine plan says "later, if wanted". Rival of M426. Cells of 1 to 2 cm are as big as an axe bite. Mustn't decide severing separately from M413. |
| [M426](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m426--analytic-half-space-plane-bisection-bspcsg-slicing-with-sliver-guard--instant-interior-caps) | Slices a part in two along a flat plane anywhere and closes both cut faces. | Next | changing shape, less far away, one blow | Simplest real cut; enough for poles, planks and trees. Needs closed models (M411). Flat saw-like faces need splinters or a stepped edge. |
| [M433](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m433--tsai-wu-orthotropic-failure-surface-with-blow-to-cauchy-stress-projection) | Decides from a stress formula whether wood tears, splits or shears at any angle to the grain (Tsai-Wu). | Doubt | materials, one blow | Needs a contact force that is itself a rough guess, so its precision is false. M414 with the grain angle already chooses split or chop. Gemini agrees to let it go. |
| [M441](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m441--radial-concentric-polar-voronoi-brittle-shattering-with--3-cm-gpu-shard-sliver-guard) | Glass and ice crack in rays and rings from the hit; car glass webs, other glass crumbles. | Later | materials, openings, less far away | Corrected: the library takes a 6 mm pane, and thins its rounded edge by itself. Drawn-only shards are still sensible, for cost. First needed for car windows and cockpits. |
| [M446](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m446--coulomb-mohr-shear-plane-fracture--conical-crater-spall-for-stone-walls-concrete--masonry) | Stone and concrete columns shear on a slant and walls crack along the mortar first, with cone-shaped craters. | Later | materials, one blow | "Mortar before stone" is simple and belongs in M410's bonds now. The slanted cut is one angle handed to M426. |
| [M447](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m447--conformal-64-ray-blast-wave-pressure-attenuation-confinement--exact-los-cover-shadowing) | Explosions are stopped by walls, people behind cover are safe, and blasts in closed rooms hit harder. | Later | one blow, rooms, openings | When there are explosions. The direct check for each person is the valuable part. Must send ordinary blows (M403). Overlaps M287. |
| [M449](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m449--hopkinson-bar-1d-elastic-stress-wave-reflection-model-for-non-piercing-rear-surface-spalling) | A heavy shot that sticks in a thick wall still throws splinters off the back (stress wave). | Doubt | one blow, materials, events | Gemini agrees the formula isn't needed. The effect stays wanted and moved to M415: a ball that sticks still throws splinters off the back. |

## Falling pieces

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M416](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m416--dual-tier-debris-pipeline-24-jolt-chunks--carrier-local-mott-gpu-heightmap-bounce-splinters) | Each break makes two to four real falling pieces; hundreds of small splinters are only drawn, and settle on the floor or deck. | Next | less far away, events, materials | Agrees with round 18. Splinters bouncing on a moving deck's height map can wait; let them fade first. |
| [M417](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m417--deterministic-ring-buffer-debris-budget-batched-chunk-re-absorption--set_shape_waking_in-eviction) | Limits loose rubble: settled pieces become part of the ground, and the oldest small ones disappear, independent of the camera. | Next | less far away, saving, changing shape | Needed before a long siege. Begin with a cap and removal; merging into the ground is harder. Disappearing in plain view needs a look. |
| [M428](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m428--dynamic-structural-island-to-chunk-rigid-body-merging-com-recentered-cluster-welding) | A loosened group of parts falls as one body instead of forty jostling ones, keeping the motion it had. | Next | changing shape, saving, less far away | Comes right after M410; the first proof may drop single stones. Weight and balance maths is the same as M460. Large flat pieces need care. |
| [M429](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m429--pre-cooked-grain-aligned-voronoi-templates-with-impact-frame-affine-warping--sliver-filtering) | Stone blocks and crates shatter by a few ready-made crack patterns, centred on the hit and stretched to fit (Voronoi). | Test | changing shape, materials, less far away | For things without parts. Rivals M443 and simply cutting models beforehand. Stretched patterns may look repeated. |
| [M431](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m431--deterministic-lethal-spall-cone-raycapsule-hurtbox-sweep-coupled-to-blow-exit-energy) | Splinters behind a pierced wall wound people in a cone, and solid cover protects them. | Next | one blow, events, materials | Raised after Gemini's argument: it is where breaking and wounds meet, for soldiers behind a wall. After M415 and people's wounds. Balls and debris ignore people today (eng-physics/src/layers.rs). Same rules for material and cover as balls. Nearly the same as M086: build once. |
| [M436](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m436--recursive-secondary-fracture-of-falling-chunks-with--015-e_pre-dissipative-impulse-handoff) | Falling slabs break again when they land, at most twice, and lose most of their bounce. | Next | one blow, materials, less far away | Raised after Gemini's argument: a two-ton slab that lands whole looks like rubber. Follows from M403 almost free, so add after M428. The cap on repeats matters. Keeping only 15% of energy is a tuning guess. |
| [M443](../../research/next-systems-500/domains/09-material-breaking-cuts-collapse.md#m443--precomputed-modal-fracture-modes-via-pure-rust-fracture-cook-cli-sellán-siggraph-2022) | Statues and columns break at their natural thin spots, worked out in advance by a special tool (fracture modes). | Doubt | changing shape, materials | A whole offline solver for a few props. An artist or the model tool can cut the thin spots beforehand. Rival of M429. Gemini agrees to let it go. |
