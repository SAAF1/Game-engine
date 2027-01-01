# Saving while playing: a save that nobody notices

- **Status:** Drafted by `@gemini`, mended after a hard review (2027-01-01). **P1 to P3 approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). P4 (loose water) needs a review of its own first, P5 waits for the rules. Nothing is built.
- **Rests on (`main`):** `eng-physics/src/save.rs` and `exact.rs`, `eng-sim/src/sim/save.rs`.
- **Keeps to:** [Saving during a big battle](../LATER.md#saving-during-a-big-battle-and-with-water-aboard), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md). `vendor/oxijolt` stays as it is.
- **Labels:** (m) measured, (g) guess.

## Where the time goes
Trial in the cloud, 3,200 people and 1,000 things of eight boxes, 11 MB of text, 155 ms in all. Physics takes 118 of them:

| Part | ms (m) |
|---|---|
| Turning Jolt's bytes into letters (`hex()` in `exact.rs`, one `format!` per byte) | **54** |
| Writing text (RON) | 42 |
| Checks | 12 |
| Really copying | about 8 |

So only the copy has to happen while the game waits. The bigger scene in LATER.md (0.32 s, 16.4 MB) should go the same way (g).

## Rules
1. **Copy between two steps, write in another thread.** `World::snapshot()` and `Runner::snapshot()` give plain owned data. `into_text()` does the rest elsewhere.
2. **The same text to the byte.** Old saves load, and a run picked up from one goes on bit for bit. `Runner` is still taken apart field by field, so a new field can't be forgotten.
3. **One save at a time.** A second one is answered `Busy`. Nothing queues up, nothing waits.
4. **Real time may not leak in.** Whether a save is refused depends on the disk. So `Busy` and results go to the caller only: never into orders, rules, `Frame` or a recording.
5. **A failed save is told.** `poll()` gives each save's result once, `finish()` waits for it, and a thread that died is an error. Written to a file beside it, `sync_all`, then renamed: the old save stays whole.

## Steps
| Step | Pen | Files | Done when |
|---|---|---|---|
| **P1. Physics copies, then writes** | eng-physics | `save.rs`, `exact.rs`, `world.rs`, `lib.rs` | The copy keeps Jolt's **raw bytes**, for the world and each person; `hex()` moves to `into_text` and uses a table. `Reader`'s checks stay (2 ms). **The old `save` stays as test code for this pull request:** both texts are equal to the byte at 10 steps of every scenario that can be saved. Expect under 25 ms for the copy (g). Over 50: stop and report |
| **P2. The same for the whole game** | eng-sim | `sim/save.rs`, `lib.rs` | Same test. The copy can go to another thread, and the game steps on meanwhile |
| **P3. The thread** | one `mod` line in `lib.rs`, put in by the lead | New `src/saving.rs` with its own `Asked { Taken, Busy }` | Saved at step 300 while the game goes on to 600; picked up from the file it reaches the same step 600. `SaveWorker` is given the writing function: the test holds it with a channel, asks again, gets `Busy`, lets go. One writer that fails and one that panics are both told. Memory is measured |
| **P4. Loose water. Waits** | eng-ocean, then eng-sim (2) | `pieces.rs`; `loose.rs`, `flying.rs`, `sim/save.rs` | After Breaking h. `Tank`, `Holder` and `Flying` are taken apart field by field as `Runner` is: each field is saved or has its reason. Numbers as hex. Saved at 10 steps and 180 steps on each: same fingerprint every step, and the second save equal to the byte. Save version 3; 1 and 2 still load. A piece takes about 354 bytes (m), so 40,000 take 14 MB |
| **P5. In the window. Waits** | none | | For `Ruled` ([rules](./GAME-RULES.md)), which must save the game's own memory in the same moment. Today nothing in `eng-bevy` asks for a save |

**3 pull requests now.** P3 may be drafted early against a made-up copy.

## Four games
Siege: saved every five minutes in the thick of it. Modern town: quick save without a hitch. Hero on foot: saved at the dungeon door. Flying game: a checkpoint in the landing.

## Not now
Binary or packed saves; saves that hold only what changed.
