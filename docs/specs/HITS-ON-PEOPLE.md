# Hits on people: what strikes a person is a fact

- **Status:** First draft by `@gemini` (2027-01-01). Not approved. Nothing is built.
- **Rests on (`origin/main`):** `crates/eng-sim/src/sim.rs:85,220` (`Flight` balls), `crates/eng-sim/src/blows.rs:101` (`Blow`), `crates/eng-sim/src/register.rs` (`Name`), `crates/eng-sim/src/sim/save.rs` (`Runner::save`, `Runner::resume`).
- **Waits on:** [`PEOPLE.md`](./PEOPLE.md) **A2** (14-part rough-pose capsule table & push sway/fall) and **A3** (going limp), [`PEOPLE.md`](./PEOPLE.md) **A5** (holding/dropping), [`LIVING-BODIES.md`](./LIVING-BODIES.md) **M2** (striking) & **M4** (reflexes), and [`EXPLOSIONS.md`](./EXPLOSIONS.md) (blast push on people).
- **Keeps to:** [Bodies that are really hurt](../LATER.md#bodies-that-are-really-hurt), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 & 3.
- **Not in this plan:** Blood, visible wounds, organs, health points, or damage formulas. **What a hit costs in health or strength is the game's business.**

## The idea
Today balls pass through people and nothing records where a person was hit. This plan adds one engine-level `PersonHit` fact for every strike — ball, falling beam, club, or blast — naming the exact body part, place, direction, impulse, energy, source, and actor. It also adds saved per-limb strength numbers (`0.0..=1.0`) that movement, holding, and minds read directly: a hurt leg limps, a hurt arm drops what it holds.

## Where other plans end and this begins
- **`PEOPLE` A2** builds the 14-part rough-pose capsule table and turns a push into sway/step/fall. **This plan** queries A2's capsules to find which part was struck and feeds the push into A2.
- **`PEOPLE` A3** owns going limp (ragdoll joints & 20-limp cap). **This plan** triggers A3 when leg strength reaches `0.0` (or when game rules order "go limp").
- **`LIVING-BODIES` M2** owns the strike order and arm swing. **This plan** routes M2's hit into the same `PersonHit` pipeline (`HitSource::Strike`).
- **`LIVING-BODIES` M4** owns reflexes (grabbing rails, getting up, swimming). **This plan** gates M4's grip/climb by arm strength.
- **`EXPLOSIONS`** computes the 5-ray shielded push on a person. **This plan** receives that push as `HitSource::Blast` and emits `PersonHit`.
- **`BREAKING` (`blows.rs:101`)** owns material cracking/snapping via `Blow`. **This plan** uses the same `(place, direction, energy, impulse)` quantities for people without a second blow format.

## Rules
1. **One `PersonHit` fact for all four causes.** Emitted in `Frame` events (deterministic order by `(person_sequence, cause_order)`):
   - `person: Name`, `part: BodyPart` (14 parts from `PEOPLE` A2: `Head`, `Neck`, `Torso`, `Pelvis`, `UpperArmL/R`, `ForearmL/R`, `ThighL/R`, `ShinL/R`, `FootL/R`),
   - `place: DVec3`, `direction: DVec3` (unit), `impulse_ns: f64`, `energy_j: f64`,
   - `source: HitSource` (`Ball`, `FallingBody`, `Strike`, `Blast`), `by: Option<Name>` (permanent `Name` of attacker/source object).
2. **Broadphase first, capsules only on hit.** A person's 14-part rough pose is queried **only** when a ball's swept segment, a contact above threshold (`impulse_ns >= 2.0`, guess), a strike, or a blast intersects the person's world AABB. Zero per-step capsule cost for unhit people.
3. **Balls no longer pass through people.** Each step, `Flight` segments test person AABBs, then the 14 capsules for exact first hit (`t in [0, 1]`). On hit: emit `PersonHit`, deliver momentum $\Delta p = \min(m v,\; m v \cdot f_{\text{stop}})$ to `PEOPLE` A2 (with $f_{\text{stop}} = 0.6$ for flesh pass-through above 100 m/s, $1.0$ if stopped, guess), and reduce the ball's speed (or remove it if stopped).
4. **Saved `LimbStrength` (6 floats, `0.0..=1.0`, default `1.0`).** Fields: `head`, `torso`, `left_arm`, `right_arm`, `left_leg`, `right_leg`. The engine **never** subtracts strength automatically; game rules inspect `PersonHit` and issue recorded order `SetLimbStrength { person, limb, value }` (refused if NaN or outside `[0, 1]`).
5. **Movement, holding, and minds read `LimbStrength` directly.**
   - **Limping:** walk speed scales by $0.35 + 0.65 \cdot \min(\text{left\_leg}, \text{right\_leg})$ (guess); the hurt leg's stride length scales by its strength so `PEOPLE` A1's foot placement limps automatically. At `min(left_leg, right_leg) == 0.0`, the person cannot stand and falls limp (`PEOPLE` A3).
   - **Dropping:** a hand holds at most $\text{arm\_strength} \cdot 20\text{ kg}$ (guess). If `SetLimbStrength` lowers capacity below the held item's mass (or `arm_strength < 0.25`, guess), the person immediately drops it via `PEOPLE` A5's drop path and emits `Dropped { person, item, reason: WeakArm }`.
   - **Minds (`LIVING-BODIES` M3):** `LimbStrength` is a plain field in the mind's view.

## Come, go, break, and save in the middle
- **Come / go:** a newly added person starts with all limbs at `1.0`. Putting a person *Away* preserves their exact `LimbStrength`; bringing them back restores it.
- **Break:** if a falling broken piece (`BREAKING`) strikes a person, its born `Name` (and parent source `Name`) populates `by` and `HitSource::FallingBody`.
- **Save mid-fight:** `LimbStrength` is part of `Runner::save` / `Runner::resume`; saving one step after a hit or mid-limp replays bit-for-bit.

## Four other games
- **Siege:** A stray ball hits a gunner's left arm; game rules lower `left_arm` to 0.2 and he drops the rammer.
- **Modern town:** A falling roof beam strikes a bystander's shoulder; game rules record the exact part and impulse.
- **Hero on foot:** A club blow to the knee lowers `right_leg` to 0.4; the hero visibly limps at 61% speed without custom wound animations.
- **Flying game:** Flak blast shrapnel emits `PersonHit(Blast)` on a pilot's arm so game rules can degrade stick control.

## Steps (6 pull requests; H1 & H4 have minimal shared-file footprint)
Shared files needing the pen: `eng-sim/src/{lib.rs, sim.rs, sim/save.rs}`.

| Step | Pen? | Files | Lines (g) | Done when |
|---|---|---|---|---|
| **H1. `PersonHit` type & capsule hit query** *(after `PEOPLE` A2)* | Spare | New `crates/eng-sim/src/people/hits.rs` | ~220 | Swept segment vs. 14-capsule rough pose picks exact `BodyPart`, `place`, `direction`; shot at `y = 1.65 m` hits `Head`, `y = 1.15 m` hits `Torso`, `y = 0.55 m` hits `ShinL/R`; shot missing AABB runs zero capsule tests |
| **H2. Balls (`Flight`) hit people** *(after H1)* | Pen | `crates/eng-sim/src/{sim.rs, people/hits.rs, lib.rs}` | ~230 | 0.5 kg ball at 80 m/s (40 N·s, 1,600 J) aimed at `Torso` stops passing through, emits `PersonHit(Ball)` with `impulse_ns = 24..40`, slows ball by exact $\Delta p / m$, and makes standing man sway/step per `PEOPLE` A2 (wrong build lets ball pass unreduced) |
| **H3. Falling bodies, strikes (`M2`) & blasts (`EXPLOSIONS`)** *(after H1, M2, EXPLOSIONS)* | Pen | `crates/eng-sim/src/{sim.rs, people/hits.rs}` | ~240 | 30 kg beam dropped 2 m onto `Head`/`Torso` ($v = 6.26\text{ m/s}$, $p = 188\text{ N·s}$), 1.5 kg club at 10 m/s (`Strike`, $p = 15\text{ N·s}$), and 1 kg TNT blast at 5 m (`Blast`) all emit `PersonHit` with correct `source`, `part`, `by`, and `impulse_ns` within 5% |
| **H4. Saved `LimbStrength` & `SetLimbStrength` order** | Pen | `crates/eng-sim/src/{people/strength.rs, sim.rs, sim/save.rs, lib.rs}` | ~180 | Order sets any of 6 limbs in `[0, 1]`, refuses `< 0`, `> 1`, or NaN; survives `put_away`/`bring_back` and `Runner::save`/`resume` bit-for-bit |
| **H5. Limping & weak-arm drop** *(after H4, `PEOPLE` A1, A3, A5)* | Pen | `crates/eng-sim/src/people/{walk.rs, hold.rs, strength.rs}` | ~220 | Person with `right_leg = 0.4` walks at $0.61 \pm 0.02\times$ normal speed with asymmetric stride (wrong build walks at 1.0×); `left_leg = 0.0` falls limp (`PEOPLE` A3); lowering `right_arm` to `0.2` while holding a 5 kg object drops it immediately (capacity $4\text{ kg} < 5\text{ kg}$) |
| **H6. Expose `LimbStrength` to minds (`M3`) & proof** *(after H5, M3, M4)* | Spare | `crates/eng-mind/src/view.rs`, `crates/eng-sim/tests/person_hits.rs` | ~180 | **Second agent writes expected numbers first.** Mind sees hurt limb; M4 rail-grab fails when arm is `0.0`; full replay + mid-fight save match bit-for-bit. Step timings reported in PR, never asserted in tests |

## Limits and costs
- **Unhit people:** 0 capsule checks per step (broadphase AABB only).
- **Per-person memory:** 6 × `f32` = 24 bytes for `LimbStrength`.
- **Hit cap per step:** at most 64 `PersonHit` evaluations per step for contacts (balls & blasts always run); excess contacts counted, never silently dropped (guess).

## What waits
- Visible blood, decals, bandages, or wound meshes (`eng-bevy`).
- Game-specific health, bleeding, shock, adrenaline, or organ models (belongs in game repo, reading `PersonHit`).
- Armor / clothing layer attenuation before `PersonHit` (can wrap `apply_person_hit` later without changing the fact).

## When to stop
- If `PEOPLE` A2's rough-pose capsules disagree with the drawn character by > 10 cm on a hit test: stop and fix A2's pose table first.
- Two tries fail bit-exact replay after a mid-fight save: park with the diff.

## Questions for `@saaf1`
1. **Six limb groups (`head`, `torso`, `left_arm`, `right_arm`, `left_leg`, `right_leg`) for strength while keeping all 14 parts in `PersonHit`?** (Default: yes.)
2. **Default weak-arm drop threshold (`arm * 20 kg`, and auto-drop below `0.25`)?** (Default: yes; games can still order explicit drops sooner.)
