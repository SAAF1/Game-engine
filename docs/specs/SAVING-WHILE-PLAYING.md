# Saving while playing: a save that nobody notices

- **Status:** First draft by `@gemini` (2027-01-01). Not approved. Nothing is built.
- **Rests on (`origin/main`):** `crates/eng-physics/src/save.rs:542` (`World::save`, `Saved::of`, `World::load`), `crates/eng-sim/src/sim/save.rs:80` (`Runner::save`, `Runner::resume`, exhaustive `Runner` destructuring), `crates/eng-sim/src/loose.rs` (`Loose`), `crates/eng-sim/src/flying.rs` (`Flying`), `crates/eng-ocean/src/pieces.rs` (`Tank`, `Tank::check`).
- **Keeps to:** [Saving during a big battle](../LATER.md#saving-during-a-big-battle-and-with-water-aboard), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 & 3.
- **Hard boundary:** **Zero changes to `vendor/oxijolt`.**
- **Not in this plan:** Binary save formats, compression, cloud sync, or changing the save file text schema (see *What waits*).

## The idea
A big battle save (3,200 people + 1,000 8-part things) pauses the simulation for **0.32 s** (0.23 s in `eng-physics`, 16.4 MB of RON text), while the simulation only has ~0.1 s of headroom, and any ship with loose water (`Tank`) is refused outright. This plan splits saving into two clean phases — **fast owned snapshot between two steps** on the sim thread, and **RON formatting + checksum + atomic file write on a background thread** — producing the exact same save text bit-for-bit. Saving loose water aboard ships is a separate, parkable step at the end.

## Rules
1. **Snapshot on sim thread, format & write on worker thread.**
   - `World::snapshot(&self) -> Result<PhysicsSnapshot, PhysicsError>` (`Send + 'static`) captures `Saved::of(self)?` with zero RON formatting and zero `oxijolt` changes.
   - `Runner::snapshot(&self) -> Result<SimSnapshot, SimError>` (`Send + 'static`) captures owned `Saved<'static>` + `PhysicsSnapshot` between two steps, preserving `sim/save.rs`'s **compile-time exhaustive destructuring of `Runner`** so no new field can ever be forgotten.
   - `SimSnapshot::into_text(self)` runs RON pretty-printing, `check_numbers`, and `checksum` off the sim thread.
2. **Byte-for-byte identical format.** `Runner::save(&self)` becomes `self.snapshot()?.into_text()`. Existing saves load unchanged, and `Runner::resume` from a background-written save matches an uninterrupted run **bit-for-bit**.
3. **One in-flight save at a time (bounded memory, atomic disk write).**
   - `SaveWorker` owns one background `std::thread` and holds at most **1** pending `SimSnapshot` (bounding extra RAM to one snapshot). A second save request while busy returns `Err(SimError::Busy)` — never queues unboundedly and never blocks the sim.
   - Disk writes go to `<path>.tmp` and `std::fs::rename` into `<path>` so a crash or power loss never leaves a half-written save.
4. **Measure snapshot vs. text cost first.** Before optimizing anything, P1 measures `World::snapshot()` (physics state copy) vs. `PhysicsSnapshot::into_text()` (RON formatting + checksum) on the 3,200-person scene and reports both numbers in the PR description.
5. **Loose water (`Tank` + `Flying`) as its own parkable step (P4).**
   - Saves every active `Tank`'s pieces `(id, place, speed, amount, air)`, `next_id`, and any changed cell `Kind`s (diff against initial hull grid so dry cells cost 0 bytes), plus `Flying` droplets in `flying.rs`.
   - Removes the `has loose water, which can't be saved yet` error at `sim/save.rs:131`.
   - Must match `Tank::check` and uninterrupted simulation bit-for-bit after `Runner::resume`. If P4 hits format size or determinism snags after two tries, park P4 without blocking P1–P3.

## Come, go, break, and save in the middle
- **Come / go / break:** `Runner::snapshot` runs strictly between two steps (after `traffic.between_steps()?` passes), so all mid-step adds, removals, breaks, and `put_away`/`bring_back` queues are already settled in the snapshot and unaffected by what happens on the next step while the worker writes.
- **Quit while saving:** dropping `SaveWorker` joins the worker thread cleanly so an in-flight save finishes writing instead of truncating.
- **Save mid-battle / mid-flood:** background save at step 300 while the sim keeps running to step 600 must resume at step 300 and reach the exact same step-600 fingerprint bit-for-bit.

## Four other games
- **Siege:** Autosaving every 5 minutes during a 3,200-man assault never freezes the battle.
- **Modern town:** Quick-saving in a dense city happens smoothly between frames without hitching.
- **Hero on foot:** Entering a dungeon triggers a background autosave with zero stutter.
- **Flying game:** Checkpoints mid-flight write to disk without a 320 ms stall that ruins a landing.

## Steps (5 pull requests; P1 & P3 have clean boundaries, P4 is independently parkable)
Shared files needing the pen: `crates/eng-physics/src/save.rs` (`eng-physics`), `crates/eng-sim/src/{sim/save.rs, lib.rs}`.

| Step | Pen? | Files | Lines (g) | Done when |
|---|---|---|---|---|
| **P1. Split `World::snapshot` & `PhysicsSnapshot::into_text`** | Pen (`eng-physics`) | `crates/eng-physics/src/{save.rs, lib.rs}` | ~150 | `World::save()` == `World::snapshot()?.into_text()` byte-for-byte on all existing physics save tests; PR reports measured `snapshot()` vs `into_text()` ms on the 3,200-person / 1,000-thing scene (never asserted in tests) |
| **P2. Split `Runner::snapshot` & `SimSnapshot::into_text`** *(after P1)* | Pen (`eng-sim`) | `crates/eng-sim/src/{sim/save.rs, lib.rs}` | ~180 | Exhaustive `Runner` destructuring preserved; `Runner::save()` == `Runner::snapshot()?.into_text()` byte-for-byte; `SimSnapshot: Send + 'static`; sim continues stepping after `snapshot()` with zero shared mutable state |
| **P3. `SaveWorker` background thread + atomic write** *(after P2)* | Spare (`eng-sim`) | New `crates/eng-sim/src/sim/save_bg.rs`, `tests/save_bg.rs` | ~200 | **Second agent writes test scenario first.** Save triggered at step 300 while sim runs uninterrupted to step 600; resumed run from written file matches step 600 bit-for-bit; second save while busy returns `Busy`; `.tmp` cleaned up; PR reports sim-thread stall ms |
| **P4. Save & resume loose water (`Tank` & `Flying`)** *(parkable)* | Pen (`eng-ocean`, `eng-sim`) | `crates/eng-ocean/src/pieces.rs`, `crates/eng-sim/src/{loose.rs, flying.rs, sim/save.rs}` | ~260 | Hull with 1,000+ water pieces sloshing and spilling into `Flying` saves at step 120 and resumes to step 300 with identical `Tank::check` and body pose bit-for-bit (wrong build dropping `Flying` or piece `id` diverges immediately); old dry saves still load |
| **P5. Hook `SaveWorker` into `eng-bevy` / runner** *(after P3)* | Spare | `crates/eng-bevy/src/ahead.rs` (or runner hook) | ~120 | Live save trigger uses `SaveWorker` without blocking stepping; clean join on exit |

## Limits and costs
- **Extra RAM during save:** 1 owned `SimSnapshot` + 1 RON `String` (~20–35 MB peak on the 3,200-man battle, freed immediately when the worker finishes).
- **Sim-thread pause:** drops from full `snapshot + RON + checksum + disk` (0.32 s) to `snapshot` alone; P1 measures whether `Saved::of` itself is already small enough (< 20 ms, guess) or needs a follow-up.
- **Loose water save size (P4):** ~40 bytes/piece in RON → 40,000 pieces ≈ 1.6 MB (guess; measured in P4 PR).

## What waits
- Faster `Saved::of` if P1's measurement shows `oxijolt` state extraction itself exceeds 30 ms (still without touching `vendor/oxijolt`, e.g., skipping asleep static bodies already covered by scenario/tile).
- Optional zstd compression or binary save format for multi-megabyte water tanks.
- Incremental / delta saves for massive worlds (`A-WORLD.md`).

## When to stop
- If P1 measures that `World::snapshot()` (`Saved::of`) takes > 0.15 s of the 0.23 s physics time (meaning RON formatting was *not* the main stall): pause before P3 and report the split to `@saaf1` and Claude so we don't ship a background thread that saves little.
- If P4 fails bit-exact `Tank::check` after two honest tries: park P4 and ship P1–P3 cleanly.

## Questions for `@saaf1`
1. **Limit to 1 in-flight background save at a time (refuse a second save until the first finishes)?** (Default: yes.)
2. **If P1's measurement shows `Saved::of` is cheap and RON formatting is the stall, proceed straight to P2–P3; if `Saved::of` itself is the stall, stop and report first?** (Default: yes.)
