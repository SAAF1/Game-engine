# Proposed savings

Ways to make each part of the engine faster, for whoever works on that part. **These are proposals, not decisions.** Use one, use another way, or leave it. Nobody has to explain why an idea here wasn't used.

**How nobody forgets:** `cargo xtask check` reads this file and names the sections about the files your branch changes. It fails when a file named here has moved.

**Already tried:** ideas that were built and timed are not on this page. How they were built and what they gave stands under [Measured since](./research/efficiency-500-sorted.md#measured-since). Read it before you propose something new.

**Before you use one:**
- **Measure first and after,** on the Mac if it is about pictures. Gains here are guesses unless it says "measured".
- **The picture stays as good.** A faster, worse picture isn't a saving.
- **Built, or measured and useless?** Say so in the [sorted list](./research/efficiency-500-sorted.md) and take it off this page.

**Where the numbers lead.** E-numbers are Gemini's 500 ideas: one line each in the [sorted list](./research/efficiency-500-sorted.md), the full text in [its files](https://github.com/SAAF1/Game-engine/tree/f443a121a6897de87483304a6c13e4ab59265bb6/docs/research/efficiency-500/domains) (search for the number). F-numbers are its [40 extra ideas for later milestones](https://github.com/SAAF1/Game-engine/blob/f443a121a6897de87483304a6c13e4ab59265bb6/docs/research/efficiency-500/FUTURE-M4-M6-AND-TOOLING.md), which we haven't checked against the code. This page has only the most promising. Ideas for things that don't exist yet are in the plans of those things, under "Proposed savings".

**Kinds:** *sure* means that the waste was seen in the code. *Test* means that only a measurement can tell. *Parked* means not worth it today, and says when to look again.

## Rain, haze, fog and clouds
Touches: `crates/eng-bevy/src/cinema/air.wesl`, `crates/eng-bevy/src/cinema/beams.rs`, `crates/eng-bevy/src/cinema/beams.wesl`, `crates/eng-bevy/src/cinema/box_fill.wesl`, `crates/eng-bevy/src/cinema/box_gather.wesl`, `crates/eng-bevy/src/cinema/box_reach.wesl`, `crates/eng-bevy/src/cinema/clouds.rs`, `crates/eng-bevy/src/cinema/clouds.wesl`, `crates/eng-bevy/src/cinema/fog.rs`, `crates/eng-bevy/src/cinema/fog.wesl`, `crates/eng-bevy/src/cinema/haze.rs`, `crates/eng-bevy/src/cinema/haze.wesl`, `crates/eng-bevy/src/cinema/rain.rs`, `crates/eng-bevy/src/cinema/rain.wesl`, `crates/eng-bevy/src/cinema/through_air.wesl`, `crates/eng-bevy/src/cinema/veil.wesl`, `crates/eng-env/src/`

- **Sure:** clear sky works out sunlit mist and throws it away (E006).
- **Test, maybe the largest here:** one system for haze, mist, beams and fog instead of three on top of each other (E002). Do it when beams move into the box of air ([SKY-PLAN](./specs/SKY-PLAN.md)).
- **Test:** rain's grey veil in the small picture, before enlarging (E001); beams in a quarter of the dots (E027); half of the fog boxes in each picture (E029); no fog boxes behind walls (E016); the clouds' pattern from a stored picture (E003).
- [All ideas about air](./research/efficiency-500-sorted.md#air-haze-fog-clouds-rain)

## Room light and shaded corners
Touches: `crates/eng-bevy/src/indoors/`, `crates/eng-light/src/`, `crates/eng-bevy/src/cinema/corners.wesl`, `crates/eng-bevy/src/cinema/corners_smooth.wesl`, `crates/eng-bevy/src/cinema/gleam.rs`, `crates/eng-bevy/src/cinema/gleam.wesl`

- **Sure:** finding rooms asks for memory hundreds of thousands of times (E067). Without that a door reacts sooner.
- **Test, maybe large:** store room light split by where it comes from, so it follows at once when a ship rolls (E051).
- **Test:** read a room's light with 2 looks instead of 6 (E084); corner shading at half size with sharp edges (E054); reflections on wet planks at half size (E060); guess the last bounces by formula (E063).
- **Parked:** room light worked out for one dot of nine. Built (`--saving rooms`), but it saves 0.7 ms below deck and costs 2 on deck at night ([job 109](./research/efficiency-500-sorted.md#the-speed-round-job-109)).
- **Parked:** room light in larger boxes (E052). Measured, not faster (Mac job 106). Again if a machine has much less memory for it.
- [All ideas about light](./research/efficiency-500-sorted.md#light-and-shadow)

## Lamps and shadows
Touches: `crates/eng-bevy/src/lamps.rs`, `crates/eng-bevy/src/lamps/`, `crates/eng-bevy/src/cinema/shadows.wesl`

- **Sure:** under full cloud the sun's shadows are still looked up (E076).
- **Test, maybe large:** work out the sun's shadows once per dot in the small picture and let everything reuse them (E053).
- **Test:** three sun shadow maps instead of four (E062).
- **Parked:** lamps' shadows kept until something near moves (E068). Built (`--saving lamps`), saves under 1 ms on the card ([job 109](./research/efficiency-500-sorted.md#the-speed-round-job-109)). Again when many more lamps are in sight.
- **Parked:** the sun's far shadow maps in turns (E071), or with fewer things in them (E077). Both measured, both save nothing. Again if those maps ever take over a millisecond.
- [All ideas about light](./research/efficiency-500-sorted.md#light-and-shadow)

## The sea
Touches: `crates/eng-bevy/src/water/water.wesl`, `crates/eng-bevy/src/water/view_grid.rs`, `crates/eng-bevy/src/water/view_grid.wesl`, `crates/eng-bevy/src/water/kept.rs`, `crates/eng-bevy/src/water/chop.rs`, `crates/eng-bevy/src/water/ripples.rs`, `crates/eng-bevy/src/water/mirror.rs`, `crates/eng-bevy/src/water/mirror.wesl`, `crates/eng-bevy/src/water/once.rs`, `crates/eng-bevy/src/water/rise.rs`, `crates/eng-bevy/src/water/rise.wesl`, `crates/eng-bevy/src/water/sea.rs`, `crates/eng-bevy/src/water/wake.rs`, `crates/eng-bevy/src/water/breaker.rs`, `crates/eng-bevy/src/water/shore.rs`, `crates/eng-ocean/src/chop.rs`, `crates/eng-ocean/src/spectrum.rs`

- **Measured waste:** the game waited 0.8 ms for the smallest waves. Start them a picture early (E470).
- **Sure:** sea dots ask up to four times whether the sun reaches them (E107), and measure the distance to every ship (E122). Water climbing the hulls is a new mesh for every picture (E137). The small waves ask for 1.5 MB of new memory at every step (E427).
- **Test, maybe large:** near, middle and far versions of the sea (E106). A leaner light sum for the open sea (E103). Through the spyglass, update far waves in turns (E132).
- **Test:** skip wave points nobody sees (E129). If the parked hidden sea (E267, below) is ever used, a next step: with only a gun port or a door to look through, work out only the waves seen through it. Today the water is colored only where it shows, but its shape is worked out for the whole view. Also skip ripples that haze hides (E119).
- [All ideas about the sea](./research/efficiency-500-sorted.md#the-sea). Hiding the sea behind the walls of a room is E267, under "Ships, land and walls".

## Loose water, spray and wetness
Touches: `crates/eng-bevy/src/water/beads/`, `crates/eng-bevy/src/water/film.rs`, `crates/eng-bevy/src/water/film.wesl`, `crates/eng-bevy/src/water/aboard.rs`, `crates/eng-bevy/src/water/aboard.wesl`, `crates/eng-bevy/src/water/wet.rs`, `crates/eng-bevy/src/water/wet.wesl`, `crates/eng-bevy/src/water/spray.rs`, `crates/eng-bevy/src/water/drops.wesl`, `crates/eng-bevy/src/surface/wet.rs`, `crates/eng-bevy/src/surface/soaked.rs`, `crates/eng-ocean/src/pieces.rs`, `crates/eng-ocean/src/pieces/`, `crates/eng-sim/src/loose.rs`

- **Measured waste:** working out how wet the hulls are took 1.3 ms of the processor. It copies far more than it needs (E152).
- **Sure:** loose water keeps 40 full copies of itself where about 12 would do (E160). It works on dry and still ships (E162), clears a table for a whole ship (E180), copies the whole picture twice (E185) and smooths with a costly function (E170).
- **Test:** fuse the smoothing steps (E157); stop pressing water once it is still (E155); spray by the card alone (E154); loose water beside the other physics (E405).
- [All ideas about loose water](./research/efficiency-500-sorted.md#loose-water-spray-wetness)

## Smoke, flashes and sparks
Touches: `crates/eng-bevy/src/smoke/`

- **Sure, a likely stutter:** the first shot unpacks all smoke pictures on the spot. Prepare them ahead (E205).
- **Sure:** skip smoke outside the picture before working it out (E210), and check for a wall before reading its pictures (E238). A flash is worked out on every dot, even miles away (E219).
- **Test, and a better look:** smoke's own shadow from a small map (E203). The same map then lets smoke throw shadows on sea, sails and deck, nearly free (E239).
- **Test, for big battles:** don't draw what thick smoke hides (E202); a limit on puffs on top of each other when you stand in smoke (E220); join old puffs (E221).
- [All ideas about smoke](./research/efficiency-500-sorted.md#smoke-flashes-sparks)

## Ships, land and walls
Touches: `crates/eng-bevy/src/surface/`, `crates/eng-bevy/src/models.rs`, `crates/eng-bevy/src/reuse.rs`, `crates/eng-bevy/src/walls.rs`, `crates/eng-bevy/src/marks.rs`, `crates/eng-bevy/src/draws.rs`

- **Sure, a likely stutter:** each hit searches every triangle of the ship while the game waits (E254). Fix it before things break.
- **Sure:** what can be seen from where on a ship is worked out again at each start. Store it once (E255, F33).
- **Parked, not given up: don't draw the sea when a room hides it** (first part of E267). It is built, on branch `claude/hidden-sea`, so don't build it again. It leaves the sea out only when no opening of the ship is in or near the picture. Measured before it was built, by leaving the sea out altogether below deck: the picture takes 3.2 ms less and the card 4.5 (Mac job 106). But that camera looks at the open hatch, where the sea is still drawn, so the real gain isn't known.
  **Worth it when** this test on the Mac saves 2 ms or more of a picture (compare "everything" with "with the hidden sea drawn"): `scenarios/air.scenario.ron --camera away --from 8 --quality medium --mirror --size 2560x1440 --minutes 5 --mac-test air`. Before merging, film a walk from the hold up to the deck. Also finish the tests of `eng-bevy`: 325 of 360 passed, 33 weren't reached in 25 minutes, and 2 about water at a shore fail on a cloud machine with and without this change.
- **Test:** don't draw the other things that walls hide (rest of E267). What it could give is open.
- **Test, maybe large:** a leaner version of the surface code for each kind of thing (E259).
- **Test:** weathering stored once per ship (E285); many wood colors in one material (E253); land in tiles (E284); shrouds on far ships as nets (E280).
- [All ideas about ships and land](./research/efficiency-500-sorted.md#ships-land-surfaces)

## People, as they are drawn
Touches: `crates/eng-bevy/src/character/`, `crates/eng-bevy/src/skins.rs`, `crates/eng-bevy/src/scene.rs`, `tools/characters/`

- **Sure:** far men still move about 55 bones, fingers included; 16 would do (E304). Hats nobody wears move along (E308). Names of all men are sorted into new lists for each picture (E314, E454). When rain begins, every material of every man is rebuilt (E341). Close skin works out sun and lamps three times (E309).
- **Test, maybe large:** a man's 19 parts become 5 or 6 (E322).
- **Test:** bones on several cores (E315); men farther off share 48 poses (E317); faces stop moving in detail beyond about 7 m (E330); fewer, thicker hairs as you step back (E325).
- **Parked, not given up: cheap far men** (E301 stored poses drawn in one go, E302 full bodies only for the nearest, E303 far men move in turns). Measured in the huge battle of 3,200 men (Mac job 107): men beyond 15 m frozen in one shape save the main thread 4.3 ms, but the picture comes no sooner, because the graphics card is the slower of the two (22.3 of 22.6 ms). Even leaving those men out saves only 2.4 ms.
  **Worth it again when** one of these is true in the huge battle: the graphics card needs less than about 18 ms, the main thread takes longer than the card, or a game wants many more men than 3,200. The trial is on branch `claude/far-men-test`, so the test can be run again.
- [All ideas about people](./research/efficiency-500-sorted.md#people)

## The end of the picture: sharpness, glow and pace
Touches: `crates/eng-bevy/src/cinema/mod.rs`, `crates/eng-bevy/src/cinema/finish.rs`, `crates/eng-bevy/src/cinema/finish.wesl`, `crates/eng-bevy/src/cinema/last.rs`, `crates/eng-bevy/src/cinema/join.rs`, `crates/eng-bevy/src/cinema/join.wesl`, `crates/eng-bevy/src/cinema/smooth.wesl`, `crates/eng-bevy/src/cinema/glow.wesl`, `crates/eng-bevy/src/cinema/most_dots.rs`, `crates/eng-bevy/src/view.rs`

- **Half built, the largest gain so far:** fewer dots (`--share 0.5625`, off) save about 5 ms ([job 109](./research/efficiency-500-sorted.md#the-speed-round-job-109)), but ropes go jagged. **Kept as an option, not the default** (`@saaf1`, 2026-12-30). **What is missing before asking again:** redraw thin ropes sharply at full size (E378). With E377 (thin things keep their history longer) and E360 (mark ropes, water and smoke).
- **Test:** Apple's own enlarging instead of ours (E355); glow in the small picture (E366); smaller numbers in the shaders (E359).
- **Test, for a steady pace:** a steady beat with the screen (E477). Later, once the average is near 60: change sharpness without a hitch (E352), foresee heavy moments (E364), keep the pace as the machine warms up (E372), detail that falls by itself (E290).
- **Parked:** joining the last steps into one (E365, E368). Tried three times, not faster. Again only on another graphics card or after a large change to those steps.
- [All ideas about the end of the picture](./research/efficiency-500-sorted.md#the-end-of-the-picture-sharpness-glow-pace)

## Movement and physics
Touches: `crates/eng-physics/src/`, `crates/eng-sim/src/`, `crates/eng-ocean/src/buoyancy.rs`, `crates/eng-ocean/src/hull.rs`, `crates/eng-ocean/src/gerstner.rs`, `crates/eng-ocean/src/many.rs`

- **Sure:** every walking man builds a new shape at every step (E402). What a man touches is asked and copied again and again (E407). Resting men sort their surroundings at every step (E421). The bridge to the physics checks for special floors we don't have (E416: a change to our copy of `oxijolt`, so ask first).
- **Sure:** whether a place is inside a ship is tested against every triangle (E442). Saving builds a tiny text for each byte (E414).
- **Test, maybe large:** men walk on several cores, always with the same result (E406). Same question about `oxijolt`.
- **Test:** each slice of a hull sums up all waves again (E404); things lying on a moving deck may rest (E408); large hulls ignore ripples (E437).
- Replays must stay the same ([ADR-010](./decisions/ADR-010-keep-multiplayer-possible.md)). Some of these change recorded runs once.
- [All ideas about physics](./research/efficiency-500-sorted.md#physics)

## Sound
Touches: `crates/eng-audio/src/`

- **Sure, before crowds make sounds:** footsteps compare each man with every other. For 3,200 men that is millions (E458).
- **Sure, a known cause of clicks:** the sound thread asks for memory (E493).
- **Sure, small:** the limiter sums 192 numbers for every sample where two are enough (E481); sounds too quiet to hear still check for walls (E466).
- Ideas for rooms that echo and very many sounds are in the [plan for sound](./specs/SPEC-M3-any-game.md#proposed-savings).
- [All ideas about sound](./research/efficiency-500-sorted.md#the-engine-underneath-loading-sound)

## The engine underneath, loading and tools
Touches: `Cargo.toml`, `crates/eng-bevy/src/ahead.rs`, `crates/eng-bevy/src/play.rs`, `crates/eng-bevy/src/studio.rs`, `crates/eng-bevy/src/lib.rs`, `crates/eng-assets/src/`, `tools/cooker/`

- **Built, not timed:** the compiler's strongest settings, `cargo xtask package --dist` (E455). Time it on the Mac against the ordinary build.
- **Sure:** waves and wetness go to the card by a slow road that copies them (E452). Things that never move are moved for each picture (E475).
- **Test, maybe large, when the main thread is the limit:** physics on its own core also while someone plays, which adds one step of delay (E451); preparing the picture on 8 cores in a better order (E456); writing the card's orders on several cores (E471).
- **When models are prepared:** sort and pack triangles there (E265, E266, F32); better small versions of pictures (E268); prepare only what changed (F39).
- **For our own tools:** keep one warm program for many test pictures (F35); warn when a shader does something known to be slow (F40).
- [All ideas about the engine underneath](./research/efficiency-500-sorted.md#the-engine-underneath-loading-sound)
