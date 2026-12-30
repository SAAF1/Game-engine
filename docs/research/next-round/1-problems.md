# Next round review: problems that would stop an autonomous builder

Reviewed against branch `claude/relaxed-mccarthy-flg182` (`docs/specs/*`, `docs/LATER.md`, `docs/decisions/*`, and the current implementation in `crates/` and `tools/cooker/`). Every number below is labelled **(measured)**, **(source)**, or **(guess)**; no frame rates are promised.

---

## Worst problems first

### 1. Approval deadlock and Builder 1 → Builder 2 dependency inversion
`NEXT-ROUND.md` line 3 states: *"Only plans marked approved may be built."* Yet **every single row in Builder 2's column** (`MODELS.md`, `BATTLE-SPEED.md`, `WIND-AND-CLOTH.md`, `PEOPLE.md`) is marked *Waits for a yes*, and the Spare row says *No plans yet*. Worse, Builder 1's *Approved* steps directly depend on Builder 2's unapproved work:
- `BREAKING.md` part b requires *"The cooker refuses a piece that hangs in the air"* (`BREAKING.md:111`), which is `MODELS.md` step 2 (*Waits for a yes*).
- `BREAKING.md` part d requires a wall of stones and a rolling cart (`MODELS.md` steps 1, 2, 4, *Waits for a yes*).
- `BREAKING.md` part f explicitly waits *"After the battle is faster"* (`NEXT-ROUND.md:17`, `BREAKING.md:121`, `BATTLE-SPEED.md` *Waits for a yes*) and requires the piece-built mast (`MODELS.md` step 6, *Waits for a yes*).
- `BREAKING.md` parts g and h require a piece-built hull (`MODELS.md` steps 7–8, *Waits for a yes*).

**What happens without a fix:** Builder 2 has zero legal work at minute 0. Builder 1 finishes Joints and Breaking part a, then stalls on parts b–h waiting for unapproved plans.
**Way out:** Approve `MODELS.md` (steps 1–7), `BATTLE-SPEED.md` (steps 1–4 only — see Problem 2), `WIND-AND-CLOTH.md` (Part A only), and `PEOPLE.md` (A1, A2, A5 with the fixes in Problem 4) before the round begins; and explicitly allow Builder 1 to use Rust-built compound test fixtures for Breaking a–e so Breaking never stalls on `tools/cooker/`.

### 2. `BATTLE-SPEED.md` step 5 needs an unapproved 4th `oxijolt` patch, collides with Joints, and hits Jolt's single-threaded `TempAllocator`
- `ADR-012:30` forbids extra edits to `vendor/oxijolt`, enforced in CI by `xtask/src/check/vendored.rs:1–44`. `JOINTS.md:4` records approval for a **third** patch to `vendor/oxijolt`. `BATTLE-SPEED.md:75` requires a **fourth** patch with `unsafe` code that has no approval and no ADR update.
- Real code check: `vendor/oxijolt/src/world.rs:232` holds a single `temp_allocator: Owned<JPH_TempAllocator>`, and `vendor/oxijolt/src/character/update.rs:314–327` passes `self.temp_allocator.as_ptr()` to `JPH_CharacterVirtual_ExtendedUpdate2` under the explicit safety invariant *"`&mut self` gives this call exclusive use of the world, the character and the temp allocator"*. Jolt's `TempAllocatorImpl` is a linear single-threaded stack allocator; concurrent calls sharing it corrupt memory. Even with per-thread temp allocators, `ExtendedUpdate` pushes dynamic bodies and invokes one shared `CharacterContactListener`, risking data races or non-deterministic impulse ordering when two ships' crowds touch shared bodies or decks.
- `BREAKING.md:121` and `NEXT-ROUND.md:17` gate **Breaking f (the mast)** on *"After the battle is faster"* — specifically *"the check before f is the battle with everyone awake"*. If step 5 stops at its own read-only feasibility check (`BATTLE-SPEED.md:76`), Breaking f is blocked indefinitely.

**Way out:** Remove `BATTLE-SPEED.md` step 5 from the autonomous round (or restrict it to a read-only spike + report that does not touch `vendor/oxijolt`). Gate Breaking f on `BATTLE-SPEED.md` steps 1–4 only, and test Breaking f on land / a single ship first per `ENGINE-PLAN.md` Rule 1.

### 3. `BREAKING.md` part h ("The sea comes in") needs unbuilt dynamic holes in `Tank` AND conflicts with `Sim::save` refusing loose water
- Real code check: `crates/eng-ocean/src/pieces.rs:213–595` (`Tank`) has `Tank::new(...)` and **no method to turn a `Kind::Wall` cell into open air or add new `Door`s at runtime**. `crates/eng-sim/src/loose.rs:226, 498–579` builds `Holder` walls and openings once at load time from `shape`, `interior_mask`, and static `holes`. `COME-AND-GO.md:159` confirms that `Event::Change` leaves `interior_mask` and loose water walls unchanged. Likewise `crates/eng-sim/src/sim.rs:850–860` (`find_splashes`) reads static `AssetManifest::interior_mask`, and the ocean shader clips interior water using the same static mask. None of `BREAKING.md`, `MODELS.md`, or `COME-AND-GO.md` specifies how a waterline breach updates `Tank` cells/doors without discarding existing water pieces, or updates `interior_mask`.
- Direct contradiction on saving: `crates/eng-sim/src/sim/save.rs:102–105` returns `Err("... has loose water, which can't be saved yet")` (`LATER.md:129`, `COME-AND-GO.md:176`), while `ENGINE-PLAN.md:100` states *"Every brick keeps saving, replay, two players and the frame rate."* Any test of part h with loose water cannot pass `Sim::save`.

**Way out:** Specify in `BREAKING.md` part h that `Tank` gets one method `open_hole(hole: Hole)` that converts intersected `Wall` cells to air and refreshes `doors`/`patches` while keeping existing water `pieces` intact, and explicitly note that part h verifies deterministic **replay** (and `Sim::save` refusal by name) rather than mid-flood `Sim::save`, until loose-water saving (`LATER.md:129`) is built.

### 4. `PEOPLE.md` A1 and A2 depend on unmerged PR 100 ("Feet") and skipped A3 ("Limp")
- Real code check: `git log --grep="#100"` is empty; `crates/eng-bevy/src/character/` has no foot-IK or knee solver (`person.rs:69–75` only scrubs a single `walk` clip by `stride.distance / STEP_LENGTH`).
- Yet `PEOPLE.md:5` says *"Starts after joints and 'Feet' in the breaking plan"*, `PEOPLE.md:42` cites PR 100's timing, and `PEOPLE.md:124` says *"PR 100's feet and knees stay, its clip mixer goes."* Meanwhile `NEXT-ROUND.md:19` drops `BREAKING-PLAN.md`'s separate "Feet" round and schedules `People, part A only, A1, A2, A5` in Row 6. A builder hitting A1 will discover PR 100 is not in `main` and has to build foot-sliding tests + stride + 2-bone leg IK from scratch.
- `NEXT-ROUND.md:19` includes **A2 (Pushes)** while skipping **A3 (Limp)**. Yet A2's spec (`PEOPLE.md:67–75`) specifies *"over 90 N s → falls"*, requires *"Balls hit people. Today they don't"* (`crates/eng-physics/src/layers.rs:51` only collides `person()` with `Layer::Prop`, not `Layer::Projectile`), requires *"A hit is the breaking plan's one blow"* (`PEOPLE.md:24` — an undocumented dependency on Breaking part a), and requires a pre-check (`PEOPLE.md:55`: *"compare the rough pose with the drawn man in every clip. If a part is over 10 cm off... fix it before A2"*) that isn't in `NEXT-ROUND.md`.

**Way out:** Clarify that A1 builds runtime stride scaling and 2-bone leg IK from scratch (using PR 100 only as a read-only reference if still on GitHub), **paired with the commercial-safe stack already vetted on `docs/r3v-resource` (PR #163; `docs/RESOURCES.md` & `docs/references/characters-and-motion.md`) — no extra tool hunting needed:**
- Use **Neko Animator** (`neko-legends/neko-animator`, MIT, verified; `bin/neko-animation.mjs --ozone-platform=headless`) for headless clip retargeting onto our 60-joint rig (`Mesh2Motion` CC0 walk/run/crouch cycles, `Handcraft` MIT 64 two-hand rope/climb/carry grips, `Kimodo` Apache-2.0 bespoke clips), pinning feet/hands, prop-in-hand `.glb` export without touching materials, automated numeric foot-slide/sink (`<= 2 cm` Gate 6) + loop checks, and picture contact sheets.
- Use **Karada Pose** (`hanageruge/karada-pose`, CC0 1.0) as the vetted reference for anatomical joint limits (NASA/CDC), clavicle/scapula/spine/pelvis follow-through, self-collision, foot-on-floor balance, and hand grips: sweep its 1,972 size-independent 17-joint poses (`poses.json`) through `tools/characters` `man.check` for rig/cloth QA, and plan to port its `model/` solver to Rust on top of locomotion clips for procedural reaching, arbitrary-object pickups, and rolling-deck balance (G5 & M5).
- Clarify that in A2 without A3, *"falls"* transitions to `State::Fallen` (a stiff capsule/pose state) without spawning ragdoll joints. Add the `PEOPLE.md:55` capsule-vs-mesh check as step A2.0.

### 5. Three unbuilt plumbing layers between `COME-AND-GO` and `BREAKING`
1. **`eng-physics::Contact` drops sub-shape IDs and pre-step velocity:** Real code check: `crates/eng-physics/src/lib.rs:107–122` defines `Contact { a, b, point, normal, depth, impulse, started }` — `contacts.rs:56` reads `sub_shape1/2` into `Pair`, then drops them. `BREAKING.md:16` requires heavy hits (like a falling mast) to identify which piece was hit and restore post-break speed, but `BREAKING.md` part b never lists changing `Contact` or `eng-physics/src/contacts.rs`.
2. **Retained per-part physics shapes are unspecified:** `COME-AND-GO.md:165` warns that `Event::Change` currently rebuilds every sub-shape from scratch (~20–45 ms for 1,000 convex hulls, measured) and says *"the first piece of the step 'Breaking' is to keep the physics shape of each part."* `BREAKING.md` part b assumes *"groups of 64 with the kept shapes of its pieces, in under 4 ms"* (`BREAKING.md:111`), which requires a new `eng-physics` shape-handle / sub-compound API that no spec designs yet.
3. **`eng-bevy` indoor light and visibility occlusion break on per-instance holes (`BREAKING.md` part g):** Real code check: `crates/eng-bevy/src/walls.rs:402–414` caches one `Hull` per model file (so a hole in one ship corrupts all ships using that model, noted in `LATER.md:84`), and `crates/eng-bevy/src/indoors/mod.rs:217` (`Home::known`) does not detect mesh-triangle changes (`LATER.md:85–86`). Also, `BREAKING.md:116` requires *"someone walks round it"* — but the engine has **no pathfinding** (`ENGINE-PLAN.md:40`: *"Minds: Follow orders"*).

**Way out:** Add `sub_shape: [u32; 2]` and pre-step relative velocity to `Contact` and design `eng-physics` retained part shapes explicitly at the start of Breaking part b. For part g, either include per-instance `Hull` invalidation + `Home::known` reset in part g's scope, and replace *"someone walks round it"* with *"a person walks straight through a ≥ 1.2 m breach in a wall and cannot walk through the intact wall beside it"* (testing collision opening rather than unbuilt AI pathfinding).

### 6. Parallel builders collide on `sim.rs`, `lib.rs`, `save.rs`, and `vendor/oxijolt.patch`
`BREAKING-PLAN.md:74` says: *"`eng-sim/src/sim.rs` and `lib.rs` belong to the first builder. The second asks for changes there."* Yet `NEXT-ROUND.md` breaks this rule in three of six rows:
- **Row 1–2:** Builder 1 patches `vendor/oxijolt` (`JOINTS.md` parts 1–2) and bumps `eng-physics` save version `2 → 3` and `eng-sim` save version `1 → 2` (`JOINTS.md:147`), while Builder 2's `BATTLE-SPEED.md` edits `eng-sim/src/sim.rs`, `loose.rs`, `eng-physics/src/character.rs`, and `vendor/oxijolt`.
- **Row 2:** Builder 1 builds Breaking a–c (`eng-sim/src/sim.rs`, `save.rs`, `eng-physics`) while Builder 2 rewrites `eng-sim/src/sim.rs` (`float_objects`, `run_loose`, thread pool) for `BATTLE-SPEED.md` steps 3–5.
- **Row 5:** Builder 1 builds Breaking g–h (`sim.rs`, `loose.rs`, `walls.rs`) while Builder 2 builds `WIND-AND-CLOTH.md` A1–A5 (`sim.rs`, `lib.rs`, `Scenario`, `crates/eng-sim/Cargo.toml` adding `eng-env`).

With ~50-minute CI cycles (`BREAKING-PLAN.md:75`), concurrent edits to `sim.rs` and `save.rs` will cause constant rebase thrash and save-version collisions.

**Way out:** Keep Builder 2 strictly in `tools/cooker/` (`MODELS.md`), a standalone Bevy-free cloth solver crate (`WIND-AND-CLOTH` A3–A4), and `eng-ocean` / `xtask` (`BATTLE-SPEED` step 1 & 4) while Builder 1 owns `eng-sim/src/sim.rs`, `lib.rs`, and `save.rs` (see the revised order below).

### 7. `MODELS.md` step 2 depends on `BREAKING.md` part e across an unplanned Node.js → Rust bridge
- `NEXT-ROUND.md:14` schedules `MODELS.md` steps 1–2 in **Row 1**, while `BREAKING.md` part e (the weight sweep) is in **Row 3** (`NEXT-ROUND.md:16`).
- `MODELS.md:79` requires: *"Already too weak | Past half of its strength untouched. Reckoned by the engine's own code, never by a copy in the cooker."*
- Real code check: `tools/cooker/` is Node.js (`.mjs`), while the engine is Rust (`crates/`). The repo already has a pattern for calling Rust from the cooker (`tools/cooker/load-check/`), but `MODELS.md` never specifies a Rust CLI subcommand (e.g. `eng-sim` or `xtask` check-model) for the weight check.

**Way out:** Specify a tiny Rust binary (or `cargo xtask check-model <file>`) that reads the cooked piece+fastening list and runs the engine's exact sweep, wired in during Row 3 after Breaking part e lands. Mark `MODELS.md` step 2 complete in Row 1 with all 7 geometric/fastening checks, and wire check #8 ("too weak") as a 1-PR follow-up once Breaking part e merges.

### 8. `MODELS.md` piece-ID encoding in `TEXCOORD_1.x` conflicts with multi-piece far LODs and risks float rounding bugs
- Real code check: `tools/cooker/src/detail.mjs:379` writes `TEXCOORD_1` as `Float32Array` `VEC2`, and `crates/eng-bevy/src/surface/surface.wesl:304` reads `piece = in.uv_b.x;` as a `0..1` per-plank visual seed. `tools/cooker/src/cook.mjs:188` runs `dequantize()`, so `f32` values survive cooking untouched as long as no mesh simplifier or vertex welder merges attributes.
- **Two hidden traps:**
  1. `MODELS.md:88` says *"We make it from the piece's number, shuffled so that it can be turned back."* If the cooker encodes `id` by dividing by `N` (number of pieces) instead of a power of two (e.g., `(bijection16(id) as f32 + 0.5) / 65536.0`), `f32` rounding will cause adjacent IDs to collide on decode!
  2. `MODELS.md:101` says *"Where one far strip stands for several small pieces, it names them."* A single `f32` in `TEXCOORD_1.x` can only store **one** ID per vertex, not a list of several pieces! So a far-LOD strip that merges multiple pieces cannot decode back to "all of them" via `TEXCOORD_1.x` alone — it needs a side table (`lod_strip_id -> [piece_ids]`) in the manifest, which `MODELS.md` does not specify.

**Way out:** Pin the exact reversible formula `(feistel16(group_id) as f32 + 0.5) / 65536.0` (exact in IEEE-754 `f32` up to 65,536 IDs, verified by a cooker round-trip test for all IDs `0..65535`), and define `group_id` so that at LOD0 `group_id == piece_id` and at coarser LODs a manifest array maps `strip_group_id -> Vec<piece_id>` (hiding the strip when >50% of its pieces are gone, or splitting it on first hit).

### 9. Piece/stretch naming, deferred-rebuild saving, and `eng-env` dependency gaps
- **Piece/stretch naming:** `BREAKING.md:25` says *"Plank 812 breaks into 812.1 and 812.2... Things come and go says 'two born pieces' and is brought in line."* Real code check: `crates/eng-sim/src/register.rs:10–35` was already merged in PR #162 with a flat 64-bit `Name(u64)` (2 tag bits + 62 bits) and no `(piece, stretch)` type. Breaking part b must introduce a distinct `PieceId(Name, u32)` / `StretchId(u32)` type in `eng-sim` rather than trying to cram `812.1` into `Name`.
- **Deferred rebuilds vs instant saves:** `COME-AND-GO.md:172` says *"Nothing has to wait for a cut, as a step finishes what it starts"*, while `BREAKING.md:50, 59` caps rebuilds at *"One big one"* per step and puts pending rebuilds into the save file. `eng-sim/src/sim/save.rs` currently assumes all changes complete inside the step; Breaking part b must serialize the pending-rebuild queue and test saving *while* a second body is queued for rebuild.
- **`eng-sim` does not depend on `eng-env`:** Real code check: `crates/eng-sim/Cargo.toml:13–17` depends only on `eng-core`, `eng-ocean`, `eng-input`, `eng-physics`, `eng-assets` — not `eng-env`. Adding `eng-env` is allowed (it is Bevy-free per `xtask/src/check.rs:27`), and `WIND-AND-CLOTH.md` A1 must also migrate `crates/eng-bevy/src/cinema/clouds.rs:61`, `rain.rs:281`, and `smoke/` from `SeaState::wind` to `eng-env` without changing old scenes that have no weather field.

### 10. Several "done when" checks are subjective, missing a number, or test an unbuilt system
Details and exact numeric replacements are in the step-by-step audit below. Worst examples:
- `BREAKING.md` part g: *"someone walks round it"* (no pathfinding exists).
- `BREAKING.md` part h: *"She fills and leans, or doesn't if the hole is small"* (no target heel angle, volume tolerance, or pump/hole threshold).
- `MODELS.md` steps 1, 4, 5, 7: *"Looks like a laid wall?"*, *"Built as a real one would be?"*, *"Looks like a boat?"* (taste questions disguised as agent checks, with no rubric or reference).
- `JOINTS.md` part 4: *"draws no nonsense"* (no machine check for NaN/degenerate geometry or sag tolerance).
- `WIND-AND-CLOTH.md` A1: omits checking that rain, smoke, and clouds actually switched to `eng-env` (`WIND-AND-CLOTH.md:18`), and A5 assumes flat-plate `C_D = 1.17` because *"I found no measured one for square sails"* (`WIND-AND-CLOTH.md:59` — Job 2 supplies published square-rig polar and sail-force measurements).

---

## Direct contradictions between plans (exact quotes)

| Topic | Plan A (quote & line) | Plan B (quote & line) | Resolution needed |
|---|---|---|---|
| **Approvals vs dependencies** | `NEXT-ROUND.md:3`: *"Only plans marked approved may be built."* | `NEXT-ROUND.md:14–19` marks all of Builder 2 (*Models, Battle Speed, Wind, People*) *Waits for a yes*, while Approved `BREAKING.md:111, 121` requires Models step 2 and Battle Speed. | Approve Models 1–7, Battle Speed 1–4, Wind A1–A5, People A1/A2/A5 before starting, or decouple Breaking from them. |
| **Loose water & saving** | `ENGINE-PLAN.md:100`: *"Every brick keeps saving, replay, two players and the frame rate."* | `COME-AND-GO.md:176`: *"Limits: loose water is refused by name"* (`crates/eng-sim/src/sim/save.rs:105` returns `Err`). | Exempt `BREAKING.md` part h (loose water) from `Sim::save` until `LATER.md:129` is built; require deterministic replay. |
| **4th `oxijolt` patch** | `ADR-012:30`: *"Change nothing else in the copy."* (`JOINTS.md:4` approves patch #3 only.) | `BATTLE-SPEED.md:75`: *"Our copy of oxijolt lets only one thread change the physics world. Changing that falls under ADR-012, and needs unsafe code."* | Drop `BATTLE-SPEED.md` step 5 from this round (or limit to read-only report); do not add an unapproved 4th patch. |
| **Who builds "Feet" & PR 100** | `PEOPLE.md:5, 124`: *"Starts after joints and 'Feet' in the breaking plan."* / *"PR 100's feet and knees stay, its clip mixer goes."* | `NEXT-ROUND.md:19` omits `BREAKING-PLAN.md`'s "Feet" round entirely, and PR 100 is not merged in `main` (`crates/eng-bevy/src/character/`). | Clarify `PEOPLE.md` A1 builds foot-sliding test, stride, and leg IK from scratch without assuming PR 100 is merged. |
| **A2 ("falls") without A3 ("Limp")** | `PEOPLE.md:73, 98`: *"over 90 N s → falls"* / *"Order: A1, A2, A3, A5..."* | `NEXT-ROUND.md:19`: *"People, part A only, A1, A2, A5."* (skips A3). | Define `State::Fallen` in A2 as a stiff topple/state transition with no ragdoll bodies until A3. |
| **File ownership of `sim.rs`** | `BREAKING-PLAN.md:74`: *"`eng-sim/src/sim.rs` and `lib.rs` belong to the first builder. The second asks for changes there."* | `NEXT-ROUND.md:15, 18` runs `BATTLE-SPEED.md` (Row 2) and `WIND-AND-CLOTH.md` A1–A5 (Row 5) in Builder 2 concurrently with Breaking in Builder 1. | Reorder so Builder 2 does not edit `sim.rs` / `lib.rs` in parallel with Builder 1 (see revised order). |
| **Instant vs deferred cuts in saves** | `COME-AND-GO.md:172`: *"Nothing has to wait for a cut, as a step finishes what it starts."* | `BREAKING.md:50, 59`: *"Bodies rebuilt in one step: One big one. Others wait their turn"* / *"Saved: ... bodies that still wait for their new shape."* | Update `eng-sim/src/sim/save.rs` in Breaking part b to serialize the pending-rebuild queue. |
| **Far LOD piece IDs** | `MODELS.md:88`: *"Each corner already carries a random number for its plank... We make it from the piece's number, shuffled so that it can be turned back."* | `MODELS.md:101`: *"Where one far strip stands for several small pieces, it names them."* (One `f32` per vertex cannot store multiple piece IDs.) | Add a manifest lookup table `strip_group_id -> Vec<piece_id>` for merged far-LOD strips. |
| **Standalone "Hands" & "Chips" steps** | `BREAKING-PLAN.md:55–60, 68–70` schedules *Sound and controls*, *Feet*, *Hands on things*, and *Chips and marks* in Rounds A–C. | `NEXT-ROUND.md:14–20` drops *Chips and marks*, merges *Feet* and *Hands* into Row 6 (`PEOPLE.md` A1, A5), and parks *Sound and controls* in Spare. | Declare `NEXT-ROUND.md` the single authoritative schedule for this round and note that *Chips and marks* is deferred. |

---

## Step-by-step audit of `NEXT-ROUND.md`

### Row 1, Builder 1: `JOINTS.md` (parts 1–5) — *Approved*
- **Is "done when" decidable?**
  - Parts 1, 2, 3, 5: **Yes** — concrete, machine-verifiable numbers (0-bit save diff over 900 steps, `137,800 N ± 5%` **(measured in `JOINTS.md:218`)**, wheel gap ≤ 5 mm, rope sag within 2%, cannon 3 m recoil + break at half strength).
  - Part 4 ("The picture", `JOINTS.md:220`): **Partially weak** — *"A rope straight up and down draws no nonsense"* has no machine check.
  - **Better "done when" for Part 4:** For a horizontal, angled (45°), and vertical (`dx = dz = 0`) rope of length `L` between endpoints `d` apart (`d < L`): 0 NaN/Inf vertices; every rendered mesh vertex lies within the bounding box expanded by `0.5 * L` **(guess)**; midpoint sag matches analytical catenary (or parabolic approximation) within `max(1 cm, 2% of L)` **(guess)**; when `d >= L`, max deviation from straight line is `< 1 mm` **(guess)**; `cargo xtask compare` shows rope pixels present between anchor projections and 0 pixels outside the vertical strip when straight up/down.
- **Hidden / missing dependencies:**
  - `JOINTS.md:147` bumps `eng-physics` save version `2 → 3` and `eng-sim` `1 → 2` — must also update the golden saved-game fixtures in tests (`COME-AND-GO.md:177`: *"A small save and a recording stay in the tests"*), or CI will fail.
  - Part 5 ("A rudder follows the course"): `JOINTS.md:31` says *"The hinged rudder follows the helm and is only seen."* Verify that a scenario can drive the rudder hinge via `Event::Work` without new `crates/` code; if the helm turns dynamically on a course, a static scenario file can only send scripted `Event::Work` timings (not live helm angle) unless the rudder is driven by fixed `Work` events in the test scenario! **This will trip up Part 5** if the builder expects the hinged rudder to track `Helm` automatically with *"no new code in `crates/`"* (`JOINTS.md:221`).
- **Most likely place to get stuck & way out:**
  - Part 5 rudder tracking `Helm` with zero `crates/` code. **Way out:** For Part 5's scenario test, verify rudder hinge motion via scripted `Event::Work(Place(...))` events (matching a straight/turn leg), and leave live `Helm → rudder` coupling to game rules (Brick 6) or a later PR.
  - `xtask/src/check/vendored.rs` failing if `vendor/oxijolt.patch` isn't regenerated cleanly after editing `vendor/oxijolt`. **Way out:** Run `cargo xtask check` after Part 1 and Part 2 immediately.

### Row 1, Builder 2: `MODELS.md` steps 1–2 — *Waits for a yes*
- **Is "done when" decidable?**
  - Step 1 (`MODELS.md:108`): Machine check is good (*same bytes twice, stands still for 60 s*). Agent check *"Looks like a laid wall?"* is vague.
  - **Better check for Step 1:** Standing wall of `180–220` stones **(from `MODELS.md:108`)** in running bond (odd/even courses offset by half a stone width); after 60 s of physics (`3,600` steps), max displacement of every stone `< 1 mm` **(guess)**, `0` stones fallen; agent checks a 4-view sheet against 3 binary questions: (1) staggered vertical joints visible between courses? (2) no floating or overlapping stones? (3) consistent mortar gap ≤ 5 mm?
  - Step 2 (`MODELS.md:109`): Machine check is strong (*each of the 8 fault types has a dedicated broken fixture refused with piece name and coordinates*), **except** check #5 (*"Too weak"*) cannot run until Row 3 (Breaking part e).
- **Hidden / missing dependencies:**
  - Depends on approval (`NEXT-ROUND.md:3`).
  - Check #5 (*"Already too weak"*, `MODELS.md:79`) depends on Breaking part e (Row 3) and an unspecified Node.js → Rust invocation bridge.
  - `MODELS.md:9, 53` outputs *"the list: a simple solid for each piece, and what holds what"* plus joints text for scenarios — the exact `.pieces.ron` / `AssetManifest` schema must be agreed with Builder 1's Breaking part b before Step 1 writes files!
- **Most likely place to get stuck & way out:**
  - Schema mismatch between `tools/cooker/` (Node.js) and `crates/eng-assets` / `eng-sim` (Rust). **Way out:** Define the exact RON/JSON piece-list schema in `crates/eng-assets` (and a tiny schema test in `tools/cooker/test/`) as the very first commit of Step 1. Defer the *"too weak"* check to a small follow-up PR right after Breaking part e merges.

### Row 2, Builder 1: `BREAKING.md` parts a–c — *Approved*
- **Is "done when" decidable?**
  - Part a (`BREAKING.md:110`): **Mostly yes** — references exact depths from `docs/research/round18/2-breaking.md:51–56, 73–77` (hatchet `1.5–2.5 cm` blow 1, `4.0–5.5 cm` blow 3, sever ≤ 10 blows; 12-pdr ball at `320 m/s` through `10 cm` oak exiting ~`280 m/s`, `30 cm` exiting ~`185 m/s`, lodging in `60 cm` oak **(source: Hocker 2014 / Barone 2022 via `round18/2-breaking.md`)**). **Missing:** numeric expected answers for *stone, steel, and a sack*! Without target numbers for those three materials, the test *"four answers"* could pass with nonsense values.
  - **Better "done when" for Part a:** Add explicit target ranges for the same 12-pdr ball (`5.4 kg`, `320 m/s`) against `30 cm` slabs: seasoned oak (perforates, exit `160–210 m/s` **(source: `round18/2-breaking.md:55`)**), limestone/mortar masonry (penetrates `15–35 cm` or knocks out stone/spalls **(source: Job 2)**), mild steel plate `2 cm` (rebounds or dents without perforating, exit `0 m/s` **(guess)**), sandbag/hemp sack `30 cm` (perforates with `> 70%` residual speed or tears with `< 20%` of oak's energy loss **(guess)**). Zero weapon-name strings in `crates/`.
  - Part b (`BREAKING.md:111`): **Yes**, solid numbers (20,000 pieces untouched within `0.1 ms` of baseline, rebuild in groups of 64 `< 4 ms` **(measured in `ENGINE-PLAN.md:109`)**, save size scales `O(broken)` not `O(total)`). **Exception:** remove *"The cooker refuses a piece that hangs in the air"* from Part b's gate (that belongs to `MODELS.md` step 2).
  - Part c (`BREAKING.md:112`): **Yes**, exact numbers from `round18/2-breaking.md:73–77` plus 0-bit save/load after blow 5. Add a visual check: `0` mesh holes/open boundary edges on the torn cut across 100 random seeds **(from `BREAKING.md:85`)**, and interior albedo visibly lighter than weathered exterior (`mean luminance diff > 0.1` **(guess)**).
- **Hidden / missing dependencies:**
  - Part b requires adding `sub_shape: [u32; 2]` to `eng-physics::Contact`, adding retained per-part shapes to `eng-physics`, and serializing the pending-rebuild queue in `eng-sim/src/sim/save.rs`.
  - Part c ("the torn cut") renders splintered geometry in `eng-bevy` — needs a clean handoff from `eng-sim`'s 32-byte break record (`BREAKING.md:8, 23`) to `eng-bevy` mesh carving (`MODELS.md` step 3 is only in Row 3!).
- **Most likely place to get stuck & way out:**
  - `eng-sim` taking over ball flight through breakable bodies (`BREAKING.md:15`) while keeping old non-breakable scenarios bit-for-bit identical! **Way out:** Only route a ball through piece-by-piece ray stepping when its step segment intersects a body that has a breakable piece list; otherwise leave the existing Jolt continuous body path untouched so all old scenarios stay bit-identical.
  - Waiting on `MODELS.md` step 3 for rendering the torn cut in Part c. **Way out:** Build Part c's torn-cut mesh generator on a single procedural test plank first (independent of `MODELS.md` step 3's multi-region ship mesh).

### Row 2, Builder 2: `BATTLE-SPEED.md` steps 1–5 — *Waits for a yes*
- **Is "done when" decidable?**
  - Steps 1–4 (`BATTLE-SPEED.md:40–69`): **Yes** — exemplary machine gates (bit-exact fingerprint including every water piece across 1, 2, 4, 8 threads; parts sum within 5%; `Tank::check` clean; interleaved timing runs on the same machine).
  - Step 5 (`BATTLE-SPEED.md:71–79`): Machine gate is clear (*20× runs, bit-exact fingerprint, thread sanitizer, line-by-line `unsafe` review*), **but** see Problem 2.
- **Hidden / missing dependencies:**
  - Depends on approval (`NEXT-ROUND.md:3`).
  - Step 5 depends on an unapproved 4th `vendor/oxijolt` patch (`ADR-012`) and edits `vendor/oxijolt` right after Joints.
  - Steps 3–5 edit `eng-sim/src/sim.rs` concurrently with Builder 1's Breaking a–c.
- **Most likely place to get stuck & way out:**
  - Step 5 hitting Jolt's single `JPH_TempAllocator` and shared `CharacterContactListener` (`vendor/oxijolt/src/character/update.rs:314–327`). **Way out:** Run Steps 1–4 only in this round (which already cut the calm battle from `22.6 ms` to a projected `14–15 ms` **(measured/guess in `BATTLE-SPEED.md:66`)**). Park Step 5 until after the round, or test non-Jolt character savings first (e.g., skipping full contact checks for awake characters whose deck acceleration hasn't changed).

### Row 3, Builder 1: `BREAKING.md` parts d–e — *Approved*
- **Is "done when" decidable?**
  - Part d (`BREAKING.md:113`): **Needs numbers.** *"A ball knocks out stones, and what hung on them falls. A plank flies off a rolling cart and the wheels stay on."*
  - **Better "done when" for Part d:** (1) 12-pdr ball at `320 m/s` hits center of the 200-stone wall (`MODELS.md` step 1): `2–12` stones detach as `2–4` dynamic bodies (respecting the chunk cap in `BREAKING.md:51`), all disconnected stones above/beside them detach on the same or next step, `0` floating stones remain (`connectivity == 100%` to ground), and all fallen pieces settle (`speed < 0.05 m/s`) within `10 s` **(guess)**. (2) On the rolling cart (`MODELS.md` step 4), a blow detaches 1 floor plank; all 4 wheel joints remain intact and `Frame::broken` reports `0` broken wheel joints; save/load mid-roll is bit-identical.
  - Part e (`BREAKING.md:114`): **Strong** — 20 benchmark cases + mid-span beam test all pass in-engine, tower tips and lies flat within `3 s` **(measured ~2 s in `BREAKING.md:101`)**, sweep time `< 1.5 ms` at `2,000` pieces **(measured 1.3 ms in `BREAKING.md:94`)**.
- **Hidden / missing dependencies:**
  - Part d needs the wall (`MODELS.md` step 1–2) and cart (`MODELS.md` step 4 — which is scheduled in the **same row** as Part d!).
  - Part e needs the shed (`MODELS.md` step 5 — also in the **same row**!) and should wire `MODELS.md` step 2's *"too weak"* cooker check.
- **Most likely place to get stuck & way out:**
  - Waiting on `MODELS.md` steps 4–5 in the same row; or the untested rule 5.3 (mid-span beam check, `BREAKING.md:99`) giving false positives on lintels/beams in the shed. **Way out:** Build `MODELS.md` steps 1–5 *before* Breaking d–e (or give Breaking d–e programmatic Rust test wall/cart/tower fixtures so it never waits), and unit-test rule 5.3 on 5 known beam cases (simply supported, cantilevered, overloaded center, damaged 50%, intact lintel) before wiring it to the shed.

### Row 3, Builder 2: `MODELS.md` steps 3–5 — *Waits for a yes*
- **Is "done when" decidable?**
  - Step 3 (`MODELS.md:110`): **Strong machine check** (same draws/triangles/picture untouched, every vertex decodes to its piece ID, hole edge within 1 px across LOD transitions, only 1 region copied). Make the agent check concrete: *"At 10 m, 80 m, and 300 m, is the missing stone's hole visible against the background with no floating faces or z-fighting?"*
  - Step 4 (`MODELS.md:111`): Machine check is good (joints work, plank detaches, wheels stay, mid-save bit-exact). Replace *"Built as a real one would be?"* with: *"Axles attached under beams, wheels outside frame, gate hinges on one vertical edge with ≥ 100° swing clearance."*
  - Step 5 (`MODELS.md:112`): **Strong** (*only text, no new cooker code*, stands 60 s untouched, removing one corner drops unsupported roof/wall pieces to the ground with `0` floating pieces).
- **Hidden / missing dependencies:**
  - Step 3's LOD piece-hiding requires the manifest strip-to-pieces table (Problem 8) and `eng-bevy` per-region mesh copy (touches `crates/eng-bevy/src/models.rs` and `reuse.rs`).
  - Step 4's *"A board comes off, the wheels stay"* needs Breaking part d or `Event::Change` (`MODELS.md:124` rightly gives the fallback: *"take the piece out by an order instead of a hit"*).
  - Step 5's *"With one corner gone, what lost its hold is on the ground"* needs Breaking part e (weight sweep) for overhanging roof collapse, or only tests connectivity if part e isn't merged yet.
- **Most likely place to get stuck & way out:**
  - `TEXCOORD_1.x` decoding collisions or `eng-bevy` dropping CPU vertex data after GPU upload (`RenderAssetUsages::RENDER_WORLD`). Real code check: `crates/eng-bevy/src/shapes.rs` uses `RenderAssetUsages::default()` (keeps CPU copy), whereas `show.rs` / `indoors` use `RENDER_WORLD` — verify glTF meshes loaded by Bevy keep `MAIN_WORLD` so region cloning works without re-reading `.glb` from disk! **Way out:** Verify CPU mesh availability in a tiny test at the start of Step 3.

### Row 4, Builder 1: `BREAKING.md` part f (The mast) — *Approved*
- **Is "done when" decidable?**
  - `BREAKING.md:115`: *"It snaps where it was hit, goes over the side, takes its ropes along and breaks what it lands on."* **Too qualitative.**
  - **Better "done when" for Part f:** Hit mast at height `h = 3.0 m` above deck with 12-pdr ball (`320 m/s`) or cut to `< 20%` ligament: (1) snaps within `±0.15 m` of `h` **(guess)**; (2) upper mast spawns as a born body with its shrouds/stays still attached (`0` silently dropped joints; leeward/windward ropes report pull and break only if > strength); (3) mast tilts past `60°` within `5 s` **(guess)**; (4) mast-to-rail contact reports `sub_shape` hit and breaks at least `1` rail/deck piece via heavy-impact path (`BREAKING.md:16`) without stopping dead on the first rail (retains `> 50%` angular speed across a single rail hit **(guess)**); (5) save/load mid-fall is bit-identical.
- **Hidden / missing dependencies:**
  - Needs `MODELS.md` step 6 (the mast and ropes) — which is in the **same row** (Row 4, Builder 2)!
  - Gated on `BATTLE-SPEED.md` (`NEXT-ROUND.md:17`, `BREAKING.md:121`) — see Problem 2.
  - Needs `eng-physics::Contact` sub-shape IDs + velocity restoration (`BREAKING.md:16`).
- **Most likely place to get stuck & way out:**
  - Mast stopping dead on a rail or exploding when shrouds pull violently during tip-over; or waiting on `MODELS.md` step 6. **Way out:** Build `MODELS.md` step 6 *before* Breaking f, and test the mast on a static land base first (`ENGINE-PLAN.md` Rule 1) before putting it on a rolling hull.

### Row 4, Builder 2: `MODELS.md` steps 6–7 — *Waits for a yes*
- **Is "done when" decidable?**
  - Step 6 (`MODELS.md:113`): **Strong** — outline within 1 px beside old mast, rope endpoints match within `1 cm` **(add explicit tolerance — exact 0.0 float equality may fail on generated curves)**.
  - Step 7 (`MODELS.md:114`): **Strong** — refused with 1 rib missing, floats within `2 cm` of Archimedes sum, `0` light-leak pixels through seams in crack test, crate rests 600 s (`max tilt/slide < 5 mm` **(guess)**), person walks bow-to-stern without snagging (`speed >= 80%` of commanded **(guess)**).
- **Hidden / missing dependencies:**
  - Step 7 introduces curved planks (`stick` along a curve) and smooth-deck collision slabs (`MODELS.md:127`) — needs careful test coverage so curved plank solids don't overlap > 10% and trigger Step 2's own *"Stuck in each other"* check (`MODELS.md:78`)!
- **Most likely place to get stuck & way out:**
  - Curved hull planks overlapping > 10% at the stem/stern and failing Step 2's overlap check, or crates rocking on plank seams (despite `ADR-012`'s unmerged contacts). **Way out:** Let the cooker mark intentional rabbet/scarph joints as *"let in"* (`MODELS.md:78`), and keep `MODELS.md:127`'s planned fallback (smooth deck slabs for walking/crates if planks cause rocking).

### Row 5, Builder 1: `BREAKING.md` parts g–h — *Approved*
- **Is "done when" decidable?**
  - Part g (`BREAKING.md:116`): *"A ragged hole that is there from far away too. Daylight falls in, someone walks round it."* **Needs numbers and must drop pathfinding.**
  - **Better "done when" for Part g:** Shot opens a hole of `≥ 0.4 m²` in a wall/hull: (1) hole visible in `cargo xtask shot` at `10 m`, `80 m`, and `300 m` (sky/interior pixels visible through opening at all 3 distances); (2) indoor light probe directly inside the hole increases by `> 2×` **(guess)** once rooms recompute, while a second identical ship beside it stays dark (proving per-instance invalidation, `LATER.md:84`); (3) a person given a straight `Walk` order passes through a `≥ 1.2 m × 2.0 m` breached wall opening, and is blocked by the intact wall beside it.
  - Part h (`BREAKING.md:117`): *"Water runs through the hole by height difference. She fills and leans, or doesn't if the hole is small."* **Needs numbers.**
  - **Better "done when" for Part h:** (1) Breach `0.25 m²` at `0.5 m` below waterline on the open boat (`MODELS.md` step 7): inflow rate matches orifice formula $Q = C_d A \sqrt{2 g \Delta h}$ ($C_d \approx 0.6$ **(source: standard sharp-edged orifice)**) within `30%` **(guess)**; boat sinks/heels `> 10°` or gains `> 500 L` within `30 s` **(guess)**; (2) breach `0.02 m²` with bilge pump set above `Q`: net water stays `< 50 L` and heel `< 3°` after `60 s` **(guess)**; (3) two replays produce identical water-piece fingerprints.
- **Hidden / missing dependencies:**
  - Part g depends on fixing `walls.rs` per-instance caching + `indoors/mod.rs` `Home::known` invalidation (`LATER.md:84–86`).
  - Part h depends on adding dynamic hole opening to `eng-ocean::pieces::Tank` + `eng-sim/src/loose.rs` (Problem 3) AND must not require `Sim::save` on a loose-water scene.
  - Both depend on `MODELS.md` step 7 (open boat) — and for the full ship, step 8 (which is in **Row 6**, AFTER Row 5!).
- **Most likely place to get stuck & way out:**
  - Updating `eng-ocean::pieces::Tank` walls/doors mid-run without breaking `Tank::check` conservation of water, or hitting `Sim::save` error on loose water. **Way out:** Test parts g and h on the **open boat** (`MODELS.md` step 7, already built in Row 4) and a land house — do NOT wait for the full ship (Row 6).

### Row 5, Builder 2: `WIND-AND-CLOTH.md` Part A (A1–A5) — *Waits for a yes*
- **Is "done when" decidable?**
  - A1 (`WIND-AND-CLOTH.md:54`): **Good numbers** (crate slides & cart tips within 5% of analytical wind force, ball never exceeds wind speed, 10,000 resting crates cost same as 10 within noise). **Missing:** verify rain, smoke, and clouds read `eng-env` (`WIND-AND-CLOTH.md:18`) while old scenes without weather stay bit-identical.
  - A2 (`WIND-AND-CLOTH.md:59`): **Good** (within 5% of table at all angles, ties sum to total force within `1e-6`, sledge terminal speed within 5%, zero wind = zero force). Replace flat-plate `C_D = 1.17` guess with published square-sail polar data (see `2-footage-and-facts.md`).
  - A3 (`WIND-AND-CLOTH.md:71`): **Very strong** (arc error `< 10%` at 8 iters / `< 3%` at 16, stretch `< 6%`, `0` pole penetrations, Strouhal number `f·L/U ∈ [0.1, 1.0]` **(source: Taneda 1968)**).
  - A4 (`WIND-AND-CLOTH.md:76`): **Strong** (frozen net matches static mesh picture & shadow, motion vector error `< 0.5 px`, other scenes unchanged).
  - A5 (`WIND-AND-CLOTH.md:81`): **Strong** (steady speed within 5% of drag balance, heel within 10% of righting moment, head-to-wind sternway `< 0`, VMG upwind `≤ 0` closer than `65°` **(source: square-rig polar data in Job 2)**).
- **Hidden / missing dependencies:**
  - `crates/eng-sim/Cargo.toml` does not yet depend on `eng-env`.
  - A1 and A5 edit `eng-sim/src/sim.rs`, `lib.rs`, and `Scenario` concurrently with Builder 1's Breaking g–h!
  - A5 replaces/parallels `Push`/`Sails` on a ship while `eng-sim/src/sim.rs:582–624` still runs legacy `Push` for old scenarios.
- **Most likely place to get stuck & way out:**
  - `eng-bevy` clouds/rain/smoke wiring in A1 accidentally altering golden screenshots of existing scenarios. **Way out:** Keep a strict fallback: when `Scenario::weather` is `None`, clouds/rain/smoke use the exact existing `SeaState::wind` path, bit-for-bit unchanged. Build A3 & A4 (completely independent cloth crate + renderer hook) first while Builder 1 finishes `sim.rs`!

### Row 6, Builder 1: `MODELS.md` step 8 (Whole ship) — *Waits for a yes*
- **Is "done when" decidable?**
  - `MODELS.md:115`: **Strong** (weight/draft/heel match current ship within `1%` / `2 cm` / `0.5°` **(add explicit tolerances)**, draws `≤` today, triangles `≤ +5%` at LOD0, step time `≤ +0.1 ms`, per-region diff sheet explained by an independent agent).
- **Hidden / missing dependencies:**
  - Needs `MODELS.md` steps 1–7, `JOINTS.md` (ports/rudder/guns), and `BREAKING.md` parts g–h to verify holes/flooding on her.
  - `MODELS.md:129` notes wood alone won't reach `345 t` — ballast pieces must be placed low enough to match today's `center_of_mass` and metacentric height, or the ship will capsize in storms (`crates/eng-bevy/src/bench/bigger.rs:391` tests heel `< 20°`).
- **Most likely place to get stuck & way out:**
  - Hull planking + ribs + ballast failing `MODELS.md` step 2 checks (gaps, overlaps, or > 5% extra triangles). **Way out:** Build in the 4 sub-PRs already hinted at in `MODELS.md:115` (1. keel+ribs+ballast, 2. hull planks+decks, 3. ends+ports+guns, 4. rig), keeping `test_ship` as default (`MODELS.md:122`).

### Row 6, Builder 2: `PEOPLE.md` Part A (A1, A2, A5) — *Waits for a yes*
- **Is "done when" decidable?**
  - A1 (`PEOPLE.md:64`): **Strong** (planted foot slide `≤ 1 cm`, sink/float `≤ 1 cm`, `0` inverted knees, step length `0.68 m ± 5%` at `1.2 m/s` **(source: gait literature cited in `PEOPLE.md:64`)**).
  - A2 (`PEOPLE.md:75`): **Strong** (200 mixed pushes match extrapolated-CoM formula **(source: Hof et al. / PMC7952635)**, single-step lean recovery up to `22° ± 2°`, balls hit people via capsule rough pose). **Add:** capsule-vs-mesh error `≤ 10 cm` across all clips (`PEOPLE.md:55`) and clear definition of `"falls"` without A3.
  - A5 (`PEOPLE.md:87`): **Strong** (palm within `1 cm` of grip while moving, holds on `40°` tilt, releases at `400 N ± 5%` per hand **(guess)**, mutual exclusion on one grip, second agent adds a 5th object via text file only).
- **Hidden / missing dependencies:**
  - A1 assumes PR 100 ("Feet") exists — it doesn't (Problem 4).
  - A2 depends on `BREAKING.md` part a's unified `Blow` (`PEOPLE.md:24`) and modifies ball-vs-person collision (`crates/eng-physics/src/layers.rs:51` + `eng-sim` ray step).
  - A5 ("Gate, crank, rail, rope") depends on `JOINTS.md` (Row 1) for gates/cranks/ropes to hold onto.
- **Most likely place to get stuck & way out:**
  - Foot IK in A1 taking too long because PR 100 isn't merged; or A2's rough-pose capsules disagreeing with `eng-bevy` clips by `> 10 cm`. **Way out:** Do **not** hunt for new animation tools — use the vetted PR #163 stack (`Neko Animator` headless `check` + `picture` for retargeting, prop-in-hand `.glb` export, and Gate 6 `<= 2 cm` foot slide/sink checks; `Handcraft` 64 two-hand rope/climb/carry grips + `Mesh2Motion` CC0 cycles; `Karada Pose` `poses.json` for `man.check` stress tests and its CC0 `model/` solver ported to Rust for procedural reach/balance on top of clips). Start with A5 (only needs Joints + `Handcraft` grips + basic walk) or run the `PEOPLE.md:55` pose audit first; treat A1's runtime 2-bone IK as its own PR with a strict 2-try stop rule.

### Spare row: Sound & controls in the window; Game rules door — *No plans yet*
- Draft plans with machine-verifiable "done when" criteria are written in `docs/research/next-round/3-draft-plans.md`. Note that neither can start until approved (`NEXT-ROUND.md:3`).

---

## Fast AI feedback loops & explicit skips (from PR #163 / `docs/r3v-resource`)

Apply the vetted workflow in `docs/references/fast-ai-feedback-loops.md` across `MODELS.md`, `PEOPLE.md`, `WIND-AND-CLOTH.md`, and `BREAKING.md` so autonomous builders iterate in milliseconds instead of cold-start render cycles:
1. **Numbers and structural checks before pictures:** `tools/cooker` (`MODELS.md` step 2), `Neko Animator` (`check`), and `man.check` return plain-text measurements (floating parts, gaps, bounds, foot slide/sink cm, broken loops, rule failures) *before* rendering contact sheets.
2. **Keep checking/preview tools open & rebuild incrementally:** Avoid 2–4 s cold starts per edit when sweeping models or poses.
3. **Co-locate semantic rules inside asset files:** Store invariants beside the geometry in the model's text file (e.g., *"door clears 1.85 m person"*, *"brace touches post and beam"*, *"mast heel seats in step"*) so later edits cannot silently break intent.
4. **Fix tool docs and worked examples when an agent guesses wrong:** Whenever a builder misreads a sign or axis convention in `tools/cooker` or a scenario format, fix the help text + add one worked example in the same PR.
5. **Parametric sweeps + 9-up contact sheets, plus headless micro-sims:** Use fast headless `eng-sim` / `eng-physics` micro-sims (no Bevy, sub-ms per run) to sweep breaking thresholds, push/stumble tables, and cloth/sail parameters before rendering pictures; present top surviving variants in 9-up contact sheets for owner review.

**Explicit skips (do not re-evaluate or re-add to this round):**
- **R3V volumetric fog caustics** (`docs/RESOURCES.md`): skipped for now (too specialized for the 80–90%-for-10%-cost bar; reference only if a future game wants hero underwater volumetric caustic shafts).
- **Tambora** (Blender-only GPLv3 Vulkan addon), the **7-tool Blender/Claude listicle** (6/7 GPL-3.0, mostly GUI tools; `PyMeshFix`/`DeepBump` niche fallbacks only), **`OpenGame Game Character Database`** (license forbids game-engine redistribution), and **`GameRig`** (GPLv2).

---

## Should we change the order? Yes — here is the safer schedule

**Why change `NEXT-ROUND.md`'s order:**
1. **Eliminate `sim.rs` and `vendor/oxijolt.patch` collisions:** Never put two builders in `eng-sim/src/sim.rs`, `save.rs`, or `vendor/oxijolt` in the same row.
2. **Finish Models BEFORE Breaking needs them:** Today, Breaking d–e (Row 3) and Breaking f (Row 4) run in the *same* row as the Models they depend on! Moving Models 1–6 ahead (or decoupling Breaking a–c onto Rust fixtures) stops Builder 1 from idling.
3. **Park `BATTLE-SPEED.md` step 5** (unapproved 4th `oxijolt` patch + single-threaded `TempAllocator`) and decouple Breaking f from it.
4. **Move `WIND-AND-CLOTH` A3–A4 (standalone Bevy-free cloth crate) earlier** because it touches zero `eng-sim` files and can run completely conflict-free beside Breaking!

### Proposed revised order (assuming owner approves Models 1–7, Battle Speed 1–4, Wind A1–A5, People A1/A2/A5)

| Row | Builder 1 (owns `eng-sim`, `eng-physics`, `vendor/oxijolt`) | Builder 2 (owns `tools/cooker`, `eng-ocean`, new cloth crate, `eng-bevy/character`) | Why this works cleanly |
|---|---|---|---|
| **1** | **Joints** (`JOINTS.md`, parts 1–5) | **Models 1–3**: wall, fastenings & geometric checks (7 of 8), piece-ID picture + LOD strip table (`MODELS.md`) | Zero shared files. Schema agreed in PR 1. |
| **2** | **Breaking a–c**: materials, `Contact` sub-shapes, retained part shapes, plank/axe/torn cut (`BREAKING.md`) | **Models 4–6**: cart & gate, shed, mast & ropes (`MODELS.md`), using Joints from Row 1 | Zero shared files (`tools/cooker` vs `eng-sim`/`eng-physics`). All models for Breaking d–f are ready before Row 3! |
| **3** | **Breaking d–e**: wall & cart on land, weight sweep (`BREAKING.md`) | **Battle Speed 1, 2, 4** (stopwatch/scenes in `xtask`, triangle sort + `Tank` intra-ship parallelism in `eng-ocean`) + **Wind A3–A4** (standalone cloth solver crate) | Almost zero overlap with `sim.rs`; Breaking d–e has Models 1–5 ready on day 1. |
| **4** | **Battle Speed 3** (helper thread pool in `sim.rs`) → **Breaking f** (mast on land, then hull) | **Models 7**: open boat (`MODELS.md`) + **Models 2b**: wire *"too weak"* check via Rust CLI using Breaking e | Builder 1 lands `sim.rs` thread pool right before mast, without colliding with Builder 2; open boat is ready before Row 5. |
| **5** | **Breaking g–h**: per-instance `walls.rs`/`indoors` holes, `Tank::open_hole`, open-boat flooding (`BREAKING.md`) | **People A1 & A5**: foot-sliding test + stride + leg IK (`eng-bevy/character`), grips & holding (`PEOPLE.md`) | Builder 2 works in `eng-bevy/character` while Builder 1 finishes Breaking g–h in `sim.rs`/`loose.rs`. |
| **6** | **Wind A1, A2, A5** (`eng-env` in `eng-sim`, wind push, sail forces) → **People A2** (pushes + balls hit people via Breaking a's `Blow`) | **Models 8**: whole ship (`MODELS.md`, 4 sub-PRs), tested against Breaking g–h | Clean file split (`sim.rs` vs `tools/cooker`); A2 uses Breaking a's `Blow` cleanly. |
| **Spare** | **Rules door** (draft plan 1) | **Sound & controls in window** (draft plan 2) | Both wait for owner approval; parked `BATTLE-SPEED.md` step 5 waits for ADR-012 review. |
