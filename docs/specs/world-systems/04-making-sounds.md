# Making sounds

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** "Beside these, when a playable build needs it" in the [engine plan](../ENGINE-PLAN.md): connecting the sound. The wind and rope sounds belong to [Milestone 4](../OUTLINE-M4-M6.md).
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

Almost everything here makes sound by calculation, without recordings. We asked of each: would a recording do as well for less, and what does the player hear?
- **A recording is enough** for things that happen once and are over: knocks, breaking wood and glass, thunder, chains. A few variants with small changes in pitch hide the repeats. The engine already plays WAV files.
- **Calculation is worth it** where something changes all the time and never the same way: engine speed, a sliding crate, a rolling barrel, wind, tyres, the size of a fire. A recording there needs many loops blended into each other.

Nobody has listened to the engine yet. That comes before any of this.

## Smallest version that proves it

On land, with real speakers. IDs: W151, W153, W154, W173, W193.
- **First, without new code:** the sounds we have and good free recordings of the same things, played side by side to `@saaf1`.
- **A crate dragged and a barrel rolling** over wood, gravel and stone. The sound follows speed and weight, and stops when they stop. Today both are silent.
- **A fire on a cart** that is pushed along. It grows and shrinks, and the sound goes with it. This needs W209 on the next page.

Then an engine (W194), then wind in ropes and sails (W181, W182).

## Must be built together

- **W151, W153, W154 with W209:** one table of lasting sounds, whether they are calculated or a recording that repeats. Two tables would be two rules for place, loudness and saving.
- **W152 with M404 and M454:** one text file for each material.
- **W175, W180 with M001:** one counter says when a foot comes down. The sound crate counts strides by itself today.
- **W166 with M444 and M357:** one report of how hard a part is loaded.
- **W181, W182, W185, W186, W187 with M253 and M286:** one wind.
- **W177 with W357, W358 or W359, and W364:** the tyre and the road say how it slips and on what.

## Can safely wait or be split off

Water, surf and hull slams (water is parked). Bells and drums. Gears, servos, springs and chains. Rolling thunder. Everything that only makes many ringing tones cheaper: W169, W200.

## Decide before starting

- **Calculated or recorded hits** (W160, W162, W163 or what we have): eight pairs of things, both ways, blind. If the recordings win six, no live ringing tones.
- **W173 with W174, or W179:** a crate dragged for 20 s with changing speed, once calculated and once from short pieces of a recording. If the pieces win by ear, W179 becomes the way for loose ground.
- **W172 or W178:** one door hinge, one ship's side against a quay. If a recording with changing pitch is as good, neither.
- **W194 or loops:** one car, idle to full speed and back, against four to six recorded loops blended by engine speed.
- **W164, W165 or recordings:** a pane and a plank, ten times each. Listen for repeats.

## Wrong or risky in the research

- **W162:** its formula for plates is for held edges, and its rule sends every thin plank there. A loose plank of 2 m by 20 cm by 3 cm then rings at 1,430 Hz, not at 31. Its other formula, for loose beams, would be right for it. And a plate that is hit at its edge makes no sound at all.
- **W188:** says a crack of 20 ms at 10 m grows into 4 s at 3 km, with the square root of the distance. That gives 0.35 s.
- **W170:** a drum of 16 by 16 points tuned to 80 Hz has no tones above 860 Hz. It would sound like a drum under a blanket.
- **W158:** the filter keeps 32 dB away from the wanted sound, not 65 to 70.
- **W189:** the rise in pitch that makes a drop sound like water is 0.1 to 0.3% in 10 ms in this formula. Nobody would hear it. A factor was lost.
- **W155** says it solves "nobody has judged by ear". It measures. Judging still needs an ear.
- **Costs:** the entries assume very different speeds for the same processor, up to seven times apart. All 50 are estimates. Don't plan with them.

**Checked and true:** rolling is silent (`crates/eng-audio/tests/foley.rs:478`). One muffling and one loudness rule serve all materials. Weather is wind and rain only.

# Every idea

## The core that keeps a sound going

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W151](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w151--persistent-continuous-synth-voice-pool-synthvoice-alongside-one-shot-strands) | Sounds that last and change while they play, such as a fire, an engine or a dragged crate, controlled by up to eight smooth numbers. | First | voices, events, saving | One design with W209: a lasting sound is either calculated or a repeating recording. Today every sound is a sample with a fixed start, place and pitch. |
| [W152](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w152--unified-acousticron-material-acoustic-property-extension-for-materialron) | A material's file says how it sounds: stiff, heavy, dull or bright, rough or smooth. | Next | materials | Extends M404 and M454, not a file of its own. Start with three numbers. Pairs of materials in the sound file must keep working. |
| [W153](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w153--sub-block-control-rate-16-sample--3-khz-audio-thread-synthesis-scheduler) | Changes in pitch and loudness are worked out every 16 samples, so a sound glides instead of stepping. | First | voices | Checked: we set loudness once a step and glide between. Part of W151, not a job of its own. |
| [W154](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w154--zero-delay-feedback-topology-preserving-transform-tpt-svf-filter-bank) | A tone filter that can ring and sweep, needed for wind, tyres, scraping and fire. | First | voices | Ours only dulls and can't ring. The filter is sound and small. Its cost assumes about 17 sums a nanosecond, which a filter done one sample at a time won't reach. |
| [W155](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w155--headless-spectral--perceptual-ci-regression-oracle-xtask-audio-check) | Automatic checks measure tone, loudness and start of every test sound. | Same | picture tests, voices | W347 already says it. Useful against mistakes, but it doesn't replace listening, as the entry claims. |
| [W156](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w156--exact-silence-floor-early-out--active-bitmask-synth-dispatch) | Sounds that have gone quiet cost nothing. | Next | voices | Checked: weather.rs and ended samples already do this. A rule inside W151. |
| [W157](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w157--sub-sample-fractional-delay-line-allpass--cubic-lagrange-for-waveguide--doppler-kernels) | A short adjustable delay, the building block for strings, pipes and sounds that bend in pitch. | Later | voices | Build it with the first idea that needs it: W178, W194 or W222. |
| [W158](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w158--multi-rate-half-band-polyphase-decimation-24-khz--12-khz-for-low-frequency-physical-kernels) | Low sounds are calculated at a quarter of the rate, to save time. | Doubt | voices | Wrong sum: the best filter of this size keeps about 32 dB away, not 65 to 70. Saves time we haven't shown we lack. Measure first. |
| [W159](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w159--deterministic-physics-to-audio-event-ring--sub-tick-impulse-offset-stamping) | A hit starts at its exact moment inside the step, so rapid hits don't fall into a 60-per-second beat. | Same | voices, events | W224 is the mixer half and simpler. The moment comes from the contact. Checked: our contacts can be reported just before touching, so its formula needs a limit there. |

## Hits, ringing and breaking

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W160](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w160--soa-4-wide-simd-complex-phasor-modal-bank-64-modesbody-with-continuous-re-excitation) | Struck things keep ringing as live tones, so a second blow adds to the first. | Test | voices, materials | Rival of recordings and of W167, which we have. Worth it for bells, anvils and sheet metal, hardly for wood or stone. |
| [W161](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w161--hertzian-contact-duration-impact-exciter-pulse-hardness-dependent-brightness) | A hard or fast blow sounds sharper, a soft one duller. | Next | materials, one blow, voices | Cheap and easy to hear: a filter on the samples we have. The formula is right for balls. A crate's corner needs a chosen size. |
| [W162](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w162--analytical-kirchhoff-love-plate--timoshenko-beam-parametric-modal-generator) | Works out the tones of a plank or plate from its size and material, so any new object has a sound of its own. | Test | materials, voices | Its rule picks the wrong formula for planks: 1,430 Hz for a loose 2 m one, where its own beam formula gives 31. A plate hit at its edge is silent. With that put right, a good rival to W163. |
| [W163](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w163--offline-tet-mesh-fem-eigen-solver-to-compact-modesron-sidecar-in-toolscooker) | The model tools work out how a finished model rings and store it as a small text file. | Later | cooking, materials, voices | For bells, gongs, large hulls. Pieces that break off at run time have no such file. |
| [W164](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w164--physics-driven-brittle-fracture--shatter-cascade-synthesizer-glass-ceramic-masonry) | Glass, pots and stone break with a crash made of many small pieces, more for a bigger break. | Test | one blow, events, changing shape, materials | Rival: five recordings by size. The scaling checks out. Needs the number of pieces from the break itself, whichever wins. |
| [W165](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w165--anisotropic-wood-splinter--fiber-snap-acoustic-synthesizer) | Wood tears with a run of small cracks along the grain before it parts. | Test | one blow, events, materials | Rival: recordings chosen by thickness. Try with the ten-blow plank of brick 3, which gives the timing. |
| [W166](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w166--structural-stress-creak-synthesizer-hulls-bridges-towers-airframes-under-load) | Beams, hulls and bridges creak when loaded and groan before they break. | Same | joints, events, materials | M444 with M357 already plan it: one load report. This entry adds how to make the sound; a few recordings with changing pitch may do. |
| [W167](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w167--modal-plus-residual-stochastic-transient-hybrid-impact-synthesizer) | A hit is clear tones plus a short burst of noise. | Built | voices, materials | Checked: bank.rs and synth.rs in crates/eng-audio make every sample this way when loading. Only the live version would be new, and that is W160. |
| [W168](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w168--coupled-contact-damping--resting-surface-loading-handground-muting-of-ringing-objects) | A pot rings on a string and clacks on mud. Touching a ringing thing stops it. | Next | materials, voices | Checked: foley.rs remembers when and which way a thing was touched, not by what. So it isn't free, as claimed, but small. |
| [W169](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w169--neural-free-bark-band-perceptual-mode-pruning-64--12-modes-by-distance--masking) | Far away, only the tones you could hear are calculated. | Later | voices, less far away | Only makes W160 cheaper. No use without it. |
| [W170](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w170--compact-2d-finite-difference-time-domain-fdtd-membrane--drumhead-kernel-1616) | A drum skin or tight canvas is simulated as a small net, so where you hit it matters. | Doubt | voices | Checked by sum: tuned to 80 Hz, its highest tone is about 860 Hz, so it sounds muffled. A recorded drum with four strengths is better and cheaper. |
| [W171](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w171--micro-collision-chatter--resting-bounce-settling-synthesizer-coins-pebbles-shell-casings-shrapnel) | Coins, pebbles and shells rattle faster and faster as they come to rest. | Later | voices, events | Nice detail for little. It can't save physics work, as claimed: a sound never changes the bodies. A recorded rattle does much of it. |

## Rubbing, feet and tyres

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W172](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w172--dynamic-lugre-bristle-stick-slip-friction-synthesizer-hinges-brakes-rigging-dragging) | Hinges, brakes and ropes under load squeal and groan as they stick and slip. | Test | joints, voices, materials | Rival of W178 and of recordings with changing pitch. The one-step sum is stable; that it stays so together with a ringing body isn't shown. |
| [W173](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w173--power-spectral-density-psd-surface-roughness-scrape--rolling-synthesizer) | Dragged and rolling things sound by speed, weight and how rough both sides are. | First | materials, voices, ground | Fills a real gap: rolling and dragging are silent today. Rival by ear: W179. Resting contacts carry no force, so weight must come from the body. |
| [W174](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w174--real-time-granular-impact-cloud-synthesizer-for-loose-media-gravel-snow-sand-dry-leaves) | Gravel, snow, sand and dry leaves crunch as many tiny knocks. | Next | ground, materials, voices | For feet, wheels and falling stones alike. Recordings do single footsteps as well; this wins for wheels and sliding. Compare with W179. |
| [W175](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w175--biomechanical-ground-reaction-force-grf-two-peak-footstep--hoof-synthesizer) | A step has two parts, heel then toe, that change with walking, running, hooves and load. | Next | pose, ground, voices | Must follow M001's counter and M023's notes, not its own. The two peaks of force aren't two sounds; heel and toe lie closer together. Recordings suit feet well. |
| [W176](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w176--wet-surface-suction-squelch--puddle-splash-formant-synthesizer-mud-wet-cobbles-deck-wash) | Mud sucks, wet stone slaps and puddles splash underfoot. | Later | ground, surface marks, voices | Needs to know where it is wet: W025 or W439. Recordings chosen by wetness will do at first. |
| [W177](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w177--tire-road-acoustic-synthesizer-tread-block-pitch-impact-air-pumping--toroidal-cavity-resonance) | Tyres hum by speed and tread, roar on rough roads, and squeal when they slip. | Next | vehicle, ground, roads, voices | For Road the most heard sound after the engine. Slip must come from the tyre model. Loudness grows with speed to the power 3.5: right as energy, about twice too steep as loudness. |
| [W178](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w178--parametric-bowedrubbed-stick-slip-waveguide-for-metallic-groans--ship-hulldock-fenders) | Metal and hulls groan and shriek when they rub, as with a bow on a string. | Test | voices, materials | Rival of W172. Try both on one hinge and one hull side. Needs W157. |
| [W179](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w179--hybrid-granular-concatenative-micro-loop-scrubbing-for-ultra-complex-surfaces-deep-mud-brushwood) | Short pieces of a real recording are strung together by speed, so no loop is heard. | Test | voices, ground, materials | The fairest rival of W173 and W174: real sound with free timing. Needs recordings with rights in CREDITS. May well win. |
| [W180](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w180--crowd--formation-footstephoof-statistical-density-continuum-synthesizer) | A marching column sounds as one tramp that gets denser with numbers, instead of a thousand footsteps. | Next | less far away, voices, minds | Good for Siege. Take numbers and pace from M001 and M206. The gain is overstated: our 32 voices take 0.29 ms in all. One design with W202. |

## Wind, cloth and leaves

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W181](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w181--aeolian-vortex-shedding-cylinder-tone-synthesizer-rigging-cables-struts-antennas-arrows) | Ropes, wires and struts sing in the wind, higher when it blows harder. | Next | wind, voices, cloth-rope solver | For sailing and old aircraft. The formula is right. Checked: weather.rs follows the same speed rule. One list with M286 and M295. |
| [W182](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w182--cloth-sail--flag-luffing-flutter--whip-crack-impulse-synthesizer) | Sails, flags and tents rumble, flap and crack. | Next | wind, cloth-rope solver, voices, events | The timing comes from M278 or M320, whichever wins. Recorded cracks timed by the cloth may sound better than calculated ones; try both. |
| [W183](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w183--curle-dipole-trailing-edge--airfoilblade-whoosh-synthesizer-wings-swings-projectiles) | Blades, arrows and wings swish by their speed. | Later | one blow, wind, voices | Likely wrong: it leaves out a factor for speed from the paper it names. At 30 m/s the pitch comes out about four times too low. Recordings do for swords. |
| [W184](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w184--rossiter-cavity-flow-resonance-synthesizer-open-windows-cockpits-canyons-gunports-hatches) | An open car window or hatch throbs at speed. | Later | openings, vehicle, voices | The formula holds: 0.5 m at 30 m/s gives about 24 Hz. Most speakers hardly play that. A rare effect. |
| [W185](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w185--turbulent-boundary-layer-tbl-wind-rush--gust-envelope-upgrade-for-weatherrs) | Wind past the ear gusts and buffets instead of a steady hiss. | Next | wind, voices | Small change to weather.rs. Gusts must come from the wind field, so ear, grass and flag agree. Heard in all four games. |
| [W186](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w186--foliage-canopy-leaf-rustle--branch-creak-spectral-texture-synthesizer) | Trees and grass rustle by leaf and wind; pines sigh, oaks hiss. | Next | plants, wind, voices | W147 says the same from the plants' side: build once, here, with leaf type and amount from the plant file. Recorded loops by wind strength are the rival. |
| [W187](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w187--rotating-blade-passing-harmonic--broadband-vortex-synthesizer-propellers-rotors-turbines-windmills) | Propellers, rotors and windmills beat and buzz by speed and number of blades. | Next | wind, voices, vehicle | For Flight and drones. The pitch is simple and right. Shares W151 and W194's controls. |
| [W188](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w188--distance-dependent-atmospheric-dispersion--nonlinear-steepening-for-distant-thunder--blasts) | Far thunder and guns arrive as a long low rumble, near ones as a crack. | Later | voices, events | Wrong sum: its rule gives 0.35 s at 3 km, not 4 s. Thunder rolls because the bolt is kilometres long. Three recordings by distance with W221 do most. |

## Water, rain and fire

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W189](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w189--minnaert-oscillating-air-bubble-population-synthesizer-streams-splashes-pouring-wakes) | Running and pouring water made of thousands of small bubbles. | Later | voices, particles | Water is parked. Wrong formula: pitch rises only 0.1 to 0.3% in 10 ms, inaudible. The original multiplies by how fast the bubble fades, some hundred times more. |
| [W190](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w190--material-specific-rain-impact-transfer-bank-tin-roof-canvas-timber-deck-glass-foliage-water) | Rain drums on tin, patters on canvas and hisses on grass, by what is over your head. | Next | materials, voices, physics questions | Checked: five rays already look up for a roof, so it needs no more, as claimed. It hears only what is above you, not the tin shed next door. |
| [W191](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w191--coastal-surf--plunging-breaker-multi-stage-wave-synthesizer) | Waves on a beach rise, break, rush in and hiss back. | Later | sea depth, voices, wind | Waits for the coast. Recorded waves timed by the real ones may do. |
| [W192](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w192--hull-slam-bow-spray--hydroplaning-water-sheet-synthesizer) | The bow slams and throws spray; tyres hiss through deep water. | Later | voices, events, particles | Checked: a splash is already a fact of the step (Frame in eng-sim), so a recorded slam can come much earlier. Wet tyres belong to W177. |
| [W193](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w193--three-layer-combustion--fire-synthesizer-rayleigh-roar-pyrolysis-crackle-turbulent-flame-hiss) | Fire roars low, crackles and hisses, each by how big and how damp it is. | First | voices, events, materials, wind | Fire changes size and moves, so it tests lasting sounds well, even as one loop with crackles on top. Size comes from M458 or M490 later. Compare with a recording. |

## Machines, strings and blasts

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W194](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w194--physical-four-stroke--two-stroke-combustion-engine--exhaust-waveguide-synthesizer) | An engine sounds by its speed, load and throttle, and by its number of cylinders and exhaust. | Test | vehicle, voices, controls | Rival: four to six recorded loops. The best case for calculation: speed never stands still and any engine can be made in text. Drive it from W370. |
| [W195](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w195--gear-mesh-fm-whine-drivetrain-backlash--turbochargersupercharger-spool-synthesizer) | Gears whine, turbos whistle, slack knocks when you lift off. | Later | vehicle, voices | After W194, on the same controls. Only for Road, and only if W194 wins. |
| [W196](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w196--nonlinear-tension-modulated-karplus-strong-string--cable-snap-waveguide) | Strings twang, and ropes snap with a crack. | Later | cloth-rope solver, voices, joints | A snapping rope is one recording. Tension for singing ropes is M357's or the rope solver's to give. |
| [W197](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w197--chain-link-armor-plate--rigging-hardware-stochastic-clink-cluster-synthesizer) | Chains, armour and tackle jingle with every move. | Later | pose, voices, strength | Recordings by strength of movement do well. If wanted, the timing comes from M001. |
| [W198](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w198--hydraulic-pneumatic--electric-servo-actuator-synthesizer-brakes-flaps-turrets-doors) | Lifts, turrets and flaps whirr, hiss and clunk. | Later | voices, joints | Start, loop and stop recordings on W209 are the usual way and enough. |
| [W199](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w199--friedlander-blast-wave--seismic-ground-borne-rayleigh-rumble-synthesizer) | A blast has its true push and pull of air, and a shudder through the ground. | Later | one blow, voices, events | Take the blast curve from M447, shared with M098. A `blast` recipe exists. Small speakers can't play the shudder. |
| [W200](../../research/world-systems-500/domains/04-procedural-physical-audio-synthesis.md#w200--real-time-frequency-domain-overlap-add-ola-modal-bank-for-ultra-high-density-impacts-256-modes) | A cheaper way to play 256 ringing tones or more at once. | Doubt | voices | Only makes W160 cheaper, for a case nobody has. Its cost leaves out part of the work (likely). |
