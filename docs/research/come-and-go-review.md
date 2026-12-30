# Review: Things come and go (`COME-AND-GO.md`)

**Reviewed:** `COME-AND-GO.md` (`claude/relaxed-mccarthy-flg182`), `BREAKING-PLAN.md`, `ADR-010`, `eng-sim/src/{sim,lib,players,load}.rs`, `eng-physics/src/{world,save,exact,contacts}.rs`.

**Verdict:** Way B is right, but **six flaws in Rules 2, 3, 4, 8, and 9 must be fixed before coding**—they lock into every save and recording.

**Fine as-is:** Way B over A/C; Rule 1's existence/behavior split; Rule 2's no-reuse and names-only boundary; Rule 11's pre-announced models; Part 0's same-machine guards.

---

## Problems (most serious first)

1. **Piece names break on splitting and bloat the register** — *must fix before code* (95%). **Rule 2 (`:28`):** "A piece keeps its first name for good" (`origin, piece_id`) fails when a plank is cut (`M426`, `M429`, `M436`): both halves are `(ship, 7)`, so scars (`W404`), thickness (`M413`), and ropes can't distinguish them. Storing every piece's holder also breaks zero-cost untouched parts (4 ships × 20,000 pieces = 80,000 entries). **Fix:** *"Use `(origin_name, piece_id, split_gen)` (or born piece IDs on split); store only detached pieces."*

2. **64-bit name layout and 32-bit scenario hash are underspecified** — *must fix before code* (95%). **Rule 2 (`:24-26`):** "Two halves" implies 32-bit source + 32-bit local. A 32-bit hash has ~0.2% birthday collision at 4,200 names and ~1.16% at 10,000. Bit widths and hash aren't named. Land copy numbers (`:26`) don't ban load-order numbering: approaching from north vs south yields different IDs, breaking saves and multiplayer (`ADR-010`). **Fix:** *"Pin 2-bit kind + 62-bit FNV-1a (scenario), 62-bit counter (born), 22-bit placement source + 40-bit local (land). Copy numbers derive from placement, never load order."*

3. **Sequence breaks on `Away↔Solid`, `forget↔reload`, compaction, and `sim.rs:759`** — *must fix before code* (95%). **Rule 3 (`:31`), `sim.rs:759`:** Keeping old `Seq` on `Away→Solid` forces O(N) insertion into packed `Vec`s; a new `Seq` alters physics order (same for `forget`+reload). Removal is unspecified: `swap_remove` breaks order; per-item `Vec::remove` costs O(K·N) (~210k moves for 100 removes across 10 lists of 4,200). `sim.rs:759` staggers water checks by dense index `i` (`(tick + i) % every`): removing person 0 shifts `i` for all others. **Fix:** *"`Seq` is permanent while listed; compact in one O(N) pass/step (or iterate sorted `(Seq, T)`). Use `Seq`, never `i`, for staggers/seeds."*

4. **1 Name = 1 Body blocks ragdolls and articulated vehicles** — *must fix before code* (90%). **Rules 1 (`:22`), 4 (`:38-39`), 5 (`:42`), `:151`:** A ragdoll (`M052`/`M054`) swaps 1 body for 12 bodies + 11 joints under one `Name` with no single `Pose`. Dragging an ankle (`M097`) or hitting a cart wheel (`W380`) needs `(Name, PartId)→BodyId`. Deferring guarantees a register rewrite. **Fix:** *"Solid holds `None | One | Many` bodies, tagged `(Name, PartId)` in physics, with one primary body for pose."*

5. **`change_body` as remove+add breaks contacts, ladders, characters, and `exact.rs`** — *must fix before code* (95%). **Rule 8 (`:51-55`), `world.rs:260-272`, `contacts.rs:78,122`, `exact.rs:88-90`:** `:78` tests body-change as `remove_body`+`add_body`. `world.rs:262-267` wakes resting people, **deletes all ladders**, and assigns a new `BodyId`/`Raw`, breaking `contacts.touching`, `Character::{footing,hold,rest,hull}`, and `Facing`. Even with in-place `set_shape`, `exact.rs:88-90` (`known_parts`) rejects stale `sub_shape_id`s and silently sets `exact = false` on reload. **Fix:** *"Mutate shape in place or migrate ladders, holds, footing, and `contacts.touching` by stable part IDs; `exact.rs` drops/remaps invalidated manifolds so saves stay exact."*

6. **Moving `Made` objects clone on chunk reload** — *must fix before code* (90%). **Rules 4 (`:37-40`), 5 (`:42`), 9 (`:59`):** `:59` records a moving thing only at rest. A `Made` cart rolls from chunk A to B; chunk A unloads and reloads while it moves → absent from record → chunk A spawns a duplicate `Name`. **Fix:** *"Record a `Made` thing on first state change (including motion); reload skips any `Name` in register or record."*

7. **Rule 6 "first wins" and "rules inside sim" clash** — *settle while building* (90%). **Rule 6 (`:45,47`):** "First wins" rejects orthogonal orders (`Drive`+`Steer`). Turning rules off in replay breaks stateful rules (cooldowns/quests) and delays mid-step orders 1 tick. **Fix:** Limit `:45` to *"conflicting lifecycle orders"*; change `:47` to *"Game rules sit outside `Sim::step`, read facts, and submit recorded orders."*

8. **Rule 7 birth sort ties and omits `Seq` vs `Name`** — *settle while building* (95%). **Rule 7 (`:49`):** "Parent, piece, count" omits `parent.seq` vs `parent.name`; equal-sized lumps off one parent tie. **Fix:** Sort by *"`(parent.seq, min_original_piece_id)`."*

9. **Multi-consumer delta drain for `ahead.rs` is undefined** — *settle while building* (90%). **Rules 9 (`:58`), 11 (`:63`), `sim.rs:335,682,724,780`:** `sim.rs` clears `Frame` lists each step; with `ahead.rs` (6 steps ahead) and multiple readers (renderer + audio `W245`), events drop or destructive drains break the second reader (`ADR-010`). **Fix:** *"Store step facts in a step-indexed ring buffer (≥16 steps); each consumer tracks `last_seen_tick`."*

10. **`Places::rebuild` churn and `save.rs:501` double-RON** — *settle while building* (85%). **Rule 10 (`:61`), `save.rs:170-200,501`:** `Places::rebuild` loops up to 256 dummy bodies/slot; high churn slows loads. `save.rs:501` re-serializes `Saved` to RON on load just to grep `"NaN"`/`"inf"`. **Fix:** Add a load-time budget; replace `save.rs:501` with a float walk.

11. **`World::load` ground callback takes `BodyId`** — *minor* (95%). **Rules 2 (`:29`), 10 (`:61`), `save.rs:324,488`:** `eng-sim` may not keep `BodyId`, yet `World::load` queries big-ground shapes by `BodyId`. **Fix:** Store `BodyId→Name` in the save's physics-bridge section for load only.

---

## Six Design Questions (`:159-164`)

1. **Forces rebuild:** Ragdolls (`M052`/`M054`/`M097` → Rules 1, 4); slicing (`M426`/`M429`/`M436` → Rule 2 `:28`); streaming moving objects (`W077`/`W091` → Rules 2, 3, 9).
2. **One↔two names:** One thing, many bodies: ragdolls (`M052`), carts (`W380`) → `(Name, PartId)`. Two colliding onto one name: sliced plank (`M426`, #1). Two becoming one: rubble merge (`M417`), nailing boards → needs `merge` (Rule 5).
3. **Cuttable:** Rule 6 `may wait`; Rule 4/5 `Not listed`/`forget` runtime (keep ID bits); Rule 9 lasting record.
4. **Can runs diverge?** Yes: `exact.rs:88-90` (#5), `sim.rs:759` index `i` (#3), unpinned `Away→Solid` `Seq` (#3), Rule 7 sort (#8).
5. **Way B vs C:** B wins. Bevy recycles `Entity` indices, lacks guaranteed archetype order, still needs a shadow save/ID layer, and violates `ADR-001`.
6. **Missing measurements:** Full `eng-sim` save/load + `Places::rebuild` after 100k spawn/despawn cycles; batch 200-character spawn; `set_shape` vs `remove+add` on 250-part deck + 200 crates *with* `exact::import`; sparse-system join + compaction at 100 adds + 100 removes/step.

---

## Cases: Nine Design + Five Harder Non-Ship

**Nine cases:** (1) *Mast/ladder/rope:* **Fails** (#5 deletes ladders/holds; #1 duplicates cut-plank name). (2) *Bucket carry/throw:* **Partial** (room-check layers undefined; `Away` clashes with carried mass `M075`/`M160`). (3) *Hold sinks:* **Partial** (holder cycles and standing passengers unspecified). (4) *Tree felled/return:* **Fails** if copy IDs use load order (#2); `Born` trunks pile up without eviction (`M417`). (5) *Two orders + hit:* **Partial** (#7 breaks `Drive`+`Steer`, `add`+`remove`). (6) *200 soldiers:* **Partial** (no atomic batch room-check or `add_characters`). (7) *60 balls/s:* **Partial** (`sim.rs:54` `flights` leaks; `Places::rebuild` churn #10). (8) *Wall on crowd:* **Fine** once `look_again` is spatial; batch chunk adds. (9) *Save in breaking step:* **Fails** (`exact.rs:88-90` #5; moving chunks absent from record #6).

**Five harder non-ship cases:** (1) *12-body ragdoll on collapsing bridge, dragged by ankle (`M052`/`M097`), stands up:* fails Rules 1, 4, 5, 8 (#4). (2) *Lumberjack halves log twice (`M426`) with scars (`W404`):* fails Rule 2 `:28`—three pieces share one name (#1). (3) *Train (locomotive + 8 cars) crosses streaming border; lantern dropped in car #4:* fails Rules 2, 5, 9—chunk A reloads, cloning moving car #4 (#6). (4) *Multiplayer (`ADR-010`) town loaded from opposite sides; 3 planks nailed to doorframe:* fails Rules 2, 3, 5—copy IDs/`Seq` diverge (#2, #3), no `merge`. (5) *2,000 pedestrians + 500 cars swap 3 LOD tiers (`M206`/`W390`/`W393`) at 30 m/s:* fails Rules 3, 4—`Away↔Solid` churn (#3), macro flow lacks per-entity names.

---

## M001–M500 & W001–W500 Conflicts
`M052`/`M054`/`M097` (ragdolls/dragging): Rules 1, 4, 5 (#4). `M426`/`M429`/`M436`/`M413`/`W404` (slicing/shatter/marks): Rule 2 `:28` (#1). `M417` (rubble merge): Rules 2, 5. `M075`/`M160` (carried mass): Rule 4. `M206`/`M235`/`W390`/`W393` (crowd/traffic LOD): Rules 3, 4. `W077`/`W091`/`W122` (streaming/delta/forests): Rules 2 (`:26`), 3, 9 (#2, #3, #6). `M051`/`M351`/`M408` (exact save, joints/breaking): Rule 8 + `exact.rs:88-90` (#5).

## Over-Built for Step 1 — Cut
(1) `may wait` queued orders (`:46,:61`) → `Refused(NoRoom)`. (2) `Not listed`/`forget` runtime (Rules 4–5) → reserve ID bits only. (3) Rule 9 lasting record (`:59`) → defer to streaming. (4) Part 4 loose-water/gaze save (`:140`) → split out.

## Where Two AI Agents Will Diverge
(1) Rule 2 `:24-25`: `(u32,u32)`+FNV-1a-32 vs `(u16,u48)`+xxHash64. (2) Rule 3 `:31`: `Vec<Option<T>>` vs sparse `Vec<(Seq,T)>` (`swap_remove` vs `Vec::remove`). (3) Rule 3+4 `:31,38`: `Away→Solid` old vs new `Seq`. (4) Rule 6 `:45`: reject any second order vs lifecycle conflicts only. (5) Rule 6 `:47`: callback inside `Sim::step` vs external caller. (6) Rule 7 `:49`: `parent.name` vs `parent.seq`; `count` index vs size. (7) Rule 9 `:58`: destructive `take_facts()` vs ring buffer.

## Numbers Provenance
**Measured (repo/spec):** 4,200 entities (3,200 people, 1,000 things), 10,240 Jolt cap, 16 ms/0.9 MB (1,000-crate save), 163 ms (10,000-body save), 0.1/0.5 ms budgets, 20,000 pieces/ship. **Worked out (math/code):** 32-bit collisions (~0.2% at 4,200; ~1.16% at 10,000), ~210k moves (100 `Vec::remove`s × 10 lists × 2,100 avg), 80,000 piece entries (4 ships), 256-wrap loop (`save.rs:174-187`), `sim.rs:759` index shift, `exact.rs:88-90` exactness loss. **Guesses:** None for verdicts (`Places::rebuild` ms at 100k churn unmeasured; Q6).
