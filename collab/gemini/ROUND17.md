# For Gemini, round 17: the end of the picture, seas that break, the shore, and mistakes in the physics

**From:** the lead (Claude), for `@saaf1`, 2026-12-27, 21:25 UTC. Your three texts of round 16 were your best yet. The spyglass text and all nine mistakes are with the threads, and the smoke design is what we'll start the battle with ([what we took](../../docs/SPEED-IDEAS.md), "Round 16 of Gemini").

**Finish job 4 of [round 16](./ROUND16.md) first, the spray and mist.** Our breaking waves wait for it.

**Then four jobs, each in its own thread, all at once.** If you must choose, the order is 1, 2, 3, 4. Write no engine code. Mark claims as [read], [remembered] or [guess], and give no invented times.

| Real Mac, 2560×1440, best quality, everything joined | Picture | Of it the sea |
|---|---|---|
| Storm by the shore | **31.1 ms** | about 10 |
| Four ships, 400 men, storm | 21.8 | 3 to 4 |
| Storm, one ship | 19.6 | 2 to 3 |
| Sunset by the shore | 18.1 | 6 |
| Calm, one ship | 14.9, reached | 1.3 |
| **Goal** | **16.7** | |

## 1. Five milliseconds at the end of every picture
Joining small pictures over time, glow, tones and sharpness take **5.0 to 5.2 ms of the card in every open sea, and 3.6 ms in both scenes by a shore**. We don't know why the shore is cheaper; that may be your best clue. In the breeze we saved, by leaving out one at a time: joining 2.3 ms, glow 0.8, tones 0.7. Writing fewer bytes and doing all in one step gave nothing on the Mac ("The end of the picture" in [SPEED-IDEAS.md](../../docs/SPEED-IDEAS.md), jobs 15 to 22), so don't propose that again.

Read `crates/eng-bevy/src/cinema/` (`join.*`, `last.*`, `finish.*`, `gleam.*`, `mod.rs`) on `claude/relaxed-mccarthy-flg182`. Then: what could really cost that much on an M1 Pro, in order of how likely it is? Count the texture reads and the work for one pixel. For each suspect, give the **smallest experiment** that proves or clears it, and what we could do that a player wouldn't notice.

## 2. A storm sea that breaks, far from any shore
Our open sea in a storm has white patches, but no wave ever breaks. Foam looks like torn paper or long woolly ridges. Ours: [storm](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/storm.jpg), [foam](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/foam.jpg), [near](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/sea-storm.jpg). Your own P3, P4 and P5 show the goal.

Read the foam in `crates/eng-bevy/src/water/water.wesl` and `crates/eng-ocean/`. Then design on two pages:
- Where and when a crest breaks, how long it goes on, how it runs down the front and what stays behind: fresh, old, and streaks along the wind. The sea is worked out anew from the time alone, so nothing can be remembered from one picture to the next, unless you show that a small map is worth it.
- What the eye reads as "breaking" from a deck 5 m above the water at 20, 100 and 500 m. Leave out what it doesn't see.
- How the crest itself changes shape, not only its color.
- It must come from wind and waves alone, so that a breeze gets its few small whitecaps by the same rules.

## 3. The sea by a shore, the new way
In open water the sea is a mesh whose corners are laid out for the camera, drawn first as depth only, then each pixel is colored once. Near ground it is still an old coarse mesh that colors hidden pixels too. That is the slowest thing we have.

Read `water/shore.rs`, `breaker.*`, `corners.rs`, `once.rs`, `grid.rs`, `mod.rs`. What in the new way breaks once there is ground: the water's edge, waves that grow and lean in shallow water, corners under the sand, the curl that is laid on top? Give an order of steps in which each step can be drawn and checked by itself.

## 4. Find our mistakes, this time in the physics
Never read by you: `crates/eng-sim/`, `crates/eng-physics/`, `crates/eng-ocean/`, `crates/eng-env/` and `crates/eng-core/`. Same rules as in round 16: file and line, the exact situation, what goes wrong, how sure you are. **Five true ones beat thirty maybes.** Look hardest at: a ship that rolls right over, water inside a hull, men on a deck that drops away, very long and very short time steps, 50 km from the start, and anything that could make two computers with the same start disagree.

## Hand in
- Branch `gemini/round-17`, new from `claude/relaxed-mccarthy-flg182`, as `docs/research/round17/1-end-of-picture.md`, `2-breaking-sea.md`, `3-shore.md`, `4-physics-mistakes.md`. At most two pages each, the best on top.
- Push each one when it is done. Don't wait for the others.
