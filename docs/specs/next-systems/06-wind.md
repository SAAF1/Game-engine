# Wind: pushes, sails and wings

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** [Milestone 4](../OUTLINE-M4-M6.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

A gusty field with one wall, a light crate, a tall cart, and a wheeled cart with a flat board as a sail (M251, M252, M253, M254, M264, M265, M270).
- The tall cart rocks, and tips over in a strong enough gust.
- The crate slides in the open and stays still behind the wall.
- The sail cart rolls across the wind, and slows as it passes behind the wall.
- Save halfway and load: the ending is exactly the same.

## Must be built together

- M251, M253, M254 and M270. Who asks for wind, in which order, and what is saved is one design.
- M264 with M253. Shelter is part of the answer to "what is the wind here?".
- M258 with M307. They are the two sides of one border between wind and cloth, so wind and cloth can't be planned separately.
- M266 with the walls and openings record (M452), smoke and fire (M492). One draught calculation for all.
- M287 with M098 and M447. One blast curve for people, cloth and walls.
- M259 with M274. A pilot needs real rudders to move.

## Can safely wait or be split off

- Finer wing behaviour: M273, M279, M280, M292, M293, M294.
- Larger weather and land: M289, M296, M297, M298.
- Speed work (M261, M268, M269) until something measures slow.
- Pictures (M271, M272) can be a separate job once M253 exists.
- M299's fire half belongs with fire (M499).

## Decide before starting

- **Border with cloth:** M258 (strips) or M307 (patches). Try one banner and one stiff wing. Keep the form that serves both.
- **Shelter:** M264 or M263. Put both behind one wall and compare pictures.
- **Flapping edges:** M278 (pictures and sound) or M320 (real pushes). First see whether gusts alone look alive.
- **Far cloth:** M284, M324 or M350. Begin with M284.
- **Holes:** M276, M307 and M325 each take away force. Only one may.

## Wrong or risky in the research

- All times are sums on paper. Nothing was measured.
- Wind isn't "unwired" any more: the land sandbox sends it to the sound (sandboxes/land/src/lib.rs:68). It still pushes nothing.
- M256 overstates today's waste. gusts.rs already stops at gusts too small to feel.
- M270 blames sun.rs, but that only feeds pictures. It also forgets to save M253's wakes. ADR-010 promises repeats on the same machine only.
- M266 reads light's rooms. The simulation may not depend on those; use the openings record.
- M261 says it has nothing to save. Its box moves and fills over time, so I doubt that.
- M274 says the stand-in rudder steers at a standstill. In sim.rs its push already shrinks with drive. It is still a stand-in.
- eng-physics has no pure turning force yet. Jolt does, so this is a small addition.

# Every idea

## Foundations

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M251](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m251--bevy-free-eng-aero-crate--4-customer-aerosurface-replacing-pushsailshelm) | One part of the engine that turns wind into pushes on any object described in a text file. Replaces today's fixed thrust, stand-in rudder and fixed sail damping. | First | wind, saving | Checked: the fixed push is still there (eng-sim/src/sim.rs:489). Keep it until old scenes have moved over. Needs only bodies, no joints. |
| [M253](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m253--two-layer-deterministic-wind-field-query-interface-ambient--perturbation-for-fire-cloth-audio--sea) | One place where cloth, smoke, fire, sound and sea all ask for the wind, including shelter, wakes and blasts. | First | wind, saving | Everything else stands on this. It uses wakes that are one step old, so those must be saved. M270's list leaves them out. |
| [M254](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m254--deterministic-aero-force-clamping--linear-implicit-damping-stability-guard) | Stops light things from shaking or flying off in strong wind, by never letting drag push them past the speed of the wind. | First | wind | M255 does the same for turning. It must not limit lift. |
| [M255](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m255--rescued-eng-simsails-analytical-rotational-aero-damping-tensor-as-implicit-sub-step-stabilizer) | Air that slows the rolling and turning of tall or wide things, worked out so that it can't start to shake. | Next | wind | Grows out of today's `Sails` damping. Needs a pure turning force: Jolt has one, but eng-physics doesn't pass it on yet. |

## Lift and drag

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M252](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m252--selig-full-envelope-360-blade-element-strip-theory-bet-with-post-stall-kirchhoff-blend) | Cuts a wing, sail or board into strips and works out lift and drag for wind from any side, also when stalled (blade element strips). | First | wind | Default; M273 is the finer rival. Test the direction of lift first: an earlier Gemini version had it upside down. |
| [M260](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m260--evolved-f06-2dar-polar-lut-α--camber-bilinear--analytic-ar-with-text-polarron-profiles) | Lift and drag of real wing and sail shapes, read from a text file and made into a small table at load. | Next | wind, materials | Start with M252's formula. Add the tables when different shapes must feel different. |
| [M262](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m262--quasi-steady-kirchhoff-stall-lag--360-symmetric-center-of-pressure-travel-x_textcpalpha) | Lets a stall come on gradually and moves the push along the wing, so noses drop and vanes turn into the wind. | Next | wind, saving | Simplest of three; M292 and M293 are finer rivals. One extra saved number for each strip. |
| [M265](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m265--bluff-body-6-axis-projected-area-drag--crosswind-yaw-moment-tensor) | Wind pushes on boxes, walls, trucks and hulls by how large they look from each of six sides, and can tip them over. | First | wind, changing shape | The sizes must be worked out again when parts break off (SHAPE). |
| [M267](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m267--evolved-eng-sim-dual-fluid-unified-foil-solver-air--eng-ocean-water-hydrofoilskeelsrudders) | The same wing code under water, for keels, rudders, water wheels and diving creatures. | Next | wind | After M252. Take these parts out of the hull's own water drag, or they count twice. |
| [M273](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m273--weissinger-34-chord-nonlinear-lifting-line-solver-with-coupled-multi-surface-influence-matrix) | Wings or sails close together change each other's wind, worked out together (lifting line). | Later | wind, saving | Finer rival of M252. Turn off M279 where it runs, or the effect counts twice. |
| [M279](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m279--multi-element-slot-effect-fowler-flap--jib-mainsail-venturi-circulation-boost) | A front flap or sail that is set just right helps the one behind it. | Later | wind | A tuned extra on top of M252. Never together with M273. |
| [M280](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m280--wieselsberger--hoerner-ground--sea-surface-effect-cushioning-hb-induced-drag-reduction) | Wings close to the ground or water float more easily. | Later | wind | Cheap and nice for landings. Wait for a flying game. |
| [M292](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m292--leishman-beddoes-4-state-unsteady-dynamic-stall--vortex-lift-ode) | A wing raised suddenly lifts extra for a moment before it stalls (Leishman-Beddoes). | Later | wind, saving | Finer rival of M262. Few players would notice. |
| [M293](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m293--2-exponential-wagner--küssner-indicial-step-response-iir-filter) | Lift builds up over a moment when a gust hits, instead of at once (Wagner and Küssner). | Later | wind, saving | Rival of M262, which already smooths gusts. |
| [M294](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m294--leading-edge-vortex-lev-polhamus-suction-analogy-for-low-ar-wings-sails--feathered-flight) | Triangular wings and sails keep lifting at steep angles (Polhamus). | Later | wind | An addition to M252. A shape file for M260 might hold the same. |
| [M295](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m295--anisotropic-cylindercable-cross-flow-drag--slenderbundle-model-hoerner-cross-flow-principle) | Wind on poles, masts, wires and struts, with many wires counted as one bundle. | Next | wind, joints | Needed for bare masts and ropes; M393 repeats it for tow cables. A snapped wire must drop out of its bundle. |
| [M300](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m300--ride-height--pitch-sensitive-ground-effect-underbody-venturi--porpoising-guard) | Fast cars are pressed to the road by air under them, and can flip on a crest. | Doubt | wind | Only one of the test games, racing, wants it. If ever needed, it is a shape file or belongs in that game. Gemini agrees to let it go. |

## Speed and saving

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M256](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m256--simd-soa-batch-eng-envmomentwind_batch-with-hoisted-height-table--vickery-filter) | Asks for the wind at many places in one go, with exactly the same answers, only quicker. | Next | wind, less far away | Measure first. Overstated: eng-env/src/gusts.rs already stops at gusts too small to feel; only the height table is worked out in full each time. |
| [M257](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m257--zero-cost-idle--sleeping-body-aero-skip-with-dirty-wind-wake-threshold) | Things at rest ask for no wind until the wind, or a blast, is strong enough to move them. | Next | wind, less far away, events | This keeps the rule that untouched things cost nothing. Things must wake in the same order every time. |
| [M261](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m261--spatial-temporal-wind-gust-cache-tile-32324-ping-pong-gust-only-moving-brick) | Keeps a coarse, moving box of gusts, so thousands of things can look the wind up instead of working it out. | Later | wind, less far away, saving | Only if M256 isn't enough. Gemini says there is nothing to save; doubtful, as where the box sits and how far it is filled depend on history. |
| [M268](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m268--parallel-per-body-aero-force-accumulation-with-scenario-order-deterministic-reduction-adr-010) | Spreads the wind work over several processor cores and adds the pushes in a fixed order, so results stay the same. | Later | wind, saving | Hulls in sim.rs already work this way. Only when measuring shows a need. |
| [M269](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m269--lod-tiered-lifting-surface-strip-collapse-with-deterministic-sim-critical-lock) | Fewer strips on far, unimportant things, judged by distance to players, never to the camera. | Later | wind, less far away | Things that matter to the game keep all their strips. |
| [M270](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m270--evolved-eng-env-unified-windbudget-replay--save-fingerprint-adr-010) | Saves everything the wind remembers, and uses one maths library everywhere so that replays match. | First | saving, wind | Add M253's wakes to its list. sun.rs is no fault today: it only feeds pictures. ADR-010 promises repeats on the same machine only, not on every machine. |

## Bending, loads and damage

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M258](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m258--deformation-agnostic-surfacegeometryview-64-b-cache-line-pod-cambertwistareatension-contract) | A small fixed form in which cloth or a bending wing tells the wind its shape, holes and tightness, and gets pressure back. | Next | wind, cloth-rope solver | Same border as M307, described in another form. Choose one before writing either side. Not a second system. |
| [M276](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m276--evolved-f04-aero-perforation--tatter-polar-degradation) | Holes and torn edges make a wing or sail pull less and drag more, on the side that was hit. | Next | wind, one blow | The same loss is also in M307 and M325 with other factors. Count it once. The factors are tuned guesses. |
| [M277](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m277--evolved-f07-apparent-wind-peak-load--shock-rate-fact-emitter) | Reports when wind strains a wing root, mast or pole too much, so that the breaking code can decide what gives. | Next | wind, events, joints, materials | After bricks 2 to 4. It never limits the wind; the thing breaks instead. Share the load check with M357. |
| [M284](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m284--quasi-static-parabolic-membrane-camber-inflation-predictor-zero-cloth-aeroelastic-equilibrium) | Far sails, tents and banners fill, sag and turn inside out with one number each, without simulating the cloth. | Test | wind, less far away, saving | Simplest rival of M324 and M350 for far cloth. Try it first. |
| [M285](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m285--reduced-order-implicit-modal-aeroelastic-pressure-projection-coupled-to-f01-modal-basis) | Wings, poles and masts bend and sway in a few basic shapes, and spill gusts by bending. | Later | wind, saving, less far away | For stiff things. For far cloth it is a rival of M284 and M324. |

## Steering and trim

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M259](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m259--unified-controlfoil-trimflapdeploy-model-flaps-ailerons-rudders-keels--sail-reefing) | One description for everything you can turn, flap or roll up: rudders, flaps, spoilers, sails. No extra moving bodies. | Next | wind, use | Rolling up overlaps M333. M274 needs this. |
| [M274](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m274--evolved-eng-simhelm-into-generic-aerotrimcontroller-closed-loop-trimautopilot-adapter) | A small autopilot that moves real rudders and flaps towards a wanted heading, pitch or speed. | Next | wind, minds, saving | Replaces `Helm`. After M259 and, for water, M267. "Steers at a standstill" is only partly true: the push already shrinks with drive. |
| [M275](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m275--offline--runtime-trim-optimizer-polar-solver-vpp-auto-trim-oracle-for-ai-minds) | Tells an AI pilot or crew the best sail or wing setting now, also with damage, by trying a few settings. | Later | wind, minds | After M274. Attractive because nobody has to write tables for each vehicle. |

## Shelter and wakes

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M263](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m263--bastankhah-porté-agel-gaussian-wind-farm-wake-superposition) | Calm air behind things that fades sooner in gusty weather, as behind wind turbines (Bastankhah and Porté-Agel). | Test | wind | Rival of M264, using the same list of wakes. Gemini prefers it. Compare both behind one wall. |
| [M264](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m264--directed-shadow-cone-occlusion--apparent-wind-gaussian-momentum-deficit-wake-list) | Calm air in a cone behind walls, trucks, hulls and sails. Several shadows add up but never reverse the wind. | First | wind, openings | Start with this; M263 only changes how the cone spreads. A wall that breaks must stop sheltering. |
| [M266](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m266--evolved-eng-lightrooms-enclosure-aware-wind-shelter--breach-draft-portal-coupling) | Still air in closed rooms, and a draught when a door opens or a wall is breached. | Next | wind, openings, rooms, events | Its method still takes rooms from eng-light, though Gemini says corrected. Use the simulation's own walls and openings (M452). Share one draught calculation with M492. |
| [M291](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m291--25d-terrain-following-advected-wind-shadow-clipmap-semi-lagrangian--divergence-free-projection) | A coarse moving grid in which wind bends round corners in courtyards and streets. | Later | wind, openings, less far away, saving | Heavier rival of M263 and M264 for closed-in places. The whole grid must be saved. |

## Seen and heard

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M271](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m271--evolved-eng-bevy-frame-driven-gpu-wind-vector-field-storagebuffer--uniform-ring) | Sends the simulation's wind to the pictures once a frame, so grass, rain, smoke and flags all lean the same way. | Next | wind | "Unwired" is out of date: wind already reaches the sound (sandboxes/land/src/lib.rs:68). It still pushes nothing. |
| [M272](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m272--disturbed-water-wind-streak-cats-paw-rg16f-gpu-field-sourced-from-eng-env-cpu-gust-tile) | Dark ripples race over water and grass where a gust is about to arrive, so you can see it coming. | Next | wind | Written on top of M261's box; a small grid from M256 would do. Water is parked, so try it on grass. |
| [M278](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m278--evolved-f01f02-wind-driven-luffing--trailing-edge-flutter-frequency-estimator) | Works out when and how fast a loose edge flaps, for pictures and sound only. | Test | wind, events | Rival of M320, which pushes the cloth itself. They use different formulas; choose one. |
| [M286](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m286--listener-agnostic-aero-acoustic-vortex-shedding--dynamic-pressure-fact-emitter-to-eng-audio) | Tells the sound system what whistles, rushes or flaps in the wind, and how strongly. | Later | wind, events | The land sandbox already sends wind past the ear to the sound. Named objects can come later. |

## Things in flight

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M281](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m281--6-dof-spin-coupled-ballistic-drag-crisis--magnus-lift-integrator) | Air drag, side wind, spin curve and arrow feathers for a few important shots. | Next | wind | Start with drag and wind; spin can wait. The extra drag of fast shots is in M283. Same flight path as M195. |
| [M282](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m282--analytical-wind-drift-perturbation--batch-simd-ballistic-solver-for-5000-projectiles) | Thousands of arrows, splinters or pellets without a physics body each, still blown by wind and hitting things. | Later | wind, one blow, less far away, events, saving | Good for volleys. Their hits must give the same blow fact as all others. The cost of so many hit tests is a guess. |
| [M283](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m283--compressible-high-speed-drag-rise--shock-stall-envelope-korn--clamped-transonic-bridge) | Extra drag near the speed of sound, for cannon balls and fast flyers. | Later | wind | Only the part for balls is useful soon. Wings can wait. |
| [M288](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m288--flapping-wing-quasi-steady-blade-element--wing-folding-upstroke-drag-collapse) | Birds and dragons fly by beating their wings instead of by a hidden engine. | Later | wind, pose, strength | For the flight game. The wing's motion must live in the simulation, not in the pictures. |

## Shape of the wind

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [M287](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m287--evolved-f10-storm-strike--explosion-anti-tunneling-friedlander-blast-wind-impulse) | Explosions send one short wave of wind through cloth, smoke, grass and loose things. | Next | wind, one blow, events, saving | After M253. Share one blast curve with M098 and M447. The front is widened on purpose, so nothing is skipped between steps. |
| [M289](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m289--terrain-slope-topographic-speed-up--lee-separation-shelter-jackson-hunt--eurocode-1) | Wind speeds up over hills, rises along slopes and is calm behind steep ridges. | Later | wind | Cheap, and good for flight once there is larger land. |
| [M290](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m290--evolved-f08-wind-to-sea-fetch-lag--spindriftwhitecap-gust-coupling-eng-ocean) | Long waves follow a change of wind slowly, small ones quickly, and floating things drift a little. | Later | wind, saving | Water is parked, and the sea is set once today. |
| [M296](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m296--evolved-eng-envstorm-drifting-outflow-microburst--continuity-exact-gust-front-advection) | Moving storm cells with a sudden burst of wind ahead of the rain. | Later | wind | Formula checked by hand: consistent. Today's `Storm` has no moving cells (eng-env/src/lightning.rs:8). |
| [M297](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m297--surface-roughness-blending-tile-z_0-land-sea-forest-city-fetch-transition) | Wind is slower and gustier over woods and towns than over fields or water, with a gradual change. | Later | wind | Today one kind of ground serves the whole world (eng-env/src/lib.rs). Wait for larger worlds. |
| [M298](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m298--monin-obukhov-thermal-stratification-correction-psi_mzl-on-eng-env-wind-shear) | Calm air at dawn, bumpy air at midday, depending on sun and cloud. | Later | wind | Few would notice outside a flying game. |
| [M299](../../research/next-systems-500/domains/06-wind-aero-sails-wings.md#m299--deterministic-aero-thermal-convective-updraft--thermal-column-primitives) | Warm air rises over sunny land and big fires, and can carry gliders, embers and smoke. | Later | wind | Formula checked by hand: consistent. The fire half is wanted sooner and is also M499; build that once. |
