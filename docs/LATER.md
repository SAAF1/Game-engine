# Wishes for later

What `@saaf1` wants one day and nobody builds now, and [weak spots](#known-weak-spots-build-nothing-new-on-these) that nothing new should rely on. Work done today must not make a wish impossible, or needlessly hard. **If your work touches one, keep to its "Keep to this" part. Don't build the wish.** If you can't keep to it, ask `@saaf1` first.

**How nobody forgets:** `cargo xtask check` reads this file. It prints each wish whose files your branch changes. It fails when a file named here has moved, when the README of a crate or tool named here doesn't link to this page, or when the spec of Milestone 4 or later doesn't.

**A new wish:** add a section. `Touches:` lists files or folders that exist, `Will touch:` the ones that don't yet. A wish that is built, or dropped by `@saaf1`, leaves this page.

## Rules that keep likely later games possible
Touches: `crates/eng-sim/src/lib.rs`, `crates/eng-sim/src/joints.rs`, `crates/eng-sim/src/players.rs`, `crates/eng-sim/src/sim.rs`, `crates/eng-env/src/climate.rs`, `crates/eng-audio/src/foley.rs`, `crates/eng-bevy/src/character/moves.rs`, `assets/materials/`
Will touch: `crates/eng-rules/`, `crates/eng-mind/`, `crates/eng-ai/`, `docs/specs/SPEC-M4`, `docs/specs/SPEC-M5`, `docs/specs/SPEC-M6`

**Likely later** (`@saaf1`, 2026-12-31): people and game masters played by AI models, a world that changes while one plays, several players or views that each see something else, a world that remembers who did what, far battles that go on as numbers. **None of it is planned or gets built now.** These rules only keep it from being shut out. New code follows them. Old code changes only when someone works there anyway.

1. **One word says what a thing is made of.** A thing names its material once, such as `oak`. Breaking, sound, grip and fire look that word up. No system starts a list of its own, except for exceptions. The words are the files in [`assets/materials`](../assets/materials/) and the kinds in its [`words.ron`](../assets/materials/words.ron). `cargo xtask check` refuses any other. What lies *on* a thing is a list of [coats](./specs/COATS.md), never one field for a coat or fixed fields such as `wet` and `burnt`.
2. **There is room for an answer from outside.** What a model, a server or another computer says is an input like a key press. It carries the step in which it counts, a fixed order among those of that step, for whom it is, its kind and the value finally chosen. It is recorded, and a replay never asks again. So whatever takes inputs takes **one struct** that can grow, as `Rules::step` in [Game rules](./specs/GAME-RULES.md) does.
3. **A report can say who or what did it,** as an optional lasting `Name`: what broke, who was hit, what was dropped. Leave it empty if nobody knows. New reports and orders name things by `Name` or `Whom`, never by text alone.
4. **A body's pose is a mix:** a short list of movements, each with its share. Never "the clip he is in", and never exactly two.
5. **Weather, sea and light can change while one plays.** The answer follows from the seed, the place, the time **and a list of changes,** each with its step, what it turns into and how long that takes. The list is recorded and saved, so the same list gives the same answer, as [ADR-010](./decisions/ADR-010-keep-multiplayer-possible.md) asks. Ask for the wind or the sea anew in every step. Never keep an answer from the start.
6. **A new kind of thing can come, change, go and be saved while one plays.** If it can't, it is refused aloud, with its name. Never only at the start and never in silence.

**And minds never get the whole simulation,** only what that person could notice. Otherwise nobody can be fooled. More: [people who decide](#sailors-who-decide-for-themselves).

## Known weak spots: build nothing new on these
Touches: `crates/eng-sim/src/lib.rs`, `crates/eng-sim/src/loose.rs`, `crates/eng-sim/src/sim/save.rs`, `crates/eng-bevy/src/scene.rs`, `crates/eng-bevy/src/models.rs`, `crates/eng-bevy/src/character/aside.rs`, `crates/eng-bevy/src/lamps.rs`, `crates/eng-bevy/src/water/`, `crates/eng-bevy/src/smoke/`, `crates/eng-bevy/src/cinema/`, `crates/eng-audio/src/foley.rs`, `sandboxes/land/scene/land.surfaces.ron`

They work today, and we know that they will change. Don't rebuild them early. Only don't let anything new depend on them. The same note stands in the code at each place. Whoever mends one takes it off this list and out of the code.

| Weak spot | Why it will change | Do this instead | Changes with |
|---|---|---|---|
| **One main view.** Water, smoke, screen effects, and how finely models and people are drawn expect a single `SceneCamera`. With two, some stop and some follow only the first | Split screen, or two people who see different things | Give new effects their view as an input and keep what they remember for each view. No new `.single()` on a camera | The new water, Milestone 4 |
| **Everyday names in reports.** `Impact::object`, `Lost`, `Splash::what`, and people in `Frame::characters` | A text can go to another thing once its own is gone, so the blame lands on the wrong one | `Name`, from `Frame::names` or the register. `Whom::Named` in orders | [Rules, step 1](./specs/GAME-RULES.md) adds the names to impacts and people. The rest when someone works there |
| **Sea, lamps, light and weather are read once, at the start.** No order changes them | A game master makes a storm, somebody blows out a lamp | Don't copy `Scenario::sea`, `lamps` or `light` at the start and count on it. Ask when you need it | Sea and weather: Milestone 4. Lamps: no plan yet |
| **Water inside a hull can't be saved** (`Loose`) | A sinking ship has to be in a save | Say so aloud. Tests around it replay from the start. Keep all that is new about it in one place | The new water, Milestone 4. [More](#saving-during-a-big-battle-and-with-water-aboard) |
| **Sails push with a wind written in the scenario** (`Push::sails`, `Sails::wind`), not with the weather | It stands in for the real wind | Ask the one wind of [Wind](./specs/WIND-AND-CLOTH.md) A1. No new scene with `sails` in it | Wind A1 and A2, in the next round |
| **Sound has a list of its own of what things are made of** (`*.surfaces.ron`, `Foley::made_of`) | Two lists drift apart: a thing breaks as oak and sounds as stone | Don't start another list. As soon as things carry a material, take it from the thing (rule 1 above) | [Models of pieces](./specs/MODELS.md) bring the material. Then sound asks for it, in `Hearing::material` alone, no step yet |

## Sailors who decide for themselves
Touches: `crates/eng-physics/src/lib.rs`, `crates/eng-physics/src/character.rs`, `crates/eng-sim/src/lib.rs`, `crates/eng-sim/src/players.rs`, `crates/eng-input/src/`
Will touch: `docs/specs/SPEC-M5`, `crates/eng-mind/`, `crates/eng-ai/`, `crates/eng-crew/`

**The wish** (2026-12-27): instead of a script for each case, a person knows what is around them, picks what to do next and does it with general movements. A sailor loading a gun can put that down, look round, see a sword, walk over, bend, pick it up, choose a target and act. They know this from the code, never from pictures. A small AI model that only chooses could be the mind. `@saaf1` expects such models to get far better, so it must be easy to swap.

**Keep to this:**
- **A mind picks *what*, ordinary code does *how*** and refuses what can't be done. So the mind can be a few rules at first and any model later.
- **A mind is a plug.** What the person notices and a short list of possible actions go in, one choice comes out. The choice enters by the same door as a player's input, with its step, and is recorded. A replay uses the record and never asks again ([ADR-010](./decisions/ADR-010-keep-multiplayer-possible.md)).
- **Things say what can be done with them:** the action, where to stand, where the hands go, how heavy, who has it now. Today only ladders do (`LadderDesc`). Any new thing that people use says it as data, not as code for that one thing.
- **Nothing waits for a mind.** Without an answer in time a person goes on with what they were doing. Simple rules can always take over.
- **Nothing assumes that input comes from keys or from one player.** Today `CharacterInput` doesn't, but it knows only walk, jump, stoop and climb.
- **Reports of big happenings** (breaches, explosions, fallen masts, dropped items, orders) wake a mind, and can say who did it: [rule 3](#rules-that-keep-likely-later-games-possible).
- **Give each mind only what it perceives, never the whole world** — keep a local perception view separate from full simulation truth so bluffing, disguises and imperfect orders stay possible.
- **Keep smooth knobs on animation, audio and camera** (hesitation/confidence, mood weights) instead of hardcoding binary `if in_combat` switches, and attach visual/audio overrides **per-camera/listener** (not a global single-player singleton), so calibrated probabilities and subjective perception lenses stay possible.

**Settle with:** Milestone 5, first on one cannon. Models to try: [`gemini-decision-2` (fast/cheap batched cloud API) & local `Jev-Style-0.8B`](./RESOURCES.md#jev-and-its-open-copies-models-that-only-choose) (see also [Semantic Physics brainstorms](./CONSIDER-LATER.md#5-semantic-physics--decision-model-brainstorms-move-37) and [AI-native engine brainstorms](./AI-NATIVE-ENGINE-BRAINSTORMS.md)). Procedural reaching/gripping from object targets: [Karada Pose](./RESOURCES.md#karada-pose-cc0-biomechanical-pose-solver-and-1972-poses). Far crews stay a few numbers: [three depths](./SPEED-IDEAS.md).

## People mixed from a library of parts
Touches: `tools/characters/`, `crates/eng-bevy/src/character/`, `crates/eng-sim/src/lib.rs`
Will touch: `crates/eng-bevy/src/animation/`, `docs/specs/SPEC-M5`

**The wish** (2026-12-27): a huge library to mix people from, and AI for the last 5%: smoothing, fitting, a little that is their own.
- **Looks:** shapes of skull, jaw, cheekbones and face, hair, beards. Men, women and androgynous people. Any build, up to a bodybuilder. Elbows, feet, and hands above all.
- **Moving:** walks, crouching, rolling, grips, and picking things up, heavy or light, from any side.
- **Sliders on top:** clumsy, stiff, "hands 10% closer to the side".
- **Alive:** eyes that go where the attention goes. Skin on a skeleton that gives way when a hand holds something heavy.

**Keep to this:**
- **One set of joint names for everybody.** Today 60, with every finger, both eyes and a place in each hand for a tool. Movements belong to the joints, never to one man's size.
- **Blend, don't glue.** All faces share one surface, and so do all bodies. No seams, and every blend can move and speak.
- **Parts are text, in files of their own:** head, body, hair, clothes and way of moving, which a person names. Today it is one recipe a man, and `body.py` knows only men. Split it when the second person is made.
- **A movement takes numbers:** where to, how heavy, how stiff, how clumsy, how far the arms hang from the body. Hands and feet are put in place last, on what they touch. Today `Moves` plays one stored clip over and over.
- **Eyes can be sent to any point.** Today `Gaze` has idle glances and a fixed angle.
- **Room for shapes that follow the load,** such as a tense arm, beside the face's shapes.

**Settle with:** the second person, and [G5 Animation](./specs/SPEC-M3-any-game.md#jobs). Runtime pose solver, joint limits, grips and 1,972 size-independent CC0 poses to try first: [Karada Pose](./RESOURCES.md#karada-pose-cc0-biomechanical-pose-solver-and-1972-poses).

## Bodies that are really hurt
Touches: `crates/eng-physics/src/lib.rs`, `crates/eng-sim/src/lib.rs`, `crates/eng-sim/src/sim.rs`
Will touch: `docs/specs/SPEC-M5`

**The wish** (2026-12-27): when someone is hit, and only then, work out what it does: blood, adrenaline, muscle, organs.

**Keep to this:**
- **A hit on a person is a plain fact:** which part of the body, where, which way, how hard, from what. The simulation gives it out like its other events. What it means is worked out elsewhere, so it can start as "falls down" and grow.
- **What it does shows up as numbers that movement and minds already read,** such as strength in the left arm, not as a special animation for each wound.

**Settle with:** Milestone 5. Today balls pass through people. Persistent wound/wetness surface state reference: [`bevy_carnage` (`wetmap`/`WoundSite`)](./RESOURCES.md#plane-cut-fracture-persistent-damage-maps--csg-m5--latermd).

## Things that break the way they were hit
Touches: `crates/eng-physics/src/lib.rs`, `crates/eng-physics/src/contacts.rs`, `crates/eng-sim/src/lib.rs`, `crates/eng-bevy/src/marks.rs`, `tools/cooker/`
Will touch: `crates/eng-destruction/`, `docs/specs/SPEC-M5`

**The wish** (2026-12-27): no choice of three ready-made ways to break. A hatchet or sword that chops at a rail, a box, a person or a kraken leaves a cut where it struck, as deep as that blow could go. The right splinter flies off, and the wood looks broken there. The second blow goes deeper. A ball goes through thin planks, slows down, throws splinters inside and may stay stuck in a thick beam. Flesh parts, bleeds and gives way. Any action can change what is around it.

**Keep to this:**
- **One rule for every blow.** An axe, a ball, a falling mast and a claw all give the same facts: where, which way, how much energy, how sharp and how wide. Never `hit_by_axe`. Today `Contact` has the place, the direction and the push, not the edge.
- **One rule for every thing that is hit.** What it is made of says how it answers: how tough, which way the grain runs, whether it splits, shatters, dents, tears or bleeds. Today no body says what it is made of. A new material is a text file, not code.
- **Damage stays and adds up.** It is kept in the thing's own space, saved, and the same in every replay. Pictures are drawn from it, never the other way round.
- **Real parts, really joined.** Models keep planks, frames and spars apart and know the grain and what holds what, so that what is left hanging falls. Don't melt them into one surface, except for drawing far away.
- **Surfaces have an inside:** pale fresh wood under grey old wood, flesh under skin.
- **Work only where something is hit,** and only as finely as anyone can see. Dents and cuts first, pieces that come loose next, a few big ones as real bodies, splinters by formula. Untouched things cost nothing.
- **What the damage does follows from it:** a hole below the waterline lets water in, a chopped mast falls, a hurt arm is weak.

**Settle with:** the breaking part of Milestone 5. The smallest trial first: one plank, one axe, ten blows. The design: [Breaking](./specs/BREAKING.md). Background: [encyclopedia, chapter 7](./AAA_ENGINE_ENCYCLOPEDIA.md#7-destruction-fracture-cloth-ropes--soft-bodies). Outside cutting/slicing references: [`bevy_carnage` + `csgrs`](./RESOURCES.md#plane-cut-fracture-persistent-damage-maps--csg-m5--latermd).

## Walls and openings that the simulation knows
Touches: `crates/eng-sim/src/lib.rs`, `crates/eng-physics/src/lib.rs`, `crates/eng-bevy/src/indoors/mod.rs`, `crates/eng-bevy/src/walls.rs`, `crates/eng-light/src/rooms.rs`, `crates/eng-light/src/lit.rs`

**The wish** (2026-12-29): flooding, fire, sound and people who decide for themselves will need to know where walls are and what is open.

**Keep to this** (agreed with `@saaf1`):
- **No simulation code reads the rooms in `eng-bevy/src/indoors/mod.rs`.** They come from a task in the background that is timed by the real clock, so a replay would differ ([ADR-010](./decisions/ADR-010-keep-multiplayer-possible.md)). Nothing does it today.
- **Once walls can break, the simulation owns the record:** the walls, and a list of openings with place, direction, size and height, changed in fixed steps. An opening comes from the hit itself and not from searching a grid: a coarse one can miss a hole of 15 cm.
- **Each system works out its own rooms from that record.** Those of `eng-light` are made for light and stay so. No shared crate for rooms now. We look at it when the first simulation system needs one.

**Known limits** (2026-12-29, for whoever makes the first hole):
- `walls.rs` keeps one `Hull` for each model file and never clears its `places`. Someone behind a new hole could stay hidden, on whichever ship of that model was hit. Clearing them isn't enough: a hole in one ship must not count for the others.
- `Solver::solve` needs the same triangles in the same order. `Home::parts` is built from the scene at the start, and only sails and other cloth join later. A hole that adds triangles needs everything done again.
- Nobody asks for that by himself: `Home::changed` compares where parts are, not their shape. Whoever cuts a hole has to clear `Home::known`. A part of its own that goes away, like a door, is noticed today and needs no full redo.
- After any change of a wall, `Rooms::find` asks again only near it what is solid, but works out `widths` and `flood` for the whole grid. That runs in the background, so time it before changing it.
- Room numbers can change whenever rooms are found again. Don't save them. Smoke, flashes and lamps ask anew for every picture.

## Water and smoke again, with a much better model
Touches: `crates/eng-bevy/src/water/`, `crates/eng-bevy/src/smoke/`

**The wish** (2026-12-28): `@saaf1` lowered the bar for now. Not "you cannot tell it from a photo", but 80 to 90% of the look for 10% of the cost, and no more two or three days on one effect. Water and smoke stay as they are, apart from what is broken or too slow. When a clearly smarter model is out, it looks at both again.

**Keep to this:** plain inputs and one form of each, so that the drawing can be swapped without touching what uses it.

**Known weak spots to start from:** white clumps and a dry strip beside the hatch in the water aboard, painted foam, too many glints in calm light; smoke lit from the front by a low sun looks like cotton, and it leaves no shadow or reflection on sea and ship.

**Two small things to try first,** from a look at [Intertidal](https://github.com/jeantimex/intertidal) (2026-12-29, not tried yet, and no code of theirs is needed). Darker hollows in all foam, the way breaking crests have them (`heap` in `water.wesl`), against foam that looks painted. A cap on how bright the sun's sparkle gets on the open sea, as the water aboard has. The four tweaks of pull request 144 aren't worth doing: lace, streaks and tilted foam are there already, and surface tension can't be seen.
**First blueprint to read when revisiting water:** [three-waterworks](./RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint) (MIT / Apache-2.0 — spectral `Bluewater` + CPU probe, moving wake window, foam history, spray, underwater split waterline, and coastal breaking waves; tier down for M1 Pro) and the full critique of our current water complaints, suspected root causes, and M1 Pro budget in [water-revisit-and-three-waterworks.md](./references/water-revisit-and-three-waterworks.md). For front-lit cotton-looking smoke, see [6-way smoke lightmaps (`Unity-URP-SmokeLighting`)](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5).

**Dynamic visual scaling (`@saaf1`'s idea, 2026-12-30 — make Medium feel "whole hog"):** design every expensive visual pass with a continuous `0.0–1.0` quality/fade knob instead of a hard on/off switch, split into two layers:
1. *Condition-driven (smooth, zero popping):* spend GPU budget where the player can actually see it — e.g. crisp planar ship reflections and fine ripples in calm seas (when spray/rain/foam are cheap), then smoothly fade planar reflections out as wind/chop scrambles them and redirect those 3–4 ms into storm spray, foam, and swells; run underwater shafts/refraction only near/below the waterline.
2. *Load-driven (absorbs spikes like a ship breaking apart):* track smoothed GPU frame time (15–30 frame window + hysteresis) and gracefully dial continuous knobs first — dynamic resolution scaling (100% → 85–90%, saves 20–30% GPU), reflection scale, spray/splinter spawn rate, and distant crew/shadow update rates (fade over 0.5–1 s, never 1-frame pops). **Guardrails:** never touch physics/simulation (keeps replays/multiplayer deterministic per [ADR-010](./decisions/ADR-010-keep-multiplayer-possible.md)), and keep a `--fixed-quality` flag for benchmarks and `cargo xtask compare`.
- **Huge battle (3,200 men), `@saaf1`'s idea:** not everything about the men has to be worked out at the moment of drawing. First have the test write down per step how long people, hulls, loose water and Jolt take and how many people are awake. Only if people lead: work out those far away or below deck less often, carried along with their deck in between, or spread them over several cores. Runs must stay repeatable. Drawing the far ones more cheaply is [measured and parked](./SAVINGS.md#people-as-they-are-drawn) (native Bevy 0.20 GPU VAT option: [`bevy_open_vat`](./RESOURCES.md#gpu-crowd-rendering-active-ragdolls--motion-matching-m5--speed-ideas)). Cheaper steps for them: E402, E406, E411 and E415 in the [sorted list](./research/efficiency-500-sorted.md#physics).

## Clouds that slowly change shape
Touches: `crates/eng-bevy/src/cinema/`, [SKY-PLAN](./specs/SKY-PLAN.md) step 4

**The wish** (2026-12-29): clouds blow with the wind today, and so do their shadows, but they keep their shape. Real ones change, slowly. `@saaf1`'s idea: because it is so slow, work out only a small part of them in each picture, and the next part in the next.

**Keep to this:** nothing else needs to know how the clouds are made. Everything asks for the light and the shade of the sky (`Daylight`, `cloud_light`). The computed clouds of step 4 looked worse than the photos in a blind test, so they must win one first. Ways to spread the work: E050, E049 and E043 in the [sorted list](./research/efficiency-500-sorted.md#air-haze-fog-clouds-rain); Bevy 0.20.1 baseline to benchmark: [`bevy-volumetric-clouds`](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5).

## Walls, light, smoke and fog
Touches: `crates/eng-bevy/src/indoors/`, `crates/eng-bevy/src/smoke/`, `crates/eng-bevy/src/lamps.rs`, `crates/eng-bevy/src/cinema/fog.rs`, `crates/eng-light/src/`

**Known limits** (2026-12-29): every dot of smoke and fog is asked which room it is in, not what is in the way. So:
- A flash in a room doesn't shine out through its door.
- Smoke that wind would blow through a hull fades there instead of flowing around it or piling up.
- Smoke in front of an open hatch doesn't drift in, and smoke of a room is only seen in that room.
- Smoke in a room gets the room's light, but no beam of sun through a window draws a bright stripe in it.
- The hollow between the test ship's outer and inner planks isn't closed at the edge of the deck. Nobody can see into it, but the crack test names it at every start.
- Only the walls of the enclosure nearest to the camera hold smoke. With several ships side by side the others leak.
- Where two boxes meet at a wall, a lit room behind it can show as a line as thin as a hair. So can the outermost edge of a model at its bow.
- The light and dust around a lamp that throws no shadows go through walls.
- Shadows of a lamp have edges that are a bit too sharp close to the flame: a real one is as wide as the flame.
- The crack test finds holes that light gets out through. It doesn't find walls one can see through from inside, because they only have an outside: a slit at the bow of the test ship was one (closed 2026-12-29). Checking models for that belongs with the model checks in the cooker, before things break.

## Saving during a big battle, and with water aboard
Touches: `crates/eng-sim/src/sim/save.rs`, `crates/eng-sim/src/loose.rs`, `crates/eng-physics/src/exact.rs`, `crates/eng-physics/src/world.rs`

**Known limits** (2026-12-30):
- **A big save is seen as a stop.** With 3,200 people and 1,000 things of 8 parts it takes 0.32 s (0.23 of it in physics) and 16.4 MB, and loading takes 0.55 s. The simulation stands still meanwhile and has only 0.1 s in hand.
- **Loose water can't be saved,** and nearly every ship has some. Whatever holds it is refused by name.

**Keep to this:** a save is made between two steps and holds all that the scenario doesn't say. `save()` names every field of `Runner`, so nobody forgets a new one.

**Later:** copy the state in the simulation's thread and write the text in another. Measure first how long copying the state of physics takes. Loose water is work of its own.

## Things that a player steers: cars, ships, planes
Found on 2026-12-30: [a race works on foot, not with cars](./research/game-rules-review/README.md). Orders know a course to follow and one force, nothing that pushes or turns a thing the way a wheel, a rudder or a wing does, and nothing grips sideways. The keys are ready: a mapping can name axes such as "steer" and "gas".

- One order that says how hard something is pushed and turned, whoever gives it: a player, a rule or a mind.
- Whoever sits at the wheel doesn't walk meanwhile.
- [Machines](./specs/MACHINES.md) cover slow carts. Fast wheels need rays instead of round bodies.

Touches: `crates/eng-sim/src/sim.rs`, `crates/eng-sim/src/players.rs`, `crates/eng-input/src/`

## Sounds that last
Engines, sails, water, rolling wheels, things that slide or creak are silent. [Sound and controls](./specs/SOUND-AND-CONTROLS.md) leaves room for them. Missing are a sample without an end, a pitch that changes, and somebody who says where the sound is now: about 250 lines by a guess.

Touches: `crates/eng-audio/src/player.rs`, `crates/eng-audio/src/foley.rs`

## Small faults the review of pull request 157 found
Touches: `crates/eng-bevy/src/cinema/join.rs`, `crates/eng-bevy/src/cinema/roofs.rs`, `crates/eng-bevy/src/reuse.rs`, `crates/eng-bevy/src/water/beads/engine.rs`, `crates/eng-light/src/bvh.rs`, `crates/eng-light/src/rooms.rs`

None shows in a scene we have. Mend one when you work there anyway.
- **`join.rs`:** with a `DrawnShare` below 1, a camera in a second window gets the size of the first, and one that draws into a picture stays at 16×16. A `SceneCamera` that is only switched off leaves the second camera on.
- **`roofs.rs`:** what comes after the 64th roof never becomes one, even when others are gone.
- **`reuse.rs`:** the second order of each mesh's triangles stays in memory after the mesh is gone.
- **`bvh.rs`, `rooms.rs`:** a stack of 64 and room numbers up to 65,535 have no check. Far more than any model needs today.
- **Two cameras with a mirror in the sea** share pipelines made for the first. Different samples per pixel would fail.
- **Wet wood while a camera is off** (`water/beads/engine.rs`, `show`): the wet marks stay where the ship was when the camera went off, so another camera would see her slide out of them. After a longer pause all wood is dry at once.
