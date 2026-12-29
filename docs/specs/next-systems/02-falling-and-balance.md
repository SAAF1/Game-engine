# Falling, balance and injury

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Milestone 5. Needs bricks 1 to 3 of the [engine plan](../ENGINE-PLAN.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

On land. A few people stand on stairs and a ledge, with a crowd behind them. One ball passes between someone's legs and misses. One hits a shoulder. That person goes limp, tumbles down and comes to rest. As a second step, one hit in the leg leaves someone standing with a limp. Saving mid-fall and loading gives the same ending. The untouched crowd costs nothing extra. IDs: M051, M052, M053, M054, M055, M057, M062, M064. It needs bricks 1 and 2, the blow from brick 3, and the pose from M003.

## Must be built together

- M051 with brick 2 and M351: one way to save joints.
- M052, M054, M057, M064: one skeleton and one set of capsule sizes.
- M055 with M403, M062, M086, M094, M098: one form of blow for people and walls.
- M055 and M072 before M076, M080, M081, M091, M096: they all read the same strength numbers.
- M056, M060, M061, M083: one sum of forces, one balance check. Stumbling steps go through M001 and M002, or two systems fight over the feet.
- M078 with the chosen smoothing tool (M079).
- M058 with M065: resting and waking.

## Can wait or be split off

M063 (people not walking through each other) is useful alone. M073 can follow materials. M059 and M077 wait until many people fall at once. M070, M084, M085, M087, M088, M093, M095, M099 and M100 are later polish.

## Decide before starting

- M052 or M071: drop twenty bodies each way and time both. Prefer M052, because limbs can be tied to things.
- M066 or M067: same hit, same stairs, two videos. Look for shaking and limbs in walls. Going simply limp is the fallback.
- M068 or M069: the same light shoulder hit beside a wall.
- M060 with M061, or M082: push one person with growing force. Keep M082 only if the sway looks clearly better.
- M081, a recorded limp, or M046: judge by eye.
- M091 or one plain tiredness number: keep the plain one unless a scene shows it failing.

## Wrong or risky in the research

- M090: says awake people weigh nothing. They do weigh: the physics library presses them down, and `crates/eng-physics/tests/resting.rs:296` compares awake with resting.
- M069: its trial shot is weaker than the threshold it should pass. Energy alone also treats a shove like an arrow.
- M061: its saving is measured against something nobody would build.
- M057: hits are only right if the simulation knows the drawn pose. Today it doesn't.
- M078: needs getting-up recordings that we don't have.
- M086 and M431 are nearly the same idea in two plans.
- True and important: saving refuses joints (exact.rs:239), and balls pass through people today (layers.rs).

# Every idea

## Falling limp

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M051](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m051--deterministic-constraint--ragdoll-exact-state-codec-in-exactrs--savers) | Saving and loading worlds that contain jointed bodies, including people halfway through a fall, with the same result afterwards. | First | saving, joints, changing shape | Blocks everything here. Checked: exact.rs:239 refuses joints. Belongs to brick 2 with M351: one joint saver. Must also save motor settings. |
| [M052](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m052--zero-patch-custom-articulated-ragdolls-built-from-bodyid--constraintid--groupfiltertable) | Builds a limp body from ordinary bodies and joints, so any limb can also be tied to a seat, rope or hand. | First | joints, saving | Rival of M071. Uses brick 2's joints, no separate system. Near-equal speed is a guess; compare against the library's own version. |
| [M054](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m054--lazy-on-demand-ragdoll-instantiation-000-ms-untouched-living-bodies) | A limp body is made only when someone is hit or falls, taking over their pose and speed, and removed afterwards. | First | joints, less far away, saving, pose | Needs brick 1 (things come and go). Always start several in the same order. Needs the drawn pose on the simulation side (M003). |
| [M058](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m058--carrier-frame-relative-velocity-damping--sleep-detection-for-ragdolls-on-moving-platforms) | Lets limp bodies come to rest on a moving floor, and slide again when it tilts too far. | Next | joints, saving | Gemini says the library's rest test ignores moving floors; test it. Needs M056. Pairs with M065. Not needed for the first scene on land. |
| [M064](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m064--rescued-proportion-normalized-anthropometric-ragdoll-mass--inertia-auto-generator) | Makes the limp body's sizes, weights and joints from a person's height, weight and build. | First | joints, pose, changing shape | Read the real skeleton, never one fixed height. Shares sizes with M057. Joint limits still need tuning by eye. |
| [M071](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m071--55-line-oxijoltpatch-per-joint-motor-stiffness-max-torque--total_lambda-on-ragdollmutragdollref) | Changes the borrowed physics library so its own ready-made limp bodies allow separate strength for each joint. | Doubt | joints, strength | Rival of M052. Needs our own library patch to look after, and still can't tie limbs to anything. Only if M052 proves clearly slower. Gemini agrees: M052 first, and this only if M052 is over 15% slower. |

## Hit facts and injury

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M053](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m053--four-layer-character-collision-matrix-personbody-ragdollpart-hurtsensor-restingperson) | Clear rules for what touches what: walking people, limp parts, resting people, balls and splinters. | First | one blow, saving | Checked: balls pass through people today (layers.rs). Let the swept test (M062) decide hits, not a bounce off a thick capsule. |
| [M055](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m055--plain-hitfact--continuous-bodyimpairment-scalar-bus-latermd44-54-core-contract) | A hit gives plain facts; the game answers with strength numbers for arms, legs, breath and awareness that movement reads. | First | one blow, strength, events, minds | The key agreement, as LATER.md asks. Use brick 3's one blow (M403), not a second form. Gemini corrected its size to 40 bytes. |
| [M057](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m057--on-demand-analytic-12-capsule-locational-hit-query-zero-persistent-hurtbox-rigid-bodies) | Finds which body part was hit, from simple capsules made only at that moment, so shots can miss between the legs. | First | one blow, pose | Needs the simulation to know the real pose (M003); a guessed pose hits air. Same capsule sizes as M064; M086 and M431 use them too. |
| [M062](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m062--swept-capsule-ccd--poncelet-pass-through-momentum-transfer-for-high-speed-strikes) | Fast things are checked along their whole path, stop at walls first, and lose speed passing through people. | First | one blow, events, materials, saving | First version: swept test and push only. Passing through several people after brick 3; share its formula with breaking (M415). |
| [M072](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m072--zero-cost-untouched-sparse-impairment-side-table-for-3200-person-crowds) | Keeps injury and tiredness only for people who have any, so healthy crowds cost and save nothing. | Next | strength, saving, less far away | Simple sorted list is enough at first. Decide with M055 so the save form doesn't change later. |
| [M081](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m081--biomechanical-antalgic-limp-synthesis-from-peak-leg-force-ceiling) | A hurt leg gives a fitting limp: shorter time on that leg, hips dipping, slower pace. | Next | strength, pose | Rival of M046 and of a recorded limp. Needs uneven strides in M001. Agree with M128. Judge by eye against one recorded limp. |
| [M091](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m091--three-compartment-3cc-muscle-fatigue--recovery-ode-driven-by-real-mechanical-work) | Hard work tires muscles quickly, light work hardly, and rest restores them. (three-compartment fatigue) | Next | strength, saving | Rival: one simple tiredness number that drains faster under heavy load. Try that first. Needs true loads from M075, M076; feeds M190. |

## Keeping balance

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M056](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m056--exact-carrier-frame-apparent-gravity--inertial-wrench-integrator-characterrs-upgrade) | Works out the forces people feel on something that turns, brakes or crashes, so a sudden stop throws them the right way. | Next | saving, strength | Same maths as M008: one owner, here. Feeds M016, M058, M060, M073, M083. Speed changes are noisy; test jitter first. The rest of that maths exists: Pose and Motion in eng-core/src/lib.rs:36-56. Put only the felt force there, once, for M157, M205, M302, M466 and M473. |
| [M060](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m060--instantaneous-capture-point-icp--divergent-component-of-motion-push-recovery-stepper) | From speed and height, works out where a pushed person must step to stay up: sway, one step, stagger or fall. (capture point) | Next | strength, pose, saving | Best single idea for stumbling. Steps must go through M001 and M002. Together with M061 the simplest choice; rivals M082. |
| [M061](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m061--closed-form-zero-moment-point-zmp--support-polygon-stability-margin) | Checks whether someone's weight is still over their feet, given slope, load and pushes. (zero moment point) | Next | strength, saving | Pairs with M060. Its saving is compared with hundreds of limp bodies nobody would run, so ignore it. Watch weightless moments. |
| [M063](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m063--soft-elastic-plastic-person-vs-person-crowd-separation--shove-propagation) | People in a crowd push each other gently aside instead of walking through one another, and hard bumps cause stumbles. | Next | saving, less far away, minds | Useful without anything limp; can be its own small job. Rival of M226, and must agree with steering (M210). Bumps need M060. |
| [M073](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m073--dynamic-material-friction-wetness--tilt-slip-solver-replacing-hardcoded-gripslide) | How well feet grip depends on the ground's material, wetness and slope, so people slip on ice or wet boards. | Next | materials, saving, strength, minds | Checked: grip is one fixed number today (character.rs:46). After brick 3 and M009. Minds should be able to ask about grip. |
| [M074](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m074--rescued-continuous-carrier-switch-transfer-with-relative-velocity-stumble-bridge) | Stepping or jumping onto something moving gives a jolt that fits the speed difference, from a knee bend to a tumble. | Next | saving, pose | Foot half is M002, stumble half is M060. The small rest belongs in M060. character.rs already lets feet skid on new ground. |
| [M082](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m082--3d-linear-inverted-pendulum-with-flywheel-lipm-f-analytic-balance-proxy) | Each disturbed person gets a simple swinging-weight model, so crowds sway smoothly and lean back. (inverted pendulum) | Test | strength, saving, pose | Rival of M060 with M061. Only adds sway over time, which M016 may already show. Try after those. |
| [M083](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m083--dynamic-pelvis-counter-tilt--stance-widening-replacing-cosmetic-hull-capsule-lean) | On a tilting floor people keep their hips upright, stand wider and bend their knees, in physics and picture alike. | Next | pose, saving, strength | One owner for lean and stance: covers M035 and overlaps M016. Also renames the ship-named `hull` in character.rs. |
| [M084](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m084--hub-inspired-extreme-perturbation-multi-strategy-balance-state-machine) | In extreme tilts people drop to a hand or knee, or grab something, before they fall. | Later | strength, pose, use, saving | After M060, M083, M093. Needs crouched poses and recordings. First see how a normal fall looks. |
| [M085](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m085--support-polygon-edge-clipping--contact-wrench-cone-at-ledges-parapets--rails) | Nobody balances on air: near an edge or hole only the part of the feet on ground counts. | Later | openings, saving | Needs M061. Uses probes at edges, so it finds broken floors by itself. Check stairs don't trigger it. |
| [M087](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m087--generalized-n-contact--aero-lift-balance-solver-bipeds-quadrupeds--winged-bodies) | One balance check for any number of legs, hands or wings. | Later | pose, strength | Only when a four-legged or flying creature exists. Write M061 so the list of contact points can be longer than two. |
| [M093](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m093--pre-impact-hand-brace-raycast--compliant-wallrail-catching) | Someone about to fall reaches for a wall or rail within arm's length and leans on it. | Later | pose, use, strength, saving | After M060 and hand placing. Pushing on light things needs M159. Must let go past arm's length. |
| [M100](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m100--vestibular-visual-proprioceptive-sensory-fusion-observer-sea-legs-adaptation) | Experienced people move with a rolling floor, newcomers react late, and dazed people sway. | Later | strength, pose, saving | Nice character touch after M083. A plain delay number for each person gives most of it. |

## Many bodies at once

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M059](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m059--deterministic-priority-scored-active-ragdoll-budget-pool-with-soft-eviction-evolving-f19) | Limits how many full limp bodies run at once, choosing by what happens to them and never by the camera. | Next | less far away, saving | Sensible guard for big blasts. Simple oldest-out rule may do. Needs a cheaper form to fall back to (M065 or M077). |
| [M065](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m065--calm-ragdoll-compound-collapse--deterministic-rest-pose-baking) | A body that has come to rest is stored as a fixed pose and its physics parts removed, until something disturbs it. | Next | less far away, saving, joints, openings | Needs reliable waking: floor breaks, tilt, blast, drag. Compare with simple sleeping first. Goes with M058, M097. |
| [M077](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m077--hierarchical-multi-lod-articulation-topologies-12-part--6-part--3-part--ballistic-capsule) | Uses simpler limp bodies with fewer parts when many fall at once. | Later | joints, less far away, saving | Swapping parts mid-fall risks pops and saving trouble. Try a limit (M059) and freezing (M065) first. |

## Driving the body

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M066](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m066--three-tier-jolt-hybrid-pose-drive-hard-keying--soft-velocity-keying--compliant-motor-pd) | Goes from firm to loose control in steps, so a hit person staggers and then falls instead of going limp at once. | Test | joints, pose, strength, saving | Rival of M067, though they can combine. Needs M052. Setting speeds directly may push limbs through walls. First version can simply go limp. |
| [M067](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m067--stable-pd-implicit-proportional-derivative-active-ragdoll-joint-controller) | Tunes the joint motors to the weight each joint carries, so hands and head follow a pose without shaking. | Test | joints, pose, strength | Rival of M066. Try the library's own motors with good settings first; the extra solver only if shaking stays. |
| [M080](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m080--wound-scaled-active-ragdoll-motor-weakness--dangling-limb-sub-island) | Hurt limbs get weaker motors: a wounded arm hangs and swings, a hurt leg gives way. | Next | strength, joints, pose | Weak motors come nearly free after M052, M055 and driven joints. The hanging arm on a walker needs M069. Hands' share is M174. |
| [M092](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m092--contact-aware-safe-falling-reflex-controller-chin-tuck-shoulder-roll--brace) | Conscious people protect themselves when falling: chin in, arms out, rolling; unconscious ones don't. | Next | joints, pose, strength | Cheap and tells the viewer a lot. After M066 or M067, because it needs driven joints. |
| [M095](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m095--gravity-compensated-feedforward-target-bias-featherstone-rnea-lite) | Aims each joint slightly higher to cancel gravity, so limbs can be soft without sagging. | Later | joints, pose | Refines M066 or M067. First see whether sagging is visible. |
| [M099](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m099--antagonist-co-contraction-impedance-modulation-independent-stiffness-vs-damping) | Someone who braces is stiffer and takes a blow better than someone surprised, at the cost of effort. | Later | strength, joints, minds | Refines M066 or M067. Needs a "brace" order from the mind. |

## Small hits and impacts

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M068](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m068--zero-ragdoll-kinematic-proxy--analytic-6-dof-spring-damper-hit-reaction-overlay) | Light hits bend back, head or limb with simple springs and need no physics body at all. | Next | pose, one blow, less far away, saving | Simplest choice against M069. Covers most hits. Don't choose by energy alone: a slow heavy shove and an arrow can have the same. |
| [M069](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m069--partial-body-masked-active-ragdoll-upper-body--single-limb-hit-islands) | Only the struck arm or upper body becomes physical, while the legs keep walking. | Test | joints, pose, one blow | Rival of M068. Gemini's trial shot is below its own threshold. Worth it if limbs must hit walls, or for M080. |
| [M070](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m070--two-way-mass-ratio-contact-governor-between-propsdebriscloth-and-active-ragdolls) | Stops small loose things from flinging a limp body about when they get wedged against it. | Later | joints, one blow | Fix when seen. Making bodies immovable for light things breaks real physics slightly. Look at simpler limits on push speed first. |
| [M086](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m086--deterministic-splinter--shrapnel-lethal-spall-hurtbox-sweep-coupling-f16--round18) | A wall blown in throws a few computed splinter paths that can wound people behind it, unless something covers them. | Next | one blow, materials, events, saving | After brick 4 and M057. Nearly the same as M431 in the breaking plan: build once, one owner. Drawn splinters should use the same seed. |
| [M094](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m094--continuous-multi-surface-fall-impact-energy-absorption--compliance-model) | How bad a fall is depends on landing speed relative to the ground, how soft it is and how one lands. | Next | materials, one blow, events, strength | After brick 3. Gives one fact for each body part, not many. Receives hard falls from M041. |
| [M098](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m098--posture-projected-friedlander-blast--shockwave-overturning-criterion) | A blast pushes people less when they lie down, crouch or stand behind cover. | Next | one blow, events, strength | Good and cheap once M054 or M060 exists. One blast formula for people, walls and loose things: share with M447. |

## Carrying and pulling

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M075](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m075--composite-personload-mass-center-of-mass-shift-inertia--drop-lifecycle-coupling) | A carried load changes weight, balance, leaning and jumping, and flies off with the right motion when dropped. | Next | use, strength, saving | Same job as M160, with M137 for the pose. Its numbers are corrected: half extra weight leaves 58% of the jump height. |
| [M076](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m076--whole-body-contact-wrench-feasibility-polytope-replacing-hardcoded-strength--300-n) | How hard someone can push or pull depends on weight, grip, stance and strength, not one fixed number. | Next | strength, use, materials | Checked: fixed 300 newtons today (character.rs:33). Take the smallest of three limits; simple and good. Needs M073, M055; feeds M159. |
| [M088](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m088--multi-person-cooperative-load-sharing--dynamic-fault-transfer) | Several people carry one real heavy object; if one lets go, their end drops and pulls on the others. | Later | use, strength, minds, saving | After M159, M075, M076. Overlaps M181 and M186. Great moment, but needs people who cooperate. Shared springs can fight and shake. |
| [M089](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m089--mechanical-advantage-tetherropepulley-back-tension--snap-recoil-loop) | People feel the pull of a rope, lean against it, and tumble back if it snaps. | Next | joints, cloth-rope solver, strength, saving | After ropes; shares the hand link with M367. Gemini says only the last part-step's pull is reported: check with a known weight. |
| [M090](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m090--carried-mass--footing-reaction-feedback-onto-light-carriers-evolving-simrs585) | People's weight tips boats, planks and carts they stand on, without keeping resting things awake. | Next | saving, changing shape | Mostly built. Resting people press down (rest.rs:355), awake people too (the physics library does it), and the test they_weigh_down_what_floats_as_much_as_before compares both. Gemini says awake people weigh nothing; that is wrong. Missing: weight of what they carry (M075) and the push of hands (M159). Test whether a cart someone stands on may sleep. |
| [M096](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m096--zero-allocation-load-driven-corrective-pose--muscle-strain-scalar-channel) | Numbers for how hard arms, back and legs work, so muscles tense and faces strain. | Next | strength, pose, events | A wish in LATER.md. Small once M075 and M076 exist. M117 and M138 draw it; agree on the numbers together. |

## Getting up and being moved

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M078](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m078--ragdoll-motion-matching--closest-pose-get-up-stitching) | Someone who fell gets up with the movement that best fits how they lie, checking floor slope and ceiling. | Next | pose, saving | Needs several get-up recordings we don't have. Start with front, back and two sides. With M079, or the change shows. |
| [M079](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m079--quintic-inertialized-ragdoll-to-kinematic-pose-handoff) | Smooths the moment when physics hands the body back to normal movement. | Same | pose, saving | Same tool as M025. Use whichever wins between M021 and M025, once for all. Must be ready with the first getting up. |
| [M097](../../research/next-systems-500/domains/02-active-ragdolls-balance-bodies.md#m097--deterministic-knockdown--incapacitated--graspable-drag-and-carry-state-machine) | Fallen people can be dragged or carried by others, with real weight. | Next | use, joints, saving, strength | After M065, M075, M159. Start with dragging a limp body by a joint; shoulder carrying later. Fits M052, not M071. |
