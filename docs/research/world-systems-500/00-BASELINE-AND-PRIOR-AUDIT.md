# 00 — Baseline Codebase & Prior-Research Deduplication Audit (`W001–W500`)

> **Branch:** `docs/world-systems-500` off `origin/claude/relaxed-mccarthy-flg182` (`a3a3adff`, 2026-12-29)  
> **Toolchain:** Rust `1.97.1` (Edition `2024`, `Cargo.toml:14-15`) · Bevy `=0.20.1` · `wgpu 30.0.2` · `naga =30.0.2` · `oxijolt =2.0.1+jolt-5.7.0` (`features = ["double-precision", "glam033"]`) · `glam 0.33` (`f64`, `serde`) · `cpal 0.17.3` · `hound 3.5.1` · `libm 0.2.16`.  
> **Purpose:** Single verified ground-truth reference for all 10 Domain Generators and all 10 Fresh Critics in Round 3 (`W001–W500`), preventing hallucinated APIs and zeroing out duplication with Round 1 (PR #155), Round 2 (PR #156), PR #153, and PR #154.

---

## 1. Live Codebase Ground Truth (Line-Cited)

### 1.1 `vendor/oxijolt`, `crates/eng-physics/` & `crates/eng-sim/`
- **Double Precision (`f64`) Is Active:** `Cargo.toml:43` enables `double-precision` + `glam033` on `oxijolt`. `Real = f64`; `RVec3` converts directly to/from `glam::DVec3` (`crates/eng-physics/src/units.rs:31-37`).
- **Hard Magnitude Limits (`vendor/oxijolt/src/limits.rs:37-61`):**
  - `MAX_POSITION = 1.0e7_f64` (`10,000 km` per axis in `f64`, vs `5 km` in `f32`).
  - `MAX_SHAPE_EXTENT = 2000.0` (`f32` metres around CoM).
  - `MAX_EXPANDED_SUB_SHAPES = 1 << 20`.
- **Floating-Origin Rebase (`vendor/oxijolt/src/world/rebase.rs:142-147`):**
  - `PhysicsWorld::rebase(&mut self, bodies_in_key_order: &[BodyId], rotation: Quat, translation: RVec3) -> Result<(), BodyError>` atomically shifts bodies, characters, vehicle gravity overrides, pulleys, and (if rotating) gravity/velocities without waking sleeping bodies.
  - **Verified Rebase Traps:** (1) `bodies_in_key_order` must list every body once (no detached bodies); (2) rotating rebase fails with `BodyError::RestrictedDofs` if any body has `< 6` DoFs; (3) **invalidates prior `save_state` snapshots** (`rebase.rs:225-227`); (4) forces added before rebase are not rotated; (5) rotating rebase requires `refresh_character_contacts` (`rebase.rs:136-139`); (6) **not yet exposed** in `eng-physics::World` or `PhysicsApi` (`crates/eng-physics/src/lib.rs:203-231`).
- **Terrain & Compound Shapes:**
  - `oxijolt` exposes `Shape::new_height_field` (`shape.rs:681`), `Shape::new_mesh` / `new_mesh_with_settings` (`shape/mesh.rs:246, 297`), `Shape::new_compound` (`shape.rs:762`), and `MutableCompound` (`shape/mutable.rs:80`).
  - `eng-physics` exposes `Box`, `Sphere`, `Capsule`, `Hull`, `Compound` (static only), `Mesh` (static only), `Ground(HeightGround)` (static only), `FromModel` (`crates/eng-physics/src/lib.rs:35-61`). `MutableCompound` is **not exposed** in `eng-physics`.
  - **`HeightGround` Limits (`crates/eng-physics/src/ground.rs:10-130`):** `columns >= 4`, `rows >= 4`, `spacing >= 0.01` m (`CLOSEST`), max half-extent `REACH = 1950.0` m (**`3.9 km` max tile width**), heights within `±1950.0` m, `bits_per_sample(16)`. Non-square grids are padded to square with `f32::MAX` holes (`ground.rs:124-129`).
- **VERIFIED JOLT VEHICLE UB TRAP (`vendor/oxijolt.patch:83-91`, `crates/eng-physics/src/exact.rs:49-55, 198-240`):**
  - `oxijolt` *does* contain full safe Rust vehicle bindings (`vendor/oxijolt/src/vehicle/mod.rs:1-604`, `tracked.rs:224`, `motorcycle.rs:221`: `create_wheeled_vehicle`, `create_tracked_vehicle`, `create_motorcycle`, `VehicleCollisionTester`, `TireFriction` callback, `DriverInput`).
  - **HOWEVER**, `vendor/oxijolt.patch:85-91` adds `pub unsafe fn export_state(&self) -> (Vec<u8>, Vec<u32>)` which calls `b.assume_init()` on every byte of Jolt's `SaveState` buffer (`# Safety: The world has no vehicles: Jolt leaves some bytes of a wheel's contact unset`). `crates/eng-physics/src/exact.rs:52-53` calls `unsafe { world.export_state() }` (`// SAFETY: this crate never makes a vehicle`), and `exact::Reader::world()` (`exact.rs:239`) asserts `constraint_count == 0`.
  - **Rule for Round 3 Vehicles (D08):** NEVER assume raw `oxijolt` vehicles are save-safe out of the box! Build on Round 2's save-safe `M355` explicit-constraint/raycast rig (zero-patch ADR-compliant) OR explicitly mark an `[ADR-CHALLENGE: ADR-012]` patch fixing `export_state` / `exact::Reader` with a zero-patch fallback.
- **Deterministic Stepping, Save & Queries:**
  - `World::new()` (`world.rs:78-87`): `.single_threaded()`, `PENETRATION_SLOP = 0.001` m, `VELOCITY_STEPS = 20`, `COLLISION_STEPS = 4` (`contacts.rs:10`), `DT = 1/60` (`eng-core/src/lib.rs:7`), `KG_PER_UNIT = 10.0` (`units.rs:8`).
  - `World::save` / `World::load` (`save.rs:477-505`): RON + FNV-1a checksum + hex `JoltState` (`exact.rs:13-20`); static meshes/heightfields omitted and supplied via callback + checksum (`save.rs:324-333`). `oxijolt/cross-platform-deterministic` is **off** (`Cargo.toml:43`); `exact.rs:22-37` embeds CPU vendor (`__cpuid(0)`).
  - `eng-sim`: fixed-step (`DT = 1/60`) + input replay + fingerprint verification (`crates/eng-sim/README.md:23`), **no** `Sim::save`/`Sim::load` yet.
  - **Collision Layers (`layers.rs:6-58`):** 2 broadphase (`NON_MOVING` for `World`, `MOVING` for rest); 6 public `Layer`s (`World`, `Hull`, `Prop`, `Projectile`, `Debris`, `Sensor`) + 2 internal (`person()`, `resting_person()`).
  - **Query API Gap (`crates/eng-physics/src/lib.rs:218`):** `PhysicsApi` exposes **only** `cast_ray(&self, from: DVec3, to: DVec3, ignore: &[BodyId]) -> Option<RayHit>` (`world.rs:349-366`). **No** `cast_shape`, `collide_shape`, `cast_ray_all`, layer filter, or camera-sweep on `PhysicsApi` (all exist in `vendor/oxijolt/src/query/{mod,cast,collide}.rs`).

### 1.2 `crates/eng-audio/` (ADR-011 Custom Mixer)
- **Dependencies (`Cargo.toml:12-23`):** `eng-core`, `eng-physics`, `hound`, `ron`, `serde`, optional `cpal` (`speakers` feature). **Not wired into `eng-sim` or `eng-bevy`** yet (only `sandboxes/land/src/lib.rs:63` calls `Foley::listen`).
- **Mixer (`mixer.rs:15-226`, `lib.rs:25`):** `RATE = 48_000` Hz (`800` frames per `60 Hz` tick); `mpsc` `Desk -> Mixer` channel (`Order::{Start, Move, Weather}`) + `Arc<[AtomicU64]>` finished-serial feedback; data-driven `Bank::voices` (`bank.rs:11`) with priority stealing (`heard.level_db + sample.left_db(age) + priority_db`, `player.rs:161, 217-227`) and `GIVE_WAY = 5 ms` crossfade-out (`mixer.rs:13, 95-98`); Catmull-Rom 4-point resampling (`mixer.rs:117-127`); per-voice 1-pole `LowPass` muffle (`mixer.rs:112, 143`); 4 ms (`192`-sample) lookahead brickwall `Limiter` at `0.95` (`limiter.rs:6-10`).
- **Spatial & Occlusion (`player.rs:8-15, 255-271`, `space.rs:7-75`):** Constant-power stereo pan (`SIDE = 0.8`), inverse-distance rolloff (`-20 log10(d.max(size))`), air-absorption LPF starting at `HAZE = 40.0` m; `Space::Physical` casts 1 direct + 4 bypass rays (`AROUND = 0.6 m` or `d/8`, smoothed at `WALLS_FOLLOW = 0.15`/step) and 5 upward `covered()` rays to `ROOF = 30.0` m.
- **Weather & Bank (`weather.rs:1-99`, `bank.rs:60-97`):** Procedural stereo noise (`Endless`) using Curle $v^3$ amplitude / Strouhal linear pitch for wind and $\sqrt{\text{rain\_mm\_h}}$ for rain; `Samples::Files` (WAV) or `Samples::Made` (load-time modal tones + filtered noise). Headless deterministic WAV via `Player::record(bank)` (`player.rs:77-83`).
- **Gaps:** No real-time modal/physical synthesis per tick, no looping/continuous pitch-modulated voices (engines, tires, rigging, fire), no Doppler, no HRTF/elevation, no reverb/early reflections, no underwater low-pass/hydrophone transition, no multi-listener support (ADR-010).

### 1.3 `crates/eng-ocean/` & `crates/eng-env/`
- **`eng-ocean` (`lib.rs:22-75`, `spectrum.rs:11-120`, `chop.rs:24-91`):** `WaterSurface::sample(x, z, t) -> WaterSample { height, normal, velocity }` and `below(x, z, t, from, to)`; JONSWAP (`WIND_WAVES = 96`, `SWELL_WAVES = 16`, `SHORTEST_FELT = 10.0` m, pure `libm`); 2 CPU FFT chop tiles (`128²`, `157 m` & `71 m`, down to `2.2 m`). **Strictly infinite deep-water** ($\omega = \sqrt{gk}$, `gerstner.rs:19-22`) — zero bathymetry/shoaling in simulation.
- **Render-Only Shore (`eng-bevy/src/water/shore.rs:1-120`):** Rasterizes static `Layer::World` colliders into a `Floor` grid (capped at `MOST_NODES = 512.0` per axis), blending out simulated waves between `4.5 m → 1.5 m` depth into refracted/breaking beach run-up (`breaker.rs`, `swash.wesl`).
- **`eng-env` (`lib.rs:32-65, 105-223`, `wind.rs:35-93`):** Pure stateless `Environment::new(climate, seed).at(time)` → `wind(pos, surface_y, size) -> DVec3` (Deaves-Harris profile + Kaimal 3D gusts), `weather(pos, surface_y) -> Weather { cloud_cover, rain_mm_h, drying_mm_h, visibility_m, temperature_c, humidity }`, `Clouds`, `Fog`, `Storm`/`Strike`, `SunPath`. **Gaps:** No snow/ice phase, no terrain/orographic wind shelter, no stateful surface wetness (only a single scene-wide `Wetness(f32)` in `eng-bevy/src/surface/mod.rs:37`).

### 1.4 `crates/eng-assets/`, `tools/cooker/`, `tools/surface-noise/` & `xtask/`
- **`AssetManifest` (`crates/eng-assets/src/lib.rs:15-140`):** `<name>.model.ron` stores `gltf_path` (BC7), `gltf_path_astc` (ASTC), `lods`, `colliders`, `ground` (16-bit PNG heightmap folded into `colliders`), `center_of_mass`, `float`, `interior_mask`, `holes`, `sockets`.
- **`tools/cooker/` (Node `>= 22.15`):** `cook.mjs` cooks `.glb`/`.glb.gz` + `.cook.json` → BC7 `.glb`, ASTC `.astc.glb`, `.model.ron`, `.report.json` (`< 1 mm` vertex drift check). Procedural scripts: `make-ship.mjs`, `make-detailed-ship.mjs`, `make-character.mjs`, `make-shore.mjs`, `cook-surfaces.mjs`. `tools/cooker/load-check/` is a Bevy verification crate.
- **`xtask/`:** `check` (`fmt`, `no_bevy` gate, `men`, `words`, `shaders` Naga 30.0.2 WGSL→MSL/HLSL, `vendored` patch check, `later`, `clippy -D warnings`, `cargo test`), `sim [--soak]` (`600 s`), `shot [--quick|--large|--shift <m>]` (headless `eng-shot` PNG + JSON metrics), `compare [--before]`, `video`, `studio`/`snap`.

### 1.5 `crates/eng-bevy/`, `crates/eng-input/`, Cameras, VFX & World Systems
- **Floating-Origin (`eng-bevy/src/scene.rs:103-105, 162`):** `Origin(DVec3)` snaps in whole `ORIGIN_STEP = 1000.0` m steps so shadow texels stay stable; `to_render(world, origin) -> Vec3`; verified by `Shifted<S>` and `xtask shot --shift`.
- **Cameras (`eng-sim/src/camera.rs:5-43`, `eng-bevy/src/orbit.rs:32-140`, `view.rs:36-58`):** Hermite spline keyframes (`Camera::view`) + `OrbitPlugin` (`NEAREST = 0.4 m`, `FURTHEST = 900 m`, `ABOVE_WATER = 0.45 m`, ship-roll blend `[10, 30] m`) + free-fly debug camera. **Gaps:** No third-person/vehicle/flight/tactical follow rigs, no collision sweep against walls/newly broken geometry, no anti-motion-sickness carrier stabilization, no shake/recoil/FOV stack.
- **Input (`crates/eng-input/src/lib.rs:51-134`, `eng-sim/src/players.rs:27-65`):** Pure Rust (`#![forbid(unsafe_code)]`), `PlayerId(u32)`, absolute `Look { yaw, pitch }`, `Action::{Hold, Pulse}`, `Command`, `Mapping` (`.ron`), `CommandQueue`, `Recording`. **Gaps:** Not wired to Bevy gameplay input, no gamepad/vehicle/flight input schemas, no input buffering/coyote-time/haptics.
- **VFX & Decals:** `marks.rs:11-111` spawns a separate `Mesh3d(Circle::new(1.0))` entity per hit after **CPU brute-force ray-triangle intersection** against finest LOD! Smoke (`smoke/mod.rs`), water splashes (`splash.rs`, `1600` GPU drop cards), `wake.rs`, `ripples.rs`, `cinema/rain.rs`. **Gaps:** No deferred/projected decals, no footprints/tire tracks/scorch/craters, no unified GPU particle system (dust, ash, embers, splinters, sparks).
- **Terrain, Foliage, Streaming:** **Zero dedicated runtime systems** in `crates/` (static shore `.glb` + single `HeightGround` capped at `3.9 km`).

### 1.6 Hardware & Budget Reality (`docs/research/efficiency-500-review.md` Job 101)
- **Primary Floor:** Apple M1 Pro (16 GPU cores, Apple7 TBDR, `200 GB/s`, `16 GiB` UMA, `2560×1440` drawn at `1707×960` / 44%, `16.67 ms` / `60 fps` target).
- **Ceiling:** RTX 4090 (4K `60+ fps`). **CI:** Linux headless CPU / Lavapipe (`llvmpipe`, 10–100× slower, inverted ALU/texture ratio).
- **Zero-Headroom Baseline (Job 101 Measured):** With room light, beams, fog, cloud shadows, lamps, and rain **all OFF**, below-deck already takes **`17.5 ms` GPU / `17.1 ms` frame** and deck-at-night **`18.2 ms`**. Shadows cost `~10.5–10.6 ms` (lamp `1024²` point shadows `4.3 ms`), room light `~2–5 ms` (`4.99 ms` deck at night), sea `~5.2 ms`, loose water at 1/3 res `0.56 / 0.39 ms`. Every Round 3 system MUST obey **`0.00 ms` when untouched/unseen**, strict TBDR low-overdraw, and strict draw-call/VRAM budgets.

---

## 2. Prior Research Deduplication Registry (Do NOT Duplicate)

### 2.1 Round 1 (`origin/docs/efficiency-500`, PR #155)
- **`F23–F31` (M6 Worlds/Streaming seeds — Round 3 must go far deeper, not repeat):** `F23` CDLOD/clipmaps + `u16` wavelet tiles; `F24` GPU compute grass/pebble scatter + Hi-Z; `F25` 2.5D octahedral island impostors; `F26` floating-origin async `256 m` `HeightFieldShape` tiles; `F27` room PVS bitsets; `F28` SVT `128²` mip-tail streaming; `F29` flight prefetch cone; `F30` cliffgen modular cliffs; `F31` statistical ODE unloaded sectors.
- **`F32–F40` (Cooker/CI seeds — Round 3 must go far deeper):** `F32` `meshoptimizer` + 12B verts; `F33` offline `Reach` visibility sidecars; `F34` ASTC `5×5/6×6/8×8` + smoke KTX2; `F35` persistent Lavapipe shader cache; `F36` precomputed static `Room` sidecars; `F37` SSIM/FLIP/ΔE2000 compare gate; `F38` `PercepTune`; `F39` content-hashed cooker cache; `F40` WGSL/WESL register & `discard` linter.
- **Core `E###` already claimed:**
  - *Ocean/Shore:* `E101–E150` (`E112` toroidal ocean clipmaps, `E118` swash envelope, `E123`/`E135` 2D/virtual coastal bathymetry, `E128` VDM breakers, `E140` Water Surface Wavelets, `E142` Eikonal ray-convergence `K_r`, `E147` Snell's window, `E148` earth-curvature dip).
  - *VFX/Splashes/Smoke:* `E151–E250` (`E154` 24k ballistic spray, `E164` rain-ripple atlas, `E167` thin-film deck rivulets, `E183` porosity puddles, `E204` `64×16×64` extinction volume, `E215` Pasquill-Gifford plume, `E222` instanced dust motes, `E223` Frostbite froxels, `E230` Stokes ejecta, `E231` sub-pixel compute splatting, `E232` stateless embers, `E233` 65k resting splinters, `E240` optical-flow flipbooks, `E245` curl-noise UV).
  - *Terrain/Geometry/Impostors:* `E251–E300` (`E252` ASTC/BC5, `E265` `meshoptimizer`, `E266` 16B verts, `E267` Hi-Z occlusion, `E272` Markov Wang tiles, `E276` hashed alpha, `E281`/`E282` parallax & hemi-octahedral impostors, `E283` RTIN terrain, `E284` `32×32 m` terrain tiles, `E289` coastal clutter scatter, `E291` Van Dongen interior mapping, `E296` compute meshlets, `E298` NTBC).
  - *Audio/Streaming/Memory:* `E451–E500` (`E461` `u16` `HeightGround` + `512×512` tiles, `E464` portal-graph UTD diffraction, `E472` NVMe `F_NOCACHE` mip-tail streaming, `E473` `xxh3_128` asset dedup, `E478` `mmap`/`madvise` sparse world paging, `E481` lookahead limiter, `E482–E484` Haas fusion + Tsingos 250→32 clustering + Bark masking, `E487–E489` SIMD mixer/modal/biquad, `E490` FOA Ambisonic diffuse bed, `E491` QOA/IMA-ADPCM, `E493` SPSC audio ring, `E494–E495` Hadamard FDN + Sabine-Eyring RT60, `E496–E497` modal impact & LPC surf/wind, `E499` audio mip decimation, `E500` Project Triton wave acoustics).

### 2.2 Round 2 (`origin/docs/next-systems-500`, PR #156)
- **7 Verified `oxijolt` Hard Walls (`W1–W7`):** `W1` (`exact.rs:239` `constraint_count==0`), `W2` (`set_shape` `UsedByConstraint`), `W3` (`MutableCompound::remove_shape` shifts indices), `W4` (`SoftBody` no aero/tears), `W5` (`RagdollMut` no per-joint motor setters), `W6` (`create_constraint` refuses locked-DOF/characters), `W7` (**Jolt `Vehicle` UB in `export_state()` + async `indoors/mod.rs` breaks ADR-010**).
- **Direct Round 3 Build-Upon Anchors:**
  - `M355`: Save-safe multi-constraint wheeled & tracked vehicle rig (Wall #7 cure) — **D08 builds directly on `M355`!**
  - `M206`/`M207`/`M231`/`M235`: 3-tier crowd LOD (`ObserverAnchor`), carrier-local NavMesh, 3D SVO Flight nav, Eulerian continuum crowds.
  - `M251–M300`: `eng-aero`, `M289` terrain-slope wind speed-up, `M291` 2.5D wind-shadow clipmap, `M297` surface-roughness `z_0` tile, `M299` convective updrafts.
  - `M401–M450`: `M401–M408` `PartId`/`Blow`/`*.material.ron`/0-byte arena, `M419` 3D solid interior cross-section shading, `M440` directional tree/mast felling, `M441` polar Voronoi glass, `M446` masonry crater spall.
  - `M451–M500`: `M452` sim-owned walls/openings, `M458` bitboard wind-advected fire CA, `M467` underwater lens/fog trigger, `M474`/`M487`/`M488` breach UTD diffraction, live RT60, orifice hydro-acoustics, `M478` ember spotting.

### 2.3 PR #153 (`terrain-and-cliffs.md`) & PR #154 (`interior-mapping-and-glass.md`)
- **PR #153 (`eridervishi/cliffgen`, MIT Rust):** Braun & Willett $O(n)$ implicit stream-power erosion (`8 m → 0.5 m`), post-erosion analytical bedded/jointed cliffs, 39 modular cliff `.glb` LODs on a shared `1.1 m` strata lattice (zero UVs, vertex RGB AO/tone/runoff + triplanar), drainage/wetness mask (`level.bin`) + cliff-lip waterfalls.
- **PR #154 (GTA VI / Leonida Interior Mapping & Glass):** 3-depth parallax interior mapping (depth `0` glass/curtains, `0.5` furniture card with dual-purpose opacity/HDR emissive alpha, `1.0` room albedo × baked lighting cubemap), vertex-RGBA variety packing, pre-wrap `dpdx`/`dpdy` `textureSampleGrad` mip-seam fix, shared upright box for curved facades/stern galleries, two-trip ($T^2$) vs one-trip ($T$) glass transmission, and two-surface wavy antique glass refraction (`IOR ≈ 1.02`).
