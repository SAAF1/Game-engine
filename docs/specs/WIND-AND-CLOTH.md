# Wind, cloth and rigging: build plan

- **Status:** Part A approved by `@saaf1`, 2026-12-30. Part B waits for their eye. Built so far: A3 and the sums of A4b, in [`eng-cloth`](../../crates/eng-cloth/README.md), and A4, in [`eng-bevy`](../../crates/eng-bevy/README.md#nets).

**Part A** has right answers a test can judge. **Part B** is looks. A comes first and is useful without B. Neither needs the Mac or the owner.

## The idea

A cloth is two things:

- **For the simulation, a few numbers:** size, weight, ties, how far let out (0 to 1), pole angle, holes, and a list of what is on it, such as water or soot, each with its amount. No moving cloth is stored, so replays stay exact and saves small.
- **For the eye, a net of points** that hangs, fills and flaps. The simulation never reads it. People walk through cloth.

Flag, tent, kite and sail differ only in their numbers.

## Rules

1. **One wind.** Pushes, cloth, rain, smoke and clouds all ask `eng-env`; today rain, smoke and clouds have their own. A scenario names its weather. If it doesn't, old scenes end exactly as before.
2. **Air pushes everything** by its size seen from the wind. What counts is the air **as the thing feels it**, its own motion included: a glider in still air gets lift, a parachute brakes. Wind alone never drives a thing it only pushes on faster than the wind. Resting things, sorted by the wind that could move them, cost one comparison a step.
3. **A cloth's push** comes from a small table (wind angle in, force out) and reaches its carrier through the ties, once.
4. **The net is coarse** (19 x 15 for a sail); the fine model rides on it. The important few are solved live, 8 rounds a step. The rest mix six stored shapes made by the same solver: hanging, half full, full, blown back, gathered, shaking.
5. **A rope is a list entry:** two ends, thickness, strength. It is nearly free while both ends are on one body. If a break puts them on two bodies, it becomes a real joint. For the simulation a cut rope only stops pulling. It writes the one fact of [rule 10](./BREAKING.md#10-when-something-lets-go) and that it parted, nothing about how its ends move. What one sees of it is [A4b](#a4b-thin-things-that-hang-lie-and-whip-after-a4). What follows comes from physics and from [rule 5.3 of Breaking](./BREAKING.md#5-what-falls). The table is what one should see, not a list of kinds in the code:

| Job | When cut |
|---|---|
| Ties a corner | Corner flies free, push drops |
| Holds a pole up | Load moves to the other lines |
| Turns a pole | Pole swings with the wind |
| Carries something | It falls |

6. **Giving way.** Ties share the load; an overloaded one lets go and its neighbours take over. A ball hole changes almost nothing, but a gust can rip it along the threads to the next seam. Many rips make rags, which push little. Fire comes with [its own plan](./FIRE.md). Weakest first: cloth, ties, lines, pole.

Turned down: Jolt's soft bodies (cloth state in every save); formula-only waving (can't hang from one corner).

## Limits and costs

12 solved cloths on screen. 16 holes and 3 open rips per cloth. 1 tie lets go per cloth per step. 6 ropes become joints per break; weaker ones snap. Simulation limits count work, never time or camera.

| What | Milliseconds | How known |
|---|---|---|
| One wind question | 0.0004 to 0.0008 | measured |
| One solved sail | 0.15 a step | measured: cloud, one core, outside the engine |
| 12 solved sails | 1.8 a step, spare core | worked out |
| 20 mixed sails | under 0.1 | guess |
| Graphics card | 0.1 to 0.3 | guess |

The card is already the limit: four ships in a storm ran at 49 FPS on the Mac. So B must remove at least what it adds, by dropping the painted folds (12 of a sail's 18 to 20 noise reads per dot). Write "not measured on the Mac" and keep an off switch.

# Part A: right answers

**Judging.** Before any code, a second agent writes the expected numbers in a separate file, without seeing the builder's work. The builder may not edit it. Never widen the gap to pass. Every step also needs the same replay twice, the same end after a save halfway, and old scenes ending the same.

### A1. One wind that pushes (needs nothing)
- **Ask anew in every step** what the wind is here and now. Nothing keeps a wind from the start, because weather will change while one plays ([rule 5 there](../LATER.md#rules-that-keep-likely-later-games-possible)). `Push::sails` with its fixed wind stays for old scenes only.
- **Done when:** a crate slides, and a cart tips, at the wind worked out by hand (within 5%). A light ball never passes wind speed. 10,000 resting crates cost the same as 10, within noise. Rain, smoke and clouds ask the same wind, and a scene without weather gives the same pictures as before.
- **Clip:** a yard as the wind rises.

### A2. Cloth that pushes (needs nothing)
- **If [`eng-aero`](./FOILS-AND-AERO.md) F1 is in `main` by then,** use its table reader, with a file of its own, `flat-plate.foil.ron` (`finite: true`). Otherwise F1 takes over this step's table later.
A sail on a sledge, a flag, an awning. Fixed ties.
- **Done when:** force is within 5% of the table at all angles; ties add up to the push; the sledge's top speed matches the sum; no wind and standing still, no push; in still air a falling awning reaches the speed worked out by hand. The table starts from published flat-plate numbers (1.17 face on). I found no measured one for square sails.
- **Clip:** the sledge, with force arrows.

### A3. The net (needs nothing)
The solver alone, in a Bevy-free crate. A sheet held on two sides under even pressure must be an arc of a circle; under its own weight, a hanging-chain curve. My throwaway test gives:

| 19 points across | Arc depth error | Hanging depth error |
|---|---|---|
| 4 rounds | 21% | 4.5% |
| 8 rounds | 7% | 1.6% |
| 16 rounds | 2% | 0.5% |

- **Done when:** within 10% at 8 rounds and 3% at 16; stretch under 6%; no point inside a pole; a flag's beat x length / wind speed is between 0.1 and 1 (Taneda's range). Mine is probably too fast.
- **Clip:** strip against exact curve.

### A4. The net drawn (after A3)
Picture, shadow and motion use the net, now and one picture ago. Off for ships until B.
- **Done when:** a frozen net gives the same picture and shadow as an ordinary model of that shape; motion is right within half a dot; other pictures do not change.
- **Clip:** net, model, difference.

### A4b. Thin things that hang, lie and whip (after A4)
The same net, one point wide, for any rope, cable, chain, vine or torn strip. It draws the thin part of [rule 10 of Breaking](./BREAKING.md#10-when-something-lets-go) and has no rule of its own about breaking. Picture only: old scenes end the same to the bit.
- **Slack, it lies on what is below it,** a rocking floor too. **Torn, it leaves both ends,** which whip, wave and come to rest.
- **Done when:** hanging, it follows the book's curve within 3% of its length. A freed end is given the speed of rule 10 once, as a plain number, so this doesn't wait for c2. Then the net takes 8 small steps of one round, not one step of 8 (tried with hemp: worst stretch 37% instead of 162%; 20 ropes 0.07 ms in the cloud over flat ground). The cloth of A3 keeps its 8 rounds. Never more energy than it was given plus what its fall brings, never stretched by more than half, and slower than 5 cm/s within 12 s. Nothing sinks in by more than its own thickness. At rest it costs nothing. A rope, a steel cable and a chain differ only in text.

### A5. Sails that drive a ship (after A1, A2)
The stand-in rudder stays. Old scenes keep their fixed push.
- **Done when:** steady speed is within 5% of a separate sum of drive against drag; lean is within 10% of push x height against the hull's righting; head to wind she goes backwards; she gains nothing upwind when pointing closer than about 65 degrees (real ones managed 67 to 79).
- **Expect:** at most 11,000 to 14,000 N in a 10 m/s wind (worked out), so about 3 m/s (guess), not today's 3.5 to 4. Don't tune it away. Real ships with 64 to 104 guns made about 3.6 to 4.1 m/s close to the wind, 5 with it from the side and 4 straight before it, in 8 to 10 m/s ([collected by Gemini](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/2-footage-and-facts.md)). Ours carries less sail.
- **Clip:** five courses from above, with speeds.

### A6. Ropes and ties (needs joints)
A kite, a tent, a hanging lamp, then the ship's lines from the rig builder.
- **Done when:** the kite's line angle and pull match lift, drag and weight within 5%; a tent's lines add up to its push; cutting one moves its load as worked out by hand; no rope stretches over 1%.
- **Clip:** the kite, then a tent losing its lines.

### A7. Cut, shot, ripped (needs Breaking part a)
- **Done when:** ties go in the order of their loads; a hole changes the push by its area only; no rip crosses a seam; a hundred random cuts keep every limit and never get stuck.
- **Clip:** a tent and a flag, shot and cut.
- **Burning isn't built here.** It comes with [fire](./FIRE.md), step A7.

### A8. The rig comes down (needs A5 to A7, Breaking part f)
- **How:** by rule 5.3 of Breaking, with no sum of its own for masts. First on land: a pole with a banner and guy ropes.
- **Done when:** a mast breaks at the wind where push x height passes its own strength plus its windward lines (within 5%), and holds just below. With half its lines cut it breaks at the lower wind worked out by hand. The ship loses exactly those sails' push.
- **Clip:** one mast shot away under sail.

If joints or Breaking are not ready, stop after A5.

# Part B: looks

**Two tries, then park.** A try is one build plus one blind verdict. After the second miss, keep the better one switched off, note what is wrong, and move on. Ships keep today's sails; nothing in A is lost.

**Throwaway test first:** one sail and one flag, filmed stiff, mixed and solved, with and without painted folds, at 10, 40 and 150 m. If the judge can't tell mixed from solved at 40 m, solve 4 cloths, not 12.

### What must be true

A machine checks:
1. In steady wind a full sail's belly moves less than 5% of its depth.
2. A wind change throws a sail over in 0.3 to 0.6 seconds (mine: 0.37).
3. Below 1 m/s, cloth hangs.
4. No pole or rope shows through cloth.
5. No jump between solved and mixed.

A judge looks for:

6. Folds start at corners and ties and run along the pull.
7. Edges curve between ties.
8. Loose edges tremble; the middle does not.
9. With sun behind, cloth glows; seams and ropes behind it show darker.
10. No shine, no repeating blotches; weave only up close.
11. Slack ropes sag, tight ones are straight, and none look like metal rods.
12. A flag's waves grow from pole to free end.

### What to judge against

Real footage, from Wikimedia Commons:

- **Ships:** `LARGE SAILING SHIPS AT SEA, 4K • ISOT PURJELAIVAT MERELLÄ.webm`, `Sail 1980.ogv`
- **Sails up close:** `MainRoyal.jpg`, `Fortop2.jpg`, `Full mast.jpg`, `Thor Heyerdahl Bergen der Segel2 0206.jpg`
- **Flags:** `Zastave na vitru 382.ogv`, `Standard of the President flying.ogv`

I know these by name only; the downloads were refused, so nobody has checked what they show. **Before part B:** fetch and look at each, note the rights, and add a tent and an awning. With fewer than one ship film, two sail photos and one flag film, don't start B. Don't judge against `brig-lookdev` or `canvas.jpg` in the repo: an image AI made them.

**The judge** is a fresh agent that has not seen the code. It gets our clip and the real one at like size and light, answers yes or no per line, and names the worst fault. **Pass:** 1 to 5 hold, at least 6 of lines 6 to 12 are yes, and it prefers new to old in 5 of 6 shuffled pairs.

### B1. Flag, awning, tent on land (after A4)
**Done when** it passes. **Clip:** light air, wind, gale.

### B2. Ship sails (after B1 passes)
Real folds replace painted ones. **Done when** it passes at 10, 40 and 150 m with fewer noise reads than today. **Clip:** old and new, same evening light.

## When to stop

- A step misses after two honest repairs: park it, write down the numbers, take the next one that doesn't need it.
- A fix needs cloth state in the simulation: stop, the idea is wrong.
- Solved cloth costs over 2.5 ms: halve the count.

## What waits

Wind shelter, crews hauling, real rudders, cloth touching people or water, cloaks.

## Sources

Read as search summaries only: Macklin 2019 (cloth), Taneda 1968 (flags), Wikipedia "Square (sailing)" (angles), Hoerner and Viterna (plates).
