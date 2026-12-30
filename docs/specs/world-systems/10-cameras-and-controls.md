# Cameras and controls: seeing, steering and feeling

- **Status:** Proposed, except the few ideas marked Built.
- **Belongs to:** the first playable build in [Milestone 4](../OUTLINE-M4-M6.md). Connecting the controls is wiring, not research.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

One person walks through a doorway with keyboard and mouse, then with a gamepad.

- **The camera never shows the inside of a wall.** Back against a wall, round a corner, through the door, and beside a wall that has just been breached.
- **The controls are really connected.** The keys reach the same orders that a script or a mind would give.
- **It replays.** Record two minutes, play it back, and the person ends in the same place to the last bit.
- **Then the same camera on a rolling deck,** with no new code, only another text file.

## Must be built together

- **W451 with W458:** a camera belongs to a camera number, not to "the player", and always says what it is fixed to.
- **W461, W463, W464:** staying out of walls needs the feeler, the quick-in and slow-out movement, and rubble that doesn't count.
- **W482 with W485:** connect the controls through the recorder that exists. Otherwise nothing played by hand can be repeated.
- **W490, W491, W492 with M185:** all forgiving keys are one rule, because each changes what a recording means.

## Can safely wait or be split off

- Split screen, group shots, vignettes and aim help (W459, W480, W470, W497).
- Rumble. It only listens to events, so it can be added on any day.
- Everything about seeing under water, which waits with the sea.

## Decide before starting

- **How to keep out of walls.** W461 sweeps one ball and is the favourite. W462 sends seven thin rays, which can miss a pole. W465 fades the thing in the way and may be needed beside either. Test: walk the same path through a doorway, a ruin and a ship's rigging. Count pictures with the camera inside something, and sudden jumps over 0.3 m. W461 loses if it jumps in the rigging.
- **How to steady the view on a ship.** Today's levelling in `crates/eng-bevy/src/orbit.rs` is the one to beat. W467 is the first rival, W469 the second. Test: one minute of storm, three films side by side, chosen by eye. If nobody sees the difference, keep today's.
- **Where the camera lives.** Aim help, first person and picture checks want it outside Bevy. That is fine, but the world must never read it. Shots go where the player's order points, not where the camera looks.

## Wrong or risky in the research

- **W455:** says a changeover of 5 time units never overshoots. It swings 13% past. The limit for its formula is 3.
- **W469:** has no upper limit on one of its settings. At 1 and above the view shakes itself to pieces.
- **W453:** the "constant screw" bends the path. A quarter turn with a 10 m move swings 2 m sideways. A plain blend goes straight.
- **W454:** formula right, but behind a car at 30 m/s it trails 4.3 m, where today's trails 2.1 m. Give it the car's speed.
- **W468, W473:** the seasickness curve is for bodies that really move, not for pictures. Good as a hint, not as a gate.
- **W490, W491, W492, W496, W497:** each changes the orders. The change must happen before the order is recorded.

**Checked and true:** no window uses `crates/eng-input` today, although its recording, replay, rebinding and hold keys are built. The camera has nothing at all against walls.

# Every idea

## The camera's base

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W451](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w451--per-cameraid-camerarigstack-owner-optionplayerid--deterministic-rig-blender) | Every camera has its own number and a stack of behaviours that blend into one view. | First | camera rig, saving | Today there is one camera and one picture. Fits split screen and several players later. The world must never read it. |
| [W452](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w452--data-driven-cameraron-rig-presets--hot-reloadable-parameter-schema) | Camera settings live in a text file and can be changed while running. | First | camera rig | Fits "all state is text". Lets one camera serve walking, deck, car and aircraft. |
| [W453](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w453--dual-quaternion-screw-linear-sclerp-rigid-rig-transition-blender) | Moves between two cameras along a screw-shaped path. | Doubt | camera rig | Its claim is backwards: it bends 2 m sideways on a 10 m quarter turn. A plain blend around the subject is better. |
| [W454](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w454--critically-damped-analytical-spring-damper-exp-ωt-framing-solver) | A soft spring that lets the camera follow without swinging past. | Next | camera rig | Formula right. Trails 4.3 m at 30 m/s unless it is told the target's speed. |
| [W455](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w455--inertialized-velocity-continuous-camera-cut--mode-switch) | Changes camera at once, but lets the old movement fade away smoothly. | Next | camera rig | Very good idea, also for poses. Wrong sum: its limit of 5 overshoots by 13%, and must be 3. |
| [W456](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w456--sub-step-render-time-pose-interpolation--latency-bounded-extrapolation-bridge) | Draws between two physics steps, so movement is smooth at any picture rate. | Built | picture tests | `crates/eng-bevy/src/play.rs`. Only guessing ahead is missing, and that isn't needed. Its size is 160 bytes, not 224. |
| [W457](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w457--floating-origin-origindvec3-safe-camera-space--relative-to-eye-basis) | Keeps the picture steady far from the start of the world. | Built | origin | `crates/eng-bevy/src/scene.rs`. The drawing is already moved near the camera, from exact positions. |
| [W458](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w458--hierarchical-carrier-relative-anchor-graph-world--position--heading--fullpose) | Says what a camera is fixed to: the world, a place, a heading or a whole moving thing. | First | camera rig | Partly built: `crates/eng-bevy/src/orbit.rs` changes between three ways without a jump, but finds its ship by name. Move that to text. |
| [W459](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w459--multi-viewport-split-screen--picture-in-picture-render-target-scheduler) | Several views at once: split screen, mirrors, a spyglass. | Later | camera rig | Each extra view costs drawing time that the Mac doesn't have today. Measure one small mirror first. |
| [W460](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w460--tacticalcommand-top-down--orthographic-to-perspective-dolly-zoom-rig) | A view from above for giving orders, that can slide into a flat map view. | Next | camera rig, controls | Useful for Siege and for us when building. The flat view needs its own check for shadows and far detail. |

## Not going through walls

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W461](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w461--physicsapicast_shape--layer-masked-sphere-sweep-spring-arm) | Sweeps a ball from the person to the camera and stops at the first wall. | First | camera rig, physics questions | The favourite. Checked: the library can sweep shapes, but `crates/eng-physics` doesn't offer it yet. |
| [W462](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w462--multi-whisker-frustum-corner-near-plane-ray-bundle-sweep) | Sends seven thin rays to the corners of the view instead of a ball. | Test | camera rig, physics questions | Rival: W461. No new sweep needed, but a thin pole fits between the rays. Its two side feelers suit both. |
| [W463](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w463--asymmetric-fast-pull-in--slow-recover-hysteresis--occluder-persistence) | Comes in fast and goes back slowly, and ignores things that pass by quickly. | First | camera rig | With W461. This is what stops the jerking. Its timing is right at our 60 steps. |
| [W464](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w464--destructible-breach-aware-occlusion-layer-masking-debris-ignore--m452-opening-update) | Rubble doesn't push the camera, and a fresh hole in a wall counts as open. | First | camera rig, openings, physics questions | Needs "skip these kinds" on rays, which wheels need too (W351). If the wall's shape is updated, the hole comes free. |
| [W465](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w465--screen-space-dithered-foreground-occluder-cutout-dedicated-occludercutout-pso) | Fades thin things in the way into a dotted pattern. | Test | camera rig | Works beside W461. Rightly uses its own material, so the rest stays fast. Test it on rigging and trees. |
| [W466](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w466--camera-clearance-volume-constraint-for-first-person-lean--peek) | Leaning round a corner or over a rail without the eye going into the wall. | Next | camera rig, pose, physics questions | Uses W461's ball. The lean must be a real order, so that others see and can hit the head. |

## A steady view

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W467](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w467--complementary-filter-horizon-lock-ahrs-mahonymadgwick-roll-pitch-decoupling) | Keeps the horizon mostly level and lets through as much roll as you choose. | Test | camera rig | First rival to today's levelling. One plain slider, so easy to judge. |
| [W468](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w468--dual-cutoff-frequency-split-carrier-tilt-filter-nauseogenic-0103-hz-band-attenuation) | Removes the slow rocking that makes people seasick, and keeps the rest. | Doubt | camera rig | The curve is for real motion, not pictures. Late reaction and a steady lean slip through. Its aim is good; W467 reaches it more simply. |
| [W469](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w469--so3-lie-algebra-so3-exponential-map-gimbal-stabilizer-with-angular-rate-saturation) | A camera held as if by a machine that resists turning, with a top speed. | Test | camera rig | Wrong sum: one setting must stay well under 1, or the view flips each step. No limit is given. |
| [W470](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w470--optical-flow-driven-dynamic-peripheral-vignette-rest-frame-fov-tunneling) | Darkens the edges of the picture when much is moving there. | Later | camera rig | Helps some people a lot. Offer it as a choice, off at first. Use the camera's own speed, not the picture. |
| [W471](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w471--distance-stratified-carrier-coupling-spline-continuous-aboard-transition) | As you move away from a ship, the camera slowly stops rolling with it. | Built | camera rig | `crates/eng-bevy/src/orbit.rs`, between 10 and 30 m, on a straight line. Only a softer curve is new. |
| [W472](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w472--stride-coupled-anti-bob-vertical-stabilization-with-comfort-accessibility-slider) | A very small movement with each step, and a slider to turn it off. | Next | camera rig, pose | Checked: the walker already gives its stride. Keep the aim point still, as it says. |
| [W473](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w473--visual-vestibular-conflict-telemetry-meter-xtask-shot-cybersickness-gate) | A number for how upsetting a camera's movement may be. | Test | picture tests, camera rig | Rival: people watching a film. Use as a warning number, never as a pass or fail. |

## Framing and feel

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W474](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w474--rule-of-thirds-screen-space-dead-zone--soft-zone-composition-solver) | The person can move a little in the picture before the camera follows. | Next | camera rig | Calmer than being pinned to the middle. Try after W461 and W463. |
| [W475](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w475--velocity--turn-rate-look-ahead-lead-framing) | Looks a little ahead in the direction you go or turn. | Next | camera rig | Best for Road and Flight. Rightly lets go as soon as the player looks around. |
| [W476](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w476--trauma-squared-procedural-camera-shake-stack-6-dof-simplex-rotational--micro-translational) | Shakes the camera from blasts and bumps, more for bigger ones. | Next | camera rig, events | Listens to the one shared event. Off switch from the first day. The shake must not move the aim. |
| [W477](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w477--physically-based-recoil-impulse--asymmetric-recovery-spring) | A weapon kicks the view up, and it settles back. | Next | camera rig, controls, one blow | Decide whether the kick moves the real aim. If so it belongs in the world, not in the camera. |
| [W478](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w478--speed-coupled-dynamic-fov--peripheral-edge-stretch-clamping) | The view widens at speed. | Later | camera rig | Wrong at zero: its curve already widens a little at standstill. Subtract that. A wider view also costs drawing time. |
| [W479](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w479--smooth-underwater-surface-crossing--meniscus-split-camera-logic-m467-evolution) | A clean change as the camera goes under water, with a visible water line. | Later | camera rig, sea depth | Waits with the sea. Today the camera is simply held above water. M467 covers the inside of rooms. |
| [W480](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w480--multi-target-group-framing--bounding-cone-auto-dolly) | Keeps several people or ships in the picture. | Later | camera rig | Wrong centre: the average place isn't the middle of the group. Use the smallest ball around them. |

## Checks

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W481](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w481--automated-sightline-framing--clip-detector-gate-for-xtask-shot) | Finds test pictures where the camera is in a wall or can't see its subject. | First | picture tests, physics questions | Worth having today: agents judge by pictures, and a bad camera wastes a whole run. |

## From device to order

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W482](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w482--live-eng-bevy-input-bridge-bevy-devices--eng_inputdeviceinput--mapper--commandqueue) | Connects keyboard, mouse and gamepad in the window to our controls. | First | controls | Truly missing. Checked: only the simulation and the tools use `crates/eng-input`. Everything else on this page can only be felt after it. |
| [W483](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w483--layered-modal-action-map-context-stack-inputron-on-foot--vehicle--flight--deck--command) | Different key sets for walking, driving, flying and giving orders, on top of each other. | Next | controls, use | Names of sets belong in game text, not in `crates/`. A held key must be let go when the set changes. |
| [W484](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w484--multi-device-hot-swap--per-playerid-device-ownership-arbitration) | Changes from keyboard to gamepad at once, and gives each player their own device. | Next | controls | Each device already belongs to one player. New: changing over while playing, and a dead zone so a drifting stick doesn't take over. |
| [W485](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w485--deterministic-fixed-tick-input-recording-checksummed-replay--live-takeover) | Records all orders, plays them back, and lets you take over in the middle. | Next | controls, saving, picture tests | Recording and replay are built in `crates/eng-input`. Only taking over is new. It would let a bug be repeated and then played on. |
| [W486](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w486--chord-tap-vs-hold--double-tap-deterministic-state-machine-in-eng-input) | One key can mean several things: a tap, a hold, twice, or with another key. | Next | controls | Count in physics steps, as it says. A key with a double tap must answer late, so use it rarely. |
| [W487](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w487--high-polling-rate-10008000-hz-os-raw-mouse-coalescing-in-f64) | Collects every small movement of a very fast mouse. | Later | controls | Bevy may already round the movement before we get it. Not checked, since its source isn't on this machine. |
| [W488](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w488--input-to-photon-frame-pacing--just-in-time-input-sampling-preupdate-late-latch) | Reads the controls as late as possible before drawing. | Next | controls, camera rig | Measure the present delay first. Looking around feels it most. The recorded order must stay the same. |
| [W489](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w489--unified-four-customer-analog-axis-schema-throttle-rudder-brake-trim-sheethelm) | Throttle, rudder, brake and sails as smooth values, also from plain keys. | Next | controls, vehicle | Orders already hold values, so this is small. Use neutral names, such as axis 1, with real names in game text. |

## Forgiving buttons

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W490](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w490--deterministic-tick-counted-input-buffer-ring-commandqueue-pre-trigger-window) | A key pressed slightly too early still counts. | Same | controls, saving | M185 says it. Build it there, for jumping, climbing and using things together. |
| [W491](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w491--physics-contact-coyote-time--ledgedeck-edge-grace-window) | You can still jump just after stepping off an edge. | Next | controls, saving | Same rule as M185, for feet. Checked: `crates/eng-physics/src/character.rs` jumps only while standing. On a pitching deck this matters twice. |
| [W492](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w492--input-release-variable-jump--action-cancel-hysteresis) | Letting go early makes a lower jump. | Next | controls | Suits a light game better than a heavy, realistic one. Make it a setting. |

## Sticks and aim

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W493](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w493--radial-scaled--axial-bowtie-hybrid-deadzone-with-elliptical-anti-snap) | A round dead zone for sticks, so slow slanted movement works. | Next | controls | Checked: today's is square in `crates/eng-input`. Small change, felt at once. Do it soon after W482. |
| [W494](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w494--dual-zone-piecewise-power--outer-ring-turn-acceleration-response-curve) | Fine aim near the middle of the stick, fast turning at the edge. | Next | controls | Text says steep in the middle. It must be shallow there for fine aim. |
| [W495](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w495--speed-sensitive-steering--control-surface-authority-damping-q-scheduling) | Steering gets gentler at high speed. | Same | controls, vehicle | W372 has it for cars. Make it one curve that aircraft and boats can use too. |
| [W496](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w496--fov-invariant-focal-length-sensitivity-scaling-tanfov2-monitor-distance-match) | The mouse feels the same when zoomed in. | Next | controls, camera rig | Right idea. Checked: today's free look uses a plain ratio, at most about 6% off. A wider normal view, such as 90 degrees, makes it 20%. |
| [W497](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w497--data-driven-optional-aim--camera-magnetism-friction--rotational-assist-cone) | Gentle help with aiming on a gamepad. | Later | controls | A choice, off for mouse. It must act before the order is recorded, and use targets from the world, not the picture. |

## Rumble

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W498](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w498--event-driven-dual-motor-rumble--haptic-envelope-synthesizer-hapticsron) | Short rumbles in the gamepad, described in a text file. | Next | events, controls | Only listens. Whether Bevy's rumble works on the Mac is unchecked, so try one buzz first. |
| [W499](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w499--audio-to-haptic-sub-bass-envelope-follower-zero-authoring-tactile-feedback) | Makes rumble from the deep part of the sound. | Later | events, voices | Rival: W498. No work for each effect, but music shakes your hands too. Leave music out. |
| [W500](../../research/world-systems-500/domains/10-cameras-cinematography-input-feel.md#w500--physics-contact-impulse--tirehull-slip-ratio-haptic-mapping) | You feel the road, a skid or a hull hitting ground through the gamepad. | Next | events, vehicle, controls | After W498. Its strength has no upper limit, so cap it. A lasting contact reports no blow today, so a skid needs its own number. |
