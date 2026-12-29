# Minds, finding a way and working together

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Brick 6 of the [engine plan](../ENGINE-PLAN.md), then Milestone 5. The wish "Sailors who decide for themselves" in [LATER.md](../../LATER.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

A yard with a small house, a ladder and a pile of crates. Ten people have simple jobs: carry, climb, ring a bell.
- Build M201, M204, M209, M229, M208 and M203, on a plain grid of walkable floor (a first cut of M219). Borrow M153 (lasting numbers) and M163 (booking a place).
- You'd see: people don't crowd one job or twitch between two. Knock a hole in the wall and someone walks through it. Saving halfway and replaying end the same.

`eng-sim/src/solid.rs:10` already turns a shape into a grid of walls, so the grid needn't start from nothing.

## Must be built together

- **M201, M203, M204:** one door for choices, facts and orders. It is brick 6, and its list of facts is the one of M451 and M403.
- **M163/M213, M216, M181/M240, M151:** all read the same places to stand and hold.
- **M208, M224, M237 with M452:** one message "this changed here". M476 is its sending end.
- **M238 with M474:** one rule for how sound goes through openings, else guards hear what the player can't.
- **M228 with the injury numbers of domains 02 and 03:** agree on the names first.
- **M214 grows with each of them.** Saving can't be added at the end.

## Can wait or be split off

- The small AI model: M217, M218, M236, M245. It plugs in later, and nothing may wait for it.
- Big crowds: M206, M223, M235, M239. First measure.
- Flying routes (M231), cover (M242), danger map (M243), M246.
- Working together (M222, M240) is a good second milestone.

## Decide before starting

- **Grid (M219) or flat shapes (M207)?** Try a house with a ramp, a fresh hole and a curved deck. Take the grid unless paths look wrong.
- **Step aside (M210) or push (M226)?** Try a corridor both ways, then a crush at a gate. Decide together with M063.
- **Scores (M209), drills (M234), reactions (M244) or planning (M247)?** Start with scores. Try the others on one cannon crew that loses a man.
- **Leader (M222) or everyone for himself (M250)?** Perhaps both: teams and loose crowds.

## Wrong or risky in the research

- M209's formula gives a score above zero to an action that should be ruled out.
- M219 shares light's rooms. The simulation may not read those.
- M239 calls its balance safe from the traffic paradox. That balance is exactly where it occurs.
- M231's grid is 256 metres a side, not a kilometre.
- M214 waits for AI answers while saving, yet promises no hitch.
- M218: whether an answer is late depends on the machine. Recording saves replays, but with several players one machine must decide.
- M248 needs light, but the check that two runs had the same scene (`scenario_hash`) leaves light out.
- `eng-nav` and `eng-mind` don't exist. Nothing here was timed.

# Every idea

## The door for decisions

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M201](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m201--single-door-mind-trait--canonical-step-agentid-intentcommand-replay-tape) | Players, simple rules and AI all give their choices through one door. Each choice is recorded, so a replay never asks a mind again. | First | minds, saving | Checked: players.rs drops actions and looking up or down, and refuses new players after the first step. Same door as brick 6. Build with M204. |
| [M202](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m202--deterministic-entity-id--replay-integrity-under-same-tick-spawn-despawn--fracture-engine-plan-open-q4) | Every person and thing gets a number that is never reused, handed out in a fixed order even when many appear, break and vanish in one step. | Same | saving, changing shape, events | Same as M153, so build that one, in brick 1, before any mind. Today things are found by their place in the scenario's list (sim.rs:541). |
| [M203](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m203--brick-6-deterministic-facts---orders-ring-buffer--typed-per-entity-custom-data-bags) | Each step gives a sorted list of facts. A game's rules answer with orders for the next step and keep their own numbers on each thing. | First | events, minds, saving | This is brick 6. One list with M451 and M403, not a second one. For numbers on things, compare M162 (engine plan's open question 5). |
| [M204](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m204--intent-vs-execution-decoupling-highlevelintent---deterministic-tactical-executor-state-machine) | A mind says only what: go there, use that. Ordinary code walks, climbs, notices being stuck and reports back. | First | minds, use, pose | Exactly what LATER.md asks for. Must be made together with M201 and M213. |
| [M214](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m214--ultra-compact-tiered-64160-b-per-agent-mind-save-snapshot-with-save-boundary-async-drain) | Save only what a person is doing and remembers, not their whole settings. | Next | saving, minds | Save the few numbers of the first version from day one. Waiting for AI answers while saving would cause the hitch it denies. |
| [M215](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m215--compact-fixed-schema-world-fact-observation-encoder-256-b--128-tokens-per-agent) | Every mind gets the same short, fixed sheet: my state, who I see, dangers, what I could do. | Next | minds, strength, use | Good contract for swapping minds. Let the first version show which fields are needed before fixing the size. |
| [M246](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m246--conflict-free-shared-tactical-blackboard-deterministic-delta-crdt-on-zero-dep-persistent-worker-pool) | Let many minds work at once on several cores and still end with exactly the same shared notes (CRDT). | Doubt | saving, less far away | Collecting the answers and sorting them by person gives the same result with far less. Take this up only if measuring shows that isn't enough. |

## Not bumping into each other

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M205](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m205--carrier-relative--world-space-dual-layer-spatial-hash-grid-o1-neighbor--affordance-queries) | A quick way to ask who is near me, with one grid on each moving thing and one for the world. | Next | less far away | Under M210, M226, M230 and M249. With twenty people a plain loop is enough. |
| [M210](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m210--pure-rust-deterministic-orca--rvo2-velocity-obstacle-solver-soa-simd--fixed-neighbor-cap) | People see a collision coming and step aside a little early (ORCA). | Test | less far away | Rival of M226. Polite passing, but freezes in a tight crush. Needs M211 at ladders. |
| [M211](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m211--token-ring--right-of-way-reservation-protocol-with-laterally-offset-egress-standoffs-for-narrow-chokes) | Ladders and narrow hatches let a few people through one way, then the other way, while the rest wait beside the exit. | Next | use, saving | Needed whichever of M210 and M226 wins. Must free the ladder when someone falls. After M216. |
| [M226](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m226--xpbd-position-based-crowd-separation--friction-constraints-tier-0-velocity-impulse--tier-1-nav-clamped) | People are soft discs that push each other apart, heavier ones more (position-based crowds). | Test | less far away, strength | Rival of M210. Better in a crush. Must push through normal walking input, never move people directly. Overlaps M063, so decide them together. |

## Big crowds

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M206](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m206--3-tier-crowd-simulation-lod-60-hz--15-hz--1-hz-macro-sim-with-observeranchor--capped-promotions) | People near a player are worked out fully, those further away less often, and hidden ones once a second as a few numbers. | Next | less far away, saving | Must follow recorded player positions, never the camera. Needed for 3,200 people; first measure what costs time. |
| [M223](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m223--carrier-local-multi-goal-eikonal--dijkstra-vector-flow-fields) | For many people with the same goal, work out one map of arrows and let everybody follow it. | Later | openings, less far away | Only pays with hundreds going the same way. M235 is this plus crowding. |
| [M235](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m235--eulerian-continuum-crowd-density--discomfort-fields-treuille-et-al-for-20008000-agent-swarms) | A far crowd moves like a liquid around obstacles and thick spots (continuum crowds). | Later | less far away, openings | For thousands only. Builds on M206 and does the job of M223 with crowding added. |
| [M239](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m239--real-time-choke-point-capacity--congestion-priced-routing-braess-safe-wardrop-equilibrium) | Crowded doors count as longer, so some people take the other door. | Later | openings | Cheap addition to M212. "Braess-safe" is wrong: this balance is where that traffic paradox appears. |

## Finding a way

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M207](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m207--carrier-local-recast-style-poly-mesh-tiles-with-dirty-aabb-incremental-rasterization) | A map of walkable floor made of flat shapes, kept in each building's or ship's own space and rebuilt in small tiles (Recast). | Test | openings, changing shape | Rival of M219. Neater on ramps and curves, more work. Must be built from the simulation's walls. |
| [M208](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m208--unified-brick-5-openingchanged-nav-invalidation-bridge-breaches-doors-collapses--debris) | When a wall breaks, a door opens or rubble comes to rest, only that part of the walking map is redone. | First | openings, events | Works with M207 or M219. M476 is the sending end of the same thing: build one. |
| [M212](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m212--hierarchical-hpa-with-abstract-portal-precomputation--anytime-path-splicing) | First plan from room to room, then work out the exact steps only for the next room (HPA*). | Next | openings, rooms | Only pays in large places. Start with a plain search. After M207 or M219. |
| [M216](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m216--parametric-affordance-off-mesh-links-ladders-hatches-ramps-vaults--ropes) | Ladders, hatches, jumps and ropes become links in the walking map, read from the thing's own data. | Next | use, strength, openings | Reads the usable places of M151 and climbable surfaces of M026, so those come first. Check again when the thing tips over. |
| [M219](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m219--dual-use-eng-lightrooms-dirty-aabb-room-portal-extractor--04-m-25d-walkable-layer-f22-evolved) | A coarse grid of walkable floor that also handles stairs, shared with the rooms used for lighting. | Test | openings, rooms | Rival of M207, simpler. Don't share light's rooms: eng-sim/src/solid.rs:10 already turns a shape into a grid of walls. |
| [M224](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m224--dynamic-risk-weighted-edge-costs-from-live-tilt-wetness-fire--flooding-hazard-bitboards) | Fire, water, smoke and slippery slopes make a route more expensive, never forbidden, so trapped people still run out. | Next | events, openings | Reads the facts of M476 and M489. Works on either walking map. |
| [M225](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m225--dynamic-cross-carrier-portal-stitching-with-2-portal-physical-bridges--sever-recovery) | Connect the walking maps of two moving things through the plank or ramp between them, with a rule for when they part. | Next | openings, joints | Siege tower and boarding. Treat the plank as a floor of its own. After M208. |
| [M227](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m227--multi-agent-clearance-annotated-medial-axis-unsmoothed-far-field-reuse-from-eng-lightrooms) | Store how wide each passage is, so one map serves a person, a horse and a cart. | Later | openings | Needed once carts find their own way. Work widths out from the simulation's walls, not light's blurred ones. |
| [M231](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m231--sparse-voxel-octree-svo-3d-volumetric-navigation-with-physicsapi-bounds--amortized-octant-rebuilds) | Finding a way through the air or under water, with big boxes in open space and small ones near things (octree). | Later | openings, changing shape | For Flight. Size claim is wrong: its grid covers 256 metres a side, not a kilometre. |
| [M232](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m232--any-angle-theta--string-pulled-funnel-smoothing-on-carrier-local-meshes) | Pull the path tight like a string, so people walk straight and don't zigzag (funnel). | Next | - | Cheap and very visible. Goes with M207; the grid of M219 needs the other method in the text (Theta*). |
| [M233](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m233--gravity-aligned-effective-slope-projection-on-accelerating--pitching-carriers) | On a tilting deck people choose routes by how steep it feels right now, and take the rail when it's too steep. | Next | strength | Must use the same felt gravity as walking in domain 01. Land trial: a tilting platform. |
| [M237](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m237--deterministic-structural-collapse-nav-pruning-f12-connectivity-bridge) | When a bridge or floor breaks off, its piece of the walking map goes with it and the edge becomes a drop. | Next | changing shape, openings, saving | After brick 4 and M202. Otherwise people walk on air. |

## Choosing what to do

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M209](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m209--data-driven-infinite-axis-utility-ai-engine-with-branchless-piecewise-linear-response-curves) | Each possible action gets a score from a few simple curves in a text file, and the best one wins (utility AI). | First | minds, strength | Simplest rival of M234, M244, M247. Its formula is wrong: a score of zero no longer rules an action out. |
| [M228](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m228--capability-aware-mind-filtering-from-continuous-impairment-scalars-latermd-wounds) | A tired or hurt person avoids jobs their arms or legs can't do, with no special case for each wound. | Next | strength, use, minds | What LATER.md asks for. Reads the numbers of domains 02 and 03, so agree on those names first. |
| [M229](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m229--schmitt-trigger-commitment-hysteresis--sunk-cost-momentum-preventing-ai-thrashing) | People stick with what they started for a while, unless something else is clearly better or danger is close. | First | minds, saving | Few lines, and without it people twitch between jobs. Applies to every kind of mind. |
| [M234](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m234--compiled-flat-array-htn-hierarchical-task-network-planner-with-partial-plan-rewind) | Fixed drills made of steps inside steps, which carry on after an interruption (HTN). | Test | minds, saving | Rival of M209, M244, M247. Likely best for gun crews with M222. After M209. |
| [M244](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m244--event-driven-flat-bytecode-reactive-behavior-trees-with-zero-poll-interrupts) | A tree of reactions that sleeps until something it watches changes (behaviour tree). | Test | minds, events, saving | Rival of M209, M234, M247. Perhaps only for reflexes such as grabbing a rail. |
| [M247](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m247--grounded-bitmask-state-goap-goal-oriented-action-planning-with-context-binding-backward-regressive-a--plan-caching) | The person works backwards from a goal to find the steps, such as fetch bucket, fill it, put out fire (GOAP). | Test | minds, use | Rival of M209, M234, M244. Can improvise, harder to steer. After M213. |

## Working together

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M213](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m213--affordance-reservation-ledger-with-lease-ttls--preemption-priority) | A person books a place at a ladder, crank or crate before walking there, so ten people don't run to one job. | Same | use, saving, minds | Same as M163, so build one, with the first usable things. Free the place when someone falls. M204 and M240 need it. |
| [M222](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m222--squad-as-one-brain--micro-station-hierarchical-controller-f20-evolved-for-all-4-customers) | One mind leads a small team and gives out roles. If someone falls, the others take over. | Next | minds, use, strength | With M240 and M181, first on one cannon or catapult. M250 is for loose crowds instead. |
| [M240](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m240--deterministic-multi-agent-cooperative-task-synchronization-barrier-26-agent-heavy-actions) | A heavy job starts only when enough people stand ready, then all pull at the same moment. | Next | use, strength, pose | Overlaps M181, so build one. With M213 and M222. Give up after a set time or when a helper falls. |
| [M250](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m250--stigmergic-response-threshold-task-allocation-p--s--s--θ-with-dynamic-specialization) | Each person has a point at which a problem bothers them enough to help, so a growing fire draws more people. | Test | minds, use, saving | Try as one more curve inside M209, before building it on its own. M222 is for fixed teams. |

## A small AI model as the mind

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M217](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m217--garp-style-two-stage-affordance-candidate-pruner-50---8-for-decision-models) | Cut a long list of possible actions down to eight sensible ones before a slow mind chooses. | Same | minds, use | Same as M173. Only needed with M218 or M247. Always keep one way to flee in the list. |
| [M218](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m218--deterministic-async-inference-queue-f21-evolved-ane--p-core-amx-fixed-horizon-commit-s--k--zero-wait-sticky-plan-fallback) | A small AI model answers in the background for a fixed later step. Until then the person goes on by simple rules. | Test | minds, saving | After M209. Speed on the Mac is a guess. Late or not depends on the machine, so with several players one must decide. |
| [M236](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m236--deterministic-multi-agent-inference-scheduler-observeranchor-weighted-priority-token-bucket) | A fixed number of thinking turns each second goes to the people who matter most, and nobody waits forever. | Later | minds, less far away, saving | Needed only when M218 or costly planners run. The limit must be recorded, never measured live. |
| [M245](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m245--delta-encoded-fact-diff-prompting--kv-cache-prefix-sharing-for-local-slms-aneamx-calibrated) | Give the AI model the common part of the question only once, then just what is new for each person. | Later | minds | Only a speed-up for M218 and tied to one kind of model. Models will be swapped. |

## Seeing and hearing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M220](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m220--deterministic-staggered-vision-cone-perception-budget-with-observeranchor--zero-alloc-physicsapiis_occluded_batch) | Who sees whom is checked in turns, more often when close or fighting, with a fixed limit for each step. | Next | less far away, minds | Checked: world.rs:350 makes a list for each ray and world.rs:357 collects all hits. A yes or no ray would be cheaper. |
| [M221](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m221--multi-hop-room-portal-potentially-visible-set-pvs-pre-culling-before-physics-los-raycasts) | A small table of rooms that can see each other saves most sight checks indoors. | Later | rooms, openings | Only a saving on M220. Needs rooms of its own, not light's. A wrong table makes people blind. |
| [M230](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m230--zero-cost-event-driven-sensory-subscriptions-untouchedquiet-worlds-cost-000-ms) | Calm people check nothing at all until a sound, a stranger or danger comes near. | Next | events, less far away, saving | After M205. Complements M220. Save who is awake. |
| [M238](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m238--room-portal-acoustic--alarm-propagation-with-distance--wall-attenuation-decay) | Sound reaches people through doors and holes, and weaker through walls, so guards don't hear whispers through stone. | Next | openings, rooms, events | Same routes as M474 for the player's ears. The mind's hearing belongs to the simulation, so share the rule, not the sound crate. |
| [M241](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m241--deterministic-environmental-query-system-eqs-with-early-out-scoring-fixed-point-tie-break--physicsapi-batch-los) | To find a good spot, make a list of places, test the cheap things first and check sight only for the best few. | Next | minds, openings | After M220. The first version can do with two or three places given in the scene. |
| [M242](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m242--pre-baked--breach-updated-cover-edge-extraction-from-carrier-geometry) | Find edges that can be hidden behind from the walls themselves, and drop them when the wall breaks. | Later | openings, events | After M208 and M241. For battles with shooting. |
| [M243](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m243--fixed-point-u8-separable-box-blur-tactical-influence-maps-threat-friendlypresence-line-of-fire) | A coarse map of danger, friends and lines of fire that anyone can read at their feet. | Later | less far away, minds | Fire and water belong to M224. Its small blur reaches only a cell or two, so stamp wider circles. |
| [M248](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m248--foveal-peripheral-dual-cone-vision-with-motion-salience--simulation-owned-visibilityfield) | Seeing takes time and depends on light, fog, movement and the corner of the eye. | Next | minds, rooms, saving | Checked: scenario_hash leaves out light and lamps, so they must join it first. Never read the drawn light. |
| [M249](../../research/next-systems-500/domains/05-ai-minds-perception-coordination.md#m249--sir-style-local-word-of-mouth-belief-propagation-anti-telepathic-squad-awareness) | An alarm spreads from person to person by shouting, with a delay, so nobody knows everything at once. | Next | minds, events, saving | After M238. Very visible for little work. Limit how many shout at once. |
