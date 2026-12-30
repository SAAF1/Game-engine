# Job 3: Short Draft Plans for the Three Unplanned Pieces

Three draft plans, each under 800 words, ordered with the two near-term engine pieces first and fire last (for a later round). Every number is tagged `[measured]`, `[source]`, or `[guess]`. None of these plans reopen water or smoke rendering.

---

## Plan 1: A Small Place for a Game's Own Rules (`ENGINE-PLAN.md`, Brick 6)

### The idea
Today `Runner<P>` (`crates/eng-sim/src/sim.rs`) accepts orders (`Runner::order`) and player commands (`Runner::command`), and outputs `Frame` and `Answer`s. Game rules live outside `Sim`: `sandboxes/skirmish/src/lib.rs` wraps `Sim` in `Battle`, indexes `sim.bodies()[ship]` directly, records its own `orders: Vec<Event>`, and cannot save or restore its state inside `Sim::save()` (`crates/eng-sim/src/sim/save.rs:58`).

Add a narrow, Bevy-free `Rules` trait in `eng-sim` that runs **between fixed simulation steps** on the simulation thread (`COME-AND-GO.md:49, 179`):
1. After step `N` finishes, the engine passes a read-only `Facts` view (`tick`, `Frame`, `answers`, object poses/tags, and step hit/contact/break events) into `Rules::step(&mut self, facts: &Facts, orders: &mut Vec<Event>)`.
2. Emitted `Event`s are queued for step `N + 1` through the **exact same order door** as a player or network peer (`ADR-010`, `LATER.md:17`), and written into the run's `Recording`.
3. `Rules` provides `save(&self) -> Result<String, SimError>` and `load(&mut self, text: &str) -> Result<(), SimError>`. `Sim::save()` stores that text in a new named field of `Saved` (bumping `save.rs` `VERSION` from `1` to `2`).
4. **Replay bypass:** When replaying a `Recording`, `Rules::step` is never called; recorded orders execute directly so replays remain bit-exact even if rule code later changes.
5. **No game words in `crates/`:** Objects carry optional plain string tags (`tags: Vec<String>`) in scenario/appear data so rules look up objects by `ObjectId` or tag instead of hardcoded body indices. Game-specific fields (ammo, laps, score, stamina) live inside the game's `Rules` struct, never inside `eng-sim`. Because `Rules` runs headless inside `eng-sim` with zero Bevy dependency, games can also run hundreds of sub-millisecond headless micro-sims for combat/AI tuning before rendering (`docs/references/fast-ai-feedback-loops.md`).

### Steps in order
1. Add `tags: Vec<String>` to object descriptions and expose stable `ObjectId -> (Pose, Motion, tags)` lookup on a read-only `Facts` struct in `eng-sim`.
2. Define `pub trait Rules: Send` (`step`, `save`, `load`) plus a zero-cost `NoRules` default; attach `Option<Box<dyn Rules>>` to `Runner` and record emitted orders inside `Recording` alongside player commands.
3. Add `rules: Option<String>` to `Saved` in `crates/eng-sim/src/sim/save.rs` (`VERSION = 2`) with deterministic round-trip tests and replay-bypass enforcement.
4. Add a tiny land test game (`sandboxes/gate-rules` or unit scenario): a lever body crossing an angle threshold emits an order that unlocks a hinged gate (or counts laps on a road loop), with zero water.
5. Migrate `sandboxes/skirmish` (`Battle`) onto `Rules` so it stops touching `sim.physics().body(...)` and saves/resumes cleanly mid-battle.

### "Done when" (decidable right answers)
- **Bit-exact mid-run save/load:** Run both the land test (`300` steps `[guess]`) and `skirmish` (`1,800` steps `[guess]`) straight through; run again saving at step `50%` and resuming into a fresh `Runner`; final `Frame` pose/motion bytes and `Rules::save()` text are **100% bit-identical (`0` diffs)**.
- **Replay without rules:** Replay the recorded `Recording` with `NoRules` attached; final `Frame` is **100% bit-identical** to the live run.
- **Zero cost when unused:** `NoRules` adds `0` heap allocations per step and `cargo xtask check` passes with zero game words in `crates/`.
- **Skirmish shrinkage:** `sandboxes/skirmish` compiles without calling `sim.physics()` or `sim.bodies()`, and loses its manual `orders: Vec<Event>` wrapper.

### When to stop
- Stop at a single Rust trait + text save/load + `Recording` integration. Do **not** build a scripting language (Lua/WASM), visual node editor, quest/health/team system, or per-object dynamic ECS component map.
- If migrating `skirmish` exposes missing `Facts` fields (e.g., hit energy/part), add only the plain physics fact — never a sailing-specific getter.

### Questions only the owner can answer
1. Should a future game be allowed to attach **multiple** small `Rules` modules to one `Runner` (e.g., match timer + AI commander), or is one composite `Rules` object per game enough?
2. Is `eng-sim` storing per-object game data inside the game's own `Rules` struct (keyed by `ObjectId`) sufficient, or do you want arbitrary key-value data authored per object directly in scenario `.ron` files (`ENGINE-PLAN.md` open question 5)?

---

## Plan 2: Connecting `eng-audio` and `eng-input` to the Window

### The idea
Both `eng-audio` (`Player::speakers` via `cpal`, `Player::record` via `hound`, `Foley`, `Physical` wall muffling, `Weather`) and `eng-input` (`Mapping`, `Mapper`, `DeviceInput`, `Command`, `Recording`) already exist and pass unit tests, but `crates/eng-bevy/Cargo.toml` depends on neither.

Wiring them into `eng-view` requires solving two real architectural constraints found in the code:
1. **Input latency vs `Ahead<S>`:** `crates/eng-bevy/src/ahead.rs:23` explicitly notes that `Ahead` buffers steps ahead and *"can take no input, and would feel it up to STEPS late."* Live play therefore needs a **Play mode** (`--play`, or auto-selected when a scenario defines a player and mapping) that steps synchronously (`0`-step buffer) while keeping `Ahead` for passive watching and benchmarks.
2. **Audio needs `&impl PhysicsApi`:** Both `Foley::listen(&world, people, tick)` (`crates/eng-audio/src/foley.rs`) and `Physical::blocked/covered` (`crates/eng-audio/src/space.rs`) query physics rays and contacts directly — data that `eng-bevy` does not hold when `Sim` runs off-thread. Running `Foley` + `Physical` alongside `Sim` (fed the camera/player `Listener` pose and `eng-env` `Weather { wind, rain_mm_h }` each step) keeps one source of truth, avoids copying physics geometry to Bevy, and works identically for live speakers and headless CI WAV recording (`ADR-011`).

### Steps in order
1. **Input bridge (`crates/eng-bevy/src/controls.rs`):** Depend on `eng-input`; read Bevy keyboard, mouse motion/buttons, and gamepad into `DeviceInput`; load a `.mapping.ron` file; call `Mapper::step` once per fixed step; feed `Command` into `Runner::command`. Add `--play`, `--record-input <path>`, and `--replay-input <path>` flags to `eng-view`.
2. **Playable camera:** When `--play` is active, attach the camera to the controlled `CharacterId` (first-person or short chase boom) with a raycast wall stop (`PhysicsApi::cast_ray`, closing `W461`/`W464` in `BREAKING-PLAN.md`) and mouse-look mapped through `Command::look`. Keep `--around` free-fly intact.
3. **Audio rate limit and distance delay in `eng-audio`:** Before wiring the window, add a per-step impact cap (e.g., loudest `8` impacts per step `[guess]`, closing `W207`) and a deterministic speed-of-sound delay queue (`343 m/s` dry air at `20 °C` `[source]`, closing `W221`) so distant cannon fire arrives late.
4. **Sim-to-Audio bridge:** Add `eng-audio` (with optional `speakers` feature) to `eng-bevy`. Run `Foley::listen` + `Physical` after each sim step using `Listener` + `eng-env` `Weather`, hand events to `Player::speakers(bank)` when a sound device exists (silent fallback if none), or `Player::record(bank)` under `--record-audio <wav>` / `cargo xtask shot --audio`.
5. **Dual verification:** Verify on a small land scene (walk, jump, drop a box behind a wall, fire a shot `170 m` away) with both live input recording/replay and headless WAV output.

### "Done when" (decidable right answers)
- **Input determinism:** Playing or injecting a scripted `DeviceInput` stream produces a `Recording`; replaying it in headless `eng-sim` and in `eng-view --play --replay-input` yields **bit-exact identical final `Frame`** (`0` diffs).
- **Controls latency:** In `--play` mode, a key press injected before render step `k` appears in `Runner::command` on the next fixed step (`<= 1` step = `16.7 ms` `[measured]` at `60 Hz`).
- **Headless audio gate (no Mac required):** Running `cargo xtask shot --audio` on the land test produces a valid 48 kHz stereo WAV where: (a) peak amplitude `<= 0.99` (zero clipping), (b) footsteps and drops land within `±1` step (`16.7 ms`), (c) the same drop behind a stone wall measures at least `6 dB` quieter `[guess]` than in open air, and (d) a shot `171.5 m` away arrives `0.50 s ± 0.02 s` (`30 ± 1` steps at `343 m/s` `[source]`) after the flash.
- **No sound-card crash:** Starting `eng-view --play` on a headless Linux machine without an audio device exits `0` cleanly (no panic).

### When to stop
- Stop once one local player can steer a character, hear spatialised/muffled/weather sound via `cpal` (and WAV in CI), and record/replay inputs cleanly.
- Do **not** build menus, key-rebinding UI, split-screen multi-listener audio, streamed OGG/MP3 music (`ADR-011`), or reverb rooms in this pass.

### Questions only the owner can answer
1. For `--play` mode's default camera, do you want first-person, over-the-shoulder chase, or a toggle key between both?
2. Should `eng-view` open in playable mode automatically whenever a scenario has a player, or require `--play` so opening a scenario still defaults to free-fly inspection?

---

## Plan 3: Fire That Spreads by Material *(For Later — Not the Coming Round)*

### The idea
**Do not build this in the coming round.** It depends on Brick 3 (material text files in `BREAKING.md`), Bricks 4–5 (breaking and simulation-owned walls/openings per `LATER.md:76–81`), and `WIND-AND-CLOTH.md` (wind field + cloth heat input).

When ready, build one small, deterministic, Bevy-free fire model (`eng-fire` or module in `eng-sim`) driven purely by **material properties and plain physical inputs** — never game-specific rules like "fire arrow" or "ship on fire":
- **Material text parameters (added to Brick 3's material files):** `ignition_temp_c` (e.g., dry oak `~300 °C`, canvas/hemp `~250 °C`, pitch/tar `~200 °C`, stone/iron = non-combustible `[source]`/`[guess]`), `burn_rate_kg_m2_s`, `heat_release_mj_kg`, `char_weakening_rate` (reduces bond/part strength per second), and `wet_heat_sink` (extra energy to boil off water before ignition).
- **Zero cost until hot:** Keep a sparse active set of heated/burning surface patches or part nodes (grid cells or part faces, e.g., `0.25–0.5 m` patch size `[guess]`). Cold objects do zero work per step. Patches return to cold and leave the active set once fuel exhausts or water/oxygen snuffs them.
- **Plain inputs and coupling:** Any cause passes `(place, energy_j, radius)`. Each fixed step, burning patches radiate/convect heat to nearby patches (biased upward by buoyancy and downwind by `eng-env` wind), feed plain heat to `WIND-AND-CLOTH` cloth patches (`WIND-AND-CLOTH.md:31`), throttle burn rate indoors by summing simulation-owned opening area (`LATER.md:80`) for draft/oxygen, cool from `eng-env` rain or loose-water contact, and continuously reduce Brick 4 bond/part strength so burned beams, doors, or masts collapse naturally through the existing breaking system.
- **Visual cues only (do not reopen smoke):** Fire emits deterministic light/ember/heat cues (note `Event::Smoke` in `crates/eng-sim/src/lib.rs:530` already accepts `heat: f64`) and updates surface char values for the existing surface shader.

### Steps in order (when its round arrives)
1. Extend Brick 3 material text files with optional combustion fields (`None` = non-flammable) and schema validation.
2. Build the sparse fixed-step thermal/burn patch solver (heat in -> moisture evaporation -> ignition -> upward/downwind spread -> fuel depletion -> sleep) in pure deterministic Rust with `Sim::save()` support.
3. Couple active fire patches to Brick 4 bond/part weakening (char reduces strength until structural collapse triggers automatically) and `WIND-AND-CLOTH` cloth heat input.
4. Couple to `eng-env` wind/rain and `LATER.md:80` simulation-owned openings (closed room starves fire; breaking a hole/opening a door feeds draft).
5. Connect minimal flame/char/point-light cues in `eng-bevy` (reusing existing lights and parked smoke hooks without redesigning smoke).

### "Done when" (decidable right answers)
- **Material contrast (zero material-specific code):** Identical `50 kJ` ignition pulse `[guess]` on dry oak, dry canvas, wet oak (`wetness = 1.0`), and stone produces: canvas ignites fastest, dry oak ignites and burns steadily, wet oak delays ignition or self-extinguishes until dried, and stone never ignites (`active_patches == 0`).
- **Wind and vertical spread:** On a vertical wooden wall in `0 m/s` wind, flame climbs upward at least `2×` faster than it spreads downward `[guess]`; in `8 m/s` horizontal wind, downwind spread distance exceeds upwind spread by at least `3×` `[guess]`.
- **Structural consequence:** Igniting the base of a wooden support post weakens its Brick 4 bond until the supported beam collapses with **zero** fire-specific collapse code.
- **Draft / openings:** The same fire inside a sealed stone room dies out once oxygen drops; opening a door or breaching a hole (`LATER.md:80`) restores burn rate.
- **Untouched cost & determinism:** A scene with `10,000` wooden parts and `0` active fires adds `< 0.01 ms/step` `[guess]`; mid-burn save/load and replay are **100% bit-exact**.

### When to stop
- Stop at believable patch-based spread, charring, material-driven structural collapse, wind/rain/opening coupling, and simple light/char rendering.
- Do **not** build volumetric fluid fire simulation, chemical gas species, flashover CFD, or new volumetric smoke shaders.

### Questions only the owner can answer
1. Should fire be able to **completely consume and delete** a wooden part, or leave blackened, brittle charred beams behind so ruins remain recognisable?
2. How fast should a wooden ship or house burn in gameplay time — realistic slow smoulder (`15–45 min`), or compressed game time (`2–5 min`) so players feel urgency during a single battle?
3. When fire reaches stored gunpowder or oil, is that a generic material property (`explosive_energy_j` in the material file) or handled by the game's Brick 6 rules?
