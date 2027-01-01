# Hits on people: what strikes a person is a fact

- **Status:** Drafted by `@gemini`, mended after a hard review (2027-01-01). **Approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). Nothing is built.
- **Rests on:** [People](./PEOPLE.md) A1 to A6, [Living bodies](./LIVING-BODIES.md) M2 to M4, [Breaking](./BREAKING.md) d, [Explosions](./EXPLOSIONS.md) X3. So it comes late.
- **Keeps to:** [Bodies that are really hurt](../LATER.md#bodies-that-are-really-hurt), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md).
- **Not in it:** blood, wounds, organs, health. **What a hit costs is the game's business.**
- **Labels:** (m) measured in a trial, (w) worked out, (g) guess.

## The idea
Today a ball flies through people, and nothing knows where somebody was hit. Now every ball, beam, club and blast that strikes a person leaves one **fact**. And each arm and leg has a **strength** that a game may set: a weak leg limps, a weak hand lets go.

## Who owns what
- **People A2** finds which part was hit, and owns push, sway, step and fall. We start from its code and never write a second search.
- **Jolt, Living bodies M2 and Explosions X3** push people themselves. For those we only write down the fact. **Only for balls do we hand A2 the push.** Otherwise a beam would push twice.
- **Going limp** is ordered by A3 or M2, never by strength.

## Rules
1. **The fact `PersonHit`:** `person`; `part: Option<BodyPart>` (one of A2's 14; empty for a blast); `place`, `direction`, `push` in N s, `energy` in J; what kind; `with: Option<Name>` (the ball, beam or club); `by: Option<Name>` (who did it). A contact takes the nearest of A2's parts; a limp person's real part is known. In fixed order. New `Frame` fields are `#[serde(default)]`.
2. **Balls.** Before physics, the ball's path for this step is cut at the first solid thing (Breaking d's walk, otherwise `cast_ray`). People on it are met in order, as seen from each moving person, with the ball's radius added. `Struck::strike` with `assets/materials/flesh.material.ron`, built in with `include_str!`, gives the outcome, as for any wood or stone.
   - Push = mass × (speed before - after). Energy = `Outcome.taken`.
   - If it goes through, it flies on from where it came out. If it sticks or bounces, it takes the person's speed and drops.
   - `Flight` remembers, saved, whom it has struck, so nobody is hit twice.
   - People's places are gathered only while a ball flies.
3. **Strength:** four numbers from 0 to 1, for both arms and both legs. Changed only by the order `SetLimbStrength`, healing too. Saved, and kept while away.
4. **Legs.** The speed physics gets is scaled by 0.35 + 0.65 × the weaker leg (g), and each leg's step is as long as 0.2 + 0.8 × its own strength (g): at 0.4 against 1 that is 0.52. The recorded order keeps its speed. With a leg at 0 he can't stand: he falls as A2 or A3 says, **stays awake**, and M4 answers "too weak". On a ladder or rail he stays while his hands bear him.
5. **Hands.** Each bears its strength × the 400 N of People A5. A grip with two hands holds while both are above 0 and their sum bears the pull; otherwise both let go.

## Steps: 9 pull requests
Files without a folder are in `crates/eng-sim/src/`. `people/` there comes with People A1 and A2.

| Step | After | Pen | Files | Done when |
|---|---|---|---|---|
| **H0. Flesh, and the numbers** | - | none | `assets/materials/flesh.material.ron`, `words.ron`, a page of expected numbers | 1,050 kg/m³, crushes at 2 MPa, 24 cm deep (g). Ball of 0.5 kg at 80 m/s sticks, 40 N s; at 200 m/s it leaves at 105, 47 N s; 5.4 kg at 400 m/s leaves at 310, 485 N s (m) |
| **H1. The fact** | A2 | a line in `lib.rs` | `people/hits.rs` | A level shot at 1.65 m hits the head, 1.15 the torso, 0.70 a thigh, 0.35 a shin |
| **H2. Balls** | H0, H1, Breaking d | eng-sim | `sim.rs`, `people/hits.rs`, `lib.rs`, `sim/save.rs` | H0's first two rows within 5%, and the man sways or falls by A2's table. Somebody behind a wall isn't hit; two in a row both are, the second more slowly. Nobody is struck twice, also over a save |
| **H3a. Physics reports hits on people** | - | eng-physics | `contacts.rs`, `character.rs`, `world.rs`, `save.rs`, `lib.rs`, `fake.rs` | Today a contact with a person is dropped. A **list of its own**, so `contacts()` stays as it is: `CharacterId`, body, its part, place, direction, push, speed. New hits only, and only where the thing itself moves over 1 m/s (g). Saved worlds from before still load |
| **H3b. Beams, clubs, blasts** | H1, H3a, M2, X3 | eng-sim | `sim.rs`, `people/hits.rs` | The push is within 5% of the beam's **own** change of momentum with gravity taken off, also for a glancing hit. M2's club: its own number. 1 kg TNT on the ground, 0.6 m²: 35.6 N s at 5 m (w). Each is told once and pushes once |
| **H4. Strength** | - | eng-sim | `people/strength.rs`, `sim.rs`, `sim/save.rs`, `lib.rs`, `load.rs` | Set, refused outside 0 to 1, saved, kept while away |
| **H5a. Limping** | H4, A1, A2, M4 | both | `eng-physics/src/stride.rs`, `people/` | Right leg at 0.4: 0.61 ± 0.02 of the speed, and the shorter step 0.5 ± 0.05 of the longer (g). Leg at 0: down, awake, can't get up |
| **H5b. Hands** | H4, A5, A6 | eng-sim | A5's and A6's files | An arm at 0.2 (80 N) drops 10 kg and keeps 5. Both at 0.4 (320 N) hold 30 kg; at 0.3 (240 N) they don't. Small things use A6's way of dropping |
| **H6. Proof, and a field for minds** | all, M3 | none | tests, M3's view | A mind sees the weak limb. A fight saved in the middle runs on bit for bit |

**May start early:** H0. H3a and H4 need only their pen. Another agent writes the numbers first. Times are reported, never asserted: nobody hit should cost nothing.

## Four games
Siege: a splinter takes a gunner's arm to 0.05 and the rammer falls. Modern town: a roof beam comes down on a passer-by, and the game knows on which shoulder. Hero on foot: a club on the knee, and he limps home. Flying game: a pilot with a weak arm pulls less on the stick.

## Not now
Anything one sees of a wound; armour and clothes that soften a hit; pieces that fly from a blast.

## When to stop
A2's parts and the drawn man differ by over 10 cm: mend A2 first. Two tries without the same bits after a save: park.
