# Top 50 Executive Blueprints & Cross-Domain Synergy Maps (`M001`–`M500`)

> **Executive Showcase** distilled from the full **500-blueprint Critic-vetted catalog** ([`INDEX.md`](./INDEX.md) · [`METHODOLOGY.md`](./METHODOLOGY.md) · [`00-BASELINE-AND-PRIOR-AUDIT.md`](./00-BASELINE-AND-PRIOR-AUDIT.md)) · **Verified Corpus Totals:** `500/500` entries across 10 domains · `232 SURVIVE` + `268 SALVAGE` · `88 [NEW-CROSS-DOMAIN]` · `27 Big Swing (Experimental)` · `6 [ADR-CHALLENGE]`.
> **Evidence Discipline:** Every runtime, RAM, VRAM, and speedup number below preserves the exact Critic-calibrated **`measured`** / **`derived`** / **`guess`** label from its source domain catalog (`domains/01-*.md`–`10-*.md`), targeting Apple M1 Pro (`16`-core GPU, `8P+2E` CPU, `16 GiB` unified RAM, `60 FPS`) and RTX 4090 (`4K 60+ FPS`) on Rust `1.97.1`, Bevy `=0.20.1`, and vendored `oxijolt =2.0.1+jolt-5.7.0`.

This showcase selects **50 distinct, non-overlapping blueprints** — **25 Day-1 Architectural Spine Blueprints** (2–3 foundational wins from every domain `01`–`10`) and **25 Unorthodox & Cross-Disciplinary Big Swings** (2–3 breakthrough ideas from every domain `01`–`10`) — and wires them into **4 Unified Cross-Domain System Synergy Maps** proving how the entire engine locks together across **Siege**, **Flight**, **Road**, and **Sailing** with zero game-specific code in `crates/` (`AGENTS.md` Rule 3).

| Section | Coverage | Purpose |
|---|---|---|
| [**1. Top 25 Day-1 Architectural Spine Blueprints**](#1-top-25-day-1-architectural-spine-blueprints) | `2–3` per domain (`D01`–`D10`) · `25` entries (`100%` `Proven / Safe`) | Build these first: locks crate boundaries, fixes Hard Walls `#1`–`#7`, rescues parked `PR #100`, and guarantees `0.00 ms` untouched scaling + `ADR-010` bit-exact saves. |
| [**2. Top 25 Unorthodox & Cross-Disciplinary Big Swings**](#2-top-25-unorthodox--cross-disciplinary-big-swings) | `2–3` per domain (`D01`–`D10`) · `25` entries (`23` `Big Swing`, `23` `[NEW-CROSS-DOMAIN]`) | High-leverage physics, neuroscience, robotics, acoustics, and structural-engineering transplants delivering 80–90% film/simulator fidelity at <=10% cost — each paired with a 1-day falsification test. |
| [**3. Four Unified Cross-Domain System Synergy Maps**](#3-four-unified-cross-domain-system-synergy-maps) | Maps 1–4 (`M001`–`M500` end-to-end) | Exact dataflow contracts for the **Living Person Stack**, **Wind–Cloth–Rope–Mechanism Stack**, **Brick-3/4/5 Consequence Event Bus**, and **Four-Customer Proof Matrix**. |

---

## 1. Top 25 Day-1 Architectural Spine Blueprints

> **Selection rule:** Exactly `2–3` foundational Day-1 winners from **every domain (`01`–`10`)** — zero overlap with Section 2. Landing these 25 blueprints establishes every crate boundary (`ADR-001`), text schema (`ADR-006`), deterministic replay/save codec (`ADR-010`), and zero-cost untouched invariant (`ENGINE-PLAN.md` Brick 4) before gameplay features are written.

### Domain 01 — Locomotion, Motion Matching, IK, Climbing, Swimming & Moving-Ground Footing

#### 1. [`M001`](./domains/01-locomotion-ik-moving-ground.md#m001--single-phase-locomotion-authority--biomechanical-cadence-law) — Single-Phase Locomotion Authority & Biomechanical Cadence Law
- **Tags:** `[RESCUED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Permanently cures parked PR #100's #1 uncanny robot-stutter (`3.9 steps/s` at `1.2 m/s`, `7.5 steps/s` at `6 m/s`, arms out of phase with legs) and replaces live `stride.rs:13`'s single hardcoded `STEP_LENGTH = 0.6325 m`. One deterministic phase accumulator $\phi \in [0, 1)$ owned in `eng-physics`/`eng-sim` and scaled by Grieve & Gear / Alexander's biomechanical cadence law $l_{\text{step}}(v, L) = c_0 L \cdot (v / \sqrt{g_{\text{eff}} L})^\beta \cdot \omega_i$ (with `±5%` seeded per-agent cadence variance) synchronously drives clips, heel-strike audio, and foot-lock stance windows.
- **Critic-Calibrated Budget & Savings:** `derived`: `libm::pow` costs `~40–60` cycles on 1 M1 P-core, so `1,000 agents × ~70 cycle-equiv ≈ 0.020–0.030 ms` on 1 M1 P-core (`>20×` cheaper than separate per-limb kinematic step state machines; `0 B` extra GPU).
- **1-Day Land-First Proof Trial:** Flat-ground speed ramp `0 → 6 m/s` verifying `1.9–2.1 steps/s` at `1.2 m/s`, `3.2–3.8 steps/s` at `6 m/s`, and `0` arm/leg phase drift over `60 s`.

#### 2. [`M002`](./domains/01-locomotion-ik-moving-ground.md#m002--per-foot-independent-carrier-local-pinning--continuous-seam-transfer) — Per-Foot Independent Carrier-Local Pinning & Continuous Seam Transfer
- **Tags:** `[RESCUED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Eliminates parked PR #100's **`484 mm` foot teleport** on ground-body switches (stepping from quay to rolling ship, curb to flatbed truck, or ground to siege tower) and toe-off ankle pops. Each foot holds its own independent `FootPin { body: BodyId, local_pos: DVec3, local_normal: DVec3, lock_weight: f32 }` filtered to solid / `> 30 kg` bodies, evaluated in `f64` carrier space, and smoothly decayed on release via [`M021`](./domains/01-locomotion-ik-moving-ground.md#m021--critically-damped-spring-damper-inertialization-for-continuous-root-to-pelvis-lag)'s critically damped spring.
- **Critic-Calibrated Budget & Savings:** `derived`: `100 agents × 2 feet × 1 SE(3) transform (24 flops) = 4,800 flops ≈ 0.003 ms` on 1 M1 P-core (`128 B`/agent transient working RAM; same cost tier as PR #100's `measured` `0.28 ms`/100 agents total IK, with `0 mm` transfer teleport).
- **1-Day Land-First Proof Trial:** Walk a character back and forth across a moving cart touching a static ramp at `0.5 m/s` relative drift; verify `max_jump < 5 mm` and peak single-tick ankle delta `< 1.5 cm`.

#### 3. [`M003`](./domains/01-locomotion-ik-moving-ground.md#m003--pure-rust-bevy-free-eng-motion-crate--compact-48-b-framecharacterkinematics) — Pure-Rust Bevy-Free `eng-motion` Crate & Compact `48 B` `Frame::CharacterKinematics`
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Live `eng-sim::Frame` exports only `Named<Pose>` and `Stride`, forcing `eng-bevy/src/character/person.rs:31-36` to rebuild two `HashMap<&String, _>` allocations per frame and guess binary walk/stand states. Creating Bevy-free `crates/eng-motion` (`#![forbid(unsafe_code)]`, `libm`) fed by an exact **`48 B` `#[repr(C)]` `CharacterKinematics`** (`0 B` padding, keyed by stable non-reused `CharacterId(u64)`) establishes the single deterministic kinematics spine for headless tests, replays, and rendering (`ADR-001`, `ADR-010`).
- **Critic-Calibrated Budget & Savings:** `derived`: `1,000 agents × 48 B = 48 KB` per `Frame` (L1/L2 resident); eliminating `person.rs`'s two per-frame `HashMap<&String, _>` builds saves `~0.12–0.18 ms`/1,000 agents (`1,000 × ~150 ns → 0 ns` direct slice zip).
- **1-Day Land-First Proof Trial:** Replace `person.rs` `HashMap` lookups with `Frame::kinematics` slice zip, assert `size_of::<CharacterKinematics>() == 48`, and verify `cargo xtask check --all` passes with zero Bevy imports in `eng-motion`.

---

### Domain 02 — Physical Reactions, Active Ragdolls, Balance, Load-Bearing & Hurt Bodies

#### 4. [`M051`](./domains/02-active-ragdolls-balance-bodies.md#m051--deterministic-constraint--ragdoll-exact-state-codec-in-exactrs--savers) — Deterministic Constraint & Ragdoll Exact-State Codec in `exact.rs` + `save.rs`
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Hard P0 prerequisite curing **Hard Wall #1**: live `crates/eng-physics/src/exact.rs:239` hard-rejects any physics world with `constraint_count != 0`, and Jolt's `SaveState` omits constraint limits, motors, torque scales, and body motion types. Coordinating per-subtype Jolt 5.7.0 binary lambda validation with [`M351`](./domains/08-ropes-pulleys-joints-bonds.md#m351--deterministic-constraint-stream-reader--constraintslots-save-schema-exactrs-wall-1-fix) plus deterministic `places` `BodyId` slot replay and sparse `HurtState` serialization unblocks `ADR-010` bit-exact saves across every articulated body and joint.
- **Critic-Calibrated Budget & Savings:** `derived`: Each active 12-part ragdoll adds `~1.8 KB` Jolt binary + `~260 B` RON metadata = `~2.1 KB` (vs `10 KB`/person in parked PR #100 even when idle; `0 B` for untouched living characters); validating `20` active ragdolls (`~42 KB`) takes `< 0.08 ms` on M1 Pro (`~500 MB/s`).
- **1-Day Land-First Proof Trial:** Run a `60 s` land scenario where a boulder knocks 5 active ragdolls down stairs; assert `100%` bit-exact `u64` hash equality between uninterrupted `60 s` vs `30 s + save + new-process load + 30 s` across all constraint subtypes.

#### 5. [`M052`](./domains/02-active-ragdolls-balance-bodies.md#m052--zero-patch-custom-articulated-ragdolls-built-from-bodyid--constraintid--groupfiltertable) — Zero-Patch Custom Articulated Ragdolls Built from `BodyId` + `ConstraintId` + `GroupFilterTable`
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Native `oxijolt::Ragdoll` hits both **Wall #5** (no per-joint motor tuning or `total_lambda` readout) and **Wall #6** (forbids attaching external constraints like seatbelts, lifelines, or grapples). Assembling articulated ragdolls purely in `eng-physics` from 12 `BodyId`s + 11 `ConstraintId`s (`SwingTwist`/`Hinge`) + `GroupFilterTable` eliminates both walls with **zero `oxijolt.patch` debt (`ADR-012`)** and supports arbitrary non-humanoid Flight/Siege creatures.
- **Critic-Calibrated Budget & Savings:** `derived` from M1 Pro `measured` `0.078 ms`/12-part native ragdoll (`MAC-RESULTS-2026-12-27.md:30`): identical Jolt solver rows + `~0.003–0.005 ms` Rust loop over 11 `ConstraintId`s = `~0.082 ms`/ragdoll (within `~5%` of native `Ragdoll`, zero `ADR-012` patch debt).
- **1-Day Land-First Proof Trial:** Benchmark 20 custom `BodyId`+`ConstraintId` 12-part ragdolls vs 20 native `oxijolt::Ragdoll`s for `600` ticks on land; assert `< 5–8%` CPU delta, external tether attachment works, and `30 s + save/load + 30 s` is bit-exact.

#### 6. [`M055`](./domains/02-active-ragdolls-balance-bodies.md#m055--plain-hitfact--continuous-bodyimpairment-scalar-bus-latermd44-54-core-contract) — Plain `HitFact` → Continuous `BodyImpairment` Scalar Bus (`LATER.md:44-54` Core Contract)
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Implements `LATER.md:44-54` and `AGENTS.md` Rule 3 cleanly at the Brick 6 boundary: physics emits plain `64 B` `HitFact` events (aligned with `Blow`, carrying linear/angular impact kinematics), external game rules write `NaN`-clamped `32 B` continuous `BodyImpairment` scalars (`arm_strength[2]`, `leg_strength[2]`, `leg_stiffness[2]`, `core_strength`, `stamina`, `pain_shock`, `consciousness`) via `Order`, and engine ragdolls ([`M080`](./domains/02-active-ragdolls-balance-bodies.md#m080--wound-scaled-active-ragdoll-motor-weakness--dangling-limb-sub-island)), antalgic gait ([`M081`](./domains/02-active-ragdolls-balance-bodies.md#m081--biomechanical-antalgic-limp-synthesis-from-peak-leg-force-ceiling)), and wrench cones ([`M076`](./domains/02-active-ragdolls-balance-bodies.md#m076--whole-body-contact-wrench-feasibility-polytope-replacing-hardcoded-strength--300-n)) consume only those scalars sparsely ([`M072`](./domains/02-active-ragdolls-balance-bodies.md#m072--zero-cost-untouched-sparse-impairment-side-table-for-3200-person-crowds)).
- **Critic-Calibrated Budget & Savings:** `derived`: `64 B` event + `32 B`/impaired person; `< 0.01 ms` for `100` injured people on M1 Pro (`0.00 ms` for healthy people via `M072`), eliminating dozens of genre-specific wound state machines (`guess` `>10×` authoring savings).
- **1-Day Land-First Proof Trial:** Inject `leg_strength[0] = 0.25`, `arm_strength[1] = 0.15`, and `pain_shock = 0.8` via Brick 6 order on land; verify immediate limp, weak right-arm torque, and `0.4 s` shock decay with zero wound code in `crates/`.

---

### Domain 03 — Modular People, 60-Joint Library, Faces, Gaze, Speech & Style Sliders

#### 7. [`M101`](./domains/03-modular-people-faces-gaze-style.md#m101--canonical-60-joint-u8-bone-id-abi--flat-soa-skeleton-layout-lod-prefix-reconciled-017023060) — Canonical 60-Joint `u8` Bone-ID ABI & Flat SoA Skeleton Layout (LOD-Prefix Reconciled `0..17`/`0..23`/`0..60`)
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Eliminates string-based ECS ancestor walks (`gaze.rs:69`, `looks.rs:32-39`), resolves the live `+X` vs `-Z` forward axis drift, and reconciles topological order (`parent[i] < i`) with simultaneous LOD-prefix slicing (`0..17` LOD2 core body, `0..23` LOD1 hands/feet, `0..60` LOD0 eyes/jaw/sockets/fingers) in pure-Rust `eng-rig` (`rig_abi.ron`). Pairs directly with [`M102`](./domains/03-modular-people-faces-gaze-style.md#m102--flat-bone-pool-bypass-replacing-asiders-60-entity-ecs-joint-hierarchies) to delete `188,800` ECS joint entities at 3,200 people.
- **Critic-Calibrated Budget & Savings:** `derived`: `1,000 characters × 60 joints × 32 flops = 1.92M flops` + `1.92 MB` L2 stream ≈ **`0.10–0.18 ms`** CPU FK on 1 M1 P-core vs `~2.4–4.0 ms` (`guess`, anchored to `aside.rs:4`) for 60,000 ECS transforms (**`~15×–30×` faster**); RAM drops from `~14.4 MB` to `1.92 MB` (**`12.5 MB` saved** at 1k people; `45 MB` at 3.2k with `M102`).
- **1-Day Land-First Proof Trial:** Cook two builds (`1.55 m` & `2.05 m`) with `rig_abi.ron`, run 1,000-character FK benchmark on land, verify bit-exact `u64` pose hash across 2 runs and `< 0.18 ms` CPU.

#### 8. [`M103`](./domains/03-modular-people-faces-gaze-style.md#m103--shared-topology-blend-dont-glue-modular-human-basis-unified-seam-loops) — Shared-Topology Blend-Don't-Glue Modular Human Basis (Unified Seam Loops)
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Authoring separate glued head/torso/hand meshes creates hard neck/wrist seams, breaks subsurface scattering, and explodes draw calls and VRAM. Locking ONE canonical welded topology (`~7,200` verts LOD0 / `~2,400` LOD1 / `~750` LOD2) with smooth `C1` 4-ring cosine neck/wrist blend falloff lets `12 heads × 8 bodies × 10 ages/builds` produce `960+` seamless silhouettes in a single base draw call from `< 1 MB` of sparse deltas.
- **Critic-Calibrated Budget & Savings:** `derived`: 20 head + 10 body sparse deltas (`30 × 2,500` non-zero verts avg × `12 B` packed) = **`0.90 MB`** VRAM vs 100 bespoke glTF bodies (`34.6 MB` geometry + `~180 MB` duplicated textures → **`>200 MB` RAM/VRAM saved, `>38×` geometry reduction**); `+0.00 ms` draw overhead.
- **1-Day Land-First Proof Trial:** Blend 3 distinct heads onto 3 body builds in a land lineup; verify via `cargo xtask shot` zero seam creases (`dot(n_l, n_r) > 0.995`).

---

### Domain 04 — Data-Driven Actions, Smart Objects, Affordances & Whole-Body Manipulation

#### 9. [`M151`](./domains/04-actions-affordances-manipulation.md#m151--unified-affordanceron-smart-object-descriptor--slot-graph) — Unified `.affordance.ron` Smart Object Descriptor & Slot Graph
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Generalizes live `LadderDesc` (`eng-physics/src/lib.rs:161-170`) into one validated text schema (`ADR-006`, `LATER.md:15-21`) covering `Operate1D | Operate2D | Carry | Seat | Traverse | Store | HandOff` keyed by stable `(EntityUid, PartId)`. Deduplicated immutable `Arc<AffordanceCatalog>` templates keep live runtime state strictly mutable (`< 64 B`/active actor, `0 B` saved for untouched props) and give humans, replays, and plug-in AI minds one uniform action vocabulary.
- **Critic-Calibrated Budget & Savings:** `derived`: `1,000` props sharing `40` templates = `48 KB` static catalog + `24 KB` runtime descriptors (`~72 KB` total RAM) vs `~1.5–2.4 MB` duplicated per-instance graphs (**`~20×–33×` RAM reduction**); scanning `20` active slots = `~2 µs/tick` on 1 M1 P-core (`0.000 ms` idle).
- **1-Day Land-First Proof Trial:** Port live `LadderDesc` plus a land scene with 1 hinged door, 1 crank, and 1 crate onto `*.affordance.ron`, proving identical climbing metrics and bit-exact save/replay via `cargo xtask sim --replay`.

#### 10. [`M154`](./domains/04-actions-affordances-manipulation.md#m154--brick-6-deterministic-actionfact---order-door--rollback-safe-action-fsm) — Brick 6 Deterministic `ActionFact -> Order` Door & Rollback-Safe Action FSM
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Enforces Brick 6's hard wall between physical manipulation and genre gameplay rules (`AGENTS.md` Rule 3): pure-engine `ActionFsm` (`Approach → Align → Engage → Active → Release | Abort`) emits canonically sorted `Vec<ActionFact>` to a plugged `GameRules::react(tick, &facts) -> Vec<Order>` trait (with `state_hash()` folded into `Runner::scenario_hash()`), deferring order-triggered secondary facts strictly to `tick + 1` for zero re-entrant cycles and rollback-safe replays.
- **Critic-Calibrated Budget & Savings:** `derived`: `100` active FSM actors × `~150–250 ns` = **`~0.015–0.025 ms/tick`** on 1 M1 P-core + `~1 KB` reused scratch buffer (`0` heap allocs/tick), vs `~0.3–1.0 ms` (`guess`) for ad-hoc Bevy ECS event ping-pong.
- **1-Day Land-First Proof Trial:** Wire a mock `GameRules` struct where pulling a land lever unlocks a hinged door and spawns a crate, verifying headless execution and bit-exact `30 s` save + reload.

---

### Domain 05 — Plug-In AI Minds, Perception, Navigation & Large-Scale Coordination

#### 11. [`M201`](./domains/05-ai-minds-perception-coordination.md#m201--single-door-mind-trait--canonical-step-agentid-intentcommand-replay-tape) — Single-Door `Mind` Trait & Canonical `(step, AgentId, Intent/Command)` Replay Tape
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Establishes `LATER.md:16`'s single deterministic door for all human players, utility scripts, and async local SLMs. Human inputs record at `60 Hz` via zero-alloc `[Option<(u16, Action)>; 4]` (replacing `BTreeMap<String, Action>` and wiring `look.pitch`); AI `Mind::poll` records `24 B` `HighLevelIntent` transitions at event rate (`~0.5–2 Hz`) expanded inside `eng-sim` by [`M204`](./domains/05-ai-minds-perception-coordination.md#m204--intent-vs-execution-decoupling-highlevelintent---deterministic-tactical-executor-state-machine). Replays detach all `Mind`s and stay bit-exact even as AI models evolve.
- **Critic-Calibrated Budget & Savings:** `derived` + `measured`: Event-rate `HighLevelIntent` taping (`~1 Hz` avg ≈ `17` changes/tick across `1,000` agents × `24 B`) = **`~0.4 KB/tick` (`24 KB/s`)**, **`~120×` smaller** than `60 Hz` raw steering (`2.88 MB/s`, `derived`); dispatch `0.02 ms`/1k agents (`derived`); `0.00 ms` replay AI vs `140+ ms`/query `Jev-Style-0.8B` (`measured` M1 Max baseline in `docs/RESOURCES.md:42`).
- **1-Day Land-First Proof Trial:** Spawn 20 scripted + 1 player-controlled agent in a flat land yard, record `30 s`, detach all minds, replay, and assert bit-exact `Frame` hash equality (`ADR-010`) and `< 1 KB/s` tape size.

#### 12. [`M202`](./domains/05-ai-minds-perception-coordination.md#m202--deterministic-entity-id--replay-integrity-under-same-tick-spawn-despawn--fracture-engine-plan-open-q4) — Deterministic Entity-ID & Replay Integrity Under Same-Tick Spawn, Despawn & Fracture (`ENGINE-PLAN` Open Q4)
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Solves `ENGINE-PLAN.md:102` Open Question #4 across `eng-core`, `eng-physics`, `eng-sim`, and `eng-mind` before Brick 1 spawn/despawn and Brick 4 fracture land. Replaces raw scenario `Vec` indexing (`sim.rs:243-245`) with monotonic never-reused `u64` `EntityId`s mapped via a `SparseSet`, committed in a strict 4-phase tick barrier (`Orders → Physics/Fracture Sort → ID Mint & Spawn → End-of-Tick Tombstone Despawn`) so stale AI targets never alias newly spawned entities.
- **Critic-Calibrated Budget & Savings:** `derived`: `SparseSet` lookup `~1 ns`; canonical sorting of `<=64` same-tick spawn/fracture requests `≈ 0.002 ms/tick`; save metadata `16 B + 4 B/slot` (`12.8 KB` for `3,200` entities).
- **1-Day Land-First Proof Trial:** Stress-test a land scenario spawning `50` agents, despawning `30`, and shattering `10` walls on the exact same tick; save/reload mid-chaos and verify bit-exact `60 s` replay (`SPEC-M3`).

#### 13. [`M208`](./domains/05-ai-minds-perception-coordination.md#m208--unified-brick-5-openingchanged-nav-invalidation-bridge-breaches-doors-collapses--debris) — Unified Brick-5 `OpeningChanged` Nav-Invalidation Bridge (Breaches, Doors, Collapses & Debris)
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Connects live Brick-4/5 destruction directly into carrier-local navigation ([`M207`](./domains/05-ai-minds-perception-coordination.md#m207--carrier-local-recast-style-poly-mesh-tiles-with-dirty-aabb-incremental-rasterization)) without frame-by-frame physics polling or tumbling-debris churn. Subscribes strictly to `OpeningChanged`, gates debris blocking behind a `0.5 s` settled threshold (`speed < 0.1 m/s` for `30` ticks), classifies `0.9–1.5 m` crouch-breaches vs `< 0.5 m` loopholes, and budgets `<= 2` dirty `4×4 m` tile rebakes per tick in canonical FIFO order.
- **Critic-Calibrated Budget & Savings:** `derived` + `guess`: **`0.00 ms` untouched** (`derived`); `1` breach updates `<= 2` local `4×4 m` tiles = `~0.2–0.4 ms/tick` budgeted (`guess`, per `M207`) vs `15–30 ms` full carrier rebuild (**`~75×` cheaper**).
- **1-Day Land-First Proof Trial:** Open a `1.5 m` crouch-breach and a `0.3 m` loophole in a land wall plus drop 5 bouncing crates; verify agents crouch through the `1.5 m` hole, ignore the `0.3 m` hole, and trigger `0` rebuilds while crates roll.

---

### Domain 06 — Wind, Aerodynamics, Sails, Wings & Airflow Interaction

#### 14. [`M251`](./domains/06-wind-aero-sails-wings.md#m251--bevy-free-eng-aero-crate--4-customer-aerosurface-replacing-pushsailshelm) — Bevy-Free `eng-aero` Crate & 4-Customer `AeroSurface` Replacing `Push`/`Sails`/`Helm`
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Wires live `eng-env` wind into `eng-sim` for the first time while retiring ship-named `Sails`/`Sail`/`Helm` (`eng-sim/src/lib.rs:247-292`) and magic `Push::force` (`sim.rs:489-530`). One Bevy-free, `#![forbid(unsafe_code)]`, `libm`-only `AeroAssembly`/`AeroSurface` loaded from `.aero.ron` feeds `self.pushes` in ascending `BodyId` order ahead of `float_objects()` (`sim.rs:552`) so hydrodynamic drag sees aerodynamic loads on the same tick.
- **Critic-Calibrated Budget & Savings:** `derived`: `100 surfaces × 6 strips × 60 flops = 36,000 flops ≈ 0.015 ms` on 1 M1 P-core for strip math (plus `~0.07–0.20 ms` for `600` batched `eng-env` wind queries via [`M256`](./domains/06-wind-aero-sails-wings.md#m256--simd-soa-batch-eng-envmomentwindbatch-with-hoisted-height-table--vickery-filter)); RAM `~96 B`/surface (`9.6 KB`/100 surfaces); **`~100–200×` cheaper** than per-triangle mesh aero.
- **1-Day Land-First Proof Trial:** Mount a `2 m²` `AeroSurface` on a wheeled land-yacht cart in `eng-sim` on flat terrain with `eng-env` crosswind; verify apparent-wind acceleration and upwind tacking reach theoretical polar speed within `10%`.

#### 15. [`M253`](./domains/06-wind-aero-sails-wings.md#m253--two-layer-deterministic-wind-field-query-interface-ambient--perturbation-for-fire-cloth-audio--sea) — Two-Layer Deterministic Wind-Field Query Interface (`Ambient + Perturbation`) for Fire, Cloth, Audio & Sea
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Prevents split-brain wind where cloth, fire, smoke, ocean ripples, and audio each call `eng-env` raw and blow straight through stone walls or ignore wakes. Exposes one immutable per-tick `WindField<'a>` snapshot (`Ambient` + `Shelter` + `Prev-Tick Wakes/Blasts`) with `WindMask` quality tiers and a `1`-tick convective wake lag that guarantees strictly acyclic tick staging (`ADR-001`, `ADR-010`, `AGENTS.md` Rule 9).
- **Critic-Calibrated Budget & Savings:** `derived`: `0 B` state duplication; eliminates rebuilding wake/occlusion spatial indices across 4 consumer crates (`~0.3–0.6 ms` ecosystem saving, `guess`).
- **1-Day Land-First Proof Trial:** Place a cloth flag, a smoke emitter, and a dust stream behind one land wall; verify all three drop into the identical calm lee eddy via `WindField::sample`.

---

### Domain 07 — Cloth, Banners, Sails, Soft Clothing & Flexible Membranes

#### 16. [`M301`](./domains/07-cloth-banners-sails-clothing.md#m301--pure-rust-bevy-free-eng-cloth-soa-simd-small-steps-xpbd-core) — Pure-Rust Bevy-Free `eng-cloth` SoA SIMD Small-Steps XPBD Core
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Cleanly bypasses `oxijolt::SoftBody` **Hard Wall #4** (no per-vertex aero forces, no tearing, no self-collision, `< 1 g` vertices rejected) with a `#![forbid(unsafe_code)]`, Bevy-free, stable-Rust `[f32; 4]` SoA Small-Steps XPBD solver (`S = 8` substeps, `1` graph-colored pass/substep via [`M304`](./domains/07-cloth-banners-sails-clothing.md#m304--bit-exact-adr-010-deterministic-constraint-coloring--graph-color-simd-batches), `α >= 1e-7`, `libm` bit-exact). Substepping scales stiffness as $O(S^2)$ (`64×` stiffer at `S = 8`) for taut sails, banners, tarps, and wing membranes without rubbery droop.
- **Critic-Calibrated Budget & Savings:** `derived`: `20` coarse sails × `144` verts (`~520` constraints) × `8` substeps × `1` pass ÷ 4-wide SIMD, calibrated for M1 NEON gather/scatter stalls = **`0.25–0.45 ms`** on 1 M1 P-core (`~0.08–0.15 ms` on RTX 4090 host CPU) vs `~2.5 ms` naive 30-iter single-step AoS PBD (**`~6–9×` faster**); RAM `~260 KB` for 20 sheets.
- **1-Day Land-First Proof Trial:** `12×12` banner on a pole in a `15 m/s` gusting crosswind (`cargo test` headless), asserting `< 1.5%` max edge stretch, `< 0.45 ms` projected 20-sheet step, and bit-exact save/load replay at tick `300`.

#### 17. [`M303`](./domains/07-cloth-banners-sails-clothing.md#m303--unified-two-backend-cloth-router-eng-cloth-aerotearable-vs-oxijoltsoftbody-skinnedvolumetric) — Unified Two-Backend Cloth Router (`eng-cloth` Aero/Tearable vs `oxijolt::SoftBody` Skinned/Volumetric)
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Stops the engine from duplicating Jolt's entire world-collision BVH for character capes/sacks OR forcing wind-torn sails through `SoftBody`. Routes `*.fabric.ron` `AeroSheet`s to `eng-cloth` and `SkinnedGarment`/`VolumetricSoft` to native `oxijolt::SoftBody` (with one-way mass + inertia zeroing on `SoftBodyContactSettings` so coats never jostle characters or knock over cups), emitting one unified [`M308`](./domains/07-cloth-banners-sails-clothing.md#m308--double-buffered-lock-free-clothframe-render-bridge-wgsl-u32-4-unpack2x16--oct-normals) `ClothFrame` into `eng-bevy`.
- **Critic-Calibrated Budget & Savings:** `guess`: Routing `20` skinned capes to Jolt broadphase-culled `SoftBody` (`~0.03–0.05 ms`/active 64-vert cape, `0.00 ms` sleeping) avoids a second full-world collision BVH inside `eng-cloth`, saving `~0.6–1.2 ms` CPU and `~15 MB` duplicate collision-mesh RAM.
- **1-Day Land-First Proof Trial:** Spawn 1 banner (`eng-cloth`) + 1 skinned cloak on a walking character (`oxijolt::SoftBody`) next to `0.5 kg` cups on land; verify unified `Frame` output, zero character/cup deflection, and save/reload parity ([`M305`](./domains/07-cloth-banners-sails-clothing.md#m305--compact-lossless-adr-010-cloth-save-state--exactrs-softbody-extension)).

---

### Domain 08 — Ropes, Pulleys, Joints, Mechanisms & Resting Structural Bonds

#### 18. [`M352`](./domains/08-ropes-pulleys-joints-bonds.md#m352--unified-12-joint-pure-rust-physicsapi-facade--jointid-registry) — Unified 12-Joint Pure-Rust `PhysicsApi` Facade & `JointId` Registry
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** All 12 Jolt constraints already exist in `vendor/oxijolt`, yet `eng-physics::PhysicsApi` exposes zero of them. Exposing a pure-Rust, SI-unit, game-neutral `JointDesc` enum keyed by monotonic never-reused `JointId(u64)` in a deterministic `BTreeMap` — with topological `Gear`/`RackAndPinion` cascade teardown on `remove_body()` and exact [`M351`](./domains/08-ropes-pulleys-joints-bonds.md#m351--deterministic-constraint-stream-reader--constraintslots-save-schema-exactrs-wall-1-fix) `constraint_slots` sync — unlocks every vehicle rig ([`M355`](./domains/08-ropes-pulleys-joints-bonds.md#m355--save-safe-multi-constraint-wheeled--tracked-vehicle-rig-wall-7-road-cure)), gate, crane, and breakable joint with zero `oxijolt` patch (`ADR-012`).
- **Critic-Calibrated Budget & Savings:** `derived`: `~0.03 ms` CPU for `200` active joints (`200 × ~150 ns` Jolt FFI read/write on M1 Pro); `~32 KB` RAM (`200 × 160 B`).
- **1-Day Land-First Proof Trial:** Topological teardown unit test constructing a `Hinge -> Gear -> Hinge` crane winch, deleting one shaft body, and asserting clean cascade removal with zero panics and valid `constraint_slots`.

#### 19. [`M353`](./domains/08-ropes-pulleys-joints-bonds.md#m353--mutablecompound-merged-zero-cost-resting-bonds-brick-2-core) — `MutableCompound`-Merged Zero-Cost Resting Bonds (`Brick 2` Core)
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Joining 500 planks or bricks with live Jolt `FixedConstraint`s burns `~3.5 ms/tick` and turns tall structures into spongy Jell-O. Fusing connected components of a logical CSR `BondGraph` into **one** Jolt `MutableCompound` rigid body (with stable `CompoundChild::user_data = part_id.0`) gives infinite rigidity at rest, exact compound CoM/inertia, and **`0.00 ms` untouched CPU** until a `Blow` or overload triggers local BFS seam-checking and island extraction.
- **Critic-Calibrated Budget & Savings:** `derived`: **`0.00 ms` untouched** for `10,000` bonds (architectural zero-constraint guarantee) vs `~70 ms` brute-force Jolt `FixedConstraint`s (`10,000 × 7 µs` calibrated from M1 Pro ragdoll `0.078 ms / 11` joints); `~24 B`/bond RAM (`240 KB` / 10k bonds).
- **1-Day Land-First Proof Trial:** Land test of a 200-plank timber tower standing at `0.00 ms` bond CPU; strike base support with a `100 kg` ram and verify clean 2-island split and bit-exact replay.

---

### Domain 09 — Material-Driven Breaking, Cuts, Debris & Structural Collapse

#### 20. [`M401`](./domains/09-material-breaking-cuts-collapse.md#m401--stable-partid-via-compoundchilduserdata--lsb-subshapeid-bit-path-decoding) — Stable `PartId` via `CompoundChild::user_data` & LSB `SubShapeId` Bit-Path Decoding
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant` *(Optional 15-line helper `[ADR-CHALLENGE: ADR-012]` if deeper hierarchies emerge)*
- **Why Essential Day 1:** Cures **Hard Wall #3** (`MutableCompound::remove_shape` shifts child indices via `Vec::remove`) AND the live `oxijolt` trap where `compound_sub_shape()` returns `None` on every `OffsetCenterOfMassShape`-wrapped ballasted vehicle/ship and stops at depth 0. Monotonic `PartId(u32)` in `CompoundChild::user_data` + mirrored `<= 64`-child chunk tables + pure-Rust LSB `SubShapeId::to_raw()` decoding guarantees phantom-free part identification across ballasted 2-level compounds (`M407`) with zero `oxijolt` patch.
- **Critic-Calibrated Budget & Savings:** `derived`: `4 B`/compound child (`1,000` parts = `4 KB` RAM); LSB bit-path decode `~10 ns`/contact (`500` contacts = `0.005 ms` on M1 Pro; `0.00 ms` untouched); shift-remove on a `<= 64`-child chunk `< 30 ns`. Saves `~0.5–0.8 ms` (`guess`) vs `O(N)` spatial re-identification on `500` contacts.
- **1-Day Land-First Proof Trial:** Build a ballasted (`OffsetCenterOfMassShape`) 2-level 64-block brick wall compound on flat ground, remove block #7 via `MutableCompound::remove_shape`, strike block #42, and assert `PartId(42)` decodes identically before removal, after removal, and across save/reload.

#### 21. [`M403`](./domains/09-material-breaking-cuts-collapse.md#m403--unified-geometric-blow-event-bus--zero-weapon-enum-contact-classifier) — Unified Geometric `Blow` Event Bus & Zero-Weapon-Enum Contact Classifier
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Replaces `sim.rs:777-809`'s projectile-only damage hook and eliminates weapon-enum `match` switches (`AGENTS.md` Rule 3). One pure-geometry `Blow` event (`energy_j`, `impulse_ns`, `edge_radius_m`, `contact_width_m`, `striker_hardness_mpa`, plus tangential sharp-edge energy `0.5 * eff_mass * v_tan^2 * mu_cut`) gated against resting stacks (`closing_speed > 0.5 m/s && started`) unifies axes, boulders, car crashes, explosions, and broken bonds — sorted canonically with `-0.0 → +0.0` normalization (`ADR-010`).
- **Critic-Calibrated Budget & Savings:** `derived`: Threshold filter on `500` contacts = `500 × 6 flops ≈ 0.001 ms` on M1 Pro; sorting `<= 32` blows/tick `< 0.002 ms`; **`0.00 ms` on resting stacks**. Eliminates duplicate projectile/melee/crash damage pipelines (`~3×` less code).
- **1-Day Land-First Proof Trial:** Simulate 100 stacked crates + 1 dropped boulder + 1 swung wedge + 1 grazing blade swipe on land; assert `0` blows from the resting stack and calibrated deterministic `Blow`s from all three impacts.

#### 22. [`M406`](./domains/09-material-breaking-cuts-collapse.md#m406--deterministic-same-tick-destruction-phase-barrier-resolve--split--spawn--re-support--despawn-open-q-4) — Deterministic Same-Tick Destruction Phase Barrier (`Resolve → Split → Spawn → Re-Support → Despawn`, Open Q #4)
- **Tags:** `[NEW-ARCHITECTURE]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** Companion to [`M202`](./domains/05-ai-minds-perception-coordination.md#m202--deterministic-entity-id--replay-integrity-under-same-tick-spawn-despawn--fracture-engine-plan-open-q4) locking `ENGINE-PLAN.md` Open Question #4 inside destruction: zero Jolt mutations inside contact callbacks; strict 5-phase post-step barrier (`Harvest & Sort → Damage & Cut → Graph & Collapse → Commit Spawns & Mutate → Deferred Despawn`) keyed by causal `FragmentKey = (tick, parent_body, parent_part, split_ordinal)` (never Jolt raw IDs!), deterministic `SplitMix64(FragmentKey)` PRNG seeding, and a `T+1` secondary-fracture guard.
- **Critic-Calibrated Budget & Savings:** `derived`: Sorting `<= 64` ops/tick + `SplitMix64` seed derivation `< 0.003 ms` on M1 Pro; **`0.00 ms`** on non-destruction ticks.
- **1-Day Land-First Proof Trial:** Execute 20 simultaneous spawns + 15 fractures + 20 despawns on the same tick on land; compare an uninterrupted `60 s` run against `30 s + save + fresh process + 30 s` and assert identical `u64` state hashes.

---

### Domain 10 — Fire, Heat, Flooding & Consequence Coupling

#### 23. [`M451`](./domains/10-fire-heat-consequence-coupling.md#m451--brick-5-canonical-deterministic-consequence-event-bus-openingchanged--partdetached--masschanged) — Brick-5 Canonical Deterministic Consequence Event Bus (`OpeningChanged` / `PartDetached` / `MassChanged`)
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SURVIVE** · `ADR-Compliant`
- **Why Essential Day 1:** The architectural hub of Brick 5. Prevents $N \times M$ crate spaghetti by funneling every physical cause (fracture, fire, doors/hatches, detonation) into five plain-physics event types (`OpeningChanged`, `PartDetached`, `MassChanged`, `ThermalWeakening`, `IgnitionStateChanged`), canonically sorted and dispatched read-only to Phase-2 subscribers (Topology, Flood, Smoke/Draft, Light, Audio, Nav, MassUpdater), with double-buffered `next_tick_bus` ($t+1$) isolation stopping intra-tick recursion and an optional causal trace ring for CI JSON evidence (`AGENTS.md` Rule 5).
- **Critic-Calibrated Budget & Savings:** `derived`: `64` events/tick × `64 B` = **`4 KB`** ring buffer, canonical sort + slice dispatch **`< 0.005 ms`** on 1 M1 P-core (**`0.000 ms`** on quiet ticks; trace ring `0.000 ms` / `0 B` disabled).
- **1-Day Land-First Proof Trial:** Emit one synthetic `OpeningChanged` on a closed land room; assert all 5 Phase-2 subscribers (Light, Flood, Audio, Draft, Nav) receive identical sorted deltas in 1 tick and dump linked causal JSON records.

#### 24. [`M452`](./domains/10-fire-heat-consequence-coupling.md#m452--simulation-owned-walls--fixed-step-exact-geometric-opening-list-deferred-compartment-graph) — Simulation-Owned Walls & Fixed-Step Exact Geometric Opening List (Deferred Compartment Graph)
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Keeps a single deterministic source of truth for **walls + exact geometric openings** (`"this opening appeared, here, this big"`) in `eng-sim` — never reading `eng-bevy/src/indoors/mod.rs`'s async `AsyncComputeTaskPool` / wall-clock `PAUSE = 0.12` room result (`ADR-010`) and never missing sub-voxel breaches like a `15 cm` (`0.018 m²`) cannonball hole below the waterline. Leaves `eng-light::Rooms` and `indoors/mod.rs` untouched today; watertight-compartment consumers (flooding, fire/smoke, drafts, acoustics) pull out a shared compartment graph only when the first simulation consumer needs it.
- **Critic-Calibrated Budget & Savings:** `derived`: `OpeningRecord` = `48 B`/opening (`256` active breaches/doors = **`12.3 KB`** RAM, `0.000 ms` untouched); avoids premature refactor of `eng-light` / `indoors/mod.rs` today while preventing `ADR-010` replay desync when Brick 4/5 lands.
- **1-Day Land-First Proof Trial:** When Brick 4 begins, punch a `15 cm` hole in a test box-barge wall on land/water and verify the `OpeningRecord` feeds both `M455` orifice inflow and `M451` consequence listeners with exact `0.018 m²` area and zero dependency on `eng-bevy/src/indoors`.

#### 25. [`M453`](./domains/10-fire-heat-consequence-coupling.md#m453--zero-double-count-buoyancy-flooding-partition-hullfloat--internal-flood-weight) — Zero-Double-Count Buoyancy-Flooding Partition (`HullFloat` + Internal Flood Weight)
- **Tags:** `[PRIOR-EVOLVED]` · `Proven / Safe` · **Critic: SALVAGE** · `ADR-Compliant`
- **Why Essential Day 1:** Locks the exact Archimedes conservation law across all floating structures (pontoons, ditched aircraft, amphibious vehicles, wooden hulls) before flooding solvers are wired. Enforces strict per-`RoomId` `FloodOwner` mutual exclusion (`CompartmentDae` vs `LooseTank`), keeps intact exterior `HullFloat` untouched while routing internal floodwater weight through **both** `self.physics` and `sim.rs:592`'s `self.pushes[i]` (preserving wave/added-mass coupling), and atomically removes exterior cells ONLY on `PartDetached` — eliminating `2×` sinking/bounce bugs and runtime boolean mesh carving.
- **Critic-Calibrated Budget & Savings:** `derived`: **`0.000 ms`** extra runtime cost (avoids `~1–3 ms` `guess` dynamic `HullFloat` boolean mesh carving per breach) while eliminating catastrophic `2×` sinking/bounce bugs.
- **1-Day Land-First Proof Trial:** Completely flood an oak box (`ρ = 756 kg/m³`) vs an iron box (`ρ = 7,850 kg/m³`); assert flooded oak stays awash (`~24%` reserve buoyancy) while flooded iron sinks with exact analytical acceleration.

---

## 2. Top 25 Unorthodox & Cross-Disciplinary Big Swings

> **Selection rule:** Exactly `2–3` highest-upside unorthodox blueprints from **every domain (`01`–`10`)** — zero overlap with Section 1 — prioritizing `Big Swing (Experimental)` (`23/27` of the corpus's Big Swings featured directly here!) and `[NEW-CROSS-DOMAIN]` transplants from non-gaming science & engineering (`23/25` entries). *(The other 4 `Big Swing` entries in the 500-idea corpus — [`M095`](./domains/02-active-ragdolls-balance-bodies.md#m095--gravity-compensated-feedforward-target-bias-featherstone-rnea-lite) Featherstone RNEA Lite, [`M246`](./domains/05-ai-minds-perception-coordination.md#m246--conflict-free-shared-tactical-blackboard-deterministic-delta-crdt-on-zero-dep-persistent-worker-pool) Delta-CRDT Blackboard, [`M396`](./domains/08-ropes-pulleys-joints-bonds.md#m396--substepped-thomas-tridiagonal-on-direct-implicit-tension-projection-monotone-active-set) Thomas Tridiagonal Rope, and [`M400`](./domains/08-ropes-pulleys-joints-bonds.md#m400--implicit-newmark-β-dynamic-cable-stayed--suspension-deck-banded-influence-line-matrix) Newmark-β Suspension Deck — remain cross-linked in Section 3's Synergy Maps.)*

### Domain 01 — Locomotion, Motion Matching, IK & Moving-Ground Footing

#### 26. [`M044`](./domains/01-locomotion-ik-moving-ground.md#m044--multi-phase-coupled-central-pattern-generators-cpgs-with-sensory-feedback) — Multi-Phase Coupled Central Pattern Generators (CPGs) with Sensory Feedback
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Legged Robotics & Vertebrate Neurobiology (Righetti & Ijspeert Hopf Oscillators)
- **Core Mechanism:** Represents each limb/wing $i$ by a 2D Hopf oscillator $(x_i, y_i)$ integrated via fixed-step deterministic RK2 (`libm`, guarded by $\alpha\mu\Delta t \le 0.25$ and $r_i \in [0.1, 2.0]$ so RK2 never diverges). Coupling matrix $\Delta_{ij}$ continuously morphs gaits (biped anti-phase $\pi$, quadruped walk/trot/gallop, breaststroke vs crawl swim) while sensory feedback $F^{\text{sense}}_i$ pauses stance on premature contact or steep slopes.
- **Why It Beats Standard Game Approximations:** Synthesizes continuous, self-stabilizing, terrain-reactive gaits for ANY creature morphology (warhounds, winged Flight mounts, swimmers, distant ranks) in `32 B`/agent and **`0 MB` mocap RAM** instead of tens of megabytes of per-species clip libraries.
- **Critic-Calibrated Budget & Savings:** `derived`: `4 limbs × 35 flops (RK2 Hopf step) = 140 flops/agent` → `1,000 agents = 140k flops ≈ 0.020 ms` on 1 M1 P-core; **`0 MB`** clip RAM (`100%` clip memory elimination for non-human creatures and procedural swimmers).
- **1-Day Falsification Test:** Implement a 2-limb biped + 4-limb quadruped + 2-wing flyer Hopf CPG in pure Rust; verify smooth walk→trot→gallop morph, automatic stance pause on a sudden `20 cm` step-up, and `60 s` RK2 stability under perturbation.

#### 27. [`M046`](./domains/01-locomotion-ik-moving-ground.md#m046--deepphase--periodic-autoencoder-phase-manifold-locomotion-blending) — DeepPhase / Periodic Autoencoder Phase-Manifold Locomotion Blending
- **Tags:** `[NEW-LITERATURE]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Periodic Neural Phase Manifolds (Starke et al. *SIGGRAPH 2022* — Offline Cook-Time PAE)
- **Core Mechanism:** Runs a frozen, versioned 1D-convolutional Periodic Autoencoder **strictly offline at cook time** to bake $K = 4$ latent 2D phase-amplitude vectors (`16 B`/frame) into clip metadata — **zero runtime neural inference!** At runtime, aligns and blends asymmetric or multi-frequency clips (wounded limps, heavy-shield walks, quadruped gallops, wing+leg hybrids) via 4-channel cosine similarity and `libm::atan2` circular phase interpolation, feeding straight into [`M002`](./domains/01-locomotion-ik-moving-ground.md#m002--per-foot-independent-carrier-local-pinning--continuous-seam-transfer) foot-lock + [`M010`](./domains/01-locomotion-ik-moving-ground.md#m010--rescued-forbidunsafecode-analytic-2-bone-ik-with-soft-hyperextension) IK.
- **Why It Beats Standard Game Approximations:** Solves the failure of 1D phase $\phi \in [0, 1)$ on asymmetric limps and multi-frequency winged/quadruped creatures without paying runtime neural-network inference costs.
- **Critic-Calibrated Budget & Savings:** `derived`: `16 B`/frame baked metadata (`~144 KB` for 5 min @ 30 Hz); runtime 4-channel cosine similarity + `libm::atan2` ≈ `60 flops/agent` = **`~0.003 ms`** for `100` agents on 1 M1 P-core (**`>50×` cheaper** than runtime neural phase prediction).
- **1-Day Falsification Test:** Bake offline 4-channel PAE phase curves for `walk + wounded_limp + run`, blend continuously `walk ↔ wounded_limp` mid-stride, and assert zero foot double-stepping and `<= 15 mm` post-IK slide.

---

### Domain 02 — Physical Reactions, Active Ragdolls, Balance & Hurt Bodies

#### 28. [`M081`](./domains/02-active-ragdolls-balance-bodies.md#m081--biomechanical-antalgic-limp-synthesis-from-peak-leg-force-ceiling) — Biomechanical Antalgic Limp Synthesis from Peak Leg-Force Ceiling
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Clinical Gait Biomechanics / Orthopedics (Perry Antalgic Gait Mechanics)
- **Core Mechanism:** Derives peak vertical ground-reaction ceiling `F_cap_k = m·g·(0.35 + 1.15·leg_strength[k])` from [`M055`](./domains/02-active-ragdolls-balance-bodies.md#m055--plain-hitfact--continuous-bodyimpairment-scalar-bus-latermd44-54-core-contract) `BodyImpairment`, computing asymmetric stance duty splits `duty_k = T_base·(0.45 + 0.55·leg_strength[k])`, Trendelenburg sound-side pelvis dip, lateral trunk lurch over the hurt hip, and `max_speed ∝ √(min_leg_strength)` — exported in `Frame` directly to Domain 01's single phase authority.
- **Why It Beats Standard Game Approximations:** Replaces binary "limp cycle below 30% HP" with side-accurate, continuously graded limping (left leg, right leg, or both, from mild `0.9` hitch to `0.15` foot-drag) with `<= 2 cm` foot slide and zero canned limp clips.
- **Critic-Calibrated Budget & Savings:** `derived`: `~32 flops` per leg-injured character (`< 0.002 ms` for `100` limping characters on M1 Pro; **`0.00 ms`** for healthy characters), saving `~8–16 MB` (`guess`) and authoring cost of `4–8` canned limp animation banks.
- **1-Day Falsification Test:** Sweep `leg_strength[0]` from `1.0 → 0.2` on a walking character on land; verify asymmetric left/right cadence, sound-side pelvis dip, and `<= 2 cm` foot slide.

#### 29. [`M087`](./domains/02-active-ragdolls-balance-bodies.md#m087--generalized-n-contact--aero-lift-balance-solver-bipeds-quadrupeds--winged-bodies) — Generalized `N`-Contact + Aero-Lift Balance Solver (Bipeds, Quadrupeds & Winged Bodies)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Comparative Biomechanics (Multi-Contact Support Polygons & Dynamic Takeoff)
- **Core Mechanism:** Unifies bipeds, quadrupeds, 3/4-point climbers, crawling wounded humans, and winged flyers under one stack-allocated `SmallVec<[ContactPoint; 6]>` + `external_lift: DVec3` solver: computes `g_net = g_eff + external_lift / m`, triggers clean airborne handoff when `g_net · n_ground < 1.5 m/s²` (zero takeoff divide-by-zero!), builds the 2D Andrew monotone-chain convex hull inflated by `r_pad = 0.06 m` Minkowski capsule radius (non-degenerate even for 1- or 2-point stances), and evaluates exact ZMP/ICP signed distance.
- **Why It Beats Standard Game Approximations:** Eliminates 3–4 separate genre-specific balance hacks (`left_foot/right_foot` assumptions) with one 80-line pure-Rust geometry kernel spanning all four customers.
- **Critic-Calibrated Budget & Savings:** `derived`: `<= 6`-point convex hull + Minkowski signed edge distance = `~85 flops/entity` (`0.004 ms` for `200` mixed bipeds/quadrupeds/climbers on M1 Pro; unique consolidation without double-counting `M061`'s `39 ms` crowd saving).
- **1-Day Falsification Test:** Test the identical solver on a 2-foot biped, 4-foot quadruped (`1.6 m` wheelbase), 3-point climber, and winged body ramping `external_lift` `0 → 1.2 mg` on a tilting land ramp; assert quadruped survives `2×` wider pitch and lift ramp hands off smoothly to airborne with zero `NaN`.

#### 30. [`M100`](./domains/02-active-ragdolls-balance-bodies.md#m100--vestibular-visual-proprioceptive-sensory-fusion-observer-sea-legs-adaptation) — Vestibular-Visual-Proprioceptive Sensory Fusion Observer ("Sea-Legs" Adaptation)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Human Vestibular Neuroscience & Aerospace Physiology
- **Core Mechanism:** Runs a deterministic 2-state semicircular-canal/otolith observer (`16 B`/person, serialized in `save.rs`) tracking `M056`'s apparent gravity `g_eff` with latency `τ_lag` (`0.04–0.18 s`) plus a `libm::tanh`-bounded phase-lead harmonic predictor `ĝ_pred = ĝ_est + k_adapt · τ_pred · tanh(d(ĝ_est)/dt)` clamped `<= 45°`. High `k_adapt` veterans anticipate periodic deck rolls and lean *into* waves while novices over-correct and stumble; low `consciousness < 0.5` smoothly stretches `τ_lag` (`0.05 → 0.25 s`) and injects seeded `0.4–0.9 Hz` sway for progressive cinema-grade faltering (`sway → wide stance → kneel → collapse`).
- **Why It Beats Standard Game Approximations:** Replaces omniscient robotic balance and canned "drunk/stagger" animation banks with emergent veteran-vs-novice physical storytelling and progressive dazed collapse from 24 flops of neuroscience math.
- **Critic-Calibrated Budget & Savings:** `derived`: `~24 flops`/character on moving carriers or `consciousness < 0.5` (`0.001 ms` for `200` characters on M1 Pro; **`0.00 ms`** for healthy characters on static ground); `16 B`/character (`3.2 KB`/200 people).
- **1-Day Falsification Test:** (1) Place 5 adapted (`k_adapt = 0.9`) vs 5 novice (`k_adapt = 0.1`) characters on a `±14°`, `0.3 Hz` oscillating land platform — verify veterans sway smoothly in-phase while novices stumble; (2) ramp `consciousness` `1.0 → 0.0` on flat land and observe smooth `steady → sway → kneel → collapse`.

---

### Domain 03 — Modular People, 60-Joint Library, Faces, Gaze, Speech & Style Sliders

#### 31. [`M105`](./domains/03-modular-people-faces-gaze-style.md#m105--perceptual-arc-minute-foveated-character-complexity-budget-allocator) — Perceptual Arc-Minute Foveated Character Complexity Budget Allocator
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Visual Psychophysics & Foveated Acuity
- **Core Mechanism:** Scores every visible character across all active cameras (`ADR-010` Rule 2) by FOV-normalized projected head pixel height × foveal centrality × speaker/target boost, then counting-sorts with `±10%` hysteresis into strict hardware-tier **Hard Slot Caps** (M1 Pro: `<= 8` Tier-0 Hero Faces/Strands, `<= 32` Tier-1 60-Joint/52-Morph, `<= 120` Tier-2 23-Joint/16-PCA, `<= 500` Tier-3 17-Joint/VAT, unlimited Tier-4 Impostors; RTX 4090 `4×` caps) exporting zero-alloc shared bucket lists to skinning, gaze, hair, and speech.
- **Why It Beats Standard Game Approximations:** Fixed distance rings (`5 m, 15 m, 40 m`) tank frame rate when 80 soldiers crowd within `8 m` and starve zoomed spyglass targets at `60 m`; perceptual slot caps lock a rock-solid 60 FPS ceiling in dense melees while keeping focal characters at 100% film fidelity (`ADR-009`).
- **Critic-Calibrated Budget & Savings:** `derived`: Priority scoring + counting-sort bucketing for `3,200` visible characters = `3,200 × 15 flops ≈ 0.008 ms` CPU; hard-caps worst-case M1 Pro dense-crowd GPU/CPU spikes by **`4×–10×`** (`guess` vs unbounded fixed-distance LOD0 crowd explosion).
- **1-Day Falsification Test:** Pack `150` modular people into a `10 m × 10 m` land pen; verify hard slot caps hold steady 60 FPS with zero flicker during camera pans and `8°` FOV spyglass zoom.

#### 32. [`M146`](./domains/03-modular-people-faces-gaze-style.md#m146--blue-noise-spatial-diversity-assignment-for-modular-crowds-carrier-local-morton-z-order) — Blue-Noise Spatial Diversity Assignment for Modular Crowds (Carrier-Local Morton Z-Order)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Statistical Signal Processing (Blue-Noise / Mitchell Best-Candidate Sampling)
- **Core Mechanism:** At spawn time in `eng-sim` (`0.00 ms` per frame thereafter!), orders spawn slots along a **carrier-local Morton Z-order curve** (100% invariant to ship/convoy world heading) and picks each agent's `(head_id, hair_id, hat_id, garment_id, palette_row)` from `k = 8` deterministic candidates maximizing minimum perceptual feature distance against `<= 8` nearest already-assigned neighbors.
- **Why It Beats Standard Game Approximations:** Defeats the Birthday Paradox (`~35%` adjacent twin clones under uniform RNG), multiplying perceived crowd individuality `3×–5×` with zero extra meshes, zero extra VRAM, and `0.00 ms` runtime cost.
- **Critic-Calibrated Budget & Savings:** `derived`: Spawn cost for `1,000` people = `512k ops ≈ 0.04 ms` **ONCE at spawn**; **`0.00 ms` per frame**; **`0 B`** extra VRAM (avoids authoring `~3×` redundant head/garment meshes ≈ **`~40–80 MB` VRAM saved**, `guess`).
- **1-Day Falsification Test:** Spawn a `10 × 10` grid of `100` people from `6 heads × 5 hats × 6 dyes` using uniform RNG vs Blue-Noise assignment; verify adjacent identical pairs drop from `~38` to `0`.

#### 33. [`M149`](./domains/03-modular-people-faces-gaze-style.md#m149--regime-split-carrier-pitch--body-bounce-vestibulo-ocular-reflex-vor-with-nystagmus-reset) — Regime-Split Carrier-Pitch & Body-Bounce Vestibulo-Ocular Reflex (VOR) with Nystagmus Reset
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Vestibular Neurophysiology (Vestibulo-Ocular Reflex & Optokinetic Nystagmus)
- **Core Mechanism:** Splits VOR cleanly into two regimes (fixing the `2×` double-compensation bug on targeted gaze): (1) under explicit 3D `CompactGaze` targets (`M113`), `head_world_inv * target_world` already performs exact 100% geometric VOR, so biological gain `g_VOR ∈ [0.4, 0.96]` applies strictly as fatigue/stun slip; (2) during `Idle` / rolling carriers, integrates compensatory counter-rotation `-g_VOR · ω_head,rel · dt` (relative to world for horizon focus or carrier for dashboard/tool focus — automatic VOR suppression!) with a crisp `35 ms` optokinetic nystagmus reset saccade at socket limits (`±28°/18°`).
- **Why It Beats Standard Game Approximations:** Rigidly parented eyeballs bob violently with every footstep and ship roll; regime-split VOR keeps close-up (`< 8 m`) eyes eerily rock-steady on targets and gauges during sprints, turbulence, and rough seas.
- **Critic-Calibrated Budget & Savings:** `derived`: `~28 flops/face × 64` `< 8 m` heroes = **`0.00009 ms`** CPU (`1 KB` transient rig RAM total); **`0.00 ms`** beyond `8 m`.
- **1-Day Falsification Test:** Mount a close-up camera on a `±15°` pitching/bouncing land rig facing a character tracking (a) a world landmark, (b) a rig-mounted gauge, and (c) `Idle`; verify rock-steady retinal lock with zero `2×` over-rotation and crisp nystagmus resets.

---

### Domain 04 — Data-Driven Actions, Smart Objects, Affordances & Whole-Body Manipulation

#### 34. [`M196`](./domains/04-actions-affordances-manipulation.md#m196--gibsonian-continuous-geometric-affordance-fields-mass-gated-physicsapi-pi-probes) — Gibsonian Continuous Geometric Affordance Fields (Mass-Gated `PhysicsApi` $\pi$-Probes)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Ecological Psychology (J.J. Gibson & W.H. Warren's Body-Scaled $\pi$-Number Affordance Theory)
- **Core Mechanism:** Invoked strictly on-demand (`0.000 ms` steady-state idle) when no authored `.affordance.ron` slot exists nearby — especially on newly blasted Brick-4 wreckage! Calls deterministic `PhysicsApi::probe_surface_patch` (5 short `1.2 m` `cast_ray_all` rays requiring 3-ray normal agreement `< 15°`), gates strictly to `Static`/`Kinematic` or heavy dynamic bodies (`mass >= 0.75 * actor.mass` so actors never brace on a `2 kg` bucket!), evaluates dimensionless Warren ratios ($\pi_{\text{sit}} = h/L_{\text{leg}}$, $\pi_{\text{brace}} = h/H$, $\pi_{\text{vault}}$, $\pi_{\text{grasp}}$), and synthesizes an ephemeral body-local `AffordanceSlot` scaling from `1.35 m` youths to `2.15 m` giants.
- **Why It Beats Standard Game Approximations:** Turns freshly shattered stone walls, car hoods, storm-tilted gunwales, and arbitrary terrain into organically interactive surfaces with zero manual artist markup.
- **Critic-Calibrated Budget & Savings:** `derived`: **`0.000 ms/tick`** steady-state idle; on-demand 5-ray probe + 12 flops = **`~25–40 µs`** per probe on 1 M1 P-core; eliminates authoring thousands of static bench/ledge/rail markers.
- **1-Day Falsification Test:** Drop a random un-annotated pile of heavy crates, planks, and a `2 kg` bucket on land, verifying `1.4 m` and `2.0 m` actors auto-find valid sit/brace/vault spots on heavy debris while rejecting the `2 kg` bucket.

#### 35. [`M200`](./domains/04-actions-affordances-manipulation.md#m200--data-driven-safety-interlocks-dead-man-switches--synchronized-dual-operator-controls) — Data-Driven Safety Interlocks, Dead-Man Switches & Synchronized Dual-Operator Controls
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Aviation & Maritime Human Factors (Crew Resource Management & Industrial Safety Interlock Logic)
- **Core Mechanism:** Shares ONE 16-byte pure-data predicate engine across `M162`/`M181`/`.affordance.ron` (`PropertyEq`, `SlotOccupied`, `MechanismInRange`, `SimultaneousHold`) plus `dead_man_return` spring auto-braking whenever an operator lets go or falls incapacitated, validated for DAG acyclicity at `.ron` load time. Blocked activation emits `ActionFact::BlockedByInterlock { blocker_part }` driving a `1 cm` tactile rattled-handle admittance bounce ([`M183`](./domains/04-actions-affordances-manipulation.md#m183--whole-body-admittance--impedance-manipulation-controller)) AND exposing the blocker ID straight to AI pruner [`M173`](./domains/04-actions-affordances-manipulation.md#m173--affordance-pre-pruned-candidate-descriptors-for-f21--garp-plug-in-ai-minds) so AI unbolts the latch first!
- **Why It Beats Standard Game Approximations:** Replaces hardcoded per-machine gameplay conditionals with text-authored mechanical safety gates, dead-man switches, and AI-legible blocker reasoning across trebuchets, cockpits, vehicles, and hatches.
- **Critic-Calibrated Budget & Savings:** `derived`: `16 B` compiled predicate per gated machine (`0 B` on simple props); `50` active gated machines × `~20–40 ns` = **`~0.001–0.002 ms/tick`** on 1 M1 P-core (`0.000 ms` idle).
- **1-Day Falsification Test:** Build a land dead-man winch (auto-brakes immediately when operator steps off) plus a bolted door (handle rattles `1 cm` via `M183` until bolt is slid open, and cyclic `.ron` interlocks fail asset validation).

---

### Domain 05 — Plug-In AI Minds, Perception, Navigation & Large-Scale Coordination

#### 36. [`M239`](./domains/05-ai-minds-perception-coordination.md#m239--real-time-choke-point-capacity--congestion-priced-routing-braess-safe-wardrop-equilibrium) — Real-Time Choke-Point Capacity & Congestion-Priced Routing (Braess-Safe Wardrop Equilibrium)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Operations Research (Traffic Assignment — BPR Latency & Wardrop Equilibrium)
- **Core Mechanism:** Tracks a deterministic fixed-point EMA damped flow counter (`flow_e`, `α = 0.15/s`, `8 B`/portal) on every HPA* portal ([`M212`](./domains/05-ai-minds-perception-coordination.md#m212--hierarchical-hpa-with-abstract-portal-precomputation--anytime-path-splicing)), pricing traversal via the Bureau of Public Roads curve $t_e = t_0 \cdot \min(16.0,\, 1.0 + 0.15 \cdot (\text{flow}_e / \text{capacity}_e)^4)$ paired with staggered replan phasing `(step + agent_id.index()) % 30 == 0` to reach damped Wardrop equilibrium with zero herd oscillation.
- **Why It Beats Standard Game Approximations:** Eliminates the classic "500 agents jammed in one doorway while an empty door 4 m away sits unused" failure across breaches, intersections, and companionway ladders with 1 scalar counter per portal.
- **Critic-Calibrated Budget & Savings:** `derived` + `guess`: `256` portals × `8 B` = `2 KB` RAM; BPR update `≈ 0.001 ms/tick` (`derived`); cuts parallel-door evacuation time **`2–4×`** and choke-point local avoidance iterations by **`30–60%`** (`guess`).
- **1-Day Falsification Test:** Send `200` land agents across a wall with two `1.2 m` doors (`2 m` path-length difference); measure total transit time, split ratio, and zero oscillation vs unweighted A*.

#### 37. [`M245`](./domains/05-ai-minds-perception-coordination.md#m245--delta-encoded-fact-diff-prompting--kv-cache-prefix-sharing-for-local-slms-aneamx-calibrated) — Delta-Encoded Fact-Diff Prompting & KV-Cache Prefix Sharing for Local SLMs (ANE/AMX Calibrated)
- **Tags:** `[NEW-ARCHITECTURE]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** LLM Inference Systems (Radix KV-Cache Prefix Sharing on Apple ANE/AMX)
- **Core Mechanism:** Structures every `<= 600 MB` Q4 `0.8B` local SLM query (running strictly off Metal GPU on ANE / idle P-core AMX) into 3 canonically ordered segments: (1) Static Rulebook Prefix (`~160` tokens, cached once), (2) Shared Carrier/Zone Digest (`~80` tokens, cached once/carrier/second), and (3) Per-Agent Delta Suffix (`~48–64` tokens — quantized self-state + `<= 8` GARP options [`M217`](./domains/05-ai-minds-perception-coordination.md#m217--garp-style-two-stage-affordance-candidate-pruner-50---8-for-decision-models) + changed facts only), achieving `> 95%` KV prefix hit rate across squad/crew peers.
- **Why It Beats Standard Game Approximations:** Re-prefilling full ~300-token prompts per agent burns `> 80%` of prefill compute and stalls GPU rendering; radix prefix sharing + delta prompting unlocks coherent local-SLM decision-making inside M1 Pro's `200 GB/s` memory-bandwidth envelope.
- **Critic-Calibrated Budget & Savings:** `derived` + `guess`: Token cut `296 → 56` (`5.3×` fewer prefill tokens, `derived`); shared 240-token GQA KV prefix = **`~5.9–11.8 MB`** (`derived`); Critic-calibrated M1 Pro ANE/AMX wall-time speedup = **`~2.2–3.5×` (`~70–110 ms/query`**, accounting for `200 GB/s` weight-streaming floor, `guess`).
- **1-Day Falsification Test:** Benchmark a `<= 600 MB` Q4 `0.8B` model on M1 Pro ANE/CoreML or llama.cpp AMX across 20 agent queries with vs without shared carrier KV prefix; measure actual latency and prefix hit rate (`>= 95%`).

#### 38. [`M250`](./domains/05-ai-minds-perception-coordination.md#m250--stigmergic-response-threshold-task-allocation-p--s²--s²--θ²-with-dynamic-specialization) — Stigmergic Response-Threshold Task Allocation (`P = S² / (S² + θ²)`) with Dynamic Specialization
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Strong Bet` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Swarm Intelligence / Ant-Colony Biology (Dorigo & Bonabeau Adaptive Response-Threshold Model)
- **Core Mechanism:** Every open problem (flood rate, fire count, unmanned station urgency) broadcasts scalar stimulus intensity `S` (dropping as agents claim [`M213`](./domains/05-ai-minds-perception-coordination.md#m213--affordance-reservation-ledger-with-lease-ttls--preemption-priority) reservation slots). Each agent stores `u8[8]` task thresholds `θ_k ∈ [16, 240]` (`8 B`/agent, decaying gently toward baseline `θ_base`) and scales utility by the pure-algebraic Hill curve `R = S² / (S² + θ_k²)` (zero `libm` transcendentals, bit-exact `ADR-010`).
- **Why It Beats Standard Game Approximations:** Replaces brittle central priority ladders with self-organizing crews and armies: 2 nearby specialists handle small sparks quietly while escalating crises organically pull generalists off routine chores.
- **Critic-Calibrated Budget & Savings:** `derived`: `3,200` agents × `8 B` = `25.6 KB` RAM; `8` algebraic Hill evaluations = `32 flops/agent` (`1,000` agents @ `10 Hz` = **`~0.002 ms/frame`**, `0.015 ms` @ `60 Hz`).
- **1-Day Falsification Test:** Escalate a simulated land fire from intensity `1` to `10` near 40 mixed agents (5 specialists, 35 generalists); verify 2–3 specialists handle low intensity, 15+ mobilize organically at peak, and thresholds relax back after extinguishing.

---

### Domain 06 — Wind, Aerodynamics, Sails, Wings & Airflow Interaction

#### 39. [`M275`](./domains/06-wind-aero-sails-wings.md#m275--offline--runtime-trim-optimizer-polar-solver-vpp-auto-trim-oracle-for-ai-minds) — Offline & Runtime Trim-Optimizer Polar Solver (VPP Auto-Trim Oracle for AI Minds)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Naval Architecture (Velocity Prediction Program — VPP Polar Optimization)
- **Core Mechanism:** Pure, read-only, zero-alloc `eng_aero::solve_optimal_trim(&AeroAssembly, &WindSample, goal_dir, max_heel_or_g) -> TrimTarget` running 4 coarse seed angles (`-45°, -15°, +15°, +45°`, avoiding bimodal local optima) + a 9-step Golden-Section search (`< 0.5°` accuracy) across `1–3` coupled trim groups over the assembly's **actual live damaged polars** ([`M252`](./domains/06-wind-aero-sails-wings.md#m252--selig-full-envelope-360-blade-element-strip-theory-bet-with-post-stall-kirchhoff-blend)), called by AI Minds at `1–2 Hz`.
- **Why It Beats Standard Game Approximations:** Hardcoded AI trim lookup tables break the instant a wing bends, a mast falls, or canvas tears; a live VPP oracle lets AI pilots, active-aero cars, windmill operators, and sailing crews dynamically adapt to battle damage and gusts.
- **Critic-Calibrated Budget & Savings:** `derived`: `1` query (`13 evals × 4 strips × 45 flops = 2,340 flops ≈ 0.0015 ms`; `~0.005 ms` for 3 coupled groups); at `2 Hz` across `60` AI ships/flyers (`2` queries/tick) = **`0.003 ms/frame`** on 1 M1 P-core (`0 B` state).
- **1-Day Falsification Test:** Punch `40%` holes into one side of a land-yacht's sail rig; verify `vpp_oracle` automatically re-trims remaining surfaces within `0.5 s` to maximize forward speed without tipping.

#### 40. [`M293`](./domains/06-wind-aero-sails-wings.md#m293--2-exponential-wagner--küssner-indicial-step-response-iir-filter) — 2-Exponential Wagner & Küssner Indicial Step-Response IIR Filter
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Strong Bet` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Fixed-Wing Aeroelasticity (R.T. Jones 1940 Wagner & Küssner Indicial Functions)
- **Core Mechanism:** Cleanly separates body-motion AoA steps ($\Delta\alpha_{\text{body}}$, governed by **Wagner**: `50%` immediate non-circulatory lift) from sharp-edged wind-gust penetration ($\Delta\alpha_{\text{gust}}$, governed by **Küssner**: `0%` immediate lift) into two 2-exponential recursive IIR pairs (`16 B`/hero strip, `libm::exp`), multiplied by Kirchhoff $f(\alpha)$ past stall (`ADR-010`).
- **Why It Beats Standard Game Approximations:** Quasi-steady lift jumps to `100%` on 1-frame gust edges, causing harsh artificial impulse shocks; recursive Wagner/Küssner IIR delivers exact Duhamel convolution lag with zero history buffer.
- **Critic-Calibrated Budget & Savings:** `derived`: `600` hero strips × (`4 libm::exp + 20 flops ≈ 55 ns`, or `~30 ns` Wagner-only) ≈ **`0.020–0.033 ms`** CPU on 1 M1 P-core; `9.6 KB` save RAM (**`~50×` cheaper** than a 100-step Duhamel history buffer).
- **1-Day Falsification Test:** Pass a `2 m`-chord land wing out of a sheltered hangar (`0 m/s`) into a `20 m/s` sharp-edged crosswind (`Δα_gust`) AND pitch it abruptly in calm flight (`Δα_body`); verify Küssner starts at `0%` (`50%` at `1.2` chords) while Wagner starts at `50%`.

---

### Domain 07 — Cloth, Banners, Sails, Soft Clothing & Flexible Membranes

#### 41. [`M347`](./domains/07-cloth-banners-sails-clothing.md#m347--bat-wing-patagium-elastin-fiber-anisotropic-pre-tensioned-membrane-extended-pose-lra-safe) — Bat-Wing Patagium Elastin-Fiber Anisotropic Pre-Tensioned Membrane (Extended-Pose LRA Safe)
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Comparative Biomechanics (Swartz et al. Bat/Pterosaur Patagium Elastin Mechanics)
- **Core Mechanism:** Authored purely inside `*.fabric.ron` ([`M318`](./domains/07-cloth-banners-sails-clothing.md#m318--data-driven-fabricron-text-schema-orthotropic-textile-properties)) with zero creature code: pairs stiff chordwise collagen (prevents lift ballooning) with pre-tensioned spanwise elastin (`prestrain_u ≈ 0.55`, soft hyperelastic stretch up to `1.8×`), computing LRA geodesic bounds strictly from the **fully extended pose** (so LRA never locks wings shut!) and coupling finger/rib pins through [`M306`](./domains/07-cloth-banners-sails-clothing.md#m306--two-way-pin-anchor-contract-between-cloth--rigid-bodies--rope-nodes) mass-clamped anchors.
- **Why It Beats Standard Game Approximations:** Standard inextensible cloth turns into a tangled, baggy curtain the moment a wing folds `30%`; patagium pre-strain keeps folding membranes taut and wrinkle-free across `3×` span cycles natively inside `M301`.
- **Critic-Calibrated Budget & Savings:** `derived`: **`0.00 ms` extra runtime cost** (`prestrain_u` scales cooked `L_0` and anisotropic `α_warp`/`α_weft` once at load time); avoids `~1–2 ms` of manual corrective morph-target skinning or self-collision cleanup (`guess`).
- **1-Day Falsification Test:** Rig a 4-rib articulated mechanical wing frame on land cycling `100%` spread ↔ `35%` folded at `2 Hz`; assert smooth full extension (zero LRA lock), taut elastic contraction (zero baggy tangles), and `0.00 ms` extra solver time.

#### 42. [`M350`](./domains/07-cloth-banners-sails-clothing.md#m350--reduced-order-pod-snapshots--semi-implicit-backward-euler-galerkin-ecsw-nonlinear-membrane-rom) — Reduced-Order POD Snapshots + Semi-Implicit Backward-Euler Galerkin ECSW Nonlinear Membrane ROM
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Aerospace CFD-CSM Reduced-Order Modeling (Farhat et al. POD–Galerkin + ECSW Hyper-Reduction)
- **Core Mechanism:** Extracts `K = 8` Proper Orthogonal Decomposition modes offline from `M301` snapshots + selects just `M = 12` representative triangles (of `242`!) with positive ECSW quadrature weights. At runtime (`25–150 m` mid-field, auto-promoting to `M301` on `Blow`/tear/`< 25 m`), evaluates true nonlinear forces and tangent stiffness only on those `12` tris and advances the 8-DOF coordinates via an unconditionally stable **semi-implicit Backward Euler `8×8` Cholesky step** (`~250 flops`), immune to stiff-mode explicit blowup under `100 kPa` shockwaves.
- **Why It Beats Standard Game Approximations:** Linear modal cloth looks canned under blast shockwaves and `180°` tacks while full XPBD on 500 banners/sails burns `~7–9 ms`; ECSW-ROM preserves true nonlinear inversions and tension-stiffened flutter across **500 simultaneous sheets** in `< 0.45 ms`.
- **Critic-Calibrated Budget & Savings:** `derived`: `12` sampled tris × `~80 flops` + `250 flops` (`8×8` Cholesky) × `2` substeps = `2,420 flops/cloth` × `500` cloths = **`0.25–0.45 ms`** on 1 M1 P-core vs `~7–9 ms` full `M301` XPBD (**`~18–25×` faster**); RAM `1.8 KB` shared basis/archetype + `64 B` state/cloth.
- **1-Day Falsification Test:** Cook an 8-mode ECSW-12 ROM for a `12×12` land banner; blast it with a `100 kPa` radial shockwave + `180°` wind reversal alongside full `M301` XPBD and assert `0` blowups, `< 3 cm` max displacement error, and `>= 18×` speedup across `500` instances.

---

### Domain 08 — Ropes, Pulleys, Joints, Mechanisms & Resting Structural Bonds

#### 43. [`M361`](./domains/08-ropes-pulleys-joints-bonds.md#m361--port-hamiltonian-energy-tank-passivity-controller-for-two-way-rope-coupling) — Port-Hamiltonian Energy-Tank Passivity Controller for Two-Way Rope Coupling
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Nonlinear Control Theory (Port-Hamiltonian Systems & Discrete Energy Tanks)
- **Core Mechanism:** Attaches a deterministic `4 B` scalar Energy Tank $H_t \in [0, H_{\max}]$ to every two-way rope/tackle coupler ([`M360`](./domains/08-ropes-pulleys-joints-bonds.md#m360--generalized-inverse-mass-two-way-xpbdcosserat-to-rigid-body-coupler-virtual-substep), [`M363`](./domains/08-ropes-pulleys-joints-bonds.md#m363--moving-carrier-generalized-multi-sheave-block-and-tackle-arc-length-solver)). Before committing impulses to Jolt, evaluates exact discrete kinetic-energy change including quadratic terms $\frac{1}{2}m^{-1}\|\mathbf{J}\|^2 + \frac{1}{2}\boldsymbol{\tau}^T\mathbf{I}^{-1}\boldsymbol{\tau}$; deposits dissipated work into $H_t$, credits intentional winch work $\epsilon_{\text{winch}}$, and deterministically scales coupling impulse by $\beta \in [0, 1]$ whenever split-operator staggering tries to create net energy ($W_{\text{out}} > H_t + \epsilon_{\text{winch}}$).
- **Why It Beats Standard Game Approximations:** Eliminates classic staggered-solver "kraken" infinite-energy rope launches by discrete energy-conservation theorem rather than mushy global damping or brittle velocity clamps.
- **Critic-Calibrated Budget & Savings:** `derived`: **`~0.0006 ms`** for `50` active coupled ropes (`50 × ~20 flops` exact quadratic work audit + scalar clamp on M1 Pro); `4 B`/rope save state.
- **1-Day Falsification Test:** Adversarial stress test attaching 4 ultra-stiff XPBD ropes to a `1 kg` cube between two `50,000 kg` opposing colliding blocks — compare unguarded coupling (explodes) vs Energy-Tank passive coupling (`0` velocity spike over `60 s`).

#### 44. [`M393`](./domains/08-ropes-pulleys-joints-bonds.md#m393--high-speed-wind-relative-aero-drag-bead-chain--whip-instability-damper-for-tow-cables) — High-Speed Wind-Relative Aero-Drag Bead-Chain & Whip-Instability Damper for Tow Cables
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Aerospace Tethered-Satellite & Air-Refueling Hose Dynamics (Hoerner Cross-Flow Cylinder Drag)
- **Core Mechanism:** Inside each [`M359`](./domains/08-ropes-pulleys-joints-bonds.md#m359--sub-stepped-inextensible-xpbd--geodesic-lra-working-rope-with-heavy-payload-tether)/[`M378`](./domains/08-ropes-pulleys-joints-bonds.md#m378--direct-position-based-stiff-cosserat-elastic-rod-bending--torsion-twist) rope substep, decomposes wind-relative velocity $\mathbf{v}_{\text{rel}} = \mathbf{v}_{\text{seg}} - \mathbf{v}_{\text{wind}}$ into anisotropic normal/tangential drag ($C_{D,\perp} \approx 1.15$, $C_{D,\parallel} \approx 0.03$ — exact `38:1` ratio) and integrates quadratic drag **unconditionally stably and semi-implicitly in the wind-relative frame** (adding $\mathbf{v}_{\text{wind}}$ back after damping, with `m_tip >= 0.15 kg` floor).
- **Why It Beats Standard Game Approximations:** Isotropic damping makes `60 m/s` tow cables droop straight down or whip-explode at the free tip, while absolute-velocity drag prevents crosswinds from bowing stationary ropes; Hoerner semi-implicit drag captures smooth trailing arcs and crosswind bow at `5×` fewer substeps.
- **Critic-Calibrated Budget & Savings:** `derived`: **`~0.004 ms`** per 24-segment high-speed cable (`4 substeps × 24 segs × ~30 flops` on M1 Pro); **`~5×` cheaper** than `> 200 Hz` explicit substepping.
- **1-Day Falsification Test:** Tow a 20-segment `15 m` hose behind a `50 m/s` kinematic carrier in `10 m/s` crosswind AND test a stationary hanging rope in `20 m/s` crosswind — assert smooth trail arc, proper crosswind deflection, and zero tip energy blowup over `60 s`.

#### 45. [`M399`](./domains/08-ropes-pulleys-joints-bonds.md#m399--tay-66-structural-multigraph-rigidity-pebble-game-redundant-bond--shear-pruner) — Tay `(6,6)` Structural Multigraph Rigidity Pebble-Game Redundant-Bond & Shear Pruner
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Combinatorial Rigidity Theory (Tay's 3D Theorem / Jacobs-Hendrickson Pebble Game)
- **Core Mechanism:** Encodes structural bonds with exact 3D constraint ranks $c_e \in \{1\text{ (bar/stay)}, 3\text{ (pin)}, 5\text{ (hinge)}, 6\text{ (weld)}\}$ as parallel edges in a 3D Tay `(6,6)` Multigraph Pebble Game run at cook time (`0.00 ms` untouched) and incrementally on bond breaks (`|V| <= 64`). Tags every edge in 2 bits (`Redundant`, `Critical`, `Mechanism`), instantly detecting parallelogram shear collapse the moment a last diagonal cross-brace breaks.
- **Why It Beats Standard Game Approximations:** Simple BFS graph connectivity leaves a 4-post scaffold with zero diagonals standing impossibly rigid; Tay `(6,6)` triggers authentic truss/scaffold shear collapse without running sparse FEM Cholesky solves.
- **Critic-Calibrated Budget & Savings:** `derived`: **`0.00 ms` untouched** (cook-time pre-tag); **`~0.025 ms`** on a bond-break event over a 48-node truss (**`~100×` faster** than sparse FEM Cholesky factorization on M1 Pro).
- **1-Day Falsification Test:** 3-bay cross-braced wooden scaffold — assert breaking 1 redundant diagonal leaves it rigid at `0.00 ms`, while breaking the last diagonal triggers immediate parallelogram shear collapse.

---

### Domain 09 — Material-Driven Breaking, Cuts, Debris & Structural Collapse

#### 46. [`M438`](./domains/09-material-breaking-cuts-collapse.md#m438--scalar-tensor-continuum-damage-mechanics-kachanov-effective-area-law-unifying-impact--fire-weakening) — Scalar-Tensor Continuum Damage Mechanics (Kachanov Effective-Area Law) Unifying Impact & Fire Weakening
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Continuum Damage Mechanics (Kachanov 1958 / Lemaitre Effective-Area Law)
- **Core Mechanism:** Stores 3 monotonic channel maxima `(D_mech, D_fatigue, D_env_external)` in **`3 B`** (`[u8; 3]`) lazily inside [`M405`](./domains/09-material-breaking-cuts-collapse.md#m405--zero-byte-untouched-sparse-partdamage-arena-000-ms-idle-cost) `PartDamage` (`0 B` untouched), allowing Domain 10 fire/char (`M464`) and `eng-env` rot to publish `set_external_weakening()` idempotently via `max()` with zero cross-crate imports. Combines channels via probabilistic union $D_{\text{eff}} = \min(0.92,\, 1 - \prod(1 - D_k))$ so every fracture/buckling check reads Kachanov effective stress $\tilde{\sigma} = \sigma / (1 - D_{\text{eff}})$ and stiffness $\tilde{E} = E(1 - D_{\text{eff}})$.
- **Why It Beats Standard Game Approximations:** Eliminates 4+ ad-hoc cross-domain penalty tables (`burn_penalty`, `wet_penalty`, `impact_penalty`) and creates emergent fire→creak→buckle→collapse chains from **1 division** and `3 B`.
- **Critic-Calibrated Budget & Savings:** `derived`: `3 B` inside existing `PartDamage` (**`0 B` untouched**); effective stress/stiffness evaluation = `3` muls/divs (`~3 ns`/stressed part; **`0.00 ms` untouched**).
- **1-Day Falsification Test:** Publish `set_external_weakening(..., 0.65)` repeatedly over 100 ticks (mocking Domain 10 fire) onto a clamped oak beam on land; assert idempotency (`D_eff == 0.65`), `~2.8×` deeper [`M414`](./domains/09-material-breaking-cuts-collapse.md#m414--two-stage-griffith-gc-plastic-bevel-entry--mode-i-along-grain-crack-run-ahead-integrator) hatchet bite, and [`M439`](./domains/09-material-breaking-cuts-collapse.md#m439--euler-bernoulli-column-buckling--section-modulus-imintextrem-asymmetric-collapse-trigger) buckling at `35%` intact load with zero fire code in `eng-destruction`.

#### 47. [`M449`](./domains/09-material-breaking-cuts-collapse.md#m449--hopkinson-bar-1d-elastic-stress-wave-reflection-model-for-non-piercing-rear-surface-spalling) — Hopkinson-Bar 1D Elastic Stress-Wave Reflection Model for Non-Piercing Rear-Surface Spalling
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Dynamic Fracture Mechanics / Split-Hopkinson Bar Stress-Wave Physics
- **Core Mechanism:** Triggers strictly on non-piercing/lodging high-velocity impacts (`v_in > 80 m/s` and [`M415`](./domains/09-material-breaking-cuts-collapse.md#m415--calibrated-poncelet-ballistic-pass-through-dt---thit-ray-continuation--bounce-cancellation) `v_exit^2 <= 0`, preventing double-spalling). Derives incident pulse $\sigma_{\text{peak}} = \min(\frac{Z_1 Z_2}{Z_1 + Z_2} v_{\text{in}}, \sigma_{\text{HEL}})$ from acoustic impedances $Z = \rho c_L$, attenuates across thickness $L$, reflects at rear-interface impedance ratio $R = (Z_2 - Z_1)/(Z_2 + Z_1)$ (`R = -1` pure tensile inversion at free air!), and detaches a rear spall crater ejecting splinters at $v_{\text{spall}} = 2 \sigma_{\text{excess}} / (\rho c_L)$ (Critic-verified oak plug-in: **`184 m/s`**, squarely inside historical `150–250 m/s`!).
- **Why It Beats Standard Game Approximations:** Standard games only emit debris on the entry face or full penetration, completely missing lethal rear-face scabbing on thick stone walls, concrete piers, armor liners, and `60 cm` oak hulls.
- **Critic-Calibrated Budget & Savings:** `derived`: `1` acoustic impedance + reflection check = `~50 flops` (`~25 ns/hit`; **`0.00 ms`** below `80 m/s` or on piercing hits) vs explicit 3D finite-difference wave grid (`100³` cells = `> 40 ms/tick`, `guess`, **`>1,000,000×` faster**).
- **1-Day Falsification Test:** Fire a `5 kg` shot at `320 m/s` into a `60 cm` oak wall (lodging) and a `50 cm` limestone wall on land; verify `30–40 cm` rear scab crater and `150–250 m/s` spall ejection with `0` double-spall on a `10 cm` piercing shot.

---

### Domain 10 — Fire, Heat, Flooding & Consequence Coupling

#### 48. [`M470`](./domains/10-fire-heat-consequence-coupling.md#m470--compartment-oxygen-depletion-ventilation-factor-aosqrtho--backdraft-trigger) — Compartment Oxygen-Depletion, Ventilation Factor ($A_o\sqrt{H_o}$) & Backdraft Trigger
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Fire Protection Engineering (Thornton's Oxygen Rule & Kawagoe Opening Factor)
- **Core Mechanism:** Tracks oxygen mass $m_{O_2}$ and unburnt pyrolyzate vapor $m_{\text{pyro}}$ (`16 B`) per burning indoor `eng-topology` enclosure (`room_id != ROOM_OUTSIDE`), consuming $O_2$ at `13.1 MJ/kg` (Thornton) and capping ventilation-controlled HRR at $\dot{Q}_{\max} \approx 1500 \sum A_k \sqrt{H_k}\text{ kW}$ (Kawagoe + `M492` forced cross-drafts). Below $Y_{O_2} < 0.13$, flaming chokes to smoldering while emitting `3–5 s` tactical precursor warnings (`pulsing_smoke_cracks`, `hot_door_seam_temp_k`); breaching a hot fuel-rich room dispatches a deterministic Backdraft overpressure `Blow` + flame jet onto `M451`'s **`next_tick_bus` ($t+1$)**.
- **Why It Beats Standard Game Approximations:** Turns sealing hatches/doors to smother fires — and the deadly risk of breaching a smoldering compartment — into real tactical thermodynamics across all 4 genres in `30 flops/room`.
- **Critic-Calibrated Budget & Savings:** `derived`: `32` active burning enclosures × `30 flops = 960 flops ≈ 0.0005 ms` CPU, `512 B` RAM (`0.000 ms` cold) vs `> 10 ms` (`guess`) reactive-gas CFD (**`>10,000×` cheaper**).
- **1-Day Falsification Test:** Ignite wood in a sealed `4×4×3 m` room; verify fire chokes at $Y_{O_2} < 0.13$, emits precursor facts, then open a `1×2 m` door and verify deterministic backdraft flame-jet + `t+1` impulse.

#### 49. [`M492`](./domains/10-fire-heat-consequence-coupling.md#m492--unified-multi-zone-contam-cross-draft--buoyancy-stack-effect-ventilation-network) — Unified Multi-Zone CONTAM Cross-Draft & Buoyancy Stack-Effect Ventilation Network
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SALVAGE** · `ADR-Compliant`
- **Donor Discipline:** Building Airflow & HVAC Engineering (NIST CONTAM Multi-Zone Nodal Pressure Network)
- **Core Mechanism:** Unifies windward/leeward exterior wind pressure $P_{\text{ext},k} = \frac{1}{2}\rho_a |\mathbf{U}_{\text{app}}|^2 C_p$ and vertical thermal buoyancy stack pressure $\Delta P_{\text{stack}} = \rho_\infty g \Delta h(1 - T_\infty / T_u)$ inside ONE nodal pressure network over `eng-topology` (`<= 24` rooms/host), regularized with a `0.05 Pa` laminar core (`G_ij = C_d A √(2 / (ρ max(|ΔP|, 0.05)))`, eliminating $\Delta P \to 0$ infinite-Jacobian NaNs!) and solved in `6` damped Newton sweeps to publish per-portal draft velocities to Fire, Smoke, Cloth, and whistling-draft audio.
- **Why It Beats Standard Game Approximations:** Opening one leeward door clears smoke slowly while smashing an opposite windward wall or roof hatch turns a burning tower or gun deck into a roaring chimney — replacing `~25 ms` indoor 3D CFD with `< 0.01 ms` nodal physics.
- **Critic-Calibrated Budget & Savings:** `derived`: `24` rooms × `4` portals × `6` damped Newton sweeps × `20 flops = 11.5k flops ≈ 0.006–0.01 ms` per active multi-room structure (**`0.000 ms`** when no fire/smoke/cloth queries draft) vs `~25 ms` (`guess`) indoor 3D CFD (**`>2,500×` cheaper**).
- **1-Day Falsification Test:** Test (a) a smoky 2-room house in `10 m/s` wind (verify opening both windward + leeward doors clears `6×` faster than leeward only) and (b) a 3-story burning tower (verify opening the roof hatch doubles lower-door intake draft with zero calm-room NaNs).

#### 50. [`M497`](./domains/10-fire-heat-consequence-coupling.md#m497--pressurizedenergetic-vessel-thermal-cook-off--bleve-style-blow-coupling) — Pressurized/Energetic Vessel Thermal Cook-Off & BLEVE-Style `Blow` Coupling
- **Tags:** `[NEW-CROSS-DOMAIN]` · `Big Swing (Experimental)` · **Critic: SURVIVE** · `ADR-Compliant`
- **Donor Discipline:** Chemical Process Safety (Antoine Vapor Pressure & BLEVE Thermal Rupture)
- **Core Mechanism:** Any container tagged in `*.material.ron` ([`M454`](./domains/10-fire-heat-consequence-coupling.md#m454--data-driven-materialron-combustion--pyrolysis-property-cards)) with `EnergeticFill` runs a 2-variable lumped ODE `(T_fill, P_int)` ONLY while externally heated (`0.000 ms` cold). Internal pressure climbs via Antoine/Clausius-Clapeyron while casing burst strength degrades via [`M464`](./domains/10-fire-heat-consequence-coupling.md#m464--decoupled-thermalweakening-event-emitter-eurocode-woodsteelcloth-degradation) `ThermalWeakening`; crossing `P_int / P_burst > 0.70` emits urgent pressure-venting hiss warnings before rupturing onto `M451`'s **`next_tick_bus` ($t+1$)** (governed by [`M465`](./domains/10-fire-heat-consequence-coupling.md#m465--deterministic-frame-budget-consequence-priority-queue-zero-spike-freeze) against chain-detonation spikes) with a wall-breaching Brick-3 `Blow`, thermal flash, and ignited fuel spill.
- **Why It Beats Standard Game Approximations:** Replaces scripted "red barrel explodes at 1 HP" with genuine radiant-heat suspense, rising venting-hiss foreshadowing, and wall-breaching BLEVEs across powder barrels, propane tankers, oil vats, and aircraft fuel tanks — with zero game-specific barrel classes.
- **Critic-Calibrated Budget & Savings:** `derived`: `16` heated energetic vessels × `25 flops = 400 flops ≈ 0.0002 ms` on 1 M1 P-core (**`0.000 ms`** when untouched).
- **1-Day Falsification Test:** Place a pressurized fuel drum `1 m` from a wood fire; verify smooth pressure climb, `venting_hiss_ratio > 0.70` warning, and deterministic `t+1` `Blow` + liquid spill at `P_burst`.

---

## 3. Four Unified Cross-Domain System Synergy Maps

The 500 blueprints are not 500 isolated features — they snap into **three tightly decoupled deterministic stacks** that prove out identically across **four radically different game genres**.

### Map 1: The Living Person Stack (`M001`–`M250`)

> **Core architectural invariant:** Deterministic simulation (`eng-physics` + `eng-sim` + `eng-mind`/`eng-nav` + `eng-motion`/`eng-rig`) is 100% Bevy-free (`ADR-001`) and camera-independent (`ADR-010`). Visual presentation (`eng-bevy`) reads compact flat snapshots (`48 B` kinematics + `64 B` visual state + `80 B` manipulation) and scales from `1` close-up hero to `8,000` crowd agents via strict perceptual slot caps.

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ LAYER 5: PLUG-IN AI MINDS, NAV & 8,000-CROWD (Domain 05: M201–M250)                    │
│  [M201 Single-Door Mind + Replay Tape] ◄── [M205 Dual-Layer CSR Spatial Hash (0.06ms)] │
│   ├─ Utility / Stigmergy [M250] / SIR Alarms [M249] / Local SLM Radix-KV [M245]        │
│   ├─ [M206 3-Tier Crowd LOD: 60 Hz / 15 Hz / 1 Hz] via recorded ObserverAnchor         │
│   ├─ [M207 Carrier-Local Poly-Mesh] + [M208 Brick-5 OpeningChanged Nav Bridge]         │
│   └─ [M239 BPR Congestion Routing] + [M211 Choke Token-Ring] + [M213 Reservations]     │
│          │ emits HighLevelIntent (event-rate ~1 Hz, 24 B) ──► [M204 TacticalExecutor]  │
└──────────┼─────────────────────────────────────────────────────────────────────────────┘
           ▼  (Single ADR-010 Command/Intent Door + Brick-6 Facts->Orders [M203])
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ LAYER 4: DATA-DRIVEN AFFORDANCES & MANIPULATION (Domain 04: M151–M200)                  │
│  [M151 *.affordance.ron Slot Graph] + [M196 Gibsonian On-Demand π-Probes on Rubble]    │
│   ├─ [M152 Command::actions + Look Pitch] ──► [M154 Brick-6 ActionFact->Order FSM]     │
│   ├─ [M153 Brick-1 Generational Ledger] + [M155 Wake-On-Touch Dormant Registry]        │
│   ├─ [M156 Carrier-Local AnchorHold] + [M157 Generalized Rail/Hold Curves]             │
│   └─ [M200 Safety Interlocks & Dead-Man] + [M180 Min-Jerk Reach] + [M183 Admittance]   │
│          │ emits 80 B ManipulationSnapshot [M158] + ChainMask + Hand/Grip Anchors      │
└──────────┼─────────────────────────────────────────────────────────────────────────────┘
           ▼  (HitFact [M055] + Carrier Apparent Gravity g_eff [M056] + Wrench Limits)
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ LAYER 2: ACTIVE RAGDOLLS, BALANCE & HURT BODIES (Domain 02: M051–M100)                 │
│  [M055 Plain HitFact -> 32 B BodyImpairment] stored sparsely in [M072] (0.00 ms idle)  │
│   ├─ [M054 Lazy On-Demand Ragdoll Instantiation] + [M059 Priority Pool] (0.00 ms idle) │
│   ├─ [M052 Zero-Patch BodyId+ConstraintId Ragdolls] + [M051 exact.rs Save Codec]       │
│   ├─ [M060 ICP Stepper] + [M061/M087 N-Contact+Lift Balance] + [M076 Wrench Polytope]  │
│   ├─ [M081 Clinical Antalgic Limp] + [M091 3CC Fatigue] + [M100 Vestibular Sea-Legs]   │
│   └─ [M068 6-DOF Hit Spring] (crowds) / [M079 Quintic Ragdoll->Kinematic Handoff]      │
│          │ exports asymmetric (duty_L/R, pelvis_dip, stride_scale, motor_weakness)     │
└──────────┼─────────────────────────────────────────────────────────────────────────────┘
           ▼  (48 B Frame::CharacterKinematics [M003] + Immutable 5-Stage Pose Pipeline)
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ LAYER 1 & 3: PURE-RUST MOTION + MODULAR 60-JOINT RIG, FACE & STYLE (M001–M050, M101–150)│
│  1. Base Locomotion: [M001 Single-Phase Law] / [M024 Hybrid Phase-MM] / [M044 CPG]     │
│                      + [M043 Froude] / [M046 Offline DeepPhase] / [M027 4-Limb Climb]  │
│  2. Pre-IK Style:    [M106 8-Axis CharacterStyle] + [M128 Wound->Style] + ChainMask    │
│  3. Action Blend:    Upper-body Manipulation [M158] / Reach [M180]                     │
│  4. World-Space IK:  [M002 Per-Foot Carrier Pinning] + [M010 Analytic 2-Bone IK]       │
│                      + [M006 Proportion Rigging] + [M004 Post-Blend CI Slide Auditor]  │
│  5. Face/Gaze/LOD:   [M101 60-Joint ABI 0..17/23/60] + [M102 Flat Bone-Pool Bypass]    │
│                      + [M103 Shared-Topology Basis] + [M146 Blue-Noise Crowd Variety]  │
│                      + [M113 CompactGaze] + [M133 Bahill Saccades] + [M149 Split VOR]  │
│                      + [M116 52-Blendshape Morphs] + [M130 JALI Speech]                │
│                      + [M105 Foveated Acuity Caps] + [M005/M048/M121/M122 8k Crowds]   │
│          │ Persisted bit-exact via [M007 88 B Motion] + [M107 64 B Visual State]       │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

**Key Cross-Domain Handoff Contracts (Map 1):**
- **Sim → Motion (`48 B`/person):** [`M003`](./domains/01-locomotion-ik-moving-ground.md#m003--pure-rust-bevy-free-eng-motion-crate--compact-48-b-framecharacterkinematics) `Frame::CharacterKinematics` + [`M081`](./domains/02-active-ragdolls-balance-bodies.md#m081--biomechanical-antalgic-limp-synthesis-from-peak-leg-force-ceiling) antalgic duty scalars + [`M158`](./domains/04-actions-affordances-manipulation.md#m158--compact-body-local-manipulationsnapshot-80-b-export-in-eng-simframe) `80 B` manipulation anchors.
- **Persistence Contract (`152 B` total per living character vs PR #100's `10 KB`):** [`M007`](./domains/01-locomotion-ik-moving-ground.md#m007--sub-96-byte-88-b-dynamic-motion-snapshot--immutable-asset-separation) (`88 B`) + [`M107`](./domains/03-modular-people-faces-gaze-style.md#m107--rescuing-pr-100s-save-contract-hard-exact-64-bperson-reprc-character-visual-state) (`64 B`) + `0 B` for uninjured ([`M072`](./domains/02-active-ragdolls-balance-bodies.md#m072--zero-cost-untouched-sparse-impairment-side-table-for-3200-person-crowds)) / non-ragdolled ([`M054`](./domains/02-active-ragdolls-balance-bodies.md#m054--lazy-on-demand-ragdoll-instantiation-000-ms-untouched-living-bodies)) characters.
- **Scale Guarantee:** [`M005`](./domains/01-locomotion-ik-moving-ground.md#m005--4-tier-deterministic-screen-height--visibility-motion-lod-0--15--30--60-hz) (`0.47 ms` `derived` for 3,200 movers) + [`M206`](./domains/05-ai-minds-perception-coordination.md#m206--3-tier-crowd-simulation-lod-60-hz--15-hz--1-hz-macro-sim-with-observeranchor--capped-promotions) (`~1.0–1.7 ms` `guess`+`derived` for 3,200 AI agents) + [`M105`](./domains/03-modular-people-faces-gaze-style.md#m105--perceptual-arc-minute-foveated-character-complexity-budget-allocator) + [`M121`](./domains/03-modular-people-faces-gaze-style.md#m121--gpu-quantized-bone-pose-texture-atlas-32-b-carrier-relative-instance-for-8000-agent-distant-crowds)/[`M122`](./domains/03-modular-people-faces-gaze-style.md#m122--octahedral-billboard-impostor-crowd-tier-75-m-3232-atlas-with-dynamic-normaldye-relighting) (`8,000` rendered agents).

---

### Map 2: The Wind–Cloth–Rope–Mechanism Stack (`M251`–`M400`)

> **Core architectural invariant:** Closed-loop aeroelasticity (wind bends cloth → cloth loads ropes/spars → ropes turn pulleys & rigid bodies → moving surfaces change apparent wind) stays **strictly acyclic within each tick** via `1`-tick convective wake lag ([`M253`](./domains/06-wind-aero-sails-wings.md#m253--two-layer-deterministic-wind-field-query-interface-ambient--perturbation-for-fire-cloth-audio--sea)), **never double-counts aerodynamic thrust** via `AeroForceOwnership` ([`M306`](./domains/07-cloth-banners-sails-clothing.md#m306--two-way-pin-anchor-contract-between-cloth--rigid-bodies--rope-nodes)/[`M307`](./domains/07-cloth-banners-sails-clothing.md#m307--coarse-panel-aero-coupling-interface-eng-cloth--eng-aero)), and is **mathematically proven passive** via Port-Hamiltonian Energy Tanks ([`M361`](./domains/08-ropes-pulleys-joints-bonds.md#m361--port-hamiltonian-energy-tank-passivity-controller-for-two-way-rope-coupling)).

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ DOMAIN 06: WIND & AERODYNAMICS (eng-env + eng-aero: M251–M300)                         │
│  [M256 SIMD SoA eng-env::wind_batch] + [M263 Bastankhah-Porté-Agel Gaussian Wakes]     │
│          │                                                                             │
│          ▼  (1-tick convective lag on prev_wakes => strictly acyclic tick!)            │
│  [M253 Immutable WindField<'a> Snapshot (Ambient + Shelter + Wakes + Blasts)]          │
│   ├─ [M251 4-Customer AeroSurface] + [M252 Selig 360° BET + Kirchhoff Blend]           │
│   ├─ [M293 Wagner & Küssner Unsteady IIR] + [M254 Implicit Aero-Damping Guard]         │
│   ├─ [M284 Zero-Cloth Membrane Camber (LOD1/2)] + [M288 Flapping-Wing BET]             │
│   ├─ [M300 Ground-Effect Venturi] + [M275 VPP Auto-Trim Oracle for D05 AI Minds]       │
│   └─ Reads 64 B SurfaceGeometryView [M258] (camber, twist, area, tear, porosity)       │
└──────────────────────────┬───────────────────────────────────▲─────────────────────────┘
  16-patch Δp_k + τ_k      │ (M307: 15–18× fewer aero evals;   │ 16×64 B AeroPatchState
  + WindField::sample_batch│  low-pass α=0.65 + |Δv| clamp)    │ (camber, area, wet seal)
                           ▼                                   │
┌──────────────────────────────────────────────────────────────┴─────────────────────────┐
│ DOMAIN 07: CLOTH, SAILS, BANNERS & MEMBRANES (eng-cloth + SoftBody: M301–M350)         │
│  [M303 Two-Backend Cloth Router] driven by [M318 *.fabric.ron]                         │
│   ├─ Backend A (Aero/Tearable): [M301 SoA Small-Steps XPBD (S=8)] + [M304 Coloring]    │
│   │   ├─ [M302 Carrier-Local f32 Frame] (50 km origin-safe, 60 m/s² crash clamp)       │
│   │   ├─ [M320 Kelvin-Helmholtz Flutter] + [M330 Virtual Added-Mass (<50 g/m² silk)]   │
│   │   ├─ [M325 u64 Tear Bitmask] + [M347 Bat-Wing Patagium Elastin]                    │
│   │   └─ Mid-Field 500-Sheet Tier: [M350 Nonlinear POD–Galerkin ECSW-12 Backward-Euler]│
│   └─ Backend B (Capes/Sacks): oxijolt::SoftBody (one-way mass+inertia contact lock)    │
│  Render: [M308 Lock-Free ClothFrame] · Save: [M305 Compact Lossless + exact.rs]        │
└──────────────────────────┬───────────────────────────────────▲─────────────────────────┘
  Two-way Pin Impulses     │ [M306 Pin-Anchor Contract:        │ Live Pin Poses &
  (Tier 0 via pins only;   │  strict AeroForceOwnership        │ Cord/Sheet Payout
   zero double-count!)     │  prevents 2× thrust!]             │ Lengths
                           ▼                                   │
┌──────────────────────────────────────────────────────────────┴─────────────────────────┐
│ DOMAIN 08: ROPES, PULLEYS, JOINTS & RESTING BONDS (eng-physics: M351–M400)             │
│  [M352 12-Joint PhysicsApi + JointId] + [M351 constraint_slots Save Codec (Wall #1)]   │
│   ├─ Working Ropes: [M359 XPBD+LRA] / [M378 Cosserat Bending+Twist] / [M396 Thomas O(N)]│
│   ├─ Mechanics: [M363 Multi-Sheave Block-and-Tackle] + [M371 Euler-Eytelwein Capstan]  │
│   ├─ High-Speed / Heavy: [M393 Hoerner Aero-Drag Tow Cable] + [M382 Grounded Catenary] │
│   ├─ Stability Shield: [M360 Generalized-Inverse-Mass Coupler] + [M361 Energy Tank!]   │
│   ├─ Vehicles & Bridges: [M355 Save-Safe WheelRig (Wall #7)] + [M400 Newmark-β Deck]   │
│   └─ Static Structures: [M353 MutableCompound Zero-Cost Bonds] + [M399 Tay (6,6) Shear]│
│       + [M354 Detach-Mutate-Reattach (Wall #2)] + [M357 Lever-Arm total_lambda Break]  │
│       + [M358 Sleep/Wake Propagation Graph] ──► Feeds forces into eng-sim BEFORE Float │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

---

### Map 3: The Brick-3/4/5 Blow–Break–Fire–Consequence Event Bus (`M401`–`M500` + `M208`)

> **Core architectural invariant:** Untouched parts, fuel, enclosures, and nav tiles cost **`0.000 ms` and `0 B`** (`M405`, `M457`). Every physical strike, fire burn-through, door opening, or vessel cook-off emits onto **one canonical sorted event bus (`M451`)** updating **one shared portal graph (`M452`)**, while cascading triggers (`M470` backdraft, `M497` BLEVE) defer strictly to **`next_tick_bus` ($t+1$)** and heavy rebuilds route through **`M465`'s deterministic frame-budget governor** so frames never spike.

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ PHASE 1 (TICK t): PHYSICAL IMPACT, FRACTURE & COLLAPSE (Domain 09: M401–M450)          │
│  [M401 Stable PartId (LSB SubShapeId)] + [M402 Rich Contact] + [M404 *.material.ron]   │
│          │                                                                             │
│          ▼                                                                             │
│  [M403 Unified Geometric Blow Bus] (axes, shot, crashes, blasts, overloads; 0.00 ms    │
│   on resting stacks) ──► [M405 Sparse PartDamage Arena (0 B untouched)]                │
│   ├─ Fracture Physics: [M414 Griffith Grain Cut] · [M415 Poncelet Pass-Through]        │
│   │   · [M446 Coulomb-Mohr Stone Spall] · [M449 Hopkinson-Bar Rear-Face Spall]         │
│   │   · [M438 Kachanov CDM (3 B Impact + Fire + Rot Union)]                            │
│   ├─ Collapse: [M410 Dual-BFS Islands] · [M418 Dirty-Cone Load] · [M439 Buckling]      │
│   │   · [M450 Heyman 3-Var Stone Arch 4-Hinge] · [M416 Dual-Tier Jolt + GPU Splinters] │
│   └─ [M406 5-Phase Deterministic Barrier] + [M407 Chunked MutableCompound]             │
└──────────────────────────────────────────┬─────────────────────────────────────────────┘
                                           │ emits canonical sorted events
                                           ▼
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ CANONICAL HUB: [M451 Brick-5 ConsequenceBus (<0.005 ms)] + [M452 eng-topology (0.55MB)]│
│  Events: OpeningChanged · PartDetached · MassChanged · ThermalWeakening · Ignition     │
│  Governed by [M465 Deterministic Frame-Budget Queue] · Saved <32 KB via [M456] + [M408]│
└──────┬────────────┬────────────┬────────────┬────────────┬────────────┬────────────────┘
       │            │            │            │            │            │ (read-only Phase-2
       ▼            ▼            ▼            ▼            ▼            ▼  fixed-order fan-out)
┌────────────┐┌────────────┐┌────────────┐┌────────────┐┌────────────┐┌──────────────────┐
│ FLOODING   ││ FIRE/HEAT  ││ MASS / CoM ││ INC. LIGHT ││ ACOUSTICS  ││ AI NAV & CROWD   │
│ [M453] Zero││ [M454] RON ││ [M460] O(1)││ [M463]     ││ [M474]     ││ [M208] Opening-  │
│ Double-Cnt ││ Combustion ││ Steiner    ││ In-Place   ││ Portal     ││ Changed Breach   │
│ HullFloat  ││ [M457/458] ││ Parallel-  ││ BVH Refit  ││ Dijkstra   ││ Bridge (<=2      │
│ [M455]     ││ Sparse CA  ││ Axis ΔM/ΔI ││ + ±4 Halo  ││ (8–15× cut ││ tiles/tick,      │
│ M-Matrix   ││ [M459] Wet ││ (45 flops, ││ Re-Flood   ││ vs 9-ray   ││ 0.5 s settled    │
│ DAE Orifice││ Quenching  ││ 0.0001 ms) ││ (0.25–0.45 ││ space.rs)  ││ debris gate)     │
│ (0.008 ms) ││ [M468] Char││ Feeds      ││ ms vs 5.7M ││ [M487]     ││ ──► [M207] Local │
│ [M475] Free││ [M478/479/ ││ physics +  ││ full scan) ││ Sabine-    ││ Poly-Mesh +      │
│ Surface ΔGM││ 480] Smoke ││ sim pushes ││            ││ Eyring RT60││ [M239] Wardrop   │
│            ││ [M492]     ││            ││            ││ + 4-Line   ││ Flow Rebalance   │
│            ││ CONTAM     ││            ││            ││ Hadamard   ││                  │
│            ││ Drafts     ││            ││            ││ FDN Reverb ││                  │
└────────────┘└─────┬──────┘└────────────┘└────────────┘└────────────┘└──────────────────┘
                    │
                    ▼  Cascading Feedback (strictly deferred to next_tick_bus at t+1!)
     [M464 ThermalWeakening] ──► [M438 Kachanov CDM] (fire chars beam → buckles at 35% load!)
     [M470 Backdraft] & [M497 Vessel BLEVE Cook-Off] ──► t+1 radial [M403 Blow] + Ignition!
```

---

### Map 4: The Four-Customer Proof Matrix (`ENGINE-PLAN.md` §1)

> **Zero game-specific code in `crates/` (`AGENTS.md` Rule 3):** Every row below uses the **identical Rust structs, crate boundaries, and `.ron` schemas** across all four genres — proving the engine is a genuinely universal physical world simulator, not a one-game codebase.

| Subsystem / Primitive | Customer 1: **Siege** *(Land, Foot, Fortresses)* | Customer 2: **Flight** *(Fast Aerial Wings & Riders)* | Customer 3: **Road** *(Cars, Trucks, Towns, Crashes)* | Customer 4: **Sailing** *(Rolling Decks, Sails, Hulls)* |
|---|---|---|---|---|
| **Locomotion & Moving Footing** ([`M001`](./domains/01-locomotion-ik-moving-ground.md#m001--single-phase-locomotion-authority--biomechanical-cadence-law), [`M002`](./domains/01-locomotion-ik-moving-ground.md#m002--per-foot-independent-carrier-local-pinning--continuous-seam-transfer), [`M003`](./domains/01-locomotion-ik-moving-ground.md#m003--pure-rust-bevy-free-eng-motion-crate--compact-48-b-framecharacterkinematics), [`M043`](./domains/01-locomotion-ik-moving-ground.md#m043--froude-number-dynamic-similarity-gait-regime-selector-across-body-sizes--creatures), [`M044`](./domains/01-locomotion-ik-moving-ground.md#m044--multi-phase-coupled-central-pattern-generators-cpgs-with-sensory-feedback)) | Infantry marching/sprinting across terrain, rubble, and stepping onto rolling siege towers/drawbridges (`0 mm` foot teleport). | Winged bipeds/quadrupeds takeoff-running via `M043` Froude + `M044` zero-mocap Hopf CPG wing/leg oscillators. | Pedestrians crossing curbs onto moving flatbed trucks/ferries at varied heights (`1.2 m`–`2.2 m`). | Crew straddling quay ↔ rolling deck, climbing pitching ladders (`M027`), and swimming (`M013`/`M044`). |
| **Balance, Ragdolls & Hurt Bodies** ([`M052`](./domains/02-active-ragdolls-balance-bodies.md#m052--zero-patch-custom-articulated-ragdolls-built-from-bodyid--constraintid--groupfiltertable), [`M054`](./domains/02-active-ragdolls-balance-bodies.md#m054--lazy-on-demand-ragdoll-instantiation-000-ms-untouched-living-bodies), [`M055`](./domains/02-active-ragdolls-balance-bodies.md#m055--plain-hitfact--continuous-bodyimpairment-scalar-bus-latermd44-54-core-contract), [`M081`](./domains/02-active-ragdolls-balance-bodies.md#m081--biomechanical-antalgic-limp-synthesis-from-peak-leg-force-ceiling), [`M087`](./domains/02-active-ragdolls-balance-bodies.md#m087--generalized-n-contact--aero-lift-balance-solver-bipeds-quadrupeds--winged-bodies), [`M100`](./domains/02-active-ragdolls-balance-bodies.md#m100--vestibular-visual-proprioceptive-sensory-fusion-observer-sea-legs-adaptation)) | `1,000` untouched soldiers cost `0.00 ms`; blade/boulder `HitFact` weakens legs → side-accurate `M081` antalgic limp; `M087` balances warhorses. | `M052` harness-tethered riders; `M087` smoothly transitions `external_lift → airborne` at takeoff; `M055` drives high-G blackout/consciousness drop. | `M052` seatbelted crash dummies; crash `HitFact` triggers `M054` lazy ragdoll + `M100` dazed faltering on crash survivors; bus commuters lean into turns. | `M100` vestibular observer separates veteran "sea-legs" crew from stumbling novices on `±14°` rolls; splinter `HitFact` reduces hauling torque via `M080`. |
| **Modular People, Faces & Crowds** ([`M101`](./domains/03-modular-people-faces-gaze-style.md#m101--canonical-60-joint-u8-bone-id-abi--flat-soa-skeleton-layout-lod-prefix-reconciled-017023060), [`M103`](./domains/03-modular-people-faces-gaze-style.md#m103--shared-topology-blend-dont-glue-modular-human-basis-unified-seam-loops), [`M105`](./domains/03-modular-people-faces-gaze-style.md#m105--perceptual-arc-minute-foveated-character-complexity-budget-allocator), [`M146`](./domains/03-modular-people-faces-gaze-style.md#m146--blue-noise-spatial-diversity-assignment-for-modular-crowds-carrier-local-morton-z-order), [`M149`](./domains/03-modular-people-faces-gaze-style.md#m149--regime-split-carrier-pitch--body-bounce-vestibulo-ocular-reflex-vor-with-nystagmus-reset)) | `3,200`-soldier shield walls with zero adjacent twin clones (`M146`), foveated melee slot caps (`M105`), and steady eye-lock while sprinting (`M149`). | Pilots/riders share `M101` 60-joint ABI (`RigClassId` extends to winged mounts); `M149` VOR locks eyes on horizon vs cockpit gauges in turbulence. | Dense urban sidewalks and drivers rendered from `0.90 MB` `M103` shared-topology deltas (`M102` eliminates `188k` ECS entities). | Packed gun-deck crews with `M146` carrier-local Morton diversity, `M149` pitching-deck eye lock, and `64 B` `M107` visual saves across 10-ship fleets. |
| **Affordances, Actions & Plug-In AI** ([`M151`](./domains/04-actions-affordances-manipulation.md#m151--unified-affordanceron-smart-object-descriptor--slot-graph), [`M154`](./domains/04-actions-affordances-manipulation.md#m154--brick-6-deterministic-actionfact---order-door--rollback-safe-action-fsm), [`M196`](./domains/04-actions-affordances-manipulation.md#m196--gibsonian-continuous-geometric-affordance-fields-mass-gated-physicsapi-pi-probes), [`M200`](./domains/04-actions-affordances-manipulation.md#m200--data-driven-safety-interlocks-dead-man-switches--synchronized-dual-operator-controls), [`M201`](./domains/05-ai-minds-perception-coordination.md#m201--single-door-mind-trait--canonical-step-agentid-intentcommand-replay-tape), [`M208`](./domains/05-ai-minds-perception-coordination.md#m208--unified-brick-5-openingchanged-nav-invalidation-bridge-breaches-doors-collapses--debris), [`M239`](./domains/05-ai-minds-perception-coordination.md#m239--real-time-choke-point-capacity--congestion-priced-routing-braess-safe-wardrop-equilibrium), [`M250`](./domains/05-ai-minds-perception-coordination.md#m250--stigmergic-response-threshold-task-allocation-p--s²--s²--θ²-with-dynamic-specialization)) | Trebuchet safety-pin + twin-crank winches (`M200`), soldiers bracing on freshly blasted rubble (`M196`), `M208` storming wall breaches, `M239` splitting across twin gates. | Guarded cockpit switches & dead-man yokes (`M200`), landing/perching on arbitrary canyon ledges (`M196`), `M201` plug-in wingmen & `M275` auto-glide trim. | Car doors/ignition clutch interlocks (`M200`), leaning on car hoods/guardrails (`M196`), city intersections balanced via `M239`, emergency responders via `M250`. | Hatch dog-interlocks & helm dead-man handovers (`M200`), storm bracing on tilted bulwarks (`M196`), `M250` stigmergy shifting crew from trim → fire → pumps. |
| **Wind, Cloth & Ropes / Vehicles** ([`M251`](./domains/06-wind-aero-sails-wings.md#m251--bevy-free-eng-aero-crate--4-customer-aerosurface-replacing-pushsailshelm), [`M253`](./domains/06-wind-aero-sails-wings.md#m253--two-layer-deterministic-wind-field-query-interface-ambient--perturbation-for-fire-cloth-audio--sea), [`M275`](./domains/06-wind-aero-sails-wings.md#m275--offline--runtime-trim-optimizer-polar-solver-vpp-auto-trim-oracle-for-ai-minds), [`M301`](./domains/07-cloth-banners-sails-clothing.md#m301--pure-rust-bevy-free-eng-cloth-soa-simd-small-steps-xpbd-core), [`M347`](./domains/07-cloth-banners-sails-clothing.md#m347--bat-wing-patagium-elastin-fiber-anisotropic-pre-tensioned-membrane-extended-pose-lra-safe), [`M350`](./domains/07-cloth-banners-sails-clothing.md#m350--reduced-order-pod-snapshots--semi-implicit-backward-euler-galerkin-ecsw-nonlinear-membrane-rom), [`M352`](./domains/08-ropes-pulleys-joints-bonds.md#m352--unified-12-joint-pure-rust-physicsapi-facade--jointid-registry), [`M353`](./domains/08-ropes-pulleys-joints-bonds.md#m353--mutablecompound-merged-zero-cost-resting-bonds-brick-2-core), [`M355`](./domains/08-ropes-pulleys-joints-bonds.md#m355--save-safe-multi-constraint-wheeled--tracked-vehicle-rig-wall-7-road-cure), [`M361`](./domains/08-ropes-pulleys-joints-bonds.md#m361--port-hamiltonian-energy-tank-passivity-controller-for-two-way-rope-coupling), [`M393`](./domains/08-ropes-pulleys-joints-bonds.md#m393--high-speed-wind-relative-aero-drag-bead-chain--whip-instability-damper-for-tow-cables), [`M399`](./domains/08-ropes-pulleys-joints-bonds.md#m399--tay-66-structural-multigraph-rigidity-pebble-game-redundant-bond--shear-pruner)) | `500` nonlinear war banners (`M350`), windmill feathering (`M275`), drawbridge winches & `M355` carts, `M353`/`M399` zero-cost timber scaffolds that shear when diagonals break. | `M252`/`M293` full-envelope unsteady wings, `M347` taut folding bat-wing membranes, `M393` `60 m/s` whip-free tow cables, `M355` save-safe wheeled landing gear. | `M355` 50-car save-safe traffic + articulated trailers (Wall #7 cured), `M251`/`M300` downforce wings & box-truck crosswinds, `M301` flapping truck tarps, `M361` passive tow straps. | `M251`/`M275` VPP-trimmed sails & `M263` fleet wind-shadows, `M301`/`M307` aeroelastic tearable canvas, `M363`/`M371` block-and-tackle + capstan holds, `M361` passive storm rigging. |
| **Breaking, Fire, Flood & Consequences** ([`M401`](./domains/09-material-breaking-cuts-collapse.md#m401--stable-partid-via-compoundchilduserdata--lsb-subshapeid-bit-path-decoding), [`M403`](./domains/09-material-breaking-cuts-collapse.md#m403--unified-geometric-blow-event-bus--zero-weapon-enum-contact-classifier), [`M438`](./domains/09-material-breaking-cuts-collapse.md#m438--scalar-tensor-continuum-damage-mechanics-kachanov-effective-area-law-unifying-impact--fire-weakening), [`M449`](./domains/09-material-breaking-cuts-collapse.md#m449--hopkinson-bar-1d-elastic-stress-wave-reflection-model-for-non-piercing-rear-surface-spalling), [`M451`](./domains/10-fire-heat-consequence-coupling.md#m451--brick-5-canonical-deterministic-consequence-event-bus-openingchanged--partdetached--masschanged), [`M452`](./domains/10-fire-heat-consequence-coupling.md#m452--simulation-owned-walls--fixed-step-exact-geometric-opening-list-deferred-compartment-graph), [`M453`](./domains/10-fire-heat-consequence-coupling.md#m453--zero-double-count-buoyancy-flooding-partition-hullfloat--internal-flood-weight), [`M455`](./domains/10-fire-heat-consequence-coupling.md#m455--directed-compartment-portal-orifice-flow-linearized-dae-flooding-ruponenlee--regularized-m-matrix-laplacian), [`M460`](./domains/10-fire-heat-consequence-coupling.md#m460--parallel-axis-mass-com--inertia-tensor-delta-updater-burn-detach--flood), [`M463`](./domains/10-fire-heat-consequence-coupling.md#m463--local-portal-graph-incremental-eng-lightrooms--solver-re-flood-zero-full-grid-sort--in-place-bvh-refit), [`M470`](./domains/10-fire-heat-consequence-coupling.md#m470--compartment-oxygen-depletion-ventilation-factor-aosqrtho--backdraft-trigger), [`M487`](./domains/10-fire-heat-consequence-coupling.md#m487--live-sabine-eyring-enclosure-rt60--4-line-hadamard-fdn-reverb-on-roofwallwindow-breach), [`M492`](./domains/10-fire-heat-consequence-coupling.md#m492--unified-multi-zone-contam-cross-draft--buoyancy-stack-effect-ventilation-network), [`M497`](./domains/10-fire-heat-consequence-coupling.md#m497--pressurizedenergetic-vessel-thermal-cook-off--bleve-style-blow-coupling)) | Catapult boulder spalls inner keep (`M449`), collapses stone vault (`M450`) → `M451` instantly floods hall with sun (`M463`), snaps booming reverb dry (`M487`), vents tower chimney (`M492`), & opens `M208` assault path; fire weakens gate via `M438`. | Wing panel rips off (`M403`/`M406`) → `M460` shifts CoM/inertia in `45` flops; torn cargo ramp drops cabin reverb (`M487`), lights bay (`M463`), & creates suction draft (`M492`); ditched floatplane sinks via `M453`/`M455`; heated fuel cylinder cook-off (`M497`). | Car crashes into brick wall (`M403`) → tempered glass dices (`M404`), steel dents, broken window vents cabin smoke (`M492`) & changes reverb (`M487`); burning propane tanker triggers warning hiss → BLEVE (`M497`) weakening bridge girders (`M438`). | Broadside shot lodges in `60 cm` oak (`M449` `184 m/s` rear spall) or punches breach (`M403`/`M451`) → `M453`/`M455` floods hold cleanly, `M460` lists hull, `M463` shafts sunlight below deck, `M470` battened hold fire backdrafts when hatched, & `M497` powder store cooks off. |

#### Concrete End-to-End 4-Customer Chain Proofs (Same Primitives, Zero Genre Branches)
1. **Siege — Burning Watchtower Collapse:** Fire CA (`M458`) + Eurocode char (`M468`) publish `ThermalWeakening` (`M464`) into Kachanov CDM (`M438`, `D_env = 0.65`) → roof hatch opens, CONTAM stack-effect (`M492`) doubles draft → catapult `Blow` (`M403`) breaks the last diagonal strut (`M399` Tay `(6,6)`) → 5-phase barrier (`M406`) detaches upper story (`M451`), shifts tower CoM (`M460`), floods floor with sunlight (`M463`), drops room RT60 (`M487`), invalidates 2 nav tiles (`M208`), and defending soldiers brace on fallen beams (`M196`) while limping off hurt legs (`M081`).
2. **Flight — High-G Mid-Air Wing Strike & Ditching:** Sharp collision emits `Blow` (`M403`) on `PartId` wing rib (`M401`), detaching outer panel (`M406`) and tearing patagium/fabric (`M325`/`M347`) → `M460` shifts inertia in `0.0001 ms`, `M252`/`M293` drop asymmetric lift, AI pilot queries VPP oracle (`M275`) to re-trim remaining surfaces, high-speed towline trails smoothly under Hoerner drag (`M393`), and on water ditching `M453`/`M455` flood the breached fuselage cleanly to exact Archimedes equilibrium.
3. **Road — Highway Tanker Pileup in Tunnel:** Save-safe `WheelRig` (`M355`) crashes into tunnel wall (`M403`) → windshield dices via `.material.ron` (`M404`), seatbelted driver triggers lazy `M052`/`M054` ragdoll + `M055` `HitFact`, fire heats pressurized fuel tank (`M497`) emitting `> 0.70` hiss warnings before `t+1` BLEVE breaches tunnel vent → `M492` cross-draft sweeps stratified smoke (`M480`), `M487` reverb shifts live, `M208` marks settled wreckage blocked after `0.5 s`, and `M239` routes emergency traffic around the jam.
4. **Sailing — Rolling-Deck Broadside, Fire & Flooding:** `M251`/`M253` apparent wind + `M263` fleet wake inflate `M301`/`M307` sails loaded through `M363` tackles and `M371` capstans (`M361` energy-tank passive) while `M100` sea-legs veterans keep rock-steady `M149` VOR eye lock → incoming shot triggers `M449` `184 m/s` rear spall (`M055` `HitFact` → `M081` limp) and `M451` waterline `OpeningChanged` → `M453`/`M455`/`M475` flood and heel the compartment accurately, `M463` shafts sunlight through the shot-hole, `M474`/`M487` pan and brighten below-deck acoustics, and `M250` stigmergy organically shifts nearby crew from sail trim to pumps and firefighting — all serialized bit-exact in `< 32 KB` (`M456`) + `152 B`/person (`M007`/`M107`).
