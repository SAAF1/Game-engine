# Round 15 — Job 1: What Did We Forget?

*Engine-only audit (`picture`, `sound`, `physics`, `input`, `loading`, `saving`; no story, rules, prices, or menus). Claims are `[read]` unless tagged `[guess]`. Checked: `docs/{MASTER_BLUEPRINT,OCEAN,LIVE-SCENE}.md`, `docs/specs/*`, `docs/decisions/*`, `collab/tasks/TASK-G3-save-physics.md`, and `crates/{eng-core,eng-assets,eng-audio,eng-env,eng-input,eng-ocean,eng-physics,eng-sim,eng-bevy}`.*

## The 10 Highest-Cost Gaps (Worst First)

### 1. Static Startup World vs. Dynamic Runtime Lifecycle
- **Hits & checked:** `start`, `load`, `harbor`, `set sail`, `fight`, `ship sinks`, `land`, `stop`, `come back tomorrow` `[read: eng-sim/src/{lib.rs:29-47,304-313,sim.rs:36-57}; eng-bevy/src/{scene.rs:19-31,148,186-327,play.rs:280-295,water/shore.rs:96}; OUTLINE-M4-M6.md:25-30]`.
- **Breaks late:** `Runner` stores `bodies`, `floats`, `characters`, `inputs`, `facings`, `holds` as parallel `Vec`s locked to startup `Scenario` order; `SimApi` lacks runtime `spawn`/`despawn` (only `Projectile`s are dynamic) and `Sim::save`/`load`. `ScenePlugin` spawns once in `Startup` from immutable `SceneData` (`PlayAgain` resets `Sim` without re-syncing Bevy); `WaterPlugin` bakes hulls/`Floor` once. Spawning boats/wreckage/crew or loading saves in-process rewrites `SimApi`, `Frame`, `ScenePlugin`, `WaterPlugin`, `Foley`.
- **Today / Waits:** Key `Frame` by stable `SimId(u64)` + spawn/despawn deltas (`ADR-010`), diff-sync `ScenePlugin`/`WaterPlugin`, add `Sim::save`/`load`. *Waits:* async streaming (`M6`).

### 2. Ghost Characters: No Person Collisions/Hits/Sensors or Swimming
- **Hits & checked:** `crew aboard`, `fight`, `boarding`, `man overboard`, `under water` `[read: eng-physics/src/{layers.rs:16-50,character.rs:72-120}; eng-physics/README.md:17,34; eng-sim/src/{sim.rs:15,441-451,lib.rs:285-287}; eng-audio/README.md:29; SPEC-M3:18; OUTLINE-M4-M6.md:16-23]`.
- **Breaks late:** Two unplanned holes: (a) `layers.rs:44` collides a person's proxy only with `Layer::Prop`—"Balls, rays and other people pass through them", sensors ignore them (`layers.rs:20`), `Foley` hears no person hits; (b) **zero swimming/buoyancy** exists—man overboard plunges through water until `Lost::Character` at −50 m. Late fixes rewrite `PhysicsApi`, `CharacterState`, `save.rs`, `G5`, `M5`.
- **Today / Waits:** Add person separation, ray/projectile/sensor hits, and a `FluidState`/buoyancy hook in `PhysicsApi`/`CharacterState`. *Waits:* ragdolls, crowd steering (`M5`), swim clips.

### 3. Static Dry-Hull Mask & Unfloodable Buoyancy (Sinking = Air Bubble)
- **Hits & checked:** `fight`, `ship sinks`, `below deck`, `under water` `[read: eng-assets/src/lib.rs; eng-bevy/src/water/{hulls.rs:15,77-140,water.wesl:1784-1788,README.md}; eng-ocean/src/buoyancy.rs:15-50; eng-sim/src/sim.rs:357-380,473-486; OUTLINE-M4-M6.md:23]`.
- **Breaks late:** `M5` requires breached hulls to flood/list, yet `interior_mask` is a static closed mesh baked once (`hulls.rs:77`), and `water.wesl:1785` discards all interior water forever (`find_splashes` likewise treats it as dry). `HullFloat` and `BodyDesc.mass` are static in `eng-sim`; `MAX_HULLS = 8` caps dry hulls. Sinking ships remain hollow underwater air pockets until manifests, `HullTerm`, `eng-ocean`, and dynamic mass/CoM change.
- **Today / Waits:** Add dynamic per-hull `flood_plane` (or compartment fill) to `HullTerm`, `PhysicsApi::set_mass_properties`, and mutable compartment buoyancy. *Waits:* inflow VFX, bilge sloshing, fracture (`M5`).

### 4. Missing Physics Constraints / Joints & Moving-Frame Anchors
- **Hits & checked:** `harbor`, `crew aboard`, `set sail`, `fight`, `boarding` `[read: MASTER_BLUEPRINT.md:48; eng-physics/src/{lib.rs:200-224,save.rs:34-52}; eng-bevy/{Cargo.toml:37-38,src/bench_physics.rs:217-265}; M1-GATE-TABLE.md:17; OUTLINE-M4-M6.md:8-11]`.
- **Breaks late:** `MASTER_BLUEPRINT.md:48` requires constraints, yet `PhysicsApi` exposes zero joints (`bench_physics.rs` imports `oxijolt` directly). Without saveable constraints, nothing moors hulls, lashes cargo/guns, tows launches, grapples rolling ships for boarding, or anchors crew to helms/yardarms. Adding joints to exact `World::save` (`save.rs`) late risks determinism.
- **Today / Waits:** Add minimal `ConstraintId`/`ConstraintDesc` (`Fixed`, `Distance`/slack rope, `Hinge`) and a character anchor hook to `PhysicsApi`/`save.rs`. *Waits:* XPBD cloth/ropes (`M4`), ragdolls (`M5`).

### 5. Discrete 4-Sky Lighting, No Time-of-Day, & No Local Dynamic Lights
- **Hits & checked:** `night`, `fog`, `storm rolls in`, `fight`, `below deck` `[read: eng-sim/src/lib.rs:49-56; eng-bevy/src/{look.rs:111-120,cinema/file.rs:13-65,cinema/mod.rs:59-89,130-245,cinema/haze.rs:39-71}; SPEC-M2:55; OCEAN.md:17,36; LIVE-SCENE.md:82]`.
- **Breaks late:** `L18` ("Lamps, fog and night") sits in "Later", while runtime code hardcodes 4 `Light` variants (no `Night`), static cubemaps that stall on switch, fixed `ev100` (no dark adaptation), one global `Haze.visibility` (no fog banks), and *"the sky itself is stopped by nothing yet"* (`cinema/file.rs:30-31`, lighting ship interiors like decks). Retrofitting dusk→night→dawn, lantern/moon water glints, spatial fog, and interior occlusion hits `water.wesl`, `haze`, `surface`, `character`, `LookFile`.
- **Today / Waits:** Replace `Light` with continuous `AtmosphereState` (sun/moon angle, fog/cloud, exposure bounds) + GPU list of moving point/spot lights (lanterns, flashes) read by `water.wesl`/`haze`/`surface`; verify `L5` occludes moving hulls. *Waits:* clouds (`L9`), froxel fog, lantern halos (`L18`).

### 6. Deep-Water-Only Ocean & Static Shore Grid Break Harbors & Jetties
- **Hits & checked:** `harbor`, `set sail`, `storm rolls in`, `land` `[read: eng-ocean/README.md:35,42; eng-env/README.md:41; eng-bevy/src/water/{README.md,shore.rs:28,80-157}; eng-physics/README.md:63-72; OUTLINE-M4-M6.md:9-10,25-30]`.
- **Breaks late:** `eng-ocean` models uniform deep water (`SeaState` fixed at load) with no wave shelter behind breakwaters (`eng-env` lacks wind shelter). `shore.rs:28,125` packs all static `Layer::World` triangles into one 512×512 `Floor` grid—multi-island spans crush resolution—and *"Every fixed thing counts as ground, by its highest point. So under a jetty no water is drawn yet"* (`water/README.md`), breaking piers/bridges.
- **Today / Waits:** Separate `Seabed` from overhanging `Structure` (jetties/bridges), pass `(depth, shelter)` to `WaterSurface`/`eng-env`, allow pure time-blended `SeaState` (`ADR-010`). *Waits:* shallow refraction, caustics (`OCEAN.md:18`), streaming (`M6`).

### 7. No Cross-Engine Underwater Contract (Picture, Physics, Sound)
- **Hits & checked:** `man overboard`, `ship sinks`, `under water` `[read: OCEAN.md:19; eng-bevy/src/water/{README.md,mod.rs:66-83,622-623,water.wesl:1749-1810}; eng-audio/src/lib.rs:61-74; eng-bevy/src/cinema/haze.rs:39-71]`.
- **Breaks late:** Beyond unbuilt visuals (`OCEAN.md:19`), `EyeInWater` (`water/mod.rs:622`) updates only while raining; `haze.rs` draws air fog submerged; `water.wesl` lacks underside Snell's-window/TIR shading and near-plane split-waterline clipping; `eng-audio::Listener` lacks submerged state. Late split-waterline and underwater audio collide with `cinema` pass ordering (`eng-bevy/README.md:65`) and audio APIs.
- **Today / Waits:** Compute signed `EyeSubmersion` every frame (respecting hull flood), pass `submerged: f32` to `Listener`/`Cinema`/`Haze`, reserve underwater/split-line pass hook. *Waits:* caustics, god-rays, lens beads, bubbles.

### 8. Unwired Subsystems & Stateless One-Shot Audio (No Moving Emitters)
- **Hits & checked:** `start`, `harbor`, `crew aboard`, `set sail`, `storm rolls in`, `fight`, `below deck`, `land` `[read: eng-bevy/Cargo.toml:21-45; eng-sim/Cargo.toml:12-22; eng-input/README.md:36-37; eng-audio/{README.md:53-62,src/lib.rs:35-74}; ADR-011:28,35-38]`.
- **Breaks late:** `eng-audio`, `eng-env`, live `eng-input` are unwired from `eng-bevy` (`eng-env` from `eng-sim` too); `cpal` speakers never ran on real hardware (`ADR-011:35`). Worse, `eng-audio` supports only stationary one-shots + scalar wind/rain (`README.md:57`: *"A sound stays where it began"*) and instant propagation (`README.md:61`, no speed-of-sound delay). Hull creaks, sails, bow wash, surf, fire, voices are moving continuous emitters.
- **Today / Waits:** Add persistent moving `EmitterId` (`BodyId`/offset) + delay buffer to `eng-audio`, wire `eng-input`/`eng-audio`/`eng-env` into `eng-bevy`, smoke-test `cpal` on Mac. *Waits:* reverb, HRTF, OGG/Opus (`ADR-011:38`).

### 9. Brittle Cross-Session Saves & Unbounded Deleted-Body Bloat
- **Hits & checked:** `load`, `save`, `stop`, `come back tomorrow` `[read: eng-physics/{README.md:40-46,src/save.rs:17-64}; ADR-012:34,47; TASK-G3-save-physics.md:38-48; eng-bevy/src/{play.rs:29-42,scene.rs:95-97,surface/README.md:17-19}]`.
- **Breaks late:** `eng-sim` lacks `save`/`load` (`TASK-G3:38-47`); visual continuity (`Trails`, `Hits`, `MakeWet`, wetness) vanishes on reload; `World::save` has three campaign traps: (a) load time grows with all ever-deleted bodies (`eng-physics/README.md:45`: 80 ms after 250k balls); (b) static-mesh patches (`GroundChanged`) or version bumps refuse to load; (c) Mac↔PC loads drop exact Jolt bytes (≤0.7 m drift).
- **Today / Waits:** Split **Exact Replay Snapshot** (CI/bugs) from **Player Save Envelope** (versioned `eng-sim` + scars/wetness/weather, compacted IDs, static-patch tolerant, atomic rename). *Waits:* compression, thumbnails, slot UI (`G7`).

### 10. Cold-Start Stalls, Device Loss, & Missing Pause/Input-Mode Plumbing
- **Hits & checked:** `start`, `load`, `spyglass`, `stop`, `come back tomorrow` `[read: LIVE-SCENE.md:62,82; eng-bevy/src/{models.rs:21-29,87-89,play.rs:277-331,view.rs:120-181,cinema/mod.rs:176-206,water/README.md}; eng-physics/README.md:72; SPEC-M2:47]`.
- **Breaks late:** First launch stalls 1–2 min and first light/quality switches freeze (`LIVE-SCENE.md:62,82`); `SceneStatus` lacks progress or async `HeightGround` build; `PlayPlugin` exits via `AppExit::error()` and lacks `Paused`; `models.rs:87` leaves GPU device loss unhandled; quality switches keep startup samplers (`cinema/mod.rs:199`); `eng-bevy` lacks input/camera-mode arbitration (walk, ladder, helm, FOV-scaled spyglass sensitivity, focus loss).
- **Today / Waits:** Add `RunState` (`Loading(progress)|Playing|Paused`), pipeline warmup, recoverable errors, `InputContext`/`CameraMode` stack (FOV-scaled look). *Waits:* governor (`L14`), disk caches, rebind UI (`G7`).

---

## 19-Moment Coverage Map (`[read]`: Have / Planned → Gaps)

**1. Start** (window, `SceneStatus` / `G7`,`L14` → **#1,#8,#10**); **2. Load** (`World::load`, `AssetManifest` / `G3`,`M6` → **#1,#9,#10**); **3. Harbor** (≤8 dry hulls, `HeightGround`, `shore.rs` / `M2`,`M6` → **#1,#4,#6,#8**); **4. Crew aboard** (deck walk/crouch/climb, `Stride`, `Gaze` / `G5`,`M5` → **#2,#4,#8**); **5. Set sail** (buoyancy, wakes, `Push`/`Helm`, `eng-env` / `M4` → **#1,#4,#6,#8**); **6. Night** (physical lux / `L18` → **#5**); **7. Fog** (`Haze`, `mist`, `eng-env` / `L18` → **#5,#8**); **8. Storm rolls in** (spectral sea, rain/drips, spray, pools / `M4` → **#5,#6,#8**); **9. Spyglass** (`TRACED`/`view_grid` 2.5°/5° water, LOD / covered → **#5,#10**); **10. Fight** (`LinearCast`, recoil, marks, `Foley` / `M5` → **#1–#5,#8**); **11. Boarding** (deck skid/carry / `M5` → **#2,#4**); **12. Man overboard** (`splashes`, `Lost::Character` / *none* `[guess]` → **#2,#7**); **13. Ship sinks** (`wet_part`, `Lost::Object` / `M5` flooding → **#1,#3,#7**); **14. Below deck** (Gate 9 dry hull, ladders, `Space::covered` / `L5` → **#3,#5,#8**); **15. Under water** (`EyeInWater` rain-only / `OCEAN.md` P16 → **#2,#3,#7**); **16. Land** (`HeightGround`, `shore.rs`, `Foley` / `M2`,`M6` → **#1,#6,#8**); **17. Save** (`World::save`, `eng-input` serde / `G3` → **#1,#4,#9**); **18. Stop** (`AppExit` / `G7` pause → **#1,#8,#9,#10**); **19. Come back tomorrow** (same-machine exact physics reload / `G3` → **#1,#9,#10**).
