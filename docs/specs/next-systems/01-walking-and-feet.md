# Walking, feet and moving ground

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** G5 of [Milestone 3](../SPEC-M3-any-game.md), and swimming and climbing in Milestone 5.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

On land. People of three heights walk, run and stop on flat ground, a ramp and stairs, then step onto a slowly moving cart and off again. Start from PR #100 and add M001, M002, M003, M004, M009, M010, M022 and M023. You would see planted feet stay put, heels and toes follow the slope, and arms swing in time. Saving halfway and loading gives the same walk.

## Must be built together

- M001, M002, M023 and M004. All use one stride counter; a second one makes feet slide again. The test comes first.
- The order of pose steps: M034, M045, M047, M022, M010, M006, inside M003 and agreed with M106. Another order undoes earlier work.
- One owner for leaning and stance: M016, M035, M083, fed by one sum of forces (M008 and M056).
- One smoothing tool: M021, M025, M079.
- M013 with M040, or swimmers can't get out.
- M026 and M027 with the shared "how can this be used" files (M151, M157).
- M015 with brick 6, M152 and M201: one form of order.
- M011, M020, M101 and M102 are one drawing job.

## Can wait or be split off

Crowds (M005, M012, M018, M042, M048), small recordings (M019), the big recording library (M028), creatures (M039, M044), M033, M045, M046 and M050. Climbing, swimming and vaulting can each be a milestone of their own after feet.

## Decide before starting

- M021 or M025: play fast repeated changes with both side by side, and save halfway through. Keep one.
- Few recordings with M024, or M028: first count which recordings we own with clear rights. Without a large library M028 is out.
- Creatures by M036 or M044: one four-legged creature, both ways, on video.
- Where pose code lives. Gemini's domains give it different homes. Choose one Bevy-free place.
- Does the simulation know the full pose of everybody, or only of people near a hit? Domain 2 depends on this.

## Wrong or risky in the research

- M001: people aren't all in step today; each already starts at another part of the stride. The single step length is real (stride.rs:13).
- M003: the fields add up to 52 bytes, not 48, so its own check would fail.
- M007: rounding saved positions can't resume exactly unless the running state is rounded too.
- M013: its body density is lighter than water, so a limp person floats.
- M015: facing is only for pictures (facing.rs:1), so it doesn't block sideways movement.
- M041: the landing squat reaches its limit after a drop of about 0.4 m.
- M049: no twist joints turned up in the character code or tools.
- M028: title and text name different search trees.
- All speeds and savings are estimates. Nothing was timed.

# Every idea

## Feet on the ground

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M001](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m001--single-phase-locomotion-authority--biomechanical-cadence-law) | One counter says where someone is in their stride. Legs, arms, footstep sounds and foot planting all follow it, with step length growing with speed and leg length. | First | pose, saving | Foundation for M002, M023, M029, M081. Today one fixed step length (stride.rs:13), but people already start out of step. Cures the hurried stepping in PR #100. |
| [M002](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m002--per-foot-independent-carrier-local-pinning--continuous-seam-transfer) | Each planted foot stays fixed to whatever is under that foot, so someone can stand with one foot on a ramp and one on a moving cart. | First | pose, saving | PR #100 is the start; its feet jumped when the ground changed. Only step when M001 allows. Can use a simple ease until M021 is chosen. |
| [M004](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m004--post-blend-post-ik-world-space-foot-slide-auditor--6-scenario-cross-platform-ci-gate) | An automatic test measures how far feet slide, sink or twist in the final drawn pose, across stairs, ladders, tunnels and moving ground. | First | pose, saving | Build before the feet. PR #100 measured before the last blend and missed large slides. Start with walking and moving ground; add swimming scenes when those exist. |
| [M008](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m008--carrier-frame-relative-kinematics-with-zero-lag-com-angular-velocity-feedforward) | Works out movement as seen from the moving thing people stand on, so a fast train or turning platform feels like still ground. | Next | pose, saving | Physics already keeps feet in the ground's own space. The acceleration half is the same as M056: build once, there. |
| [M014](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m014--deterministic-turn-in-place-foot-pivot-controller--signed-climb-velocity-export) | Someone turning on the spot steps round with their feet instead of twisting at the ankles. Also passes on climbing speed and direction. | Next | pose, saving | Two unrelated things. Turning goes with M001 and M002; climbing speed goes with M027. PR #100 leaves feet twisted. |
| [M017](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m017--cached-3-point-ground-plane--lazy-foot-probe-raycast-elision) | On flat ground, foot height comes from the known floor surface; extra probes only near steps, edges and changes. | Next | pose, less far away | Needs M009. First get feet right with plain probes, then save them. Risk: small lips on flat floors. |
| [M022](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m022--biomechanical-foot-ik-heel-toe-roll-ankle-pitchbank--dynamic-pelvis-drop) | Heel and toe settle on slopes, stairs and stones, ankles tilt within limits, and hips drop so the lower leg reaches. | First | pose | Biggest visible gain. After M010, needs M009. Order matters: M034, M045, M047, then this, M010, M006. |
| [M023](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m023--footstep-coupled-contact-tag-extraction-zero-drift-phase-time-luts--4-landmark-sync) | Notes from each walk recording when feet touch and how the body speeds up and slows, so playback matches ground covered. | First | pose | Checked: person.rs maps distance evenly to time. Cheap and removes sliding at the source. Do with M001; made by M038. |
| [M034](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m034--slope-warping--stair-stepping-pelvis-trajectory-remapping) | Bends a flat-ground walk to follow slopes and stairs, leaning the hips suitably. (slope warping) | Next | pose | Before M022 in the order. Try M022 alone first; it may cover gentle slopes. |
| [M045](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m045--look-ahead-predictive-terrain-foot-placement-corridor-2-step-visual-horizon) | People nearby choose the next foothold ahead, landing on the middle of a stair instead of its edge. | Later | pose, less far away | After M022 and M029. Nice for rubble and stairs. Compare with M022 alone first. |
| [M047](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m047--analytical-minimum-toe-clearance-mtc-kneehip-flexion-solver-for-stairs--rubble) | Lifts the moving foot higher when a step or beam is in the way, so toes don't cut through. | Next | pose | Small and very visible on stairs. After M022; reuses the probe from M017, so check that thin beams are seen. |

## Shared plumbing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M003](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m003--pure-rust-bevy-free-eng-motion-crate--compact-48-b-framecharacterkinematics) | A part of the simulation side, free of Bevy, that turns facts about each person into a pose, plus a fuller list of those facts. | First | pose, events | Needed so tests see the drawn pose. Gemini's 48 bytes is wrong: its own fields add to 52, 56 padded. Agree on one place with M079 and M106. |
| [M007](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m007--sub-96-byte-88-b-dynamic-motion-snapshot--immutable-asset-separation) | Saves only what changes about a person's movement, in a small fixed form, and leaves the fixed movement tables in their own files. | Next | saving, pose | Same aim as M107: one layout. Principle right, layout isn't: rounding positions to millimetres breaks exact replay unless the running state is rounded too. |
| [M009](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m009--ground-normal-save-safe-surface-material--carrier-motion-export-from-charactervirtual) | Physics passes on what it already knows about the ground: slope, material, slipping and how the ground speeds up. | First | materials, pose, saving | Checked: CharacterState drops all this (eng-physics/src/lib.rs:173). Slope first, material after brick 3. Feeds M017, M022, M073. |
| [M015](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m015--multi-player--replay-exact-command-locomotion-extension-strafe-sprint-swim-aim-facing) | Orders to a person can also say where to face, how to move and up or down, for players and computer minds alike. | Next | minds, saving | Checked: players.rs drops aiming and actions. But facing is for pictures only (facing.rs:1), so sideways movement isn't blocked, just drawn wrong. Same orders as M152 and M201. |

## Many people at once

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M005](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m005--4-tier-deterministic-screen-height--visibility-motion-lod-0--15--30--60-hz) | Works out people less often and in less detail when they look small or are hidden, judged over every camera, without changing the simulation. | Next | less far away, pose | moves.rs already slows small people to 30 or 15 times a second. Extend that. Goes with M042, M048. Overlaps M105 and M118: one rule for all. |
| [M011](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m011--pooled-prop-animationgraph--custom-gpu-joint-ssbo--3-socket-bypass-in-eng-bevy) | Sends finished poses straight to the graphics card instead of keeping sixty separate joint objects for each person in Bevy. | Test | pose, less far away | Overlaps M102 and today's aside.rs. Decide with M020, M102 and M111 as one job. Gain is a guess: measure first. |
| [M012](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m012--carrier-batched-restrs-kinematic-sleep-refactor--005-ms-idle-crowd-physics) | Makes standing crowds cheaper: asks once for each floor or vehicle what now is asked for every resting person. | Next | less far away, saving | Checked: rest.rs:346 does ask per person, and only ships count as carriers (character.rs:293). Small, separate job. Measure before and after. |
| [M018](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m018--event-driven-static-stand-zero-cost-pose-cache-000-ms-untouched-idle) | Someone standing still keeps their pose and only breathes, until something moves or touches them. | Next | less far away, pose | Fits "untouched costs nothing". On a rolling deck it saves less. Goes with M012. |
| [M020](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m020--deterministic-soa-skeleton-pose-buffer--strict-ieee-8-wide-simd-quaternion-blending) | Keeps many people's joints packed together in memory and works out eight people at a time. | Later | pose, less far away | Same job as M101 and M102: one design. Only if measuring shows joints cost most. Exact equality across machines unproven. |
| [M042](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m042--zero-overshoot-1-step-delayed-geodesic-pose-interpolation-for-throttled-crowds-1530-hz) | People updated less often are drawn smoothly between their last two poses, slightly late. | Next | less far away, pose | Checked: today poses hold between updates (moves.rs). Goes with M005; rival place to do it is M119. Feet still slide a little on moving floors. |
| [M048](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m048--phase-quantized-shared-pose-instancing-for-10008000-distant-crowd-agents) | Very distant people share a small set of ready-made poses instead of each having their own. | Later | less far away, pose | For thousands in view, after M005. Rival of M121 and M122 for the same distance: pick one. Zooming in must switch people back. |

## Posture and leaning

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M006](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m006--proportion-normalized-canonical-rigging--capsule-ceiling-head-clamp) | All heights come from the person's own skeleton, and nobody's head goes through a low ceiling: they stoop with hips moving back. | Next | pose | PR #100 assumed one head height. Do the measuring part together with M010. Overlaps M108. Runs after foot placing (M022). |
| [M016](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m016--exact-single-counted-gravitoinertial-vertical-spine-lean-turns-braking--rolling-decks) | People lean into turns, braking and rolling floors, with the head kept level, from one sum of the forces they feel. | Next | pose | Needs M056. Only one idea may own leaning: agree with M035, M083, M100 or people lean twice. |
| [M032](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m032--continuous-headroom-driven-posture-manifold-with-yaw-symmetric-low-crawl-collider) | People stoop, crouch or crawl as low as the ceiling needs, without jamming when they turn in a tunnel. | Next | pose, saving, openings | Stoop and crouch exist by order. Automatic part first, crawl later; a short round crawler leaves legs without collision. |
| [M033](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m033--multi-floor-pre-baked-local-clearance-strips-for-moving-carrier-interiors) | A map prepared beforehand of head and side room on every floor, corrected where walls or floors were broken. | Later | openings, less far away | Speed-up for M032 only; use plain probes first. Must not read the picture side's rooms. Listen to the shared list of openings. |
| [M035](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m035--rolling-load-lateral-stance-width-expansion--compensatory-pelvis-drop-sea-legs) | People on a rolling floor place feet wider and bend their knees, as far as the corridor allows. | Same | pose | Same as the stance half of M083. Build once there; one owner for stance, or people crouch twice. |

## Body and limb solving

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M010](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m010--rescued-forbidunsafe_code-analytic-2-bone-ik-with-soft-hyperextension) | Bends a knee or elbow so the foot or hand reaches its spot, by direct geometry, easing before the limb is fully straight. (two-bone IK) | First | pose | PR #100 has it. Only the easing near full stretch is new. Base for almost every other limb idea; M164 uses the same code for hands. |
| [M036](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m036--ik-rig-retargeting-kernel-for-multi-morphology-creatures--bipeds) | Transfers a movement to a body of other proportions, or another kind of creature, by matching how far limbs reach. | Next | pose | Needed for the wish "people mixed from parts" (M103, M108). Do people beforehand first (with M038); creatures later. Uses M010, M037. |
| [M037](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m037--analytic-3-bone-clavicle-shoulder-wrist--digitigrade-leg-ik) | Lets the shoulder rise when someone reaches up, and handles animal legs with one more bone. | Next | pose, use | Shoulder part goes with climbing (M027). Animal legs can wait. Twist belongs to M049. |
| [M039](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m039--conic-constrained-fabrik-with-joint-stiffness-weights-for-spines-necks--tails) | Bends long chains such as spines, necks and tails toward a goal within natural limits. (FABRIK with cones) | Later | pose | For creatures with necks and tails. M006 handles human stooping more simply. Same method as M191: one shared solver. |
| [M049](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m049--analytic-swing-twist-limb-roll-joint-propagation-lbs--looksrs-safe) | Spreads the twist of a wrist or shoulder along the limb so the skin doesn't pinch. | Next | pose | Assumes helper twist joints in our skeleton; a name search in the character code and tools found none. Rivals for pinched skin: M132, M143. |
| [M050](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m050--reduced-12-dof-adaptive-damped-least-squares-dls-full-body-ik-via-deterministic-cholesky) | Shifts and turns the hips so a climber's two hands and two feet can all reach awkward holds. | Later | pose, less far away | Try a simple hip shift toward the average of the holds first. Close by only, after M027 and M037. Overlaps M192. |

## Swimming and jumping

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M013](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m013--archimedes-buoyancy-driven-swimming--stamina-gated-treading-kinematics) | People float, tread water and swim, pushed up by the water they displace. Heavy gear or exhaustion pulls them under. | Next | strength, minds, saving | People sink today. Error: its own body density is lighter than water, so a limp person floats, not sinks. Needs only a water-height question, not ocean code. |
| [M041](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m041--airborne-jump-apex-2-segment-parabolic-landing-prediction--impact-handoff-squat) | People tuck in the air, reach for the ground before landing and soften the landing. Hard falls go to the falling system. | Next | pose, events | Checked: mid-air walk freezes now. Its squat formula reaches the limit after a small drop, so most landings look alike. Hard falls: M054, M094. |

## Movement files and tools

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M019](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m019--acl-style-variable-bitrate-uniform-block-quaternion-track-compression-812-clip-ram-cut) | Stores movement recordings much smaller, spending precision only where joints move. (ACL-style compression) | Later | pose | Pointless while there are a handful of clips. Becomes needed with M028. |
| [M038](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m038--offline-retargeting--mathematical-clip-quality-gate-via-neko-animator--mesh2motion) | A tool prepares each movement recording: fits it to our skeleton, closes the loop, marks footfalls and refuses bad ones. | Next | pose, saving | A small version is needed for M023. Check licences and pin tool versions. One tool with M115 and M170; the outside programs it names are untried. |

## Choosing and blending movement

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M021](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m021--critically-damped-spring-damper-inertialization-for-continuous-root-to-pelvis-lag) | Smooths any sudden change with a damped spring that forgets the past, for body, hips, feet and landings. (inertialization) | Next | pose, saving | Rival of M025 and M079. Simplest single tool for M002, M016, M022, M041. Choose one for the whole engine. |
| [M024](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m024--hybrid-two-tier-locomotion-synthesis-phase-graph-core--optional-hero-motion-matching) | A simple blend of few movements drives everybody. Later, a richer search through recordings can take over for people close by. | Next | pose, less far away | Build only the simple half and leave the socket for M028. Close-up version must never change the simulation. |
| [M025](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m025--inertialization-pose-blending-cubicquintic-polynomial-offset-decay) | Smooths a jump between two movements with a curve that ends after a fixed time, playing only the new movement. (quintic inertialization) | Test | pose, saving | Rival of M021; M079 is this same method. Try both on fast repeated changes, keep one. |
| [M028](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m028--compact-feature-indexed-motion-matching-with-quantized-kd-tree-acl-storage--stable-stagger) | Picks the best matching moment from a library of recordings several times a second, for natural starts, stops and turns. (motion matching) | Test | pose, less far away | Rival of plain M024, M044, M046. Needs a large licensed recording library we don't have, plus M019. Title and text disagree on the search tree. |
| [M029](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m029--foot-stride-warping--speed-matched-pelvis-arc-scaling-anti-tip-toe) | Stretches or shortens the stride of one recording to fit many speeds, with hips lowering for long steps. (stride warping) | Next | pose | After M001 and M010. Saves many recordings. Extreme stretch will look odd; still wants separate walk and run. |
| [M030](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m030--directional-strafe-walk-orientation-warping-pelvisspine-counter-twist) | Turns hips and legs toward the way someone walks while chest and head keep facing the target. (orientation warping) | Next | pose, minds | Needs facing orders from M015, and at least a backward walk recording. Without it sideways walking looks wrong. |
| [M043](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m043--froude-number-dynamic-similarity-gait-regime-selector-across-body-sizes--creatures) | Small people start to run at lower speeds than tall people, by one known rule about leg length. (Froude number) | Next | pose | One line of maths beside M001. Useful once sizes differ. Creature values need tuning. |
| [M044](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m044--multi-phase-coupled-central-pattern-generators-cpgs-with-sensory-feedback) | Makes walking, swimming or flapping rhythms from linked oscillators, without recordings, for creatures of any limb count. (pattern generators) | Test | pose | Rival of recordings for creatures (M036). Needs a creature first. Often looks robotic; not for people close by. |
| [M046](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m046--deepphase--periodic-autoencoder-phase-manifold-locomotion-blending) | Uses learned rhythm data, prepared beforehand, to blend uneven movements such as limps smoothly. (DeepPhase) | Later | pose | Rival of M081 for limps. Needs training, data and tools we don't have. Footfall marks from M023 may be enough. |

## Climbing and vaulting

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M026](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m026--unified-parametric-climbablesurface-affordance-payload--2d-traversal-input) | One description of anything climbable: ladder, net, wall or scaffold, with places to hold, and climbing sideways too. | Next | use, saving | Extends today's LadderDesc. Must live in the shared "how can this be used" files (M151, M157), not its own list. Older recordings must still load. |
| [M027](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m027--four-limb-contralateral-climbing-phase-machine-with-3-point-contact-invariant) | Climbers move one limb at a time from hold to hold, keeping three on, whatever the spacing or direction. | Next | pose, use | After M026, M010 and climbing speed from M014. Needs no climbing recordings. May look mechanical: judge by video. |
| [M031](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m031--automatic-ledge-detection-collision-safe-vaultingmantling--sprint-speed-vault-solver-045-m215-m) | People find ledges by themselves and vault or pull themselves over, stopping safely if something gets in the way. | Next | use, pose, saving | Probing shapes works on rubble too. Own milestone after feet. Must be saved mid-move. Shares hand pinning with M027. |
| [M040](../../research/next-systems-500/domains/01-locomotion-ik-moving-ground.md#m040--wave-surface-relative-buoyant-treading--water-to-ledgeclimbable-boarding-handoff) | A swimmer can grab a ledge, ladder or boat side in waves and pull out of the water. | Next | use, pose, saving | Build with M013, or swimmers get stuck. Needs M031 or M026. Refuse grabbing things that pass too fast. |
