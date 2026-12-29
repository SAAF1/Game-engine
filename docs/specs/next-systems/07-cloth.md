# Cloth: banners, sails and clothing

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** [Milestone 4](../OUTLINE-M4-M6.md). Clothes on people also belong to Milestone 5.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

One canvas banner on a pole on land, in gusts (M301, M305, M306, M307, M308, M318, M319, M323). It needs wind (M253) and brick 2, joints that can be saved.
- It fills, drops and wraps round the pole without passing through.
- It pulls on the pole; a strong gust rips out one fastening.
- Swap the text file and silk moves unlike canvas.
- Save in mid-gust and load: the same motion follows.

## Must be built together

- Cloth and rope share one solver (M301 with M359 and M373), one set of shapes to slide over (M319, M369) and one way of pulling on bodies (M306, M360). Don't plan them as unrelated milestones.
- M301, M302 and M305. The space cloth is solved in decides what is saved.
- M306 and M307. Wind reaches the cart or pole through the fastenings only.
- M318 with brick 3's material files (M404).
- M325 or M332 with M309, M315 and M316. All must hear about a tear.
- M310, M338 and M342. One plan for how clothes sit on bodies.

## Can safely wait or be split off

- M322, better cloth look: no simulation, could be done now.
- M310 and M342: only the clothes models, no simulation.
- Tearing (M317, M325, M344): after bricks 3 and 4.
- Crowds and speed: M331, M341, M350.
- Folding wings (M347): with a flying game.

## Decide before starting

- **Solver:** M301 or M327. Hang a heavy bar on light cloth, and try a rope.
- **Clothes:** the library's cloth (M303, M312, M340) or our own (M336). Put one cloak on a crouching person, then save and load.
- **Tearing:** holes (M325) or real flaps (M332). Start with holes; look at one sword cut close up.
- **Fine folds:** M321, M334 or M335. Compare one squeezed cloth in low sun.
- **Far cloth:** M284, M324 or M350.

## Wrong or risky in the research

- No times were measured. "Proven" only means known elsewhere.
- M334 and M335 disagree: for the same squeeze, M335's folds are 2.5 times higher. M334's sum is right by my check. M335's folds also look 1.4 times too narrow against the published rule, as I remember it.
- M313 reads light's rooms for shelter. Ask the wind instead.
- M312 and M343 use nearness. It must be to players, never the camera.
- M309 fights rolling up (M333), folding wings (M347) and ribs (M348) unless each adjusts it.
- M320 adds fast shaking forces, which M278 warns against.
- Wet and burnt are stored twice (M308, M329).
- M340 changes the physics library. That needs the owner's yes (ADR-012).
- The library doesn't save every cloth setting (vendor/oxijolt/src/soft_body/skinning.rs says so).
- The library refuses cloth points lighter than one gram, so fine silk needs few points or our own solver.

# Every idea

## The cloth itself

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M301](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m301--pure-rust-bevy-free-eng-cloth-soa-simd-small-steps-xpbd-core) | Cloth as a net of points kept at the right distances, solved in many small steps (small-step XPBD). | First | cloth-rope solver, saving | The default; M327 is the rival. Share the solver with ropes (M359, M373). No cloth code exists in the simulation yet. |
| [M302](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m302--carrier-local-simulation-frame-for-moving-vehicles-ships-aircraft--carts) | Cloth on a cart, ship or plane is worked out in that thing's own space, so speed and distance don't tear it. | Next | cloth-rope solver, saving | Decide it at the start, because it changes what is saved. The first pole stands still, so building it can wait. |
| [M309](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m309--geodesic-long-range-attachment-lra-inequality-constraints-preventing-over-stretch) | Every point knows how far it may be from its fastening, so long banners don't stretch like rubber (long range attachments). | Next | cloth-rope solver | Work it out again after a tear, or loose flaps hang in the air. Conflicts with M333, M347 and M348 unless they adjust it. |
| [M318](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m318--data-driven-fabricron-text-schema-orthotropic-textile-properties) | Each fabric is a text file: weight, stretch, stiffness, tear strength and how it takes water. | First | materials | Should be the same material files as brick 3 (M404), not a second kind. |
| [M323](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m323--singularity-free-linear-quadratic-isometric-bending--stiff-hem-seams) | Cloth resists bending, more so at hems, with a cheap calculation (quadratic bending). | First | cloth-rope solver, materials | Without it, cloth crumples into spikes. |
| [M327](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m327--vertex-block-descent-vbd-distance-2--split-bend-parallel-cloth-solver-siggraph-2024) | Another way to solve cloth, point by point, said to be steadier with heavy weights (vertex block descent). | Test | cloth-rope solver | Rival of M301. Settle it with a heavy bar on light cloth, and with ropes. |
| [M337](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m337--velocity-level-rayleigh-edge--rigid-preserving-cloth-damping-zero-billow-loss-anti-jitter) | Calms trembling in the cloth without making it fall or fill as if under water. | Next | cloth-rope solver | Small. Add with M301 as soon as trembling shows. Work it out in M302's own space. |
| [M341](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m341--deterministic-cfl-wave-speed-adaptive-substep-scheduler-s_min--4-tensioned-floor) | Calm cloth is solved in fewer small steps and violent cloth in more, decided by the simulation, never by a clock. | Later | cloth-rope solver, less far away | Measure M301 first. Changing the number may change stiffness visibly. Needs M349's smallest spacing. |
| [M345](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m345--triangle-colored-strain-limiting-continuum-projection-singularity-safe-svd-of-mathbff) | Stops cloth stretching unevenly when its model has irregular triangles (strain limiting). | Later | cloth-rope solver, materials | Rival of M321's stretch. Not needed while cloth is made of regular squares. |
| [M346](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m346--tension-only-non-linear-yarn-crimp--lock-up-hyperelastic-curve-soft-drape--3-lock) | Cloth is soft when loose and turns firm once pulled tight, like real woven thread. | Next | cloth-rope solver, materials | Small addition to M301, with numbers in M318. Test early: it may make M345 unnecessary. Never apply it when squeezed. |
| [M347](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m347--bat-wing-patagium-elastin-fiber-anisotropic-pre-tensioned-membrane-extended-pose-lra-safe) | Stretchy skin between wing bones stays tight when a bat or dragon folds its wings. | Later | pose, cloth-rope solver, materials | For the flight game, with M288 and M348. M309 must measure from the open wing, or the wing locks shut. |
| [M348](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m348--embedded-breakable-batten--rib-beam-curvature-constraint-rotation-invariant-local-normal) | Thin ribs inside the cloth, as in tents, kites and some sails, which can snap. | Next | cloth-rope solver, one blow, materials | After M323; snapping waits for M317. Loose poles and rods belong to ropes (M378). Needed by M347. |
| [M349](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m349--adaptive-anisotropic-mesh-coarsening-near-pins--refinement-along-free-leechhem-edges) | Puts more points along the loose, whipping edge and fewer near the pole, for the same total. | Next | cloth-rope solver, less far away | Done when the cloth is made. Cheap and easy to compare. Uneven spacing must not change stiffness. |

## Clothes on people

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M303](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m303--unified-two-backend-cloth-router-eng-cloth-aerotearable-vs-oxijoltsoftbody-skinnedvolumetric) | Sails and flags use our own cloth; coats and sacks use the cloth that comes with the physics library. | Test | cloth-rope solver, pose, saving | Two kinds of cloth mean two ways to save, tear and blow. Compare with one cloth for all. Rival choice behind M312 and M340. |
| [M310](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m310--apparel-ease-allowance--cached-64-bit-hidden-body-face-culling-bitmask) | Leaves out skin that is hidden under clothes, so it can't poke through. | Next | pose, less far away | Needs no cloth simulation: can be built early and alone. People with the same clothes should share one body model. |
| [M312](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m312--oxijoltsoftbody-skinned-garment-pipeline-with-backstop--030-clamp--wake-safe-lod-ramp) | Coats and capes near players move with the library's cloth, and a limit keeps every point outside the body. | Test | pose, cloth-rope solver, saving, less far away | Rival of M336. Measure distance from players, not the camera. The library itself warns that some of these limits aren't saved. |
| [M328](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m328--pre-converted-dual-quaternion-skin-weight-shell-with-joint-angle-crease-normals--20-m-lod) | Far clothes simply follow the body, with better bending at elbows and a swaying hem (dual quaternions). | Next | pose, less far away | First check whether the elbow fault can be seen at all from afar. The swaying hem may be enough. |
| [M336](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m336--topology-aware-smooth-min-smin-articulated-skeleton-sdf-body-proxy-with-analytical-gradient) | A smooth body shape for cloth to slide over, without sharp creases at armpits and hips. | Test | pose, cloth-rope solver | Rival of M312. Goes with our own cloth (M301), so M303 decides it. Uses M319's shapes. |
| [M338](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m338--modular-clothing-socket--multi-layer-stack-manager) | Clothes in layers, from shirt to cloak. Only the loose outer one moves; inner ones push it outwards. | Next | pose, materials, less far away | Fits the wish for modular clothes in LATER.md. With M310; M312 or M336 moves the outer layer. |
| [M340](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m340--pure-rust-oxijoltpatch-single-lock-batched-soft-body-vertex-velocity-push-joltc_exth) | A small change to the physics library, so that wind can push library cloth quickly. | Later | wind, cloth-rope solver | Only needed if M303 keeps library cloth. Changes the vendored library, so ADR-012 and the owner's yes come first. Lock costs unmeasured. |
| [M342](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m342--clean-room-2d-pattern-grading--build-bucket-cached-garment-auto-refitting-across-body-builds) | One coat fits thin, broad, short and tall people, by moving it with the body's shape. | Next | pose, less far away | Needs no simulation. Wish in LATER.md. About ten body builds, so crowds still share models. With M310. |

## Saving and showing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M304](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m304--bit-exact-adr-010-deterministic-constraint-coloring--graph-color-simd-batches) | Sorts the cloth's links beforehand, so several can be solved at once with the same result every time. | Next | cloth-rope solver, saving | A fixed order, one after another, is enough to start. M327 would need another sorting. |
| [M305](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m305--compact-lossless-adr-010-cloth-save-state--exactrs-softbody-extension) | Saves moving cloth exactly, and still cloth in very little space. | First | saving, cloth-rope solver | Library cloth would need more work in exact.rs; our own cloth doesn't. Later also save tears (M325, M332) and wetness (M326). |
| [M308](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m308--double-buffered-lock-free-clothframe-render-bridge-wgsl-u32-4-unpack2x16--oct-normals) | Sends only the moved points of a cloth to the graphics card, packed small. | First | less far away | Saves rebuilding whole models each frame. Its wet and burnt values are also in M329; keep them in one place. |
| [M315](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m315--temporal-reprojection-live-shadows--motion-vector-accurate-cloth-taatsr-depthwesl) | Moving cloth casts moving shadows and leaves no smear behind it in the picture. | Next | less far away | With M308. Checked: today's motion code only knows moving objects, not bending ones (eng-bevy/src/surface/depth.wesl:44). |
| [M316](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m316--multi-resolution-cage-deformed-render-mesh-u32-2-unpack2x16float--tangent-frame) | A detailed model with buttons and hems rides on a coarse simulated cloth. | Next | less far away | Needed as soon as a cloth is more than a plain sheet. M332 must tell it where the cloth has split. |

## Fastening and collisions

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M306](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m306--two-way-pin-anchor-contract-between-cloth--rigid-bodies--rope-nodes) | Cloth pulls on what it is fastened to: a pole, cart, person or rope. A fastening can rip out. | First | joints, cloth-rope solver, events, wind | The border with ropes (M360). Wind on the cloth reaches the carrier only through these points, or it counts twice. |
| [M311](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m311--sub-step-relative-motion-swept-capsule-ccd--wet-friction-for-thin-cloth) | Fast poles, swords and arms don't pass through cloth between two steps. Wet cloth grips more. | Next | cloth-rope solver, one blow | After M319. Ropes need the same test (M369). |
| [M319](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m319--dynamic-hierarchy-of-analytic-tapered-capsules-roundedbox--swept-spars-with-break-aware-detachment-f03) | Simple shapes for poles, beams and limbs that cloth slides over, and that split when the pole breaks. | First | joints, changing shape, events | Only a whole pole at first; splitting waits for brick 4. Needs steady part names (M401). Share with ropes (M369). |
| [M339](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m339--compact-2-byte-history-based-penetration-recovery--hard-escape-untangling) | Cloth caught inside a shield or wall is pulled back the way it came, instead of staying knotted. | Next | cloth-rope solver, saving | After M311 and M319. A safety net only. Its counters must be saved. |
| [M343](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m343--normal-cone-intra-patch--3-level-bvh-inter-patch-deterministic-spatial-hash-self-collision-culling) | Cloth close to players doesn't pass through itself when folded or piled up. | Later | cloth-rope solver, less far away, saving | Costly and tricky. Rolled-up sails avoid the need through M333. Nearness is to players, not the camera. |

## Wind and wet

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M307](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m307--coarse-panel-aero-coupling-interface-eng-cloth--eng-aero) | Splits a cloth into a few patches. Each asks for the wind once and gives back its shape, area and holes. | First | wind, cloth-rope solver | Same border as M258; choose one form. The loss through holes must not repeat M276. |
| [M320](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m320--kelvinhelmholtz--traveling-wave-flag-flutter-instability-oscillator-u--u-ρ_air-l--b) | Flags ripple and snap even when edge-on to the wind, by a travelling wave of pressure. | Test | wind, cloth-rope solver | Rival of M278, which warns against such fast shaking forces in the simulation. Try ordinary gusts alone first. |
| [M326](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m326--deterministic-sim-owned-wet-cloth-mass-per-fabric-stiffness-sag-diffusion--drying-sailsrswetrsf09) | Cloth gets wet and heavy, drips and dries in the simulation, and this is saved. | Next | saving, wind, materials | Today wetness lives only in the pictures (eng-bevy/src/surface/wet.rs). Fire needs the same number (M459). |
| [M330](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m330--aerodynamic-added-mass-virtual-air-inertia-stabilization-for-ultra-light-silk-sails--parachutes) | Light silk and parachutes carry some air with them, so they float instead of dropping or shaking apart. | Next | wind, cloth-rope solver | Only for very light cloth. The extra air changes wind and weight, not the links between points. |
| [M333](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m333--continuous-parametric-reefing-furling--brailing-anisotropic-uv-constraint-controller) | Sails, awnings and tent flaps roll or gather up gradually, by shortening the cloth in one direction. | Next | cloth-rope solver, wind, use | Use M259's number for how far it is rolled up. M309's limits must shrink too, or the cloth fights itself. |

## Many cloths at once

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M313](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m313--zero-cost-untouched-sleep-furledhardsleep--calmdynamicsleep--activity-island-wakeup) | Furled or still cloth is skipped until wind, a touch or an order wakes it. | Next | less far away, wind, saving, openings | Gemini reads light's rooms to find shelter. Not allowed: ask M253's wind instead. |
| [M314](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m314--deterministic-sim-tier-vs-visual-tier-4-level-cloth-lod-with-velocity-matched-handoff) | Full cloth near players, simpler cloth far off. What is simulated never depends on the camera. | Next | less far away, saving | Choose one far model first: M284, M324 or M350. |
| [M324](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m324--multi-customer-pcafourier-modal-cloth-basis-with-gust-spectrum-excitation--xpbd-blend-f01) | Far flags and sails move in six prepared basic shapes, driven by the gusts. | Test | less far away, wind | Rival of M284, which is simpler, and M350, which is heavier. |
| [M331](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m331--race-free-vertex-centric--colored-subgroup-tiled-gpu-compute-xpbd-cloth-for-cosmetic-crowds) | Many small cloths that are only decoration run on the graphics card. The game never reads them back. | Later | less far away, wind | Only for crowds. Since the game can't know them, nobody can cut or grab them. Try M328's swaying hem first. |
| [M350](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m350--reduced-order-pod-snapshots--semi-implicit-backward-euler-galerkin-ecsw-nonlinear-membrane-rom) | Middle-distance cloth in eight learned shapes that still reacts to blasts and sudden wind changes (reduced model). | Later | less far away, wind, cloth-rope solver | Heaviest rival of M284 and M324. Must be prepared for each cloth from recorded motion. Only if both look wrong. |

## Tearing and wear

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M317](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m317--unified-blow--cloth-impact-fatigue--puncture-adapter-g_tear-jm-exact-scaling) | The common blow fact decides whether cloth bounces, wears, is slit or gets a hole. | Next | one blow, materials, events | After brick 3 (M403). Tear strength is for each metre of cut; don't multiply it by thickness again. |
| [M325](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m325--u64-tear-bitmask-with-aero-liftdrag-loss-gust-peak-propagation-shadow-mask--tatter-strips-f04) | Holes as 64 squares on each cloth: less pull, light falls through, and rips grow in gusts. | Next | one blow, wind, saving | Simplest tearing; M332 is the rival with real flaps. Its loss of force repeats M276. |
| [M329](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m329--unified-4-channel-cloth-weathering--damage-texture2darray-wet--char--torn--fray-f09--pr-152) | One small picture for each cloth holds wet, burnt, torn and worn, all read at once. | Next | materials, saving | Pictures only; the truth stays in the simulation. Overlaps M308's packed values and M481's picture for buildings. |
| [M332](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m332--fixed-capacity-pre-split-half-edge-seam-pool-with-1-ring-fan-partitioning-for-topological-tearing) | Cloth really splits into separate flaps, using spare points set aside when the cloth is made. | Test | cloth-rope solver, one blow, saving | Rival of M325, which stays as its fallback. A split must also update M309, M315, M316 and M324. |
| [M344](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m344--orthotropic-griffith-warpweft-tear-front-propagation-t_edge--f_edge--w_tributary--ripstop-grid) | Rips run straight along the threads and stop at hems and strong seams. | Next | materials, cloth-rope solver | A rule on top of M325 or M332, so choose that first. Units checked by hand: consistent. Same strengths as M318. |

## Folds and looks

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M321](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m321--anisotropic-warpweftbias-xpbd-compliance--tension-field-principal-strain-wrinkle-normals-f02) | Cloth stretches more on the diagonal, and fine folds are drawn along the direction of pull. | Next | materials, cloth-rope solver | Replaces today's painted folds on moving cloth. Rivals: M334 and M335 for folds, M345 for stretch. |
| [M322](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m322--procedural-micro-weave-charlie-sheen-fwidth-anisotropic-weave--wetness-translucency-surfacewesl) | Soft edge glow, fine threads and believable wetness, so cloth stops looking like plastic. | Next | materials | Needs no simulation: can be done soon and alone. Build on the light through cloth that surface.wesl already has. |
| [M334](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m334--gpu-bicubic-b-spline-subdivision-isometric-cosine-micro-fold-synthesis--analytic-normals) | The graphics card rounds off a coarse cloth nearby and adds real small folds where it is squeezed. | Test | less far away | Rival of M321 and M335 for folds. Shadows need the same shape. Its fold height formula checks out; M335's differs. |
| [M335](../../research/next-systems-500/domains/07-cloth-banners-sails-clothing.md#m335--föpplvon-kármán-post-buckling-tension-field-wrinkle-wavelength-synthesizer) | Tight silk gets many fine folds and heavy canvas a few broad ones, by the fabric's stiffness (tension wrinkles). | Test | materials | Adds to M321. By my own check, folds are 1.4 times too narrow and 2.5 times too high compared with M334's formula. |
