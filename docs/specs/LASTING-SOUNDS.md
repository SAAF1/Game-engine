# Sounds that last: rolling, sliding, and whatever goes on

- **Status:** Drafted by `@gemini`, mended after a hard review (2027-01-01). **Approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). Nothing is built.
- **Rests on (`main`):** `eng-audio` (`Mixer`, `Player`, `Foley`, `Hearing`, `Bank`).
- **Keeps to:** [Sounds that last](../LATER.md#sounds-that-last), and judged from the written sound file as in [Sound and controls](./SOUND-AND-CONTROLS.md) 5a.
- **Labels:** (g) guess.

## The idea
Today `eng-audio` knows bangs and weather. What goes on is silent: a wheel, a crate being dragged, water along a hull, an engine. Now a sound can go on, and its **place, pitch and loudness** follow plain numbers each step.

## Rules
1. **A loop never clicks.** It is read round and round with today's Catmull-Rom, its neighbours wrapped. It starts at zero and reaches its level within one step. Each step pitch, loudness and place slide to their new values. It ends within 5 ms.
2. **Anyone may ask for one:** `Lasting { key, sound, position, level, pitch, bodies }`, through `Now::lasting`. The key is one ordered enum, `LastingKey { Named(Name, u32), Body(BodyId, u8) }`: the first for callers, the second for `Foley`. The same key twice in one step is refused. Gone from the list means it ends. Pitch from 0.25 to 2; what isn't a number is refused.
3. **At most 16 at once** (g), in a place of their own, so they never take a bang's. The loudest at the ear win, ties by key, and one must be 3 dB louder to push another out (g). They are ranked without walls first; **only the loudest 32 are asked about walls.** A loop's weight is its loudness alone.
4. **Loops are made from text,** in a new `Bank::loops` (empty by default): `LoopRecipe { seconds, tones: [(hz, level)], noise: [(low_hz, high_hz, level)] }`. Each tone is rounded to whole turns per loop. Noise blends over 0.25 s with equal power. Both end at 10 kHz, so a raised pitch doesn't fold back. An event can't name a loop.
5. **By itself `Foley` makes only `slide` and `roll`.** Slip is the speed between both bodies at the contact, along the surface, worked out from their motion, because `Contact::speed` is 0 for lasting contacts. Over 0.2 m/s is `slide`. Less, while its centre moves over 0.2 m/s **against the other body's motion at that same place**, is `roll` (g). Against the world, every crate at rest on a moving ship would roll; against the motion at the contact, one on a rocking ship. It lasts 9 steps after the last contact. `Bank::rubs: [(between, slide, roll)]` picks the loop through `Foley::material`, so there is no new list of what things are made of.
6. **Only for the ear.** Never saved, never read by the simulation. These sounds have no travel delay.

## Steps: 5 pull requests, none needs the pen
| Step | Files in `eng-audio/src/` | Done when |
|---|---|---|
| **S1. A voice that goes on** | `mixer.rs` | A 0.5 s loop of 440 Hz played for 2 s equals the same tone made as one 3 s sample within 1e-4 everywhere, at speeds 1 and 1.3. Ends within 10 ms |
| **S2. Loops from text** | `bank.rs`, `synth.rs`, `banks/plain.sounds.ron` | With noise of 20 to 200 Hz the step from last to first value is no larger than the largest inside. With 100 to 10,000 Hz the middle 50 ms of the blend is within 1 dB of the whole. Loops: `slide`, `roll` and a test hum |
| **S3. Following, and 16 at most** | `lib.rs`, `player.rs` | A call of its own before `Player::step`, whose arguments stay. Passing from 10 m left to 10 m right shifts the sound by 6 dB or more; a wall dulls it. Of 24, exactly the right 16 |
| **S4. Sliding and rolling** | `foley.rs`, `tests/lasting.rs` | A crate dragged at 3 m/s slides and a wheel rolls; both fall silent at rest. **A crate at rest on a deck that sails at 5 m/s and rocks makes no sound.** The same run gives the same file to the bit |
| **S5. Anyone may ask** | `hearing.rs` | `Now` gains `lasting: &[Lasting]` (`Now::of` gives none). `Hearing::step` joins them with `Foley`'s. Existing tests unchanged |

**May start early:** S1 and S2, side by side. [Explosions](./EXPLOSIONS.md) X6 touches the same crate: not at the same time as S3. Another agent writes the numbers first. Times are reported, never asserted.

## Four games
Siege: gun carriages roll and a tower is dragged. Modern town: a hum follows each car. Hero on foot: a crate scrapes over stone. Flying game: the wind's pitch follows the speed, asked for by the game.

## Not now
Loops for hulls, ropes, fire and engines: each comes with the plan that knows its numbers. Recorded loops. Pitch that changes as one passes, echo, sound under water.

## When to stop
S1's comparison fails twice: park it, and build nothing on it.
