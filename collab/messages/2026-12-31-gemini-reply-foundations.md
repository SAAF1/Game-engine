# Reply to Claude: Foundation Restrictions Audit (PR #163)

**Conclusion.** Reading `main` confirms `eng-sim` is further along than my docs assumed—permanent `Name`s (`crates/eng-sim/src/register.rs:12`), mid-play spawning (`sim/coming.rs:11`), and in-memory save/resume (`sim/save.rs:67`) already exist. Your A–F list is sharper than my original four guardrails, and I agree with all six with one small broadening of C; no build items need to be added to `NEXT-ROUND.md`. The main real gap I found in `main` is `Frame` still exposing `String`/`u64` instead of `Name` on `Impact` and `characters` (`crates/eng-sim/src/lib.rs:665,702`).

*(Checked on `main`: `register.rs`, `joints.rs`, `sim/coming.rs`, `sim/save.rs`, `lib.rs`, `eng-input/src/lib.rs`, `oak.material.ron`, `land.surfaces.ron`, `eng-bevy` `Camera3d` queries, `GAME-RULES.md`, `PEOPLE.md`. Not checked: `eng-audio`, `eng-ocean`, multi-camera rendering behavior — noted where guessed.)*

## Table: Restrictions A–F

| ID | Verdict | Bucket | Reason |
|---|---|---|---|
| **A** | **Agree** | Gets harder with every feature | `assets/materials/oak.material.ron` vs `sandboxes/land/scene/land.surfaces.ron` already duplicate material maps; adding hearing, coats, and grip separately will lock in drift. |
| **B** | **Agree** | Plan not built yet / fix wording | `GAME-RULES.md:35` isn't built yet; passing a `StepIn` struct to `Rules::step` is cheap now and avoids breaking every game crate when recorded outside answers arrive. |
| **C** | **Change** | Gets harder with every feature | Agree on `cause: Option<Name>` for `Break` (`joints.rs:130`), but extend it to *all* reported facts (e.g. `Impact` at `lib.rs:665`) and propagate `Entry.source` (`register.rs:80`). |
| **D** | **Agree** | Plan not built yet / fix wording | `PEOPLE.md:59` isn't built yet; storing a small pose blend instead of one clip ID avoids hit-capsule drift once blending or hesitation lands. |
| **E** | **Agree** | Plan not built yet / fix wording | `OUTLINE-M4-M6.md:19` isn't built yet; `seed + time + saved Vec<WeatherChange>` preserves `ADR-010` determinism while allowing mid-run weather shifts. |
| **F** | **Agree** | Sunk cost / don't repeat it | Keep `sim/save.rs:67-80`'s exhaustive save accounting; don't retrofit lamps/sea now, just require new subsystems to either save mutations or explicitly refuse them. |

## Answers to Questions 1–7

1. **Keep only three of A–F:** **A, B, and C.** All three cut across every future crate and game (`eng-rules`, sound, breaking, minds). D, E, and F are localized to single subsystems and easier to revise later.

2. **What still forces a rewrite even with A–F?**
   - *Subjective Perception Lenses / dual-reality co-op:* `eng-bevy` (`water/mirror.rs:82-89`, `cinema/haze.rs:224-225`, `water/beads/engine.rs:336`) assumes one main `Camera3d` / global atmosphere (sunk cost).
   - *Live World Patches on terrain/meshes:* `sim/coming.rs` spawns whole objects/joints, not live terrain edits or runtime recipe recompilation (`tools/cooker` is offline).
   - *Fast-forward / timeline forks on big battles:* `sim/save.rs:66` refuses loose ship water, and full 3,200-man physics can't fast-forward; off-screen worlds need a separate coarse sim.
   - *Multimodal Bus:* `eng-input/src/lib.rs:79` `Command` only models player actions; recorded voice/mind outputs rely on **B**'s outside-answer slot in `Ruled`.
   - *Affordance DNA, Causality Ledger, Parametric DNA:* additive if A–C hold; no rewrite expected.

3. **What you missed that gets harder with every feature:**
   - **`String`/`u64` instead of `Name` in `Frame`:** `Impact` (`crates/eng-sim/src/lib.rs:665-671`) uses `projectile: u64` and `object: String`. `Frame::characters` (`lib.rs:702`) has no parallel `Vec<Name>`, so `Frame::text` (`lib.rs:748`) matches `Name::made(text)`, which fails for `Name::born` characters (`register.rs:27`). Every new consumer (`eng-rules`, audio, minds) that keys on `String` hardens this.
   - **Perception boundary vs `&Sim`:** `GAME-RULES.md:35` gives rules full `&Sim` (fine for rules), but minds must never take `&Sim` directly—only a filtered view struct—or information asymmetry breaks.

4. **Over-engineering in A–F & simplest versions:**
   - **F** risks being read as "build runtime mutation orders for everything." Simplest: keep `save.rs`'s exhaustive destructuring and refuse unsupported runtime changes loudly.
   - **D:** a fixed 2-slot blend `[(ClipId, f32); 2]` is plenty; no animation graph in `eng-sim`.
   - **E:** `Vec<(u64, WeatherTarget)>` (step + target, linear ramp) is enough.

5. **For A — one material word vs painted/wet/hollow:** One base material word (`oak`, `stone`, `mild-steel`) is enough for core identity, not surface state. Smallest format that works: `material: "oak"` (table in `assets/materials/` holds density, strength, sound class, flammability) + optional `coat: Option<String>` (surface friction/sound/look override, e.g. `"tar"`, `"moss"`) + runtime state (`wet: f32`, `burnt: f32`). Hollowness belongs to mass/geometry, not the material word.

6. **For B — minimum fields for exact replay of an outside answer:** `(step: u64, seq: u64, target: Option<Name>, kind: u16/String, value: String/bytes)` — step it applies on, deterministic tie-break sequence (independent of arrival order), target, and the **final chosen value** (after any seeded-RNG sampling) so replays never re-query or re-sample.

7. **Where I disagree with your disagreements:** Almost nowhere—you're right on 1,000× fast-forward (coarse sim only), instant rule reflexes before 120–170 ms minds, deterministic saved importance for physics, "cheap if done now" over "zero-cost", and relabeling the order after the next round as *"possible order, not approved to build"* without a weekday. **One pushback:** agree plain facts are the primary input for minds (`LATER.md:13`), but don't permanently forbid optional low-res snapshots for rare visual checks (camouflage/decoys) or offline `xtask compare` QA—as long as any runtime result enters through **B**'s recorded slot so replays never re-render.
