# People, faces, gaze and style

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** G5 of [Milestone 3](../SPEC-M3-any-game.md) and the wish "People mixed from a library of parts" in [LATER.md](../../LATER.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

Three people stand at a rail on land: short and slim, average, tall and heavy. One text file each. Two hold the rail while a lamp is carried past.

You'd see: three different bodies without seams. Knees and elbows sit in the right place. Eyes and heads follow the lamp. When "tired" goes up, backs bend, but hands stay on the rail and feet on the ground.

IDs: M101 (joint list), M103 (one shared surface), M109 (joints fit the build), M110 (recipe), M106 (order of steps), M113 (look at a point). From domain 01 it needs M006 and M010.

## Must be built together

- **M101, M103, M109, M110.** Every model, clip and piece of clothing is made for this joint list and this surface. Change one later and all of them are remade.
- **The order of pose steps (M106)** with domains 01, 02 and 04: base movement, style, action and lean, hands and feet, eyes. Walking, falling and carrying all write into the same joints. The upper back must turn (M126) before hands are placed.
- **One set of strength and tiredness numbers:** M055, M128, M174, M150, M190.
- **One list of face and muscle shapes:** M116, M117, M189, and M143 if it wins.
- **One chooser for detail:** M105 for M118, M123, M148, M167.

## Can safely wait or be split off

- Speech: M130, M131, M139, M145, M147, M148. A milestone of its own, once there are voices.
- Far crowds: M121, M122. They need the final look first.
- Close-up polish: M127, M136, M149.
- Graphics card savings: M111, M112. Only after measuring.
- Small gaze touches (M133, M134, M140) can be done any time after M113.

## Decide before starting

- **Name of the pose crate.** Gemini uses eng-motion, eng-rig and eng-anim for one job. Pick one.
- **Own body at spawn (M114):** ordinary mesh or special pool? Spawn 50 people and look for a hitch.
- **Bent and twisted skin:** one extra twist joint, M132 or M143? Render one forearm twisted and one shoulder raised.
- **Walk styles:** M129 first. Try M142 only if M129 looks plain in a video.
- **Mouths:** M147 first, M130 if words must be readable on the lips.
- **Far people:** M118 against M121. Only a scene with thousands settles it.

## Wrong or risky in the research

- M101 lists eight joints for seven numbers (23 to 29). M102 and M118 count six attachment points, M101 five.
- M118 drops the jaw beyond 12 m. M148 still moves it at 16 to 40 m.
- M137 and M176 are the same lean with different smoothing. With M016 people could lean three times.
- M107 fixes an exact 64-byte save block before anything exists.
- M119 sells taking turns as new. It exists already (moves.rs:135-138).
- M115 wants a new head model. Our maker already uses a face source with such shapes (tools/characters/man/build.py:889).
- True claims: gaze knows only idle or a fixed angle (gaze.rs); the lean freezes when someone holds on (looks.rs:23); eight colours (kinds.rs:60).

# Every idea

## Skeleton and body shape

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M101](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m101--canonical-60-joint-u8-bone-id-abi--flat-soa-skeleton-layout-lod-prefix-reconciled-017023060) | One fixed list of 60 joints for everybody, with the same directions, sorted so that far people use only the first part of it. | First | pose, saving, less far away | Counting error: eight joints listed for seven numbers (23 to 29). Eyes face another way today (gaze.rs:103). Settle the list before any clip or model. |
| [M103](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m103--shared-topology-blend-dont-glue-modular-human-basis-unified-seam-loops) | All heads and bodies share one surface with the same points, so any head blends onto any body without a seam. | First | pose | LATER.md asks for this. Faces, clothes and builds all stand on it. Changing it later means remaking all models. |
| [M108](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m108--rescuing-pr-100s-proportion-normalized-12-m22-m-rig-retargeting-contract) | Scale steps and hip height to leg length, and keep the head below a low ceiling. | Same | pose | Same as M006. Build once, there. Step length is fixed today (stride.rs:13). |
| [M109](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m109--parametric-pca-body-space-with-analytical-joint-regressor-matrix-commercial-safe-mesh-basis) | Move joints with the body's shape, so that knees, elbows and eyes sit right in every build (joint regression, PCA). | First | pose | Only the joint placing is needed first; ten statistical body sliders can wait. Never use SMPL data: its licence forbids our use. |
| [M114](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m114--spawn-time-compute-mesh-baker-with-persistent-storagebuffer-lru-archetype-pool) | Work out a person's own body shape once when they come near, then reuse it (compute bake). | Test | less far away | Try the plain way first: bake an ordinary mesh at spawn. The proposed pool needs its own drawing path. |
| [M124](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m124--allometric-human-proportion-laws-cranial-index--limb-ratio-scaling) | Tall people get longer legs, not bigger heads (allometry). | Next | pose | Replaces today's plain stretching (looks.rs). Feeds M109 and the physics height. Simple formulas; judge by eye. |

## Many people at once

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M102](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m102--flat-bone-pool-bypass-replacing-asiders-60-entity-ecs-joint-hierarchies) | Keep all joints of a person in one plain list instead of sixty separate objects in the scene. | Next | pose, less far away | True today: people coming into sight wake all joints at once (aside.rs). Overlaps M011. Deep change to drawing; measure first. After M101. |
| [M105](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m105--perceptual-arc-minute-foveated-character-complexity-budget-allocator) | Give the finest detail to a fixed number of people who look largest on screen, also through a spyglass. | Next | less far away | One chooser for M118, M123, M148 and M167, or each invents its own distances. Drawing only, never the simulation. Related to M005. |
| [M111](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m111--character-shared-modular-skinning--instance-mega-ssbo-skinuniforms-bypass) | All clothes of one person share one set of joints on the graphics card. | Later | less far away | Only when many layers of clothes really cost. After M102. Overlaps M011. Large own drawing path beside Bevy's. |
| [M112](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m112--compact-24-bjoint-quantized-skinning-buffer-u32-packed-snorm16-quat--f32x3-trans--isotropic-scale) | Pack each joint into less space before sending it to the graphics card. | Later | less far away | Pays only after M111 and with many people near. Can't stretch a joint more in one direction than another. |
| [M118](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m118--hierarchical-60--23--17--0-prefix-joint-skeletal-lod-collapse) | People further away use fewer joints: first no fingers and face, then no hands and feet. | Next | less far away, pose | After M101. Conflicts with M148, which moves the jaw where it is already dropped. Related to M005. Rival of M121 far away. |
| [M119](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m119--frame-coherent-temporal-skinning-staggering--gpu-pose-interpolation-movesrs-upgrade) | Far people are worked out less often; the graphics card fills the pictures between. | Test | less far away | Taking turns already exists (moves.rs:135-138); only the filling in is new. Rival of M042. The code says skips are a pixel or two. |
| [M121](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m121--gpu-quantized-bone-pose-texture-atlas-32-b-carrier-relative-instance-for-8000-agent-distant-crowds) | Very far crowds play movements stored in a texture, with no work on the processor. | Test | less far away | Rival of M118 and M048. Loses limp bodies, wounds and special poses. Only if thousands are seen at once. |
| [M122](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m122--octahedral-billboard-impostor-crowd-tier-75-m-3232-atlas-with-dynamic-normaldye-relighting) | The farthest people are flat pictures that still take light and their own colours (octahedral impostors). | Later | less far away | Only for armies and fleets. Needs the final look of people first. Comes behind M118 or M121. |

## Face and breathing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M104](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m104--compressed-sparse-row-csr-gpu-vertex-delta-morph-buffer-u32-3-wgsl-legal-packing) | Store a face shape only where it moves the skin, not for every point of the body. | Next | less far away | After M103. Needs own drawing code for skin, lashes and the depth pass. Pays only with many shapes; we have three (build.py:889). |
| [M116](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m116--pure-52-blendshape-arkitopenxr-sparse-gpu-morph-pipeline-zero-facial-bones) | Show expressions with 52 standard face shapes instead of extra face bones (ARKit blendshapes). | Next | pose | Our source faces already carry such shapes (build.py:889). Start with about fifteen. Jaw stays a joint. Needs M104 when many. |
| [M117](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m117--unified-64-weight-facs--load-driven-muscle--breathing-morph-bus) | One list of shape strengths for face, breathing and tense muscles. | Next | pose, strength | Settle the list with M116, or load shapes need a second system. 64 places are too few if M143 joins. |
| [M138](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m138--affective-neuroscience-vad--painexertion-state-to-facs-mixer) | Mood, pain and strain numbers become expressions. | Next | strength, minds | After M116. Start with pain, strain, fear and calm. Mouth belongs to speech first. |
| [M144](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m144--sparsity-preserving-localized-regional-16-mode-facs-pca-basis-for-lod1-google-gnm-head-v4-adapted) | Fewer, combined face shapes for people at middle distance. | Later | less far away | Only if M116 proves costly there. Simpler: just use fewer of the same shapes. |
| [M150](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m150--cardiopulmonary-exertion--respiratory-cycle-bodyface-coupling) | Breathing gets faster and deeper with effort, in chest, shoulders and face. | Next | strength, pose | Shows tiredness without a display. Needs one effort number shared with M190. After M117. |

## Posture and movement style

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M106](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m106--pre-ik-8-axis-characterstyle-descriptor--strict-5-stage-pipeline-ordering) | Numbers for heavy, stiff, tired, old and clumsy bend the body before hands and feet are placed, in one fixed order. | First | pose, strength, saving | The order matters most: base movement, style, action, hands and feet, eyes. Removes holds_on (looks.rs:23). Agree it with M003. |
| [M128](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m128--continuous-wound-to-style-impairment-bridge-hurt-bodies--posturegait) | A hurt leg or arm changes walk and posture by a number, without special clips. | Next | strength, pose | After M106 and M055. Must read the same numbers as M055 and M174; Gemini defines three versions. |
| [M129](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m129--strictly-monotonic-stylewarp-phase-aligned-kinematic-style-warping-zero-foot-slide) | Bend the timing and size of one walk into limping, stiff or tired walks (StyleWarp). | Next | pose, strength | After M001 and feet that stay put. Keep time always running forward. Simplest rival of M142. Cited paper not checked. |
| [M137](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m137--ergonomic-load-moment-spine-counter-lean--clavicle-depression) | The back leans against a heavy load and the loaded shoulder drops. | Same | pose, strength | Same as M176, with other smoothing. Build one, or people lean twice. Keep its shoulder drop. |
| [M142](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m142--low-rank-4-harmonic-972-bstyle-svdpca-additive-style-basis-residuals) | Learn small differences of style from recorded walks and add them (Fourier residuals). | Test | pose | Rival of M129, or on top of it. Only if M129 looks too plain. Needs matching recorded clips. |

## Recipe and variety

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M107](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m107--rescuing-pr-100s-save-contract-hard-exact-64-bperson-reprc-character-visual-state) | Save only a few numbers for each person and refer to shared tables by name. | Next | saving | Good rule, but an exact block of 64 bytes freezes the layout too early. Same thought as M007; have one save record, not two. |
| [M110](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m110--deterministic-64-bit-genome--text-validated-characterron-recipe-grammar) | A text file says which heads, hair, clothes and builds a kind of person may have; one number picks from it. | First | saving | Asked for in LATER.md. Give each part its own random draw, so a new hat never changes old faces. |
| [M135](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m135--hierarchical-64-kib-rgba8unorm-multi-slot-palette-lut-texture-upgrading-kindsrs-dyes) | A small colour table gives every person own skin, hair and cloth colours without extra materials. | Next | less far away | Today eight colours for each material (kinds.rs:60), and batching already works. Needed when variety grows. |
| [M146](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m146--blue-noise-spatial-diversity-assignment-for-modular-crowds-carrier-local-morton-z-order) | Neighbours never get the same face, hat and colours. | Next | saving | Small rule at spawn. Later arrivals and rearranged crowds stay imperfect, which is fine. After M110. |

## Eyes and attention

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M113](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m113--upgrading-gazers-to-sim-authored-3d-compactgaze-12-b-f64-safe-entitycarrierpolar-tracking) | A person can look at any thing or point, also on something that moves. | First | pose, minds, saving | True today: only idle glances or a fixed angle (gaze.rs). Wished in LATER.md. Give the target in the frame, not only the angle. |
| [M126](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m126--pipeline-split-eye--head--pre-ik-upper-spine-gaze-synergy-35-ms-biological-lag) | Eyes jump first, the head follows, and far to the side the upper back helps. | Next | pose | After M113. The back must turn before hands are placed, or hands leave the rail. Depends on M106's order. |
| [M133](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m133--bahill-main-sequence-saccade-kinematics--microsaccade-fixation-drift) | Big eye jumps take longer than small ones, and resting eyes still move a little (saccades). | Next | - | Tiny change to gaze.rs, where every jump takes the same time today. Good value for little. |
| [M134](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m134--true-binocular-vergence--interpupillary-distance-ipd-convergence) | Both eyes turn inward to meet on a near thing. | Next | - | After M113. True today: both eyes get the same turn (gaze.rs). Small and cheap. |
| [M140](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m140--gaze-shift-triggered-blink-reflex--dual-lid-eyeball-bulge-contact) | People often blink when they turn their gaze, and squint in rain and wind. | Next | wind | After M113. Today blinks run on their own clock (gaze.rs). Small. |
| [M141](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m141--renderer-side-deterministic-salience-driven-visual-attention-multiplexer-adr-010-pure) | Idle people glance at bangs, speakers and fast things nearby. | Next | events, minds | Drawing only, so replays stay the same. Mustn't replace what a mind really notices. After M113. |
| [M149](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m149--regime-split-carrier-pitch--body-bounce-vestibulo-ocular-reflex-vor-with-nystagmus-reset) | Eyes stay still on their target while the body bounces or the ground tilts. | Later | pose | With M113 a target already does most of this. Only idle glances on a moving floor gain. |

## Making and checking models

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M115](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m115--commercial-safe-character-asset-factory-mesh2motion--kimodo--handcraft--gnm-v4--neko-animator) | One command turns freely licensed movements, grips and heads into our joints and files. | Next | pose | Overlaps M038. Tools and licences not tried here. We already make faces from another source (build.py), so the new head model is optional. |
| [M125](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m125--automated-12-pose-extreme-skin-weight-seam--poke-through-cooker-qa-gate) | A check bends every model into hard poses and finds skin poking out, loose points and open seams. | Next | - | Build with the second person, before the library grows. Belongs to the model checks that brick 4 also needs. |

## Skin, hair and clothes

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M120](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m120--anatomical-u32-coverage-bitmask-triangle-range-body-culling-zero-poke-through-zero-seam-holes) | Leave out the skin that clothes cover, so nothing pokes through. | Next | less far away | After M103. Simplest: cut covered triangles in the model tool, one ready cut for each outfit. M310 does the same for cloth. |
| [M123](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m123--fringe-ribbon--msaa-hair-card--tangent-baked-sculpted-cap-hair-lod-cascade-meshrs-upgrade) | Fine hair strands only at the edges and for few people; the rest get hair cards or a cap. | Next | less far away | True today: strands are see-through with no limit on people (surface.rs:271). The limit is the cheap part, do it first. Needs M105. |
| [M127](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m127--finishing-nobodys-missing-mit-wgsl-micro-realism-upgrades--vascular-tone-on-lean-7k-faces) | Close skin and eyes get undistorted pores, sweat and rain drops, blushing and pallor, light in the iris. | Later | materials, strength | Four small separate jobs. Pores stretch today (skin.wesl:56), worth fixing when builds differ. Drops are polish. |
| [M132](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m132--dual-quaternion-skinning-dqs-with-unorm16x2-radial-bulge-compensation--motion-vector-prepass) | Another way to bend skin so that twisted forearms don't collapse (dual quaternions). | Test | pose | Rival of M143. Both need own drawing code. First try one extra twist joint, which is plainer. |
| [M136](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m136--4-channel-regional-dynamic-tension--wrinkle-normal-map-30-mb-bc5--unpack4x8snorm) | Wrinkles appear when the face frowns, squints or strains (wrinkle maps). | Later | - | Only near faces. After M116. Old, simple method. |
| [M143](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m143--linear-blend-skinning-lbs--15-joint-analytical-corrective-psd-incl-neck-cords) | Shoulders, elbows and neck get hand-made shape corrections at strong bends (pose-space deformation). | Test | pose | Rival of M132. Better looks, more making. Uses M104. |

## Speech

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M130](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m130--jali-two-factor-jaw--lip-procedural-speech-with-lookahead-coarticulation) | Lips and jaw follow the sounds of recorded speech, each sound shaped by its neighbours (JALI). | Later | pose | No voices planned yet. Needs transcripts and an alignment tool. Rival of M147. After M116. |
| [M131](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m131--deterministic-fixed-rate-compressed-viseme-track-format-speechron) | A small text and packed format for mouth movement, started at a step so it replays the same. | Later | saving | Only with speech. Serves M130 and M147, so settle it before either grows. |
| [M139](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m139--prosody-driven-head-nods-eyebrow-accents--phrase-boundary-blinks) | Head, brows and blinks follow the melody of the voice. | Later | pose | After M130 or M147. |
| [M145](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m145--occluded-tongue-2-dof-simplification--analytical-lip-seal-collision-clamp) | Simple inner mouth, hidden when shut, and lips that never pass through each other. | Later | less far away | Lip rule needed with M130 and M138. Hiding the inner mouth can come sooner. |
| [M147](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m147--zero-asset-3-band-acoustic-formant-lip-sync-f1-jaw-f2-lip-round-sibilant) | Mouth moves from the sound alone, also for grunts and roars (formants). | Test | events | Rival of M130 and much simpler. Try it first when voices exist. |
| [M148](../../research/next-systems-500/domains/03-modular-people-faces-gaze-style.md#m148--distance-tiered-speech-lod-16-viseme-jali--3-shape--head-gestures-only) | Mouth movement gets simpler with distance and stops far away. | Later | less far away | Moves the jaw where M118 has dropped it: one must give. After M105. |
