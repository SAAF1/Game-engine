# Gemini final check: the eight plans on `claude/relaxed-mccarthy-flg182`

- **Date:** 2027-01-01
- **Checked against:** `origin/main` (`4c6bd15`) and `origin/claude/relaxed-mccarthy-flg182` (`FETCH_HEAD`). No plans edited, nothing built.

## Verdicts (one line per plan)
1. **`FOILS-AND-AERO.md`:** **ready after these fixes** (1 must-fix: F2 board test omits water density).
2. **`MENUS-AND-SETTINGS.md`:** **ready** (no must-fixes; 1 small note on root `Cargo.toml`).
3. **`LASTING-SOUNDS.md`:** **ready after these fixes** (2 must-fixes: Rule 5 triggers `roll` on stationary crates aboard a moving ship; Rule 2 gives `Lasting::key` two incompatible Rust types).
4. **`SAVING-WHILE-PLAYING.md` (P1–P3):** **ready** (clean, verified against `exact.rs` and `save.rs`).
5. **`MACHINES.md` (M1, M4, M6):** **ready** (all sums re-derived and exact; 1 small note on `eng-sim` file list in M1).
6. **`LIVING-WEATHER.md`:** **ready after these fixes** (1 must-fix: LW3a references "the list of what lies on a thing" in `eng-sim`, which does not exist on `origin/main` yet; 1 nice-to-have on LW2 exposing weather in `Frame` so LW2b stays pen-free).
7. **`HITS-ON-PEOPLE.md`:** **ready after these fixes** (1 must-fix: Rule 4 omits the stride-length formula needed to hit H5a's `0.5 ± 0.05` target).
8. **`A-WORLD.md`:** **ready after these fixes** (1 must-fix: L1's "7 to 9 tiles" fails at a tile corner `(0, 0)` for both `<` [4 tiles] and `<=` [12 tiles]).

---

## Must-fix faults (worst first)

### 1. `LASTING-SOUNDS.md` Rule 5 — stationary crates on a moving ship will trigger `roll`
- **Evidence:** Rule 5 says: *"Over 0.2 m/s is `slide`. Less, while the centre moves over 0.2 m/s, is `roll` (g)."* For a crate sitting motionless on a ship moving at 5 m/s, relative slip at the contact is `0.0 m/s` (`<= 0.2`), while the crate's world centre speed is `5.0 m/s` (`> 0.2`). Every resting crate on a moving ship or cart would emit `roll`.
- **Exact replacement wording (Rule 5, sentences 3–4):**
  > Over 0.2 m/s is `slide`. Less, while the body's centre moves over 0.2 m/s **relative to the other body at the contact** (or its relative spin times distance to the contact exceeds 0.2 m/s), is `roll` (g).

### 2. `HITS-ON-PEOPLE.md` Rule 4 & H5a — missing formula for the shorter step
- **Evidence:** Rule 4 says *"the speed physics gets is scaled by 0.35 + 0.65 × the weaker leg (g), and the weak leg's step is shorter."* H5a requires *"Right leg at 0.4: 0.61 ± 0.02 of the speed, and the shorter step 0.5 ± 0.05 of the longer (g)."* Speed checks out (`0.35 + 0.65 × 0.4 = 0.61`), but no formula is given for the step ratio: a builder using `leg` directly gets `0.40` (fails `0.5 ± 0.05`), and one using `0.35 + 0.65 × leg` gets `0.61` (also fails `0.5 ± 0.05`).
- **Exact replacement wording (Rule 4, first sentence):**
  > The speed physics gets is scaled by 0.35 + 0.65 × the weaker leg (g), and each leg's step length scales by **0.2 + 0.8 × that leg's strength** (g; at 0.4 vs 1.0 this gives 0.52, inside 0.5 ± 0.05).

### 3. `FOILS-AND-AERO.md` F2 — board test omits fluid density (water vs. air)
- **Evidence:** F2 says: *"(1) Board: 5 kg, fin of 0.05 m² and ratio 6 at its centre of mass, 4 m/s ahead, 0.5 m/s sideways — sideways speed never changes sign, and the same test without damping must fail (at 10 kg it would pass, so keep the 5)."*
  - **My sum:** $\alpha = \text{atan2}(0.5, 4) = 7.13^\circ$, finite-AR $C_L \approx 0.585$.
  - In **water** ($\rho = 1025\text{ kg/m}^3$): $F_y \approx 243.6\text{ N}$, undamped $\Delta v_y = F_y / (5 \times 60) = 0.812\text{ m/s} > 0.5\text{ m/s}$ (flips sign and fails; at 10 kg $\Delta v_y = 0.406 < 0.5$ and passes).
  - In **air** ($\rho = 1.225\text{ kg/m}^3$): $F_y \approx 0.29\text{ N}$, undamped $\Delta v_y = 0.001\text{ m/s}$ (undamped build passes trivially). Because F2 is in `eng-aero`, a builder working alone could assume air.
- **Exact replacement wording (F2, test 1 & 2):**
  > (1) **Board (in water, ρ = 1025 kg/m³):** 5 kg, fin of 0.05 m² and ratio 6 at its centre of mass, 4 m/s ahead, 0.5 m/s sideways... (2) **Arrow (in air, ρ = 1.225 kg/m³):** 0.75 m...

### 4. `A-WORLD.md` L1 — "7 to 9 tiles" fails at a tile corner `(0, 0)`
- **Evidence:** L1 says *"One anchor heats 7 to 9 tiles and holds at most 16."* On a 256 m grid with `near = 256 m`, `far = 384 m`:
  - **My sum (distance from anchor to tile AABB):**
    - With `<=`: min **7**, max **12** (at corner `(0, 0)`, 4 incident + 8 edge-adjacent tiles are at distance 0 or 256 m).
    - With `<`: min **4**, max **9** (at corner `(0, 0)`, only the 4 incident tiles have distance `< 256 m`; at interior `(128, 128)`, 9 tiles).
  - A test placing the anchor at `(0, 0)` fails "7 to 9" under either operator.
- **Exact replacement wording (Rule 4 & L1):**
  > Rule 4: A tile heats when its box is within `<= near` of any anchor and cools when beyond `> far` of all.
  > L1 Done when: One anchor at tile centre `(128, 128)` heats 9 tiles, at `(10, 128)` heats 7–8, at corner `(0, 0)` heats 12 (`<=`), and holds at most 16 under `far = 384 m`.

### 5. `LASTING-SOUNDS.md` Rule 2 & S3 — `Lasting::key` has two incompatible Rust types
- **Evidence:** Rule 2 says *"The key is (`Name`, number); `Foley`'s own is (`BodyId`, kind)."* On `origin/main`, `eng-audio/src/player.rs` uses `BodyId` (no `Name`), while `hearing.rs` uses `Name`. A single struct `Lasting` in `lib.rs` (built in S3) cannot hold two different tuple types for `key` without naming the unifying type.
- **Exact replacement wording (Rule 2, sentence 2):**
  > `key` is a single `u64` (built by `LastingKey::named(name, slot)` or `LastingKey::body(body, kind)` with disjoint high bits, or an ordered enum `LastingKey { Named(u64, u32), Body(BodyId, u8) }`), so `Player` ranks and tie-breaks all lasting sounds in one order.

### 6. `LIVING-WEATHER.md` Rule 3 & LW3a — "the list of what lies on a thing" does not exist in `eng-sim`
- **Evidence:** Checked `origin/main` (`crates/eng-sim/src/` and `docs/specs/COATS.md`). `COATS.md` lives in `crates/eng-bevy/src/surface`; there is no coats/surface-layers list in `eng-sim` yet. A builder starting LW3a will look for an existing list.
- **Exact replacement wording (Rule 3, sentence 1):**
  > **Water on things** is stored in a new general map of what lies on a thing (`crates/eng-sim/src/wetness.rs`, keyed by `Name` and coat kind, so soot or snow can join it later), never as a bare `wet` field.

---

## Nice-to-have notes (not blockers)
- **`FOILS-AND-AERO.md` F3a:** Adding `Event::SetFoilAngle` will also touch `load.rs`, `fake.rs`, and `sim/joints.rs:230` (where `Event` is matched exhaustively on `origin/main`), just as noted in `LIVING-WEATHER.md`. Mentioning those three files saves the builder a surprise.
- **`LIVING-WEATHER.md` LW2 / LW2b:** State explicitly in LW2 that `Frame` exposes the simulation's current weather, so LW2b truly needs zero edits to `eng-sim/src/lib.rs` (no pen). Also name `crates/eng-bevy/src/indoors/mod.rs` (instead of "indoor light") in LW4b.
- **`HITS-ON-PEOPLE.md` H0 & H1:** `0.5 × (200 - 105) = 47.5 N s` (plan writes `47`) and `5.4 × (400 - 311) = 480.6 N s` (plan writes `485`, implying exit speed `310.2 m/s`); both are within H2's 5% tolerance, just worth noting exact decimals. Also mark `crates/eng-sim/src/people/` as created by `PEOPLE` A1/A2 (does not exist on `origin/main` yet).
- **`MACHINES.md` M1:** `JointKind::Hinge` is matched in `crates/eng-sim/src/joints.rs:163,214` (`From<Turns>` at line 97), so the file list is accurate; `M1` is 2 PRs (~250 lines each).
- **`MENUS-AND-SETTINGS.md` M1:** Root `Cargo.toml` is also touched by `FOILS` F1 and `A-WORLD` L1; the lead should merge those `Cargo.toml` edits cleanly in turn.

---

## What Claude changed or dropped from my drafts (verdict)
- **All major changes were improvements:**
  - `A-WORLD`: splitting 10 PRs → 14 PRs, making a lit fuse an anchor (`64 m / 128 m`), using `Contacts::touching` + `renewed` (since sleeping bodies emit no contacts), and fixing `is_born()` in `scene.rs:478` and `hearing.rs:142,210`.
  - `LIVING-WEATHER`: parking `ChangeSea` until felt + drawn sea move together, fixing the 11.7 m/s `gusts.rs` jump, and saving lamp shutoff step instead of counting down floats.
  - `HITS-ON-PEOPLE`: using `Struck::strike` with `flesh.material.ron` instead of a guessed `0.6` pass-through constant, adding `H3a` for `eng-physics` person contacts, and keeping `LimbStrength` to 4 limbs (arms/legs) without auto-triggering limp.
  - `LASTING-SOUNDS`: using existing Catmull-Rom (`mixer.rs:116`), capping wall rays to top 32, and noticing `Contact::speed == 0` for lasting contacts.
  - `SAVING-WHILE-PLAYING`: finding `hex()` (`exact.rs:39`) was 54 ms of the 118 ms physics save and parking P4 (loose water = 354 B/piece).
- **Nothing important from my drafts was wrongly dropped.** The only regressions introduced by the rewrites are the 6 must-fixes listed above (mostly missing edge-case wording in tests/rules).

---

## PR size check (my estimates, with tests)
All 55 PRs fit the 150–300 line target (a few sit at 280–320):
- **Foils (6 PRs):** F1 ~260, F2 ~220, F3a ~300 (includes `load.rs`/`fake.rs`/`sim/joints.rs`), F3b ~180, F4 ~150, F5 ~120.
- **Menus (5 PRs):** M1 ~260, M2 ~280, M3 ~220, M4 ~260, M5 ~120.
- **Lasting sounds (5 PRs):** S1 ~200, S2 ~200, S3 ~240, S4 ~220, S5 ~120.
- **Saving P1–P3 (3 PRs):** P1 ~180, P2 ~180, P3 ~200.
- **Machines M1/M4/M6 (6 PRs):** M1a ~250, M1b ~250, M4a ~225, M4b ~225, M6a ~180, M6b ~220.
- **Living weather (7 PRs):** LW1 ~220, LW2 ~240, LW2b ~140, LW3a ~200, LW3b ~180, LW4a ~200, LW4b ~160.
- **Hits on people (9 PRs):** H0 ~120, H1 ~180, H2 ~240, H3a ~240, H3b ~240, H4 ~180, H5a ~220, H5b ~200, H6 ~180.
- **A world (14 PRs):** L0a ~220, L0b ~240, L1 ~240, L2 ~220, L3a ~160, L3b ~220, L4 ~200, L5a ~200, L5b ~240, L5c ~220, L6 ~220, L7 ~180, L8 ~100, L9 ~220.

---

## Whole-list check: `NEXT-ROUND.md` order & 3-builder pen concurrency

### Dependency order
**No step waits for something that comes after it.** All upstream dependencies (`Wind A1/A2`, `Sound & Controls 1/2/5b`, `People A1–A6`, `Breaking d`, `Living Bodies M2–M4`, `Explosions X3/X4`, `Machines M3`) land in or before the approved rows preceding these 8 plans.

### Pen vs. non-pen breakdown (55 PRs total)
- **No `eng-sim` / `eng-physics` pen (27 PRs):** `F1, F2, F4, F5` (4), `Menus M1–M5` (5, `eng-bevy` only), `S1–S5` (5), `P3` (1), `M6a, M6b` (2), `LW1, LW2b, LW4b` (3), `H0, H1, H6` (3), `L1, L2, L8, L9` (4).
- **`eng-physics` pen only (4 PRs):** `P1`, `M1a`, `H3a`, `L3a`.
- **`eng-sim` pen (23 PRs):** `F3a, F3b` (2), `P2` (1), `M1b, M4a, M4b` (3), `LW2, LW3a, LW3b, LW4a` (4), `H2, H3b, H4, H5b` (4), `L0a, L0b, L3b, L4, L5a, L5b, L5c, L6, L7` (9).
- **Both pens (1 PR):** `H5a`.

### Will three builders stay busy under "take the pen late"?
- **Not if worked strictly top-to-bottom.** The first 3 plans (`Foils`, `Menus`, `Lasting Sounds`) contain **14 of the 27 pen-free PRs** and only **2 `eng-sim` pen PRs** (`F3a`, `F3b`). The last 3 plans (`Living Weather`, `Hits on People`, `A World`) contain **18 of the 24 `eng-sim` pen PRs** (including 9 in `A World` alone). If Builders 2 and 3 burn through `Menus` and `Lasting Sounds` early, they will run dry and sit behind Builder 1 during `Hits on People` and `A World`.
- **Suggested order tweak (no plan edits needed, just scheduling in `NEXT-ROUND.md`):**
  1. Start `eng-sim`-heavy work (`Foils F3a/b`, `Saving P1–P2`, `Machines M1/M4`, `Living Weather LW2–LW4a`) on **Builder 1** right away, while **Builder 2** runs `Menus M1–M5` (and grabs `eng-physics`-only pen steps `P1`, `M1a`, `H3a`, `L3a` whenever Builder 1 holds `eng-sim`), and **Builder 3** runs `F1/F2 → S1–S5 → P3 → LW1/LW2b/LW4b → H0/H1 → L1/L2/L8`.
  2. Holding `Lasting Sounds` (5 PRs) and `Menus` (5 PRs) as parallel ballast for Builders 2 and 3 keeps all three builders busy through `Hits on People`; only the final serial spine of `A World` (`L5a–L7`) drops to 1–2 builders.

---

## What I checked vs. what I assumed
- **Checked on `origin/main` (`4c6bd15`):** `eng-sim/src/{register.rs, news.rs, pieces.rs, blows.rs, joints.rs, sim/joints.rs, sim/coming.rs, sim/save.rs, sim/breaking.rs, splash.rs, lib.rs}`, `eng-sim/tests/kept/island.save`, `eng-physics/src/{save.rs, exact.rs, contacts.rs, joints.rs, character.rs, stride.rs, fake.rs, lib.rs}`, `eng-audio/src/{mixer.rs, player.rs, foley.rs, hearing.rs}`, `eng-env/src/{air.rs, climate.rs, lib.rs}`, `eng-input/src/mapping.rs`, `eng-bevy/src/{scene.rs, lamps.rs, ropes.rs, indoors/, play.rs, view.rs, show.rs, heard.rs}`, `assets/materials/words.ron`, `docs/references/sand80-2114-naca0012-re360k.md`, and `docs/specs/{EXPLOSIONS.md, PEOPLE.md, SOUND-AND-CONTROLS.md, COATS.md, LATER.md, NEXT-ROUND.md, HOW-WE-BUILD.md}`.
- **Re-derived by Python / hand:** `FOILS` F2 board water vs. air $\Delta v_y$; `LASTING` S1 Catmull-Rom error (`8.37e-13` at 1.0×, `3.06e-6` at 1.3×) and S3 pan dB shift (`9.54 dB/ear`); `MACHINES` M1 sag (`50 mm`) & period (`0.449 s`), M4 lift (`4.59 m`, `1.15 m`), inertia (`25 rad/s²`), and 47 rad/s wheel speed (`55.8 km/h`); `LIVING-WEATHER` LW3a rain accumulation (`0.50`) and `air.rs` drying at humidity 1 (`0.0`); `HITS-ON-PEOPLE` H3b blast impulse (`59.3 × 0.6 = 35.6 N s`), H5a speed (`0.61`), H5b hand loads (`80 / 240 / 320 N`); `A-WORLD` L1 tile counts (`<` vs `<=`) and L4 Jolt height-map quantization (`0.76 mm`).
- **Assumed (not run in Rust/Jolt):** Claude's measured trial numbers (`gusts.rs` 11.7 m/s jump, `exact.rs` 54 ms `hex()`, `H0` flesh `Struck::strike` exit speeds, and `MACHINES` M1 `-0.278 m` limit-spring sag).
