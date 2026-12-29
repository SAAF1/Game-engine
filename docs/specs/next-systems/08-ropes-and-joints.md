# Ropes, pulleys, joints and bonds

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** Brick 2 of the [engine plan](../ENGINE-PLAN.md), ropes as particles in [Milestone 4](../OUTLINE-M4-M6.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

A yard on land. IDs: M351, M352, M353, M354, M356, M357, M364.
- A gate on two hinges swings and is stopped by a crate.
- A cart with four hinged wheels rolls down a hill and over a stone.
- A weight hangs on a rope from the moving cart and lags behind.
- A plank is knocked off the cart. The wheels stay on.
- A weight that is too heavy tears a hinge off the gate.
- Then 500 kg on a thin rope. It mustn't stretch like rubber.
- Save in the middle, load, same ending.

This is brick 2's proof plus one lost plank.

## Must be built together

- **M351, M352, M356:** one save format. A joint that can't be saved stops every save. Ragdolls (M051, M052) use the same format.
- **M353, M354, M366 with domain 09 (M401, M407, M410):** one list of what holds what, one set of part names, one way of making clusters. Both domains change the same body; two teams would build it twice.
- **M358, M359, M360 with cloth (M301, M306, M319):** one way to pull a body, one set of obstacle shapes. The solvers may be separate.
- **M367 with M159:** how a hand feels the pull of what it holds.
- **M357, M353, M376:** strengths from the same material file (M404).
- **M377 with M440:** a half-broken connection that acts as a hinge.

## Can wait or be split off

M373, M374, M382, M385, M386, M387, M389, M391, M392, M393, M394, M400. Wheels for traffic (half of M355) wait for traffic.

## Decide before starting

- **M354, M422 or M423** for a jointed body that loses a part. Hang a loaded drawbridge, remove a plank, look for a sag or a jerk. M354 first, because it changes no library.
- **M376, M383 or M418** for slow overload. Load one beam slowly.
- **M368 or M369** for rope round things. One square post, one round post, one moving post.
- **M359, M396, M397, M398 or M378.** One heavy weight on a long rope. Keep M359 unless it visibly stretches.

## Wrong or risky in the research

- All times are sums on paper or guesses. Nothing ran.
- It offers six ways to simulate a rope. Two are enough for years: M364 and M359.
- M354 turns an overloaded hinge into a rope without telling anyone. Break it instead.
- M361 is called proven stable, but it lets the rope stretch.
- M353 looks only a few parts away for support. That can't tell whether something still stands. M410 is needed.
- M351 is called a one-day trial. It depends on the library's inner save format, so expect more.

**Checked and true:** loading refuses joints (`crates/eng-physics/src/exact.rs:239`). A jointed moving body can't change shape (`vendor/oxijolt/src/body/structure.rs:219-220`). The library's pulley hangs from fixed world points (`constraint/pulley.rs:48-54`). Saving with library vehicles is unsafe (`state/portable.rs:11-12`).

# Every idea

## Joints and saving

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M351](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m351--deterministic-constraint-stream-reader--constraint_slots-save-schema-exactrs-wall-1-fix) | Lets a world with joints be saved and carry on exactly, by storing every joint's settings and the order the physics library keeps them in. | First | saving, joints | Blocks everything else here; today loading refuses joints (eng-physics/src/exact.rs:239). Same file format change as M051, so do both once. The library's joint order must be saved too. |
| [M352](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m352--unified-12-joint-pure-rust-physicsapi-facade--jointid-registry) | One plain door in our physics crate for hinge, slider, ball, rope, spring and gear joints, each with a lasting name. | First | joints, saving | With M351. Start with hinge, ball, distance, slider and fixed. The other seven can come when something needs them. |
| [M356](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m356--immutable-groupfiltertable--chainnoadjacenttablen-self-collision-matrix) | Stops neighbouring linked parts from pushing each other apart where they overlap, while the rest of the chain still collides. | First | joints, saving | Needed by every hinge and chain, and by M423 and M440. The table can't change once built, and Jolt doesn't save it, so M351 must. |
| [M357](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m357--off-com-seam-lever-arm-corrected-total_lambda-break-monitor--stress-telemetry) | Reads how hard each joint is being pulled or bent, breaks it when that is too much, and reports creaking before that. | First | joints, events, materials | Stale numbers on sleeping joints must be skipped. Creaks can come later, with M444. Shares strength numbers with M353 and M376. |
| [M374](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m374--bit-packed-deterministic-rope--joint-delta-snapshot--96-b-save--replay) | Stores ropes very compactly for saves and network, with a second exact form for replays. | Later | saving | Two forms mean two sets of bugs. Start with the exact one only. Size is no problem yet. |
| [M395](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m395--carrier-safe-multi-constraint-solver-iteration-overrides-solveroverrides--priority) | Gives extra solving effort to joints between very light and very heavy things, without slowing everything standing on the heavy one. | Test | joints, less far away, saving | Try only when a light thing on a ship or truck wobbles. Extra effort spreads to every touching body. |

## Resting bonds

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M353](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m353--mutablecompound-merged-zero-cost-resting-bonds-brick-2-core) | Parts nailed or mortared together are one solid body with a list of what holds what, so an unbroken wall costs nothing extra. | First | joints, changing shape, one blow, saving | Needs M401's lasting part names first. Use one bond list with M410, not two. Only blows are checked here; steady overload needs M376 or M418. |
| [M354](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m354--same-tick-pre-force-detach-mutate-reattach-transaction-wall-2-pure-rust-cure) | Lets a jointed body lose a part: take its joints off, change the shape, put the joints back, all between two steps. | First | joints, changing shape, saving | Rival of M422, which patches the library, and M423. Loses the solver's memory for a step. Silently turning a hinge into a rope is wrong; break it instead. |
| [M366](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m366--chunked-root-mutablecompound--leaf-staticcompound-bond-trees-f17-evolution) | Splits a big bonded thing into clusters of up to 64 parts, so a break rebuilds only the cluster that was hit. | Same | changing shape, saving, less far away | Same as M407: build once, one way of cutting into clusters for bonds and breaking. Measure rebuild times first (engine plan, open question 1). |
| [M376](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m376--analytical-dual-layer-staticinertial-load-check-pre-activator-for-bonds) | Checks a few marked weak spots for steady weight and wind, so a crane can bend and break without being struck. | Next | joints, changing shape, materials, wind | Simplest answer to steady overload. Rivals M383, M418. Who marks the weak spots is undecided. |
| [M377](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m377--compound-to-articulated-joint-seamless-runtime-promotion-cracked-hinges--welds) | A nearly broken connection becomes a stiff hinge, so a door dangles or a chopped tree tips before it comes off. | Next | joints, changing shape, materials, saving | Same mechanism as M440 for trees: write once. Needs M354 and M356. Big visual gain, so build with breaking. |
| [M381](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m381--dual-opposing-pre-tensioned-guy-wire--stay-group-truss-stiffener-f05-structural-evolution) | Stays hold a pole up as a sum of strengths; cut those on one side and it falls to the other. | Next | joints, materials, one blow | Needs M376 and M377. Same thing for masts, tents and towers. Overlaps M439 and M440. |
| [M383](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m383--dormant-jolt-fixedconstraint-pool-with-island-sleep-gating) | A small number of real library welds for important parts that should share load and break. | Test | joints, saving | Rival of M376 for the same few seams. Settle with one loaded beam. Welds in chains go soft. |
| [M399](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m399--tay-66-structural-multigraph-rigidity-pebble-game-redundant-bond--shear-pruner) | Tells which braces a frame needs, so a scaffold without its last diagonal folds sideways (pebble game). | Test | joints, changing shape | Clever answer to open question 2, but heavy theory. Rivals M418 and M448. Try a simple marked-brace rule first. |

## Wheels and towing

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M355](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m355--save-safe-multi-constraint-wheeled--tracked-vehicle-rig-wall-7-road-cure) | Carts and cars built from ordinary joints, or from downward rays for traffic, because the library's own vehicle can't be saved safely. | Next | joints, saving, less far away | Two different methods in one idea. Cart with real wheels first; rays when there is traffic. Brick 2's cart can use plain hinges. |
| [M387](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m387--tow-bar-fifth-wheel--sleep-safe-sixdof-yaw-damped-articulated-hitch-assembly) | Trailer hitch that turns freely but can't flip or fold into the cab, and doesn't snake. | Later | joints, saving | After M355. A ball joint with limits is enough for a cart. Must not wake parked trailers. |

## Ropes pulling bodies

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M358](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m358--event-driven-sleep--wake-propagation-graph-for-rope--and-joint-linked-islands) | Lets ropes and what hangs from them fall asleep together, and wakes them when something touches, pulls or blows on them. | Next | cloth-rope solver, joints, wind, less far away | Needed as soon as our own rope solver pushes bodies. Ropes made of one library joint (M364) already sleep. |
| [M360](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m360--generalized-inverse-mass-two-way-xpbdcosserat-to-rigid-body-coupler-virtual-substep) | Makes a rope pull a body at the exact point it is tied, so a tall crate tips, without counting the pull many times. | Next | cloth-rope solver, joints | Must come with M359, and is the rope side of M306. Small steps must move a stand-in copy of the body, or the pull is far too strong. |
| [M361](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m361--port-hamiltonian-energy-tank-passivity-controller-for-two-way-rope-coupling) | Counts the energy a rope gives to bodies and weakens the pull when it would create energy from nothing. | Test | cloth-rope solver, saving | Only if M360 blows up in trials. "Proven stable" is overstated: weakening the pull lets the rope stretch. |
| [M367](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m367--two-way-character-hand--soft-body-force-coupler-with-wake-safety-wall-6-cure) | Lets a person hold a rope or thing and be pulled back by it, slipping or bracing, though the library forbids joints on characters. | Next | joints, strength, use, cloth-rope solver | Same job as M159: build once, with people's hands. Cloth reaction part is a rough estimate. |

## Rope behaviour

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M359](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m359--sub-stepped-inextensible-xpbd--geodesic-lra-working-rope-with-heavy-payload-tether) | A working rope as a row of points that hardly stretches, even with a heavy load, solved in several small steps (XPBD). | Next | cloth-rope solver, joints, saving | Its own solver, apart from cloth (settled with Gemini), but the same way to pull on bodies (M360 with M306). Heavy loads need the extra direct tether. Main rival for very long ropes M396. |
| [M364](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m364--analytic-catenary-singularity-guarded--jolt-distanceconstraint-working-tether-f05-evolution) | Simplest working rope: one length limit between two things, drawn as a hanging curve when slack (catenary). | First | joints, saving, wind | Enough for brick 2's hanging weight. Passes through obstacles. Needs a guard for ropes that hang straight down. After M351, M352. |
| [M365](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m365--seamless-3-tier-rope-lod-handoff-analytic-catenary--coarse-xpbd--cosserat) | Ropes switch between a simple, a detailed and a stiff version when something happens to them, never because the camera moves. | Next | cloth-rope solver, less far away, saving | Start with two levels, M364 and M359. Third level only if M378 wins its trial. Risk is a visible jump. |
| [M373](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m373--shared-bucketed-soa-4-wide-simd-lockstep-rope-kernel--cache-line-node-layout) | Solves four ropes at once by laying their points side by side in memory (SIMD). | Later | cloth-rope solver, less far away | Speed only. Do it when M359 is measured and too slow. Agree the memory layout with cloth early. |
| [M378](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m378--direct-position-based-stiff-cosserat-elastic-rod-bending--torsion-twist) | Stiff cables, hoses and bending poles that resist bending and twisting and coil naturally (Cosserat rod). | Test | cloth-rope solver, materials | Brick 2 says no bending beams. Try only when M359 looks limp. Its speed number is from a paper, not ours. |
| [M393](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m393--high-speed-wind-relative-aero-drag-bead-chain--whip-instability-damper-for-tow-cables) | Wind pushes ropes sideways much more than along them, so towed cables trail in an arc. | Later | wind, cloth-rope solver | Same formula as M295: write once, in the one wind. Put a simple version inside M359 from the start. |
| [M396](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m396--substepped-thomas-tridiagonal-on-direct-implicit-tension-projection-monotone-active-set) | Solves the pull along a whole long cable in one go instead of passing it from point to point (Thomas algorithm). | Test | cloth-rope solver | Rival of M359 for hundreds of points. Brick 2 rules out ropes of a thousand links, so not soon. |
| [M397](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m397--reduced-coordinate-quaternion-spherical-featherstone-articulated-pendulum-chain-on) | Hanging chain worked out by joint angles, so it can never stretch, whatever hangs on it (Featherstone). | Doubt | cloth-rope solver, joints | Third way to do what M364, or M359 with a direct tether, does. Can't handle lying on the ground. Gemini agrees to let it go. |
| [M398](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m398--multi-body-jolt-rigid-link-chain-pointswingtwist--chainnoadjacenttable) | Short heavy chain made of real links that clank, pile up and block things. | Test | joints, changing shape, less far away | Rival of M359 drawn as links. Needs M356 and a safety length limit. For short chains only. |
| [M400](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m400--implicit-newmark-β-dynamic-cable-stayed--suspension-deck-banded-influence-line-matrix) | Rope bridge as one springy strip that sways when people or carts cross, and twists when a cable is cut. | Later | cloth-rope solver, joints, use | One special structure with its own solver. First try planks on M359 ropes. Smoothing hides footstep bounce. |

## Drawing and finding ropes

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M362](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m362--gpu-procedural-instanced-spline-tube--braided-strand-parallax-rope-renderer) | Draws all ropes from a few points each, with the tube shape and strands made on the graphics card. | Next | less far away, wind | Works for every rope kind. Compare with today's rigging drawing first. Thin lines far away must not shimmer. |
| [M375](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m375--hybrid-conservative-catenary-capsule--gravity-aabb-broadphase-proxy-o1-queries) | Keeps a simple box or capsule round each rope, so a blow, hand or ray quickly finds which ropes it might touch. | Next | one blow, use, less far away | Needed by M370 and by grabbing. A plain box for each rope is enough at first; two kinds can wait. |

## Pulleys, winches and gears

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M363](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m363--moving-carrier-generalized-multi-sheave-block-and-tackle-arc-length-solver) | Tackle with several pulleys on moving things, worked out as one total rope length, giving the right gain and pull on every block. | Next | joints, cloth-rope solver, saving | The library's pulley hangs from fixed points in the world (oxijolt constraint/pulley.rs:48-54), so it is useless on carts and ships. After M360. Overlaps M089. |
| [M371](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m371--euler-eytelwein-capstan--bollard-exponential-friction-wrap-solver) | Rope turned round a post holds far more with each turn, so one person can lower a heavy load (capstan law). | Next | strength, materials, joints | Cheap, classic formula, great in play. The post must feel the pull too. |
| [M379](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m379--adaptive-winch-pay-out--haul-in-particle-subdivision--coalescing) | Rope gets longer or shorter at the winch by adding or removing points there, keeping wear on the wound part. | Next | cloth-rope solver, saving | Needs M359. With M364 alone, just change the length limit. Overlaps M388 on the drum. |
| [M386](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m386--cooperative-multi-agent-rope-hauling--rhythmic-heave-aggregator-f20-evolution) | People hauling one rope are added up into a single rhythmic pull, so losing two makes the lift stall. | Later | strength, use, minds, joints | After M367 and M363. Overlaps M088, M178, M181 and M240: one team record for all. |
| [M388](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m388--mechanical-coupling-graph-gear--rackandpinion--velocity-motor-ratchet-trains) | Gears, racks and ratchets that really pass force on, so a crank lifts slowly and a broken catch spins back. | Next | joints, saving, use | After M352. Its ratchet is a one-sided motor: test that first. Overlaps M161. |
| [M389](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m389--continuous-slip-clutch--overload-friction-brake-torque-limiter-f07-evolution) | A brake that slips under too much pull, paying out rope before anything breaks. | Later | joints, materials, events | Tiny once winches exist (M379, M388). Must stop at the end of the rope. |
| [M392](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m392--exact-asme-b305-sheave-bearing-efficiency-etak-multi-fall-reeving-modifier) | Pulleys lose some force to friction, so old wooden blocks lift worse and hold better. | Later | materials, joints | Small add-on to M363. Gemini corrected its first formula; check against a rigging table. |

## Wrapping and sliding

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M368](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m368--zero-node-geodesic-polygonal--cylinder-tangent-wrap-point-graph) | Tight rope bends crisply round corners and posts, storing only the points where it touches. | Test | cloth-rope solver, changing shape, saving | Rival of M369. Best for taut lines. Moving obstacles and several corners at once are the hard part. |
| [M369](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m369--substepped-swept-capsule-vs-segment-obstacle-wrapping-via-shared-analytic-proxy-bank) | Loose rope catches on poles and beams without slipping through between its points, using simple stand-in shapes for obstacles. | Test | cloth-rope solver, changing shape | Rival of M368, may live beside it. The stand-in shapes must be shared with cloth (M319). |
| [M382](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m382--quasi-static-elastic-grounded-catenary-touchdown--laydown-restoring-solver) | Heavy chain lying partly on the ground pulls gently harder as more of it lifts (anchor chain). | Later | joints, materials | Good cheap formula. Mostly for anchors. M364 does until ships anchor. |
| [M385](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m385--tangent-smoothed-sliding-ring-fairlead-grommet--zip-line-trolley-1d-curve-constraint) | Rings, zip lines and rope guides that slide along a rope and make it sag. | Later | cloth-rope solver, joints, use | After M359 and M360. Sails on hoops could need it sooner. Also the fallback for M394. |
| [M394](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m394--parametric-pathconstraint-track--spline-guided-linkage-with-lever_arm_ratio-guard) | Things that run on a curved rail, such as sliding doors, hatches and cranes, without catching on a modelled groove. | Later | joints, use, saving | Straight doors need only a slider. Small trolley on a long rail is refused by the library; then M385. |

## Snapping and shock

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M370](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m370--exact-1d-rope-severing-blow-intersection--dual-half-momentum-split-round18-evolution) | A blade or ball that crosses a rope cuts it there; a tight rope parts more easily than a slack one. | Next | one blow, materials, events, saving | After the one blow of brick 3 (M403). The halves need M359, or can simply fall in the first version. |
| [M372](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m372--tension-clamped-distanceconstraint-shock-snubber-spring-anti-impulse-spike-tether) | Gives a rope limit a little stretch and damping, so that a jerk is caught over a few steps instead of one huge kick. | Next | joints, materials, saving | Goes with M364, almost free. The library doesn't save the spring settings, so M351 must. |
| [M380](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m380--elastic-strain-energy-linear-ramp-ballistic-whip-recoil-snap-solver--weakest-link) | An overloaded rope breaks at its weakest spot and the ends whip back; stretchy rope whips harder than steel. | Next | one blow, materials, events, saving | Snap first, whip second. One break per step prevents rope confetti. A whipping end is an ordinary blow (M403). |
| [M384](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m384--thermal-char--moisture-bondrope-degradation-hook-cross-domain-d10d06-interface) | Heat, wet and wear lower the strength, grip or weight of ropes and bonds through one plain input. | Later | materials, wind, saving | One weakening input together with M438 and M464, not three. Keep one health number per rope piece now. |
| [M390](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m390--arboriculture-axis-projected-peak-shock-load-factor-solver-for-rigging-catches) | Works out the real peak pull when a slack rope jerks tight, which falls between two physics steps. | Next | materials, joints, events | Simple formula, makes long drops break ropes. Must replace the step's own reading, not add to it. With M372, M380. |
| [M391](../../research/next-systems-500/domains/08-ropes-pulleys-joints-bonds.md#m391--viscoelastic-standard-linear-solid-zener-tension-clamped-surge-damped-hawser) | Synthetic or hemp rope that gives, then slowly settles, instead of bouncing like a rubber band. | Later | materials, cloth-rope solver, saving | For our own rope solver; M372 does it for library joints. Few would see the difference. |
