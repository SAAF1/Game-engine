# Build plan: a faster simulation for big battles

- **Status:** Steps 1 to 4 approved by `@saaf1`, 2026-12-30. Step 5 is reading only and step 6 waits: both need their own yes. **Step 1 is built,** the others aren't.
- **Built for:** agents without a Mac and without `@saaf1`'s eye. A machine alone can judge steps 1 to 4, and step 5 needs a second agent too.

## In short
- **It is the water, not the people.** In a calm part of the four-ship storm battle, 3,190 of the 3,200 rest, and physics with all people takes a tenth of a step. Loose water and waves take four fifths.
- **31 ms was a bad reading.** It comes from job 109, whose notes call it unreliable: other programs were using the Mac. Its five lines did the same simulation work, yet read 16 to 47. The quieter job 107 says 16 to 17.5 ms a picture. With 1.35 steps to a picture, that is **about 13 ms a step** (worked out, not measured).
- **It doesn't set the picture rate today.** It has its own thread, and drawing takes longer: 21 to 22 ms. This plan makes room for breaking and fewer stutters, not 60 FPS alone.
- **The next danger is a crowd that wakes.** With all 3,200 awake, a step takes three times as long.

## Where a step goes
Measured on the cloud server, 4 cores, release build, seconds 20 to 25 of the battle. The Mac takes about 0.6 of these times (worked out).

| Part | ms a step |
|---|---|
| Loose water, four ships side by side | 13.8 |
| Sea pushing on the hulls, side by side | 3.9 |
| Physics: people 1.2, looking around 0.6, Jolt 0.3 | 2.2 |
| Who falls into the sea or stands in water | 1.8 |
| Facings and the list for the picture | 0.7 |
| **Whole step** | **22.5** |

What is behind it:
- **One ship holds 12,800 of the 17,300 pieces of water.** The other threads wait for hers.
- **Pressing the water is cheap** (0.8 ms for all ships). Going over its 72,000 cells many times is not.
- **2,600 questions to the sea a step,** about 8 µs each: 20 of some 41 ms of work over all cores. Hull columns ask three times each.
- **Awake people:** 12.5 µs each. All 3,200 awake: 65 ms a step, as at the start of the battle.

The server drifts by up to 20%, so let runs take turns.

## Rules
- **Same results** means: every position, speed and piece of water has the same bits after 1,500 steps, with 1, 2, 4 and 8 threads.
- Two tries for each step, then leave it out and write down why.
- One pull request for each step. Another agent reviews.
- My trials below compared the places of all people and ships after 10 to 25 seconds, not each piece of water. Step 1 adds that.

## The steps

### 1. A stopwatch and four fixed scenes
- **Build:** `cargo xtask sim --parts`. It prints ms for each part of a step, how many are awake, pieces of water, questions to the sea, and one fingerprint that includes the water. `crates/eng-bevy/src/bench/bigger.rs`, which makes the battle, moves out of Bevy.
- **Scenes:** the battle, everyone awake, four flooded ships (16,900 pieces each), and one without any sea: 1,000 people walking on land beside a wall that falls.
- **Gain:** none, but all other steps need it. Results stay the same.
- **A machine judges:** two runs give the same fingerprint, and the parts add up to the step within 5%.
- **Built.** The command plays each scene for 1,500 steps, once with the stopwatch and once without, and fails if the two ends differ or the parts miss the step by over 5%. It takes about two minutes. The scenes are in [`parts.rs`](../../xtask/src/sim/parts.rs), and `cargo xtask sim <scenario> --parts` takes any other.

**Before steps 2 to 4,** mean of the last 300 of 1,500 steps, in ms. Measured on a Mac on 2026-12-31 while other work ran on it too, so measure the version before once more beside any new one:

| Part | Battle | Everyone awake | Flooded | On land |
|---|---|---|---|---|
| Loose water | 5.98 | 6.60 | 10.66 | 0 |
| Sea pushing on the hulls | 1.67 | 1.70 | 1.70 | 0 |
| Physics: people moving | 0.51 | 35.71 | 0 | 3.37 |
| Physics: people looking around | 0.24 | 0.97 | 0.01 | 0.31 |
| Physics: Jolt | 0.18 | 5.74 | 0.03 | 1.42 |
| Who falls into the sea or stands in water | 0.97 | 2.08 | 0.05 | 0 |
| Facings and the list for the picture | 0.29 | 0.89 | 0 | 0.20 |
| **Whole step** | **9.9** | **53.7** | **12.5** | **5.3** |
| Whole step in a second run | 10.0 | 53.0 | 12.7 | 5.3 |
| Awake | 6 of 3,200 | 3,200 | nobody aboard | 1,000 |
| Pieces of water | 17,227 | 18,169 | 78,367 | 0 |
| Questions to the sea | 2,596 | 2,709 | 2,469 | 0 |

- The flooded ships begin with 16,900 pieces each. The storm adds to that: the fullest has 25,700 at the end.
- Later runs on the same busy Mac read 10.1 to 11.8 for the battle, 53.2 to 56.9 awake, 12.3 to 12.9 flooded and 5.4 to 6.0 on land. Fingerprints, pieces and questions were the same each time. So a gain under a fifth needs several runs that take turns.
- Everyone awake walks at 5 cm a second, so they stay about where they are.
- Compare fingerprints only on the same machine.
- There is no switch for the number of threads yet. Steps 3 and 4 need one, to be judged with 1, 2, 4 and 8.

### 2. Small savings with the same results
- **Build:**
  - Sort the triangles of a ship's inside by place (E442). **Measured:** 0.87 → 0.05 ms.
  - Don't ask the sea for hull columns that are above the highest wave (at most 53 of 544).
  - Skip the water work of a tank without pieces, but not its openings (E162).
- **Gain:** about 1 ms here. Only the first is measured.
- **Risk:** low.
- **A machine judges:** same fingerprint. A test asks 100,000 random places both ways.
- **Stop:** drop any part that saves less than 0.1 ms.

### 3. Do things at the same time that don't need each other
- **Build:** one fixed group of helper threads instead of new ones twice a step (E468). While the water moves, others do facings, the list for the picture, who falls in, and what the sea does to the hulls in the *next* step. Use that only if ship and time still match exactly, else work it out again.
- **Gain, measured on 4 cores with step 2's first part:** 22.6 → 20.9 ms, same results. More on the Mac, which has more cores (guess).
- **Risk:** medium. Never more threads than cores: in my trial, too many made flooded ships slower, 18.5 → 23 ms. Leave two cores for drawing.
- **A machine judges:** the fingerprint for each number of threads, saving and loading in the middle, and orders that move a ship between two steps. All four scenes at least as fast as before.
- **Needs the Mac later:** how many helpers are best there, and whether drawing gets slower.
- **Stop:** if a scene stays slower after two tries.

### 4. Several cores for the fullest ship
- **Build:** split the work inside one ship's water: clearing and collecting cells, each piece's new speed, and her questions to the sea. Add up forces in the old order. Only from about 2,000 pieces, and only when helpers are free. Then join passes over the same cells.
- **Gain, measured:** 22.6 → 20.4 alone, **18.7 with step 3,** same results. My trial split only part of the work. All of it: 14 to 15 (guess).
- **Risk:** medium. Spreading pieces over cells depends on their order, so it stays on one core.
- **A machine judges:** the fingerprint, `Tank::check` at every step, and no water lost or made.
- **Stop:** when the battle's step is under 14 ms on this server (about 8 on the Mac, a guess), or a try gains less than 1 ms.

### 5. A crowd that wakes
Helps the mast, because a hit wakes people.
- **Build:** people on different ships walk on different cores. Those of one ship keep their order. Anyone who touches something shared between ships goes last, alone and in order.
- **Gain:** 65 → about 30 ms with everyone awake, nothing in the calm battle (guess).
- **Risk:** high. Our copy of `oxijolt` lets only one thread change the physics world. Changing that falls under [ADR-012](../decisions/ADR-012-carry-a-patched-oxijolt.md), and needs unsafe code.
- **First, only reading:** can Jolt do this safely at all? If not, stop there and report. One reason against it is known: all people share one piece of working memory (`temp_allocator` in `vendor/oxijolt/src/world.rs`) that two threads may not use at once. **Building it needs `@saaf1`'s yes,** as it would be a fourth change to `vendor/oxijolt`. The mast doesn't wait for it.
- **A machine judges:** the fingerprint with everyone awake, balls flying and crates pushed, 20 times over, and a tool that finds threads touching the same memory.
- **An independent agent judges:** the unsafe code, line by line, before merging.
- **Stop:** at the first difference in results that nobody can explain.

### 6. Only after a yes: ask the sea once for each hull column
- **Build:** the column's top uses the slope at its bottom, as the hull slices already do.
- **Gain, measured:** a fifth fewer wave sums. Little on the clock, but it frees cores for drawing.
- **Results:** they change once. After 15 seconds the ships were at most 1 cm from where they were. New recordings replay exactly as before.
- **A machine judges:** all hull tests, and ships within 5 cm after 15 seconds.
- **Needs `@saaf1`:** the yes below.

### When the Mac is back
Nothing in steps 1, 2, 4 and 5 waits for it. Run the four scenes before and after, on the charger with nothing else running. **Aim:** at most 8 ms a step, and 99 of 100 steps under 16.7. If it falls short, try water at half pace on far ships (E176). That can look rough, so it needs `@saaf1`'s eyes.

## Looked at and left out

| Idea | Why not |
|---|---|
| Stronger compiler settings (E455) | Tried: no faster, same results |
| Keep each man's shape instead of building it (E402) | Measured: 0.15 of the 15 ms it was blamed for |
| Skip looking for the ground when feet are barely in it | Tried: wrong in 41 of 63,749 cases, so results change |
| Jolt on several cores (E423) | Jolt takes 0.3 ms of a calm step |
| Loose water one step late (E405) | Changes results. Step 3 doesn't |
| Far people simulated less often | They already rest |

## Question for `@saaf1`
**May battles recorded before step 6 play out very slightly differently, once?** New recordings would still replay exactly. My advice: yes, if the Mac shows that drawing needs the cores. Nothing else waits for it.
