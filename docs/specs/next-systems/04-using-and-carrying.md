# Using, carrying and handling things

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Milestone 5. Needs brick 1 of the [engine plan](../ENGINE-PLAN.md), shares brick 6.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

One yard on land. A person walks to a crate, bends, grips it, carries it across and sets it down. Then they pull a lever. Do it with a short and a tall person. Save halfway through carrying and load again.

You'd see: hands on the handles, a natural reach, the crate following the hand, and the same result after loading.

IDs: M151 (what things offer), M152 (ask for an action), M154 (steps of an action), M158 (tell the picture where hands are), M160 (carry), M165 (grips), M175 (bend and reach), M180 (natural hand speed). It needs brick 1 (M153) and the elbow solver M010.

Use a simple lever that moves along a set path. A real door needs brick 2 and saving of joints (M351).

## Must be built together

- **M151, M152, M154, M158** are one agreement: what is offered, asked, happening, shown. The first mind uses it too (M201, M173).
- **Reserving (M163) and separate hands, legs and head (M166).** Build them after the first scene, but leave room from the start. Adding them to a one-person, one-action design is a rewrite.
- **Stable names for things and parts:** M153, M169, M194 with bricks 1 and 4. Handles must survive when parts break off.
- **Strength numbers:** M174 with M055, M128, M150, M190.
- **Hands and lean:** M156, M175, M176 use the order in M106.

## Can safely wait or be split off

- Ropes in hands: M178, after a working rope (M359).
- Teamwork on one thing: M179, M186, M187.
- Slipping, reflexes and yielding arms: M183, M197, M199.
- Throwing: M195. Forgiving key presses: M185.
- Grabbing any shape: M177, after brick 4.

## Decide before starting

- **When does a carried thing stay real?** M160 or M168. Carry a beam and a crate through one door.
- **Which arm solver?** M164 (same as M010) is the default. Try M191 and M192 only where pictures show elbows in posts or hands off handles.
- **Grips:** M165. M182 only if five grips look too few.
- **Long jobs:** step lists (M154, M181) or a small language (M198)? Write three real jobs both ways.
- **Unmarked rubble:** M196 beside M151. Try after brick 4.
- **Who owns the lean?** One owner for M016, M137, M176.

## Wrong or risky in the research

- M152, M160, M171, M195 and M196 count on `cast_ray_all` in PhysicsApi. It has only `cast_ray` (eng-physics/src/lib.rs:218).
- M160 carries up to 0.45 of body weight; M168 starts at 15 kg. They overlap.
- M194 removes joints for a moment to change a shape. Nobody has tried it here. The limit is real (oxijolt body/structure.rs:219-225). Our parts all carry the number 0 (eng-physics/src/shape.rs:49).
- M163, M173 and M153 return as M213, M217 and M202. Build each once.
- True claims: commands for actions are ignored (players.rs:76-98); the frame says nothing about hands (eng-sim/src/lib.rs:516).
- Springs to push things (M159, M168, M186) can shake. Test early.

# Every idea

## What things offer

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M151](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m151--unified-affordanceron-smart-object-descriptor--slot-graph) | A text file says what can be done with a thing, where to stand, where hands go, how heavy. | First | use, saving, changing shape | LATER.md asks for this; only ladders have it (LadderDesc). Name things by stable part names. Covers M026. |
| [M155](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m155--zero-cost-dormant-affordance-registry-physicsapioverlap_sphere--wake-on-touch) | Things nobody uses cost nothing; they are looked up only when someone reaches or searches. | Next | use, less far away | Needs a new "what is near" question in physics. A plain list is enough for the first scene. Overlaps M205. |
| [M157](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m157--generalized-rail--hold-engine-climbingrs--universal-1d2d-guide-curve-affordances) | The ladder code becomes a general "follow this line or arc" for ladders, sliders, wheels and nets. | Next | use, pose | Overlaps M026. Ladders must behave exactly as before. Don't force doors through it; brick 2 joints do those. |
| [M162](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m162--compact-typed-propertybag-on-smart-objects-answering-engine-planmd-open-question-5) | A game can hang its own few values on a thing, such as locked or loaded. | Next | saving, use | Answers open question 5 of the engine plan. Belongs to brick 6, with M203. Keep it small. |
| [M171](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m171--smart-zones--floor-validated-interaction-volumes-physicsapicapsule_stand_valid) | Instead of one spot, a thing gives an area to stand in; the person picks a free, safe place. | Next | use, openings | A fixed spot does for the first scene. Needs a new physics question. |
| [M196](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m196--gibsonian-continuous-geometric-affordance-fields-mass-gated-physicsapi-pi-probes) | Find places to sit, lean, vault or grab from the shape alone, without marks (Gibson affordances). | Test | use, changing shape | Good for rubble, but five rays guess badly. Try after brick 4, beside M151, not instead. Needs new physics questions. |

## Choosing and starting an action

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M152](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m152--wiring-commandactions--typed-actiontarget--actionintent-in-eng-simsrcplayersrs) | A player, script or mind asks for an action through the same command as walking. | First | use, minds, saving | True gap: obey() ignores actions and looking up (players.rs:76-98). PhysicsApi has no cast_ray_all, only cast_ray (lib.rs:218). Same door as M201. |
| [M153](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m153--brick-1-generational-arena-spawndespawn-pool--deterministic-id-ledger-preserving-placesrebuild) | Things that come and go get names never used twice, and changes in one step happen in a fixed order. | First | saving, events, changing shape | This is brick 1 and must exist before carrying. Plan it there, once, with M202. Keep how bodies are restored in save.rs. Everything carried, thrown, broken or born needs it. |
| [M154](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m154--brick-6-deterministic-actionfact---order-door--rollback-safe-action-fsm) | An action runs in steps: go, line up, hold, do, let go; each reports what happened to the game's rules. | First | events, saving, minds | Steps of the action first; the rules half is brick 6 (M203) and can follow. |
| [M166](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m166--sims-style-posture-compatibility--5-channel-concurrent-affordance-layering) | Legs, back, each hand and head can be busy separately, so someone walks, carries a lamp and opens a door. | Next | pose, use | Decide the split early; adding it to a one-action design later is a rewrite. After M154. |
| [M173](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m173--affordance-pre-pruned-candidate-descriptors-for-f21--garp-plug-in-ai-minds) | A mind gets a short list of what is possible here, with hints such as "needs help". | Next | minds, use, strength | Exactly LATER.md's plug. After M151 and a first mind. M217 describes the same list: build once. |
| [M185](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m185--deterministic-input-buffering-coyote-grab--ron-cancel-windows) | A key pressed a moment too early or late still counts. | Next | saving | Raised after Gemini's argument: grabbing a ladder a moment early must work. Small. Goes with M157. Keep in the simulation, so replays match. |
| [M198](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m198--algebraic-manipulation-action-grammars--contact-graph-compositional-primitives) | Write long jobs, such as opening a chest and taking something out, as a list of six simple verbs. | Test | use, saving | Rival of the step lists in M154 and M181. Decide after three real jobs; a small language is costly to change. |

## Doors, levers and heavy things

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M156](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m156--carrier-local-coordinate-invariance-via-post-step-anchorhold-in-eng-physics) | Hands and feet hold a place on the moving thing itself, worked out after it has moved. | Next | pose, use | climbing.rs already does it for ladders. Decide it before levers, or hands trail one step behind on carts. |
| [M159](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m159--two-way-character-to-mechanism-reaction-bridge-rotational-m_eff-wall-6-cure-absorbs-n02-46) | A person pushes a heavy thing with limited strength and is pushed back (reaction bridge). | Next | joints, strength | A person can't be tied into a physics joint, so push both ways by formula. After brick 2. Stiffness needs a trial. |
| [M161](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m161--universal-5-primitive-articulated-mechanism-kinematics-descriptor) | Five kinds of movement describe all handles: turn, slide, screw, two ways, crank. | Next | joints, use | Start with turn and slide. Doors need brick 2 joints and saving them (M351). |
| [M178](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m178--continuous-hand-over-hand-cyclic-hauling-synthesis-alternating-pin-pull-reach-fsm) | Hands take turns on a rope and move exactly as fast as it does. | Later | cloth-rope solver, use, pose | Needs a working rope first (M359). Then clearly wanted. |
| [M183](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m183--whole-body-admittance--impedance-manipulation-controller) | Arms and shoulders give way when a held thing jerks. | Later | pose, strength | Polish on M159. Picture only at first. |
| [M188](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m188--stribeck-static-to-kinetic-breakaway-friction-for-stuck-doors-cranks--heavy-crates) | Stuck doors and cranks resist, then suddenly give (Stribeck friction). | Later | joints, materials | After M161. Jolt's friction setters are there (rotational.rs:243, slider.rs:407). Two numbers, holding and moving, give most of it; the curve is extra. |
| [M200](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m200--data-driven-safety-interlocks-dead-man-switches--synchronized-dual-operator-controls) | Machines can be locked until something else is done, need two people, or stop when let go. | Later | use, events, minds | Most follows from M162 and M181. Build one checker of conditions for all three, as Gemini says. Letting go stops it: do early. |

## Arms and hands

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M158](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m158--compact-body-local-manipulationsnapshot-80-b-export-in-eng-simframe) | The simulation tells the picture who holds what, where each hand is, and how hard they work. | First | pose, events, use | True gap: Frame has only places and steps (eng-sim lib.rs:516). Places relative to the held thing. Exact byte count is unimportant. |
| [M164](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m164--rescuing-pr-100-two_boners--world-pin-math-for-continuous-dual-hand-transfer) | Work out the elbow exactly from shoulder and hand (two-bone IK). | Same | pose | Same solver as M010. Build once for arms and legs. Default for arms before M191 or M192. Keep its idea for changing hands. |
| [M165](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m165--handcraft-parametric-grip-library--per-finger-mask-layering) | A small set of ready hand grips, opened or closed to the size of the handle. | First | pose, use | Five grips are enough. Licence and thumb direction of Handcraft to be checked. Rival of M182. |
| [M175](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m175--whole-body-affordance-aware-kinodynamic-reachability--proportion-scaling-replaces-holds_on) | To reach low or far, the person bends, squats, then steps, and refuses what is out of reach. | First | pose, use | Removes holds_on (looks.rs:23,57,74). Works for short and tall. The small step can wait. |
| [M177](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m177--signed-distance--surface-normal-analytic-contact-manifold-grasp-projection-eng_physicsshape) | Fingers close until they touch any shape, also broken pieces without marked handles. | Later | pose, changing shape | After brick 4. Fallback for things without a handle; M165 is enough before. |
| [M180](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m180--minimum-jerk-quintic-arm-reach-trajectories-with-fittss-law-duration-scaling) | A hand speeds up and slows down naturally, and takes longer for small or far targets (minimum jerk, Fitts). | First | pose | Very little code, removes robotic reaching. Do it with M175. |
| [M182](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m182--4d-hand-eigengrasp-postural-synergy-subspace) | Describe every grip with four numbers learned from many grips (eigengrasps). | Test | pose | Rival of M165 and made from it. Saves memory we don't lack. Probably unnecessary. |
| [M189](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m189--pre-lift-finger-tightening-wrist-yield--load-driven-corrective-morphs) | Before lifting something heavy, fingers tighten, wrists give and forearms swell; light things come up at once. | Next | pose, strength | Wished in LATER.md (shapes that follow load). Tightening and the short wait come first; muscle shapes after M117. No tremble needed. |
| [M191](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m191--constrained-fabrik-with-joint-cone-limits--obstruction-sliding-arm-solver) | Shoulder blades move and elbows go around posts instead of through them (FABRIK). | Test | pose | Rival of M192; try only where M164 visibly fails. M037 may be enough for the shoulder. Overlaps M039. Near people only. |
| [M192](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m192--2-iteration-task-space-priority-nullspace-ik-hands-locked-first-spine-second) | Hands stay exactly on the handle while back and elbows balance around them (nullspace IK). | Test | pose | Rival of M191. Lean first and place hands last with M164 may already do it. Overlaps M050. |

## Carrying and storing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M160](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m160--kinematic-parented-socket-carry-with-mass--traction-feedback) | A small carried thing stops being a physics body, follows the hand and still weighs on the person. | First | use, saving, pose | After brick 1. Weight limits clash with M168: its own trial carries 20 kg. Check for walls when letting go. See M075. |
| [M168](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m168--soft-constraint-virtual-proxy-spring-damped-carry-principal-axis-inertia-pd--physicsapi) | Long or heavy things stay real while carried, swing, and catch on door frames. | Test | use, strength | Partner of M160 for bulky things. Springs may shake; try one beam and one door. After M159. |
| [M172](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m172--hierarchical-container--socket-dag-with-o1-aggregated-mass-propagation) | Things in a chest or cart stop being physics bodies but keep their name and weight, and can spill out. | Next | use, saving, changing shape | After M160. Add weight as a force, as the water aboard does; a jointed cart can't be reshaped. |
| [M176](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m176--hierarchical-whole-body-motion-layering-with-analytic-load-shifted-com-counter-lean) | The body leans against the load, so weight can be seen. | Next | pose, strength | Twin of M137; also mustn't add to M016's lean. Lean before placing hands. Cheap, big effect. |
| [M184](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m184--ergonomic-niosh-lifting-index--automatic-posture--helper-escalation-thresholds) | Weight, size and strength decide: one hand, two hands, drag, or call for help (NIOSH lifting rule). | Next | strength, use, materials | One simple rule instead of marks on each thing. The formula is for safe work, not greatest strength; tune the limits. |
| [M193](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m193--environment-aware-carried-object-trajectory-warping-doorway--corridor-tuck) | People turn a long beam or tuck a wide box when passing through a door. | Next | use, openings | Raised after Gemini's argument: beams go through doors in every siege. After M160 or M168. Two rays to the sides miss low beams and thresholds. Its cited paper was not checked. |
| [M194](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m194--sub-shape-item-harvesting--unbolting-affordances-phase-1-pre-force-brick-41) | Take a plank, spear or spare wheel off a rack or cart; until then it costs nothing extra. | Next | changing shape, saving, use | After bricks 1 and 4. Limit is real (structure.rs:219-225). Parts have no names today (shape.rs:49). Removing joints for a moment is unproven. |
| [M195](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m195--parametric-ballistic-throw--predictive-catch-intercept-solver) | Throw a thing so it lands at a chosen place, and let someone catch it. | Later | use, events | After M160. Throwing is easy once letting go works; catching can wait. cast_ray_all is missing in PhysicsApi. |

## Working together

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M163](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m163--deterministic-affordance-slot-reservation-mutex--anti-thrash-lease-queue) | People reserve a handle or seat before they walk there, so they don't crowd it. | Next | use, saving, minds | Asked for in LATER.md ("who has it now"). Needed as soon as two people act. Build once with M213. |
| [M179](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m179--contact-frame-grasp-transitions--two-phase-physical-handover-mechanics) | One person hands a thing to another: both hold it for a moment, then it changes owner. | Later | use, pose | After M160 and M163. |
| [M181](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m181--evolving-f20-squad-micro-stations-into-cooperative-multi-slot-action-orchestrators) | A machine lists its roles and steps; a crew fills them and carries on slower when someone falls. | Next | use, minds, events, saving | Wished for the cannon in LATER.md. After M163 and M154. Needs no clever mind. |
| [M186](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m186--virtual-leader-rigid-formation-frame--1k-scaled-shared-object-impedance-control) | Several people carry one heavy beam; it dips at the corner where someone falls. | Later | use, strength | After M159, M163 and M168. Same job as M088: one solution. Share the stiffness between carriers, or the beam shakes. |
| [M187](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m187--deterministic-bucket-brigade--chain-transfer-slot-queue) | A line of people passes buckets or stones along; each waits until the next is free. | Later | use, events | After M179 and M163. Things go from hand to hand without becoming loose. Nice scene, small code by then. |

## Distance and checks

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M167](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m167--deterministic-action-micro-lod-full-hand-ik--12-m-socket-snap-1235-m-abstract--35-m) | Near people get real hands and fingers, far ones only a pose; the action itself is the same for all. | Next | less far away, pose | Use M105's chooser. Never let camera distance touch the simulation. |
| [M170](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m170--neko-animator-automated-manipulation-qa--contact-drift-gate-pr-150) | A check measures the final picture: do hands really touch the handle, for short and tall people? | Next | pose | Build with the first grip. Overlaps M004 and M038; one tool for feet and hands. |

## Damage, injury and effort

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M169](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m169--damage---breach-aware-dynamic-affordance-invalidation-brick-45-coupling) | When a thing breaks, its handles go with the pieces, jam or vanish, and a hole can be stepped through. | Next | changing shape, openings, events, use | After bricks 4 and 5. Needs stable part names. Uses the openings list, not rooms. |
| [M174](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m174--wound-impairment-continuous-manipulation-degradation-latermd50-54) | Weak arms push less, reach slower, drop heavy things and use the other hand. | Next | strength, use, pose | One set of numbers with M055 and M128, not a third. |
| [M190](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m190--hill-equation-muscle-force-velocity-manipulation-pacing--anaerobic-effort-decay) | Heavy cranks turn slowly, light ones fast, and hard work tires people until they rest (Hill's muscle law). | Next | strength, saving | Formula corrected: an empty crank now turns at its top speed. Share the tiredness number with M150, M106 and M174. |
| [M197](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m197--reflexive-load-shedding--brace-transfer-on-sudden-external-shock) | At a sudden jolt, people drop heavy things and grab the nearest rail. | Later | strength, use, events | After M160 and falling bodies. Same reflex as M093. Use marked rails (M151) first; M196 isn't needed. |
| [M199](../../research/next-systems-500/domains/04-actions-affordances-manipulation.md#m199--contact-state-fingertip-micro-slip--coulomb-friction-cone-drop-physics) | Wet, icy or tired hands slip slowly, then drop the thing. | Later | strength, materials, events | After M160, M174 and wet surfaces. Share grip numbers with M073. Visible warning before dropping is the good part. |
