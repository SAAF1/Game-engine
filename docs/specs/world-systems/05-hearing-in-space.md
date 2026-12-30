# Hearing in space

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** "Beside these, when a playable build needs it" in the [engine plan](../ENGINE-PLAN.md): connecting the sound. Doors and echoes come with openings (brick 5).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

What the engine does today: up to 256 short sounds at fixed places, left and right, quieter and duller with distance and behind walls, and wind and rain. What it can't do is listed, worst first, in the [sound crate's own notes](../../../crates/eng-audio/README.md#limits). The ideas here that matter most are the ones on that list.

## Smallest version that proves it

On land, with real speakers, in the window. IDs: W207, W209, W221, W245, W246.
- **A burning cart rolls past.** The sound moves with it, goes behind a house and comes out again. No click, no loop heard.
- **A far blast:** seen first, heard after its time.
- **A wall of 50 stones falls.** One big sound and a few small ones, not 50 equal ones.
- **Two listeners** hear the same scene from two places, in two files. Both are the same on every run.

Then pitch by speed (W222), doors and holes (M474), one hall that echoes (M487).

## Must be built together

- **W209 with W151, W208 and W248:** one table of lasting sounds, with a name for each, a place in its loop, and a way to save it.
- **W245 with M451:** one list of what happened in a step. Sound reads it, as light and minds do.
- **W221, W222 with W209:** the delay and the change in pitch are both about something that moves.
- **M474 with W230, W232 and M238:** one answer to "how does sound get from here to there". Guards' ears belong to the simulation, so they share the rule, not the crate.
- **M487 with W236 and W237:** the echo needs a size of the room and a channel of its own.

## Can safely wait or be split off

All of under water except W244. Baked echo points. Hills that echo. Height and front/back in headphones: good, but last, and it runs into [ADR-011](../../decisions/ADR-011-sound.md): more than two jobs reopens that decision. Loudness norms.

## Decide before starting

- **M474 alone, or with W231:** one wall with a door, one free wall, one tower. If W231 is only better at corners, keep it for places without rooms.
- **W236 or the list of openings for M487:** a hall, a hall without a roof, a street. The one that needs no rays wins if the numbers agree within a quarter.
- **W201, W202 with W180, or W204:** 3,000 walking people. Count what is lost: turn round and point at the loudest group.
- **W212 or W214 for headphones:** six people, eight directions each. If neither gets front and back right in 70 of 100, build neither.
- **W229 or nothing:** first time the rays, which the crate's own number leaves out.

## Wrong or risky in the research

- **W229:** 24 rays a step can't keep 64 muffled sounds fresh in 4 to 8 steps. Each takes up to nine rays, so it is 24 steps, or 0.4 s.
- **W230:** the wall formula is right, its example isn't. A heavy stone wall weakens 120 Hz by 47 dB, so nothing comes through. In real houses sound comes through the door. That is M474.
- **W225:** looks for echoes up to 250 m off, but its memory of half a second reaches 86 m.
- **W226:** looks along the ground in steps that grow to 150 m. A cliff 100 m high at 500 m is missed.
- **W201:** its shells begin at 15 m. A crowd nearer than that, beyond the first 24 sounds, falls into none.
- **W247:** says two listeners cost 0.35 instead of 0.58 ms by sharing rays. The 0.29 it doubles was measured without rays, so sharing them saves none of it.
- **W234:** calls its saving measured. Only the line of code was looked up.

**Checked and true:** no echo, no delay, no pitch change, one muffling for every wall (`crates/eng-audio/src/player.rs:261-275`). A small list is made anew for every sound and step (`crates/eng-audio/src/space.rs:54`).

# Every idea

## Many sounds at once

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W201](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w201--listener-relative-geodesic-shell-emitter-aggregation-300048-voices) | Sounds far off are gathered by direction and distance, so 3,000 become at most 48. | Test | less far away, voices | Rival of W202 and W204. Gap: shells start at 15 m, so a nearer sound beyond the first 24 is lost. Groups can jump when someone crosses a border. |
| [W202](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w202--auditory-scene-analysis-bregman-common-fate-stream-grouping) | Things that move together and sound alike, such as a marching column, become one sound. | Test | less far away, voices, minds | Favourite: the game knows its groups already. Make it one thing with W180, and take the groups from M206. |
| [W203](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w203--stochastic-importance-sampled-voice-reservoir-restir-audio) | Chance decides which hidden sounds get a wall check in this step. | Doubt | voices, physics questions | Checking the loudest first (W229) does it more simply. Its 15 ms for 27,000 rays would be about 66 at W229's price. |
| [W204](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w204--multiband-erb-spectral-envelope-virtualization-bed-telecom-codec-crowd-floor) | Everything too quiet for a voice of its own is heard as a soft murmur of the right tone. | Test | voices, less far away | Cheap and nothing is ever quite silent. But noise has no rhythm: feet and hammers become surf. Try after W202. |
| [W205](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w205--itu-r-bs1770-k-weighted-bus-loudness-metering--transparent-sidechain-ducking) | The game measures its own loudness and lowers the rest when something important sounds. | Next | voices | Lowering is the useful half: speech over battle. The full norm can wait. Which sounds matter is the game's to say, in text. |
| [W206](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w206--hysteretic-voice-stealing-guard-with-transient-novelty-boost--minimum-hold) | A sound that has just begun isn't cut off by the next one, and equals don't flicker. | Next | voices | Checked: we compare loudness, fading and priority each time, with no protection. Small. Do with W209, because lasting sounds flicker most. |
| [W207](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w207--cinema-stem-concurrency-quotas--spatial-radius-retrigger-deduplication) | At most so many of one kind, and equal hits close together become one louder hit. | First | voices, events | A few lines and a number in the sound file. Falling walls and hail need it at once. Foley already joins contacts of one thing. |
| [W208](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w208--virtual-voice-cursor-tracking--phase-accurate-re-materialization-beyond-e483) | A sound that loses its voice goes on silently and comes back at the right place. | Next | voices, saving | Checked: only for lasting sounds; short ones that lose their voice are gone, and that is fine. Second step of W209. |
| [W209](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w209--continuous-moving-emitter-lifecycle-emitterid-loop-crossfade-ordertrack) | Sounds that last, repeat without a seam, and move with the thing that makes them. | First | voices, events, saving | Third on the crate's list of limits. Engines, fire, voices, M488 and W222 all wait for it. One table with W151. |
| [W210](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w210--iso-226-equal-loudness-weighting-for-voice-priority) | What the ear hears badly, such as very low tones, gives way first. | Later | voices | The curve needs real loudness; ours only compares. One fixed number for each sample, worked out when loading, gets most of it. |

## Direction and height

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W211](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w211--order-3-spherical-harmonic-compressed-hrtf-sh-hrtf-with-woodworth-itd) | Full sound in headphones, with above, below, ahead and behind, from a small table of measured ears. | Test | voices | Best quality of the four for its size. Needs a free table of ear measurements with its rights in CREDITS. After W212 or W214. |
| [W212](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w212--parametric-structural-pinna-torso-binaural-model-zero-table-pure-math) | The same from a few simple filters that imitate head, ears and shoulders. | Test | voices | No table and small. Height is weak in such models. The cheapest to try, so try it first. Includes W220. |
| [W213](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w213--hybrid-partitioned-fft-hrir-top-16-hero-voices--parametric-fallback-voices-1764) | The 16 most important sounds get exact ears, the rest simple ones. | Doubt | voices | Wrong sum: counts one conversion a block where three are needed, and each too cheaply: about four times the work. Two ways to place sound means twice the bugs. |
| [W214](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w214--2nd-order-ambisonics-9-ch-soa-virtual-speaker-binaural-decoder-beyond-e490) | All sounds are mixed into one sphere around the head, then turned into two ears once. | Test | voices | Cost hardly grows with the number of sounds, and turning the head is easy. A bit blurred. Rival of W212. |
| [W215](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w215--duda-martens-rigid-sphere-near-field-ild--acoustic-parallax-model) | A sound right beside the ear is much louder on that side. | Later | voices | For whispers and insects. Only with W211 to W214. |
| [W216](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w216--volumetric--polyline-extended-source-angular-spread-surf-fires-rivers-highways) | Surf, a burning house or a road sounds wide, not like a point. | Next | voices, roads | Checked: a sound has a size already, and closer than that it stops growing louder. This adds width and the nearest point. Good for fire. |
| [W217](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w217--explicit-monitoring-profile-adaptation-headphones-vs-stereo-speakers-vs-mono) | The player chooses headphones, speakers or one speaker, and the sound fits. | Next | voices, controls | Checked: today one fixed share goes to each ear. Mono exists only when the card has one channel. Useful even without height. |
| [W218](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w218--offline-magnitude-least-squares-magls-high-frequency-hrir-phase-relaxation) | A better table of ears, corrected beforehand for high tones. | Later | cooking, voices | Only if W211 or W214 wins. Its numbers come from the paper, not from us. |
| [W219](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w219--analytical-directivity-balloon-radiation-patterns--off-axis-high-frequency-rolloff) | A sound is louder in front of its maker: a shout, a horn, an exhaust, a cannon. | Next | voices, events | A direction and two numbers for each sound. Cheap after W209. Tells the player which way someone faces. |
| [W220](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w220--per-voice-thiran-allpass-sub-sample-fractional-itd-delay-with-slew-limiter) | A sound from the right reaches the right ear a fraction of a millisecond earlier. | Later | voices | Only with headphones; over speakers it colours the sound. Part of W212, not alone. |

## Distance and speed

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W221](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w221--physical-speed-of-sound-propagation-delay-queue-343-ms-air--1480-ms-water) | You see the flash, then hear the bang, three seconds for each kilometre. | First | voices, events, saving | Last on our list of limits, but much felt in Siege and Flight. Checked: thunder_after in eng-env has the time but nothing uses it. Sounds on their way must be saved. |
| [W222](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w222--dual-velocity-kinematic-doppler-pitch-shift-with-smooth-sub-sonic-clamp) | A car or aircraft that passes drops in pitch. | Next | voices, vehicle | The formula and its signs are right: 40 m/s gives 13% up, 10% down. Needs W209 and speeds from bodies. Limit it near the speed of sound. |
| [W223](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w223--iso-9613-1-atmospheric-air-absorption-cascade-temperature--humidity-coupled) | Air swallows high tones by heat and damp. | Later | voices, wind | Checked: HAZE in player.rs does it by distance alone, and that is what one hears. Weather's part is small in a game. |
| [W224](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w224--sub-tick-impulse-alignment-offset_frames-0799-in-orderstart) | A hit starts at its exact sample inside a step. | Next | voices, events | Build it here; W159 is the same. Rapid fire and falling debris gain. W221 needs it for the fraction of a step. A few lines. |

## Walls, doors and echoes

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W225](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w225--stochastic-sparse-image-source-ray-cache-with-temporal-coherence--24-raystick) | Rays feel for walls around you and return a few clear echoes. | Test | physics questions, voices, openings | Wrong sum: finds walls 250 m off, but half a second of memory reaches 86. Try after M487; may cost as many rays as all muffling. |
| [W226](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w226--heightfield-horizon-profile-slapback-echo-estimator-zero-raycast-terrain-echoes) | Hills and cliffs throw back a shout or a shot. | Test | ground, voices | Wrong as written: its last step is 150 m, so most cliffs beyond 300 m are missed. Steps of one height-map cell on fewer lines fix it. Lovely for Siege and fjords. |
| [W227](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w227--compact-directional-acoustic-probe-grid-parametric-early-reflection-baking-beyond-e500) | Echoes are worked out beforehand at many points of a map and stored. | Later | cooking, loading | Best quality for places that never change. Ours are to break, so it goes stale with the first hole. |
| [W228](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w228--radarsonar-clutter-cell-specular-cluster-tapped-delay-network) | Echoes are gathered in cells and move smoothly when you do. | Test | voices, physics questions | A cure for the jumps of W225. Only if W225 is tried and jumps. |
| [W229](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w229--amortized-round-robin-occlusion-ray-scheduler-with-angular-velocity-invalidation) | Wall checks are shared out over the steps, the newest and fastest sounds first. | Next | physics questions, voices | Good plan, wrong sum: 64 muffled sounds need up to 576 rays, so 24 steps, not 4 to 8. Measure first. Checking the straight line more often than the detours halves it. |
| [W230](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w230--architectural-mass-law-frequency-dependent-wall-transmission-loss) | Light walls let more through than heavy ones, and all let low tones through best. | Next | materials, voices | Checked: one number for all walls today. The law is right, the examples aren't: 47 dB less at 120 Hz behind stone. Use a few steps by weight, and do M474 first. |
| [W231](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w231--2-step-silhouette-edge-fresnel-diffraction-estimator-beyond-spacers-midpoint-bypass) | Sound bends round the edge of a wall, less the sharper the turn. | Test | physics questions, voices | Better than our four fixed detours, for free-standing walls and corners. Its at most 7 rays hold only for the first try; the second adds six. Rival of M474, or its partner outside. |
| [W232](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w232--continuous-interiorexterior-enclosure-state--directional-portal-leak-weather-bus) | Inside, the storm is heard through the open door and not through the wall. | Next | openings, rooms, voices, wind | Strong and simple. Checked: today a roof share dulls all weather alike, with no direction. Same openings as M474. With W190 the roof drums. |
| [W233](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w233--iso-9613-2-volumetric-foliage--forest-canopy-excess-attenuation) | A forest swallows sound. | Later | plants, voices | Wrong numbers, likely: the norm gives 0.04 to 0.09 dB a metre for those tones, 0.12 only for the highest. Slight to the ear. The rustling (W186) does more. |
| [W234](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w234--zero-allocation-stack-fixed-ignore-list--batched-spaceeval_batch) | No small list is made anew for every wall check. | Next | physics questions, voices | Checked: true, space.rs:54, for every sound and step. Minutes of work. Its saving isn't measured, though it says so, and is likely 10 times too high. |
| [W235](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w235--vehicle-cabin--hull-enclosure-acoustic-isolation-with-chassis-resonance-coupling) | In a cabin the world outside is dull, but your own engine isn't. | Next | vehicle, rooms, voices, openings | Heard all the time in Road and Flight. One number for how closed it is, from the windows. No rays needed. |
| [W236](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w236--online-fibonacci-sphere-geometry-probing-for-dynamic-room-volume--mean-free-path) | Rays in all directions tell how big the room is, and so how long it echoes. | Test | rooms, physics questions, voices | A second way to feed M487, without a list of rooms. Works in caves and streets. Rival: the openings record (M452). |
| [W237](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w237--zero-cost-bypass-multi-bus-mixer-graph-direct-early-late-submerged) | The mixer has separate channels for direct sound, echo and under water, each free when unused. | Next | voices | Needed by M487, W205 and dull water. Build with the first of them. Two or three fixed channels, not a free network. |

## Under water

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W238](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w238--airwater-acoustic-impedance-mismatch-filter-z_textwaterz_textair-approx-3500) | Little sound gets through the surface, either way. | Later | voices | With M488. The 29 dB is right for energy. As pressure, which ears feel, sound from the air isn't weakened that way (likely). One dull filter is enough. |
| [W239](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w239--continuous-ear-submersion-meniscus-plunge-drain--surface-bob-crossfade) | Going under and coming up is smooth, with a gulp and water running from your ears. | Later | voices, camera rig | With M467 and W479, so picture and sound cross the surface together. Small and pleasant. |
| [W240](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w240--hull-conducted-structure-borne-underwater-flanking-transmission) | Under water you hear a ship's engine and hull from far. | Later | voices, vehicle | True and eerie. After W244, when someone swims. |
| [W241](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w241--underwater-binaural-localization-collapse-023-itd--bone-conduction-narrowing) | Under water you can't tell where a sound comes from. | Later | voices | Right, and nearly free: bring left and right together. A line in W244's filter. |
| [W242](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w242--wenz-curve-depth---sea-state-driven-underwater-ambient-hydrophone-bed) | The deep hum and hiss of the sea, by depth and wind. | Later | voices, wind | A recorded loop by depth does it. |
| [W243](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w243--shallow-water-lloyds-mirror-phase-inverted-surface-reflection--seabed-bounce) | The surface and the sea floor cancel some tones under water. | Doubt | voices, sea depth | Few could name what they hear. Echo between surface and floor is for submarines, which no game plans. |
| [W244](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w244--unified-mediumpath-classifier-on-space-trait-air-water-hullflank-crossed) | One question tells whether ear and sound are in air, in water or across. | Next | voices, events | With one filter, it gives M488's dull underwater sound without any new water work. The answer must come from the simulation's sea, not the drawn one. |

## Connecting, saving and checking

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W245](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w245--decoupled-audioframe-event-log-in-eng-sim-closing-the-engine-planmd-wiring-gap) | The simulation hands out what happened in each step, and sound reads it. | First | events, voices, less far away | Partly outdated: the land sandbox does it (sandboxes/land/src/lib.rs:59-72). Missing in the window. Keep facts in M451's list; the simulation shouldn't make sound orders. |
| [W246](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w246--eng-bevy-audioplugin-bridge-with-f64-floating-origin-compensation) | The game window plays sound, with ears where the player's head is. | First | origin, voices, camera rig | Checked: no crate uses eng-audio, only the land sandbox. scene.rs:103 moves the zero point in kilometres, as said. The other half of W245. |
| [W247](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w247--true-multi-listener-pool-listeneridu32--shared-occlusion-split-screen-bus) | Several listeners at once, for split screen or replays. | Next | voices, less far away | Checked: each listener has a Player already. Missing: adding them into one sound card. Its saving is wrong: 0.29 ms was measured without rays. |
| [W248](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w248--deterministic-audio-state-saveload-re-hydration-zero-dsp-filter-serialization) | After loading, fires and engines sound on, and a bang still under way arrives. | Next | saving, voices | Checked: the crate's notes say sounds don't come back. Save the list, not the mixer. With W209 and W221 from the start. |
| [W249](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w249--graceful-cpal-device-hot-swap-stall-recovery--headless-auto-drain) | Pull out the headphones and the game plays on through the speakers. | Next | voices | Checked: a lost card is noticed, but then the step returns an error, and a machine without a card can't open one. Try real speakers first. |
| [W250](../../research/world-systems-500/domains/05-spatial-acoustics-voice-budget-underwater.md#w250--deterministic-headless-ci-audio-regression-suite-xtask-shot---audio-metrics) | Every change is checked by a set of test sounds. | Same | picture tests, voices | W347, W348 and W349 say it in parts, and tests/heard.rs has many of them. Its limit for jumps (0.35) would fail loud noise. Add its list of scenes there. |
