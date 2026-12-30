# Review: Joints (`docs/specs/JOINTS.md`)

**Verdict: Build it after changes.**

The core architecture is sound, well-measured, and fits `COME-AND-GO.md` cleanly. Every critical risk—exact saving, Jolt's internal constraint order, 4-substep impulse loss, and group-table rebuild cost—was actually tested instead of guessed. Before coding, fix the nine issues below (the first five prevent silent save/determinism bugs or avoidable rewrites).

---

## Findings (most important first)

### 1. Part 9 `OnStep` runs *before* each substep: reading on round 0 double-counts the previous step and can diverge after load
- **Basis:** checked in the code or source (`JOINTS.md:109, 151`; `vendor/oxijolt/src/world.rs:5-13`; Jolt `PhysicsStepListener::OnStep` runs before each collision step).
- **What goes wrong:** In a 4-substep `step_with_collision_steps`, `OnStep` fires before substeps 0, 1, 2, and 3. Before substep 0, Jolt's `GetTotalLambda*` still holds substep 3 of the *previous* step (or `0` after a non-exact load). Summing all four `OnStep` callbacks drops substep 3 of the current step and double-counts substep 3 of the previous step, causing a joint to break on different steps in a live run vs a loaded save. Separately, `JOINTS.md:153` doesn't specify `RwLock` vs `Mutex` for the global world-list lock: a `Mutex` would serialize parallel `PhysicsWorld::step` calls (e.g., parallel tests).
- **Smallest fix:** In Part 9, state: *skip reading on substep 0, read before substeps 1, 2, and 3, and read substep 3 after `step_with_collision_steps` returns.* Use a `RwLock` (read lock during step, write lock on world create/drop) so independent worlds still step in parallel.

### 2. Quiet `set_collision_group` can leave a sleeping crate hanging in mid-air if any collide→no-collide pair isn't woken
- **Basis:** checked in the code or source (`JOINTS.md:119, 150`; `vendor/oxijolt/src/body/properties.rs:284-291, 331-365`).
- **What goes wrong:** `oxijolt`'s `set_collision_group` calls `wake_after_filter_change` specifically because Jolt itself wakes nothing when a collision filter changes (`properties.rs:286-289`). If a sleeping crate rests on a static beam or sleeping door and a quiet table update disables collision between them without waking both, the crate stays asleep hovering in the air. Updating unchanged neighbours (the other 299 doors on a hull) is safe to keep asleep; skipping the wake on the *changed pair* is not.
- **Smallest fix:** In Part 5 and Part 9, tie the quiet setter to an explicit invariant: *only skip the neighbourhood broadphase wake when the caller explicitly wakes both endpoints of every pair whose collide bit changed from true to false, and no other pair's bit flipped.*

### 3. `exact.rs` constraint validation and `sim/save.rs` cross-check can miss silent save corruption
- **Basis:** checked in the code or source (`JOINTS.md:135, 137, 141, 145`; `crates/eng-sim/src/sim/save.rs:170-184`; `vendor/oxijolt/src/state/record.rs:74-75`).
- **What goes wrong:** (a) Jolt's `ConstraintManager::RestoreState` writes no kind tag per constraint, so `Reader::world` cannot tell a `Fixed` (6 floats) from a `Rope` (4 floats) from Jolt's bytes alone; a reordered or edited save misaligns Jolt's non-validating restore. (b) `sim/save.rs:170-184` checks `eng-sim`'s lists against `entries` but never cross-checks `eng-sim`'s solid `JointId`s and endpoints against `World::load`'s joints, allowing silent desync between `eng-sim` and `eng-physics`.
- **Smallest fix:** Pass the ordered list of expected constraint kinds from `Saved::joints` into `Reader::world`, and add a post-`World::load` check in `Sim::resume` verifying 1:1 `JointId` and endpoint `BodyId` agreement.

### 4. Cached center-of-mass and two-sided local frames must update on `change_body` and persist across `Away → Back`
- **Basis:** checked in the code or source (`JOINTS.md:52-53, 89, 93, 100, 136`; `crates/eng-physics/src/world.rs:424-437`; `vendor/oxijolt/src/constraint.rs:11`).
- **What goes wrong:** (a) Jolt's `LocalToBodyCom` constraint frames are relative to center of mass (`constraint.rs:11`). When `change_body` cuts a gate or hull, its CoM shifts (`world.rs:424`); rebuilding joints from a stale cached CoM shifts every hinge anchor by the CoM offset. (b) If an open gate (`+60°`) goes `Away` and comes `Back`, re-deriving `b`'s frame from current poses resets `0°` to `+60°`, shifting limits `[-100°, 100°]` to `[-40°, 160°]`. (c) Cutting a solid body that has a *waiting* (`Away`) joint attached isn't checked or updated until `Back`.
- **Smallest fix:** Store both bodies' local frames in shape-origin space inside `JointDesc`, refresh `Body`'s cached CoM from `built.center_of_mass()` inside `change_body` before re-creating joints, always reuse both saved frames on `Back`, and mark/check waiting joints attached to a changed body.

### 5. Putting joints in `Register` leaks into too many places immediately
- **Basis:** checked in the code or source (`JOINTS.md:81-83`; `crates/eng-sim/src/register.rs:58-92`; `crates/eng-sim/src/sim/coming.rs:531-745`).
- **What goes wrong:** `JOINTS.md:81` sets a rule: *"If more than three places mistake it for a thing, it gets a list of its own."* Today's `sim.rs` and `coming.rs` already have over ten places assuming a `Register` entry is a physical thing (`whereabouts`, `vanish`, `put_away`, `back`, `change`, `object_of`, `person_of`, `Launch`, `Smoke`, `Turn`, `Steer`, `Drive`, `Play`). Every future system (Hands, Minds, Breaking, Fire) will inherit "is this a joint?" guards.
- **Smallest fix:** Put joints in their own `Listed<Joint>` (still using the same `Name` generator and `Sequence` if desired) from Part 3 onward instead of sharing `Register::entries`.

### 6. One `GroupFilterTable` per connected component hits the 4,096 cap and O(N²) rebuild cost on large static worlds
- **Basis:** checked in the code or source (`JOINTS.md:117-120, 187-192`; `vendor/oxijolt/src/collision_group.rs:61-66, 161`).
- **What goes wrong:** Every non-touching joint attached to one fixed ground/quay/fortress body merges into one `GroupFilterTable` (an $N \times N$ upper-triangular bit matrix, ~1 MB at 4,096 bodies). At 1,000 doors, rebuilding already takes 4 ms and loading 58 ms (measured in `JOINTS.md:118, 192`). In a city/fortress on one static terrain body, the 4,097th door is `Refused`. Also, any `touch: false` rope tied to a quay would merge a whole ship's group into the quay's.
- **Smallest fix:** Explicitly require that `touch: true` joints (including ropes) never enter collision groups, and document that large static worlds must split static ground/buildings into separate static bodies (or move to a pair-filter) before hitting 1,000+ joints on one static body.

### 7. Omitting `Part` on `a`/`b` and banning `a == b` breaks the ragdoll reuse promise
- **Basis:** checked in the code or source (`JOINTS.md:51, 247`; `COME-AND-GO.md:22`; `crates/eng-sim/src/register.rs:45, 86`).
- **What goes wrong:** `COME-AND-GO.md:22` already added `Part` (`u32`) to `Register::by_body` so a falling person can own 12 limb bodies under one `Name`. Because `JOINTS.md:51` names only two different `Name`s (`a != b`) with no `Part`, a ragdoll elbow cannot join `(man, 1)` to `(man, 2)` without changing the `Joint` schema and save format, contradicting `JOINTS.md:247` ("through the same door").
- **Smallest fix:** Add `part_a: Part, part_b: Part` (defaulting to `0`, omitted in RON when `0`) to the internal joint description and allow `a == b` when `part_a != part_b`.

### 8. Single-step average force breaking is fragile to timestep and rigid-body shock spikes
- **Basis:** from known practice ([PhysX `PxJoint::setBreakForce`](https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/Joints.html#breakable-joints), [Unity `Joint.breakForce`](https://docs.unity3d.com/Manual/class-HingeJoint.html), [Jolt `Constraint::GetTotalLambdaPosition`](https://jrouwe.github.io/JoltPhysics/class_two_body_constraint.html)).
- **What goes wrong:** Rigid constraints resolve an impact impulse $J$ in one step $\Delta t = 1/60\text{ s}$, producing a force spike $F = J / \Delta t$ that scales inversely with `DT` (as `JOINTS.md:111` measured: 200 kg at 10 m/s → 190,000 N). Heavy ships in rough waves or stacked crates produce 1-frame solver spikes that either snap gates on nudges or force thresholds so high that steady overloads never break them.
- **Smallest fix:** Keep raw per-step `pull`/`bend` in `eng-physics` and the breaking check in `eng-sim` (as designed), and reserve either a 2–3 step overload window or small hinge compliance if the sea trial shows false snaps—never bake breaking into `eng-physics`.

### 9. Cut the 5 cm "hanging in air" heuristic and static broken-rope drawing from Step 2
- **Basis:** checked in the code or source (`JOINTS.md:100, 126, 162, 220`; `crates/eng-sim/src/sim/coming.rs:753`).
- **What goes wrong:** (a) The 5 cm distance heuristic (`:100`, untried) will falsely refuse cuts on chamfered beams or thinned spars, and is explicitly throwaway code until Step 4 (Breaking) gives pieces lasting names. (b) Drawing broken ropes as two dangling catenaries (`:126, :220`) has no lifetime or motion in `Frame` (`:162`), forcing `eng-bevy` to invent dead-rope cleanup and draw stiff vertical strings on a pitching ship.
- **Smallest fix:** Cut the 5 cm heuristic—require explicit `lost_joints`/`Piece::joints` in `Change` (matching `lost_ladders`/`Piece::ladders` in `coming.rs:753`) plus Jolt's 22-size check (`:97`). Let snapped ropes simply disappear in Step 2.

---

## Direct Answers to the Seven Questions

1. **What would force a rebuild later?**
   - **Ragdolls / falling people:** `JOINTS.md:51` (`a != b` with no `Part`) forces a schema/save rewrite (Finding 7).
   - **Large land / cities / fortresses:** One `GroupFilterTable` per static body hits the 4,096 cap and 4 ms/58 ms rebuild/load cost at 1,000+ doors (Finding 6).
   - **Hands / Minds / Breaking:** Sharing `Register` between things and joints forces "is this a joint?" checks into every future system (Finding 5).

2. **Can a save still go wrong without anyone noticing?**
   - **Yes, in three concrete ways:** (a) `Reader::world` not checking each constraint's expected `JointKind` against Jolt's untagged byte stream (Finding 3a); (b) `Sim::resume` not cross-checking `eng-sim`'s solid `JointId`s/endpoints against `World::load` (Finding 3b); (c) `change_body` shifting a body's CoM without updating the cached CoM used to rebuild `LocalToBodyCom` frames, or `Back` re-deriving `b`'s frame instead of reusing both saved frames (Finding 4). Also check that `change_body` marks bodies with re-created joints in `World::known.touched` (`world.rs:431`) so `before_step`/`seen_from` stay in sync.

3. **Breaking on 1-step average pull (1/60 s): good rule? How do other engines handle it?**
   - Acceptable for Step 2 *only* because breaking lives in `eng-sim` and can be tuned without changing `eng-physics` (Finding 8). PhysX, Unity, and Unreal also expose single-step reaction force/torque (`breakForce`/`breakTorque`), and games avoid nudge-snapping by either adding slight joint compliance (as `JOINTS.md:125` already proved for ropes), requiring overload for 2–3 consecutive steps, or accumulating fatigue above a yield threshold.

4. **Ropes (one distance constraint + 3% stretch, drawn curve only): right for mast rigging and cannon rope?**
   - **Cannon breeching rope:** Yes—great 80/20 choice (straight pull, no wrapping, 3% stretch tames the recoil spike).
   - **Mast rigging:** Good for intact standing rigging (shrouds/stays), with two real limits to accept: (a) a cut mast tethered by a shroud will swing through solid bulwarks/rails because the constraint ignores obstacles (`JOINTS.md:126`), and slight length differences among parallel shrouds can overload one shroud first; (b) trimming/furling sails later (`JOINTS.md:22`) will need `longest` adjustable via `Work`.

5. **Part 9 `oxijolt` patch: simpler/safer way? Could skipping neighbourhood wake leave a crate hanging in mid-air?**
   - **Yes, it can leave a crate hanging in mid-air** if the quiet setter ever disables collision between two sleeping bodies without waking both (Finding 2). Guard it with the explicit changed-pair wake rule.
   - **For the step listener:** There is no simpler way without changing `oxijolt-sys` (C++) or changing `COLLISION_STEPS` (which breaks old scenarios). It is safe *if* you fix the substep-0 off-by-one bug and use a `RwLock` instead of a `Mutex` (Finding 1).

6. **Leaving out sliders, hauling in ropes, winches, joints on people—any mistake?**
   - **Sliders, winches, and person-to-object harnesses:** Right to leave out now (`CharacterVirtual` has no rigid body for Jolt constraints).
   - **Hauling in ropes:** Fine to defer, though adding `longest: Option<f64>` to `Work` is tiny (~10 lines) if you want to avoid a save-version bump when sails arrive.
   - **Joints on people's own parts (ragdolls):** Leaving out the ragdoll implementation is right, but omitting `Part` on `a`/`b` now is a mistake (Finding 7).

7. **What should be cut now?**
   - The 5 cm "hanging in air" distance heuristic (`JOINTS.md:100`, Finding 9).
   - Sharing `Register` between things and joints (`JOINTS.md:81-83`, Finding 5).
   - Drawing snapped ropes as two dangling catenaries (`JOINTS.md:126, 220`, Finding 9).
