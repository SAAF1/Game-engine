# Grass, trees and forests

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Plants in [Milestone 6](../OUTLINE-M4-M6.md). Felling a tree is brick 4 of the [engine plan](../ENGINE-PLAN.md), Milestone 5. Fire comes later.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

In the land sandbox, a meadow and a small wood. IDs: W101, W105, W108, W112, W122, W127, W148.
- **Meadow:** close grass made of solid blades. Move the world's zero point by 1,000 m: no blade jumps.
- **Path:** ten people walk the same line. The grass lies flat, then stands up again. Save halfway, same ending.
- **Wood:** 2,000 trees that cost the physics nothing while nobody is near. A ball and a person are still stopped by a trunk.
- **Memory:** cut one tree, walk 2 km away, come back. It is still down.

Then wind through the grass (W103, W104), then far trees (W134), then the tree that falls the way it was cut (M426, M440).

## Must be built together

- **W101, W105 and W148:** blades, where they stand, and the text file that describes them.
- **W108, W112 and W109, with W366 and W432:** one record of pressed ground in the simulation, and one picture made from it. Vehicles ask for the same grid at the same size.
- **W122 and W127, with W091 and M456:** trees made from a number, and one list of what changed. Without that list a cut tree grows back.
- **W122 and a way to hit resting trees:** see "Wrong or risky".
- **W103, W104, W115 and W117 with M271 and M272:** one wind for grass, trees, ripples and sound.
- **W131, W132 and W409 with M481:** one place that says burnt, wet or broken.
- **W110 with M459:** the simulation must own how wet the ground is. Today only the pictures know.

## Can safely wait or be split off

Fire in the woods (W128, W129, W130, W133), storms that fell trees (W123, W125), shelter behind woods (W118), crowd paths (W113), leaf sound (W147), light spots under trees (W142), and hiding in plants (W146) until there are minds to hide from.

What must stay possible: every tree keeps one lasting number, each species has room for more figures in its file, and wind is asked for by place.

## Decide before starting

- **W101 with W102, or W107, for grass beyond 35 m.** Solid blades, or grass painted by a compute program. Test: the same meadow in the land sandbox at 1707×960. Solid blades lose if the other is at least 0.25 ms faster on the M1 Pro and looks the same.
- **W134, W135 or W136 for far trees.** Stored pictures, closed treetop surfaces, or a dozen flat cards. Test: 50,000 trees from a turning aircraft. Compare time and picture jumps.
- **W108 or W111 for paths.** A grid of squares, or a list of strips. Test: ten cars on the same road and 500 people crossing a field. The grid loses if it can't show a clean tyre edge up close.
- **W150 or ordinary drawing.** We turned drawing led by the graphics card off for ships because it was slower. Plants may be the opposite case, so measure again with plants.

## Wrong or risky in the research

- **W122:** resting trees have no body. W126 finds them for vehicles, but nothing says how a walking person, a ball in flight or a line of sight does. As written they pass through. Trunks must be solid near anything that moves, not near the camera, and a fast shot must ask about the trees along its path.
- **W124:** two equal and opposite pushes make a trunk turn around its own middle. They don't hold its foot on the stump.
- **W126:** compares momentum with a bending strength. Those are different things. By its rule a 1,500 kg car needs 267 m/s to break a 20 cm tree.
- **W146:** forgets the depth of the crown, so 5 m of leaves hides everything. A sensible version lets about a third through.
- **W137:** promises 2.4 times less empty leaf card. Its own figures give 1.3 to 1.8 times.
- **W111:** one car fills its limit of 16 strips in one tile.
- **W119:** its formula gives 20 flutters a second for a 5 cm leaf, not 3 to 9.
- **W140:** assumes four shadow maps. We use two or three, and nothing beyond 120 to 200 m casts a shadow in our current looks.

**Checked and true:** the weather already has rain, drying, temperature, humidity, and colder air higher up (`crates/eng-env/src/lib.rs`). Wind has one sound for each ear and nothing for leaves (`crates/eng-audio/src/weather.rs`). Saving refuses any joint (`crates/eng-physics/src/exact.rs:239`). There is no plant code yet: grass in the land sandbox is only a ground picture.

# Every idea

## Grass

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W101](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w101--analytic-quadratic-bezier-opaque-grass-ribbons-zero-discard-tbdr-vertex-pull) | Close grass is made of solid curved blades instead of see-through cards, which suits our graphics card. | First | plants, less far away | The 2.4 MB for 150,000 blades is right. Keep ground tiles small: its number format places blades only to 3 cm at 32-64 m. Rival far away: W107. |
| [W102](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w102--area-conserving-blade-widening--sub-pixel-quad-overdraw-prevention) | Farther grass uses fewer but wider blades, so a meadow stays full without drawing millions. | Next | plants, less far away | Pair with W101. The width must grow smoothly or the field shimmers. Test while walking, not in one picture. |
| [W103](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w103--euler-bernoulli-tapered-cantilever-blade-flexural-rigidity-eis) | Each blade bends properly in the wind and keeps its length instead of stretching. | Next | wind, plants | Sum wrong: the tip drop should be about 0.30, not 0.38, so blades bend 25% too deep. Length is off 2 to 5%, not under 1%. Easy to correct. |
| [W104](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w104--analytic-honami-canopy-mixing-layer-wave-coherent-meadow-wind-ripples) | Visible waves of wind travel across a field, slower than the wind itself. | Next | wind, plants | Same waves as M272. Build once, with M271, so grass, water and sound agree about each gust. |
| [W105](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w105--i64-world-millimeter-tile-hashed-grass-seeding-origin_step-invariant) | Every blade grows from a fixed number for its place, so nothing jumps when the world's zero point moves. | First | origin, plants, picture tests | Our zero point moves by 1,000 m steps. `xtask shot --shift` already exists and can prove this. Same idea as W014 and W016. |
| [W106](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w106--rounded-blade-normal-tilting--derivative-driven-specular-anti-aliasing) | Blades look rounded and stop sparkling in low sun. | Next | plants, less far away | Cheap addition to W101. Compare with the smoothing over time we already have before adding more. |
| [W107](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w107--compute-software-rasterized-sub-pixel-grass-splats-into-u32-visibility-buffer-35150-m) | A compute program paints far grass directly into a small picture, with no triangles. | Test | plants, less far away | Rival of W101 with W102. It must read the ground's depth first, which can be dear on our card. Start only if solid blades prove too slow. |

## Paths and pressed ground

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W108](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w108--sparse-chunk-delta-trample-grid-0-b-untouched-adr-010-saveable) | The simulation remembers where grass was walked or driven flat, only where it happened, and saves it. | First | ground, surface marks, saving | Same grid as W366: build one. Sum gap: its clock runs out after 255 s with 12% of the bend left, so grass jumps up. No save function exists in `eng-sim` yet. |
| [W109](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w109--multi-observer-toroidal-gpu-trample-clipmap-fed-by-sim-stamp-stream) | The graphics card keeps three rings of the pressed-ground map around the viewer, copied from the simulation. | Next | ground, surface marks, plants | Same job as W432: one map, not two. It must be possible to rebuild it fully from the simulation's record. |
| [W110](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w110--agronomic-viscoelastic-stem-recovery--moisture-dependent-plastic-soil-yield) | Springy stems stand up again, while wet ground keeps a rut and stays softer. | Next | ground, materials, saving | Needs wetness owned by the simulation (M459). Today only pictures know it (`surface/wet.rs`). One pressure rule with W361. |
| [W111](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w111--polyline-swept-capsule-analytical-trail-buffer-for-sharp-wheel--hoof-ruts) | Long tracks are stored as strips from point to point instead of a grid. | Test | surface marks, saving | Sum wrong: one car lays 16 strips in a 16 m tile, so the limit is full at once. Same idea as W434. Good for far tracks beside W108. |
| [W112](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w112--zero-tick-lazy-elastic-recovery-via-closed-form-timestamp-decay) | Grass stands up again by looking at when it was pressed, so no work is done each step. | First | plants, saving | Same trick as W096. Works after loading and for places nobody watches. Needs a rule for dry grass that never recovers, and for old times. |
| [W113](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w113--continuum-crowd-flux-to-trample-aggregator-bridging-m235) | A large crowd presses paths by how dense it is, not foot by foot. | Later | ground, less far away, minds | Needs M235. Each 2 m crowd square covers 64 small squares, so it saves less than claimed. Same result must come from few and many people. |
| [W114](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w114--anisotropic-rut-micro-normal-exposed-subsoil-albedo--pooled-water-roughness) | Ruts and footpaths look like grooves with bare, wet soil, without changing the ground's shape. | Next | ground, surface marks, materials | Same shader job as W440. Use its choice of reading neighbours in the map, which avoids blocky edges. |

## Trees and leaves in the wind

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W115](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w115--cook-time-3-level-pivot-painter-hierarchical-trunk-branch-twig-gpu-sway) | Trunk, branches and twigs each sway in their own rhythm, worked out on the graphics card. | Next | wind, plants | Needs M271. Limits a species to 256 joints. The model tool must know which branch each point belongs to. |
| [W116](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w116--shinozaki-pipe-model-allometry-for-automatic-branch-resonant-frequencies) | Big trees sway slowly and saplings quickly, worked out from their size. | Next | wind, plants, strength | Trunk sum fits: about 0.4 swings a second at 20 m. Branches give about 4.5, not the 0.7-1.5 claimed, because the leaves' weight is missing. |
| [W117](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w117--vogel-exponent-canopy-streamlining--non-linear-gale-reconfiguration-f_d-propto-u2mathcalv) | In a storm treetops fold and narrow instead of bending flat to the ground. | Next | wind, plants | W123 uses a different wind rule, so doubling the wind means 2.4 times the push here and 4 times there. Use one rule. |
| [W118](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w118--canopy-aerodynamic-roughness-z_0--leeward-wind-shelter-wake-coupling) | Wind is slower inside and behind a wood. | Later | wind, plants, voices | Join M297 and M291, never a second wind map. Matters for sailing past a wooded shore and landing beside trees. |
| [W119](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w119--dual-frequency-strouhal-leaf-card-flutter-with-distance-amplitude-clamping) | Leaves flutter close by, and the motion fades out before it becomes flicker. | Next | wind, plants, less far away | Sum wrong: a 5 cm leaf gives 20 beats a second, not 3 to 9. Use a measured pace. The fading rule is good. |
| [W120](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w120--quasi-static-blast-wave-impulse-ring-buffer-for-shockwave-foliage-recoil) | An explosion or rotor sends a ring of bending through grass and leaves. | Same | wind, plants, events | M287 already says it. One blast (M447) should drive plants, dust, pushes and sound. |
| [W121](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w121--16-byte-quantized-foliage-vertex-format-with-packed-pivot--thickness) | Tree shapes take a third to a quarter of the usual memory. | Later | plants, loading | Sum right: 16 bytes for each point. Worth it once we have forests to measure. Leave room for the branch number W115 needs. |

## Trees that break, fall and are remembered

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W122](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w122--zero-cost-dormant-forest-stand-with-lazy-eng-physics-promotion-000-ms-untouched) | A forest costs the physics nothing until someone touches a tree. Only then does it become real. | First | less far away, saving, plants, physics questions | Missing: how people, balls and sight notice a resting tree. Only vehicles do (W126). Make trunks solid near movers, not the camera. It cites M401 for blows, but that is M403. |
| [W123](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w123--forestgales-critical-windthrow-vs-mid-trunk-snap-failure-model) | A storm breaks or uproots the weakest trees at the edge of a wood. | Later | wind, strength, events | Uses another wind rule than W117. Needs W122, W127 and gusts first. Rare, but unforgettable. |
| [W124](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w124--wedge-notch--torsional-hinge-wood-directional-felling-advancing-m440) | A cut tree falls around its notch, tears on its hinge and comes down properly. | Same | joints, strength, one blow | M440 with M426. Sum wrong: its pair of pushes turns the trunk around its middle and leaves the foot free. Either a joint that can be saved, or a worked-out fall. |
| [W125](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w125--root-plate-uproot-disk--permanent-soil-pitmound-stamp-coupling) | An uprooted tree lifts a plate of earth and leaves a pit. | Later | ground, changing shape, saving | Changing the ground makes a save refuse to load today. Needs W032 first. The plate alone could come earlier, over a painted pit. |
| [W126](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w126--dbh-tiered-vehicle-vs-sapling-breakaway-vs-mature-trunk-impulse-gate) | Vehicles push down bushes and thin trees and lose a little speed. | Next | vehicle, one blow, plants | Sum wrong: it compares momentum with bending strength. Use the energy of the blow (M403). Trees of 12 to 20 cm have no rule at all. |
| [W127](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w127--compact-sparse-forest-mutation-log-btreemaptreekey-treedelta-for-adr-010-saveload) | Only trees that changed are saved: cut, burnt, bent or moved. The rest grow from their number. | First | saving, world recipe, loading | One list with W091 and M456. Text lines take more than the 65 KB claimed. A fallen log that rolled needs its place and turn too. |

## Fire in plants

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W128](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w128--rothermel-surface-spread--byram-fireline-intensity-coupling-m458-evolution) | Grass fire runs faster uphill, in wind and in dry fuel. | Same | wind, plants, materials | M495, which is already a trial. The fire squares themselves are M458. |
| [W129](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w129--van-wagner-crown-fire-initiation--ladder-fuel-bridging-criterion) | A small campfire doesn't light a tall tree at once. Fire climbs only when it is strong enough below. | Later | plants, materials, events | Known forestry formula, and it was copied correctly. Needs M458 and M495. Mind the moisture of living leaves, which is separate from W130. |
| [W130](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w130--closed-form-nelsonfosberg-timelag-fuel-moisture-1h-grass-10h-brush-100h-logs) | Twigs dry in an hour, branches in a day and logs in days, so a dry summer matters. | Later | plants, saving, materials | Checked: humidity is already in the weather. Cheap, and useful without fire too: colour of the grass and brittle wood. |
| [W131](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w131--single-byte-4-stage-tree-burn-progression-intact--scorched--torch--charred-snag) | One number for each tree shows whether it is green, scorched, burning or a black trunk. | Next | plants, saving, surface marks | Put it in W127's record. Decide M481's layout of burnt, wet and broken first. |
| [W132](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w132--gpu-char-front--ash-bed-ground-splatting-with-automatic-grass-suppression) | Burnt fields lose their grass and turn black, and cost less to draw. | Next | surface marks, plants, ground | A fourth channel beside pressed ground. Share the map with W109 instead of a separate ring. |
| [W133](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w133--vertex-shrinking-incandescent-ember-edge-leaf-burn-shader-zero-tbdr-overdraw-spike) | Leaves shrink away along a glowing edge instead of needing a flame on each. | Later | plants, particles | Nice and cheap, but only after W131 and M458. Flames above still need something of their own. |

## Far trees and leaf light

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W134](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w134--tight-hull-wind-phase-warped-hemi-octahedral-tree-impostors-with-depth-parallax-self-shadowing) | Far trees are flat cards that show a stored picture taken from the nearest direction. | Test | plants, less far away, camera rig | Favourite of the three: well known, and right for one tree in a field. Watch for jumps while an aircraft banks. |
| [W135](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w135--multi-tree-stand-cluster-canopy-shells-1664-trees-merged-beyond-400-m) | Beyond 400 m a wood becomes a closed treetop surface, so you never look through cards. | Test | plants, less far away | Sum wrong: 400 tiles hold 24,000 trees at its own density, not 200,000. A view to 10 km needs about 19,000 tiles. Good beside W134. |
| [W136](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w136--tight-hull-silhouette-preserving-billboard-cloud-mid-lod-80350-m) | A tree in the middle distance becomes about ten flat cards placed where they hide the change best. | Test | plants, less far away | Same as W259. Triangle sum is right. The empty parts of 30,000 cards may cost more than they save. |
| [W137](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w137--cook-time-tight-convex-hull-leaf-card-trimming-24-tbdr-overdraw-cut) | Leaf cards are trimmed tightly to the leaf, so less empty space is drawn. | Next | plants, less far away | Same job as W258 and W416: one tool step. Sum wrong: the gain is 1.3 to 1.8 times by its own figures, not 2.4. Still worth it. |
| [W138](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w138--two-lobe-foliar-subsurface-scattering-backlit-henyey-greenstein--crown-thickness) | Leaves and grass glow green-gold when the sun is behind them. | Next | plants, materials | Cheap and very visible. Judge it by picture first; no measurement needed to start. |
| [W139](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w139--lidar-informed-canopy-clumping-index-omega--spherical-shell-crown-ao-baking) | Treetops are darker inside, stored in the model beforehand. | Next | plants, less far away | Costs nothing while playing. Give the far card the same shade, or trees change brightness as you approach. |
| [W140](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w140--shadow-cascade-foliage-proxy-splitting-full-csm0-opaque-proxy-hull-csm12-height-mask-csm3) | Simple stand-in shapes cast the shadows of treetops instead of every leaf. | Next | plants, less far away | Same as W256. Its four shadow maps don't match ours: we use two or three, reaching 120 to 200 m in our looks. The idea still holds. |
| [W141](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w141--dither-free-coverage-scaling-lod-hysteresis-preserving-tbdr-early-z) | Trees change detail by shrinking their leaves, not by a dotted fade. | Next | plants, less far away | Good fit for our card. Trunk and far card still need their own change-over. |
| [W142](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w142--wind-drifted-dual-layer-worley-dappled-canopy-light-cookies) | Soft round spots of sunlight move under a tree. | Later | plants, wind | Small slip: two pictures take 32 KB, not 16. Real shadows already give some of this close by. Compare before building. |

## Where plants grow

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W143](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w143--yoda-self-thinning-power-law--shade-tolerance-competition-stand-generator) | A wood grows from a number, with large trees far apart and young ones in the gaps. | Next | world recipe, plants, loading | Neighbouring tiles must agree along their edge. The crowding figure is Reineke's rule, not Yoda's, but it suits. Fits tiles from domain 01. |
| [W144](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w144--biogeographic-alpine-tree-line-salt-spray-coast--riparian-ecotone-rules) | Each kind of plant picks its place by warmth, height, slope, wetness and salt. | Next | world recipe, plants, ground | Checked: the weather already cools with height. Shares its inputs with W025 and W306. The wetness map file isn't in our cooker yet. |
| [W145](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w145--road-verge-hedgerow--fortification-clearing-sdf-masking) | Roads and clearings stay open, with tall weeds and hedges along the edge. | Next | roads, world recipe, plants | Takes plain lines and widths, so walls, rivers and camps can use it. Shares distance-to-road with W038. |

## Hiding, sound and tools

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W146](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w146--pure-rust-foliage-optical-transmittance--ambush-cover-query-eng-foliage) | Tall grass and leaves hide people, and hide them less where the plants are flat or burnt. | Next | minds, plants, physics questions | Sum wrong: 5 m of leaves would hide everything. Divide by the crown's depth. Must read the simulation's plants, not the drawn ones. |
| [W147](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w147--species-parameterized-aeroacoustic-canopy-soughing--leaf-rustle-eng-audio-coupling) | Pines whistle, leaves rustle and tall grass hisses in the wind. | Same | voices, wind, plants | W186: build it there. Checked: our wind has a single tone for each ear. The land sandbox already passes wind to sound. |
| [W148](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w148--validated-text-only-foliageron-species--biome-schema-xtask-check-gated) | One checked text file for each plant holds its size, strength, home, fuel and recovery. | First | materials, plants, world recipe | Start with what grass and trees read now. Wood strength should point to M404's material, not repeat it. |
| [W149](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w149--headless-foliage-overdraw-blade-count--forest-delta-telemetry-gate-xtask-shot) | Each test picture also reports blades, trees, empty pixels and how many trees became real. | Next | picture tests, plants | Extend the counts in `stats.rs` and the timings in `gputime.rs`. Fail a check only on counts, not on timings. |
| [W150](../../research/world-systems-500/domains/03-living-foliage-forests-grass-ground.md#w150--unified-hierarchical-gpu-foliage-scene-graph-grass--brush--trees--impostors-in--8-indirect-calls) | One path on the graphics card picks and draws all plants. | Test | plants, less far away | We turned card-led drawing off for ships as slower (`draws.rs`). Plants may differ. Decide before writing a second plant drawer, not before the first. |
