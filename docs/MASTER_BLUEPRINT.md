# Master Technical Blueprint — `SAAF1/Game-engine`

> **Phase:** Architecture & Multi-AI Planning Setup *(No engine code written yet)*  
> **Target Repository:** `https://github.com/SAAF1/Game-engine` *(clean public repo—keeps `SAAF1/Abraham` and `SAAF1/Dragon-Rider` untouched and regression-free)*  
> **Core Stack (Locked In):** **Rust** + **`wgpu`** + **`bevy_ecs`** + **`Jolt Physics 5.7` via `oxijolt` v2.0 (`f64` double precision, prebuilt binaries for Linux/macOS M1/Windows/WASM)** *(behind a swappable `PhysicsWorld` trait with `Rapier3D` available as an optional fallback)* + **WGSL / Slang shaders**  
> **Target Hardware:** Dev/CI on **GPU-less Linux VM** (`cargo test` + `naga` shader validation + **Mesa Lavapipe** headless renders) → Runtime on **Apple M1 MacBook Pro (native Metal)** & **Windows RTX 4070 / 4080 (native DX12/Vulkan)** + optional **Browser WASM/WebGPU**

---

## 1. Repository & Cargo Workspace Layout (Multi-AI Ready)

Every subsystem lives in its own isolated Rust crate with strict, minimal dependencies—and all planning docs, AI-to-AI messaging, and shared assets live in clear top-level folders so **multiple AIs (Antigravity/Gemini, Claude, Codex, etc.)** can collaborate without stepping on each other:

```text
Game-engine/
├── Cargo.toml                     # Workspace root (shared versions, profiles, lints)
├── README.md                      # Quick overview & entry points for humans and AIs
├── AGENTS.md                      # Universal multi-AI operating manual (roles, rules, conventions)
├── docs/                          # Persistent research, encyclopedia, architecture & phase specs
│   ├── AAA_ENGINE_ENCYCLOPEDIA.md
│   ├── ARCHITECTURE_PLAN.md
│   ├── MASTER_BLUEPRINT.md
│   └── specs/                     # Per-subsystem technical design specs (Phases 0–7)
├── collab/                        # Multi-AI messaging board, request tickets & handoffs
│   ├── BOARD.md                   # Live shared message board for all AIs
│   ├── PROTOCOL.md                # How AIs post, claim work, open tickets & avoid conflicts
│   └── requests/                  # Structured cross-AI requests (design, shader, physics, assets, review)
├── assets/                        # Shared testbed & cross-game asset staging
│   ├── raw/                       # Incoming Blender / TRELLIS.2 .glb, CC0 textures, Kimodo .npz clips
│   ├── cooked/                    # Engine-cooked LODs, CoACD hulls, Voronoi fracture graphs, KTX2
│   └── references/                # Look-dev reference plates & golden Lavapipe screenshots
├── crates/
│   ├── eng-core/                  # f64 WorldPos, f32 RenderPos, FixedTimestep, QualityPreset, Budgets, EventBus
│   ├── eng-ecs/                   # Thin wrapper & schedule stages around standalone `bevy_ecs`
│   ├── eng-assets/                # glTF 2.0 loader (EXT_meshopt_compression, KHR_mesh_quantization, KHR_texture_basisu/KTX2, skins, 30+ morph targets)
│   ├── eng-physics/               # `PhysicsWorld` trait + Jolt Physics 5.7 (`oxijolt` f64: rigid bodies, soft bodies, ragdolls, character controller, CCD, 12 constraints) + optional Rapier fallback
│   ├── eng-env/                   # Unified 3D Wind Field, Weather State Blender, Wetness & Shelter Field
│   ├── eng-ocean/                 # Multi-cascade JONSWAP FFT (compute) + Gerstner Low fallback, CPU-synced Archimedes Buoyancy & Hydrodynamics
│   ├── eng-aero/                  # Unified Aerodynamics (lift/drag/stall polars: powers ship sails AND dragon/glider wings!)
│   ├── eng-destruction/           # Material Fracture Profiles, Voronoi Connectivity Graph, stress propagation, debris island spawner
│   ├── eng-cloth/                 # Custom pure-Rust XPBD Sails & Rigging (hurricane wind billowing, reefing, tearing) coupled to Jolt bodies & Jolt SoftBody
│   ├── eng-animation/             # Dual-Quaternion Skinning, Morph Target blending, Kimodo/glTF clip playback, Blend Trees, Foot/Hand IK, Jolt Ragdoll mapper
│   ├── eng-audio/                 # 3D Spatial Audio (`Kira` pure-Rust core + optional `Steam Audio` HRTF/occlusion feature flag)
│   ├── eng-ai/                    # Local-frame moving NavMeshes (pitching ship decks!), steering/flocking, Utility AI
│   ├── eng-render/                # `wgpu` Device/Swapchain/Headless Lavapipe, Declarative Render Graph, PBR, Shadows, GTAO, GI, Volumetrics, Wetness, AgX, DoF, Upscaling
│   ├── eng-particles/             # GPU Compute Particle System (splinters, cannon smoke, sea spray, rain, dragon fire, depth-fade soft particles)
│   └── eng-app/                   # Windowing (`winit`), Input Action Mapping (`gilrs`), Debug Inspector (`egui`), GPU Timestamp Profiler, Headless Capture CLI
├── tools/
│   ├── cooker/                    # Offline CLI: Blender/TRELLIS.2 .glb → LODs (`meshopt`), Hollow Hull Colliders (`CoACD`), Voronoi Fracture Graphs, KTX2
│   └── verify/                    # Automated CI Gate: Physics zero-clipping stress tests, shader cross-compile check, Lavapipe golden PNGs, budget assertions
└── sandboxes/
    ├── maritime-slice/            # Flagship testbed: Ship hull (victory.glb), storm FFT ocean, buoyancy, wetness, cannon destruction, XPBD sails, crew IK
    ├── aerial-slice/              # Reusability proof: Dragon/glider flight (`stepFlight`), volumetric clouds, thermals, morph-target faces (vael.glb)
    └── physics-lab/               # Headless + interactive torture tests (200 stacked crates, 5cm plank CCD cannonball, hollow hull walk, fracture wall)
```

---

## 2. Core Contracts & Cross-Crate Interfaces (Design Before Coding)

Locking these 6 clean Rust traits/structs in **Phase 0** guarantees every module snaps together cleanly and stays 100% reusable across completely different games:

### A. Precision & Time (`eng-core`)
* **World Coordinates:** `DVec3` (`f64` meters, +Y up, right-handed) everywhere in simulation & physics. Before rendering, subtract `camera_world_pos` to produce camera-relative `Vec3` (`f32`) transforms → **zero jitter even 10,000 km out at sea or 3 km high in the clouds**.
* **Fixed Timestep Loop:** Simulation steps at deterministic `1 / 60 s` (or `1 / 120 s` for high-speed flight/ballistics) with accumulator clamping; renderer reads an interpolated snapshot (`alpha ∈ [0, 1]`) for smooth 60–144 FPS visuals.
* **Physical Material Registry (`MaterialId`):** One data-driven RON/JSON definition per surface (`WetOak`, `CanvasSail`, `TarredRope`, `Granite`, `CastIron`, `DragonScale`) storing **rendering** (`porosity`, `sss_strength`, `clearcoat`) + **physics** (`density`, `friction_dry`, `friction_wet`, `restitution`, `fracture_profile`, `toughness`) + **audio** (`acoustic_absorption`, `impact_bank`).

### B. Swappable Physics Boundary (`eng-physics`)
```rust
pub trait PhysicsWorld {
    fn step(&mut self, dt: f64);
    fn add_body(&mut self, desc: RigidBodyDesc) -> BodyHandle;
    fn add_compound_collider(&mut self, body: BodyHandle, hulls: &[ConvexHull], layer: CollisionLayer);
    fn apply_impulse_at(&mut self, body: BodyHandle, impulse: DVec3, world_point: DVec3);
    fn sweep_shape(&self, shape: &SweepShape, from: DVec3, to: DVec3, mask: LayerMask) -> Option<Hit>;
    fn drain_contacts(&mut self) -> Vec<ContactEvent>; // Drives fracture, splashes, foley audio!
}
```
* **Primary Backend — Jolt Physics 5.7 (`oxijolt` v2.0):** Ships prebuilt static libraries for Linux x86_64, macOS Apple Silicon (M1), Windows x64, and `wasm32` (no CMake/C++ setup friction!). Gives us **64-bit double-precision huge worlds + floating origin rebase**, **deterministic multi-core stepping**, **moving-platform humanoid Character Controller** (walking smoothly on pitching ship decks!), **built-in Soft Bodies**, **Ragdolls with skeleton mapper**, and **12 constraint types**. *(Optional pure-Rust `Rapier3D` fallback remains easy to plug behind `PhysicsWorld` if ever needed.)*
* **Collision Layers:** `STATIC_WORLD`, `SHIP_HULL`, `DYNAMIC_PROP`, `CHARACTER`, `PROJECTILE_CCD`, `HITBOX`, `HURTBOX`, `DEBRIS`, `TRIGGER` — strictly separating physical solids from gameplay damage zones.
* **Anti-Interpenetration Guarantees:** Mandatory CCD on `PROJECTILE_CCD`, `CoACD` compound convex hulls for walkable hollow ship interiors, Jolt's battle-tested warm-started solver + sub-stepping for extreme mass ratios (3,500-ton ship + 20 kg barrels + 80 kg sailors), and sleeping islands.

### C. Unified Living-World Environment Fields (`eng-env` + `eng-ocean`)
Every system queries **one single source of truth**:
* `WindField::sample(pos: DVec3, time: f64) -> Vec3` — Prevailing wind + altitude shear + gusts + thermals/jetstreams (for dragon flight!) + local wind shadows behind cliffs/sails.
* `OceanField::sample(x: f64, z: f64, time: f64) -> WaterSample { height, normal, velocity, foam }` — Same wave spectrum powers GPU ocean displacement, CPU Archimedes ship buoyancy, wave splashes, hull waterline wetness, and splash audio!
* `WetnessField::sample(pos: DVec3, normal: Vec3) -> WetnessSample { saturation, puddle, streak_speed, shelter }` — Drives Lagarde porosity darkening, roughness drop, rain ripples, *and* lowers `eng-physics` deck friction when soaked!

### D. Declarative Render Graph & Quality Presets (`eng-render`)
Every frame is a directed graph of named passes (`ShadowPass`, `OceanFftPass`, `GBufferPass`, `GtaoPass`, `LightingGiPass`, `FroxelFogPass`, `VolumetricCloudsPass`, `WaterForwardPass`, `ParticlesPass`, `DofPass`, `BloomTonemapPass`, `UpscalePass`).

| Feature | **Low** *(M1 60 FPS)* | **Medium** *(M1 30–60 FPS Crisp)* | **High** *(RTX 4070 1440p)* | **Ultra** *(RTX 4080 4K)* |
|---|---|---|---|---|
| **Triangle / Draw Budget** | `≤ 400k` tris / `≤ 150` draws | `≤ 650k` tris / `≤ 200` draws | `≤ 2.0M` tris / `≤ 400` draws | `≤ 4.0M+` tris (GPU cull) |
| **Texture VRAM Cap** | `≤ 384 MB` (KTX2 ASTC/BC7) | `≤ 512 MB` | `≤ 1024 MB` | `≤ 2048 MB+` |
| **Shadows** | 2-cascade CSM 1024px PCF | 3-cascade CSM 2048px + Contact | 4-cascade CSM 2048px PCSS + Contact | 4-cascade 4096px PCSS / VSM |
| **AO & GI / Reflections** | Sky IBL + Half-res GTAO | IBL + Half-res GTAO + Half-res SSR | IBL + Full GTAO + SSGI + Full SSR | Full GTAO + Probe/SDF GI (+ RTGI hook on Vulkan/DX12) |
| **Ocean** | 8-wave Gerstner / 1×128² FFT | 2-cascade 256² JONSWAP FFT + Foam | 3-cascade 256² FFT + Caustics + Wakes | 4-cascade 512² FFT + Wave Particles |
| **Fog & Clouds** | Height Fog + Analytical Sky | Froxels `80×45×32` + ¼-res Clouds | Froxels `160×90×64` + ½-res Clouds | Froxels `160×90×128` + High-step Clouds |
| **Wetness** | Porosity Darken + Roughness | + Shelter Mask + Puddles + Ripples | + Vertical Streaks + Hull Splash | + High-res Puddle Reflections + Lens Drops |
| **Post & Upscale** | AgX + 3D LUT + Bloom + FSR | + Auto-Exposure + Fast DoF + TAA/FSR | + Bokeh DoF + Motion Blur + FSR/MetalFX | + Full Cinematic DoF + Native 4K / Upscale |

*(Apple Silicon M1 optimization baked into `eng-render`: compact G-Buffer, `R11G11B10F` HDR targets, aggressive `LoadOp::DontCare` / `StoreOp::Discard` for transient passes to keep data in M1 on-chip tile memory!)*

### E. Asset Compatibility Contract (`eng-assets` + `tools/cooker`)
Guaranteed native ingestion for **both** your existing repos with zero remodeling:
* Standard **glTF 2.0 (`.glb` / `.glb.gz`)** with **`EXT_meshopt_compression`**, **`KHR_mesh_quantization`**, and **`KHR_texture_basisu` (KTX2)** transcoding to ASTC (M1) / BC7 (RTX).
* **Skeletal Rigs + 30+ Morph Targets** (directly supports `Dragon-Rider`'s `vael.glb` / `face.ts` expressions AND `Abraham`'s `crew.bin` / `Kimodo` `.npz` animations!).
* Offline **`tools/cooker`** CLI generates LOD0/1/2 (`meshopt`), hollow compound colliders (`CoACD`), and pre-fractured Voronoi bond graphs automatically.

---

## 3. GPU-Less Linux VM Verification Pipeline (`tools/verify`)

Every phase ships with **4 automated gates** that run right here on a CPU-only Linux VM:

1. **Deterministic Physics & Simulation Suite (`cargo test --workspace`)** — Zero GPU needed. Asserts max interpenetration `< 2 mm`, 100% CCD catch rate on 400 m/s cannonballs vs. 5 cm planks, buoyancy equilibrium & sinking curves, zero `NaN`s in 80-knot XPBD sails, and deterministic fracture island splitting.
2. **Offline Multi-Backend Shader Check (`naga`)** — Validates every WGSL/Slang shader compiles cleanly to **Metal MSL (M1)**, **SPIR-V (Vulkan)**, **HLSL (Windows DX12)**, and **WGSL (Web)** on every commit.
3. **Headless Software-Rasterized Visual Captures (`--headless --backend lavapipe`)** — Renders 1080p PNGs + debug passes (Albedo, Normals, Roughness/Wetness, Shadow Cascades, GTAO, Ocean Foam, Volumetric Fog) via **Mesa Lavapipe** on CPU for visual inspection & regression diffing.
4. **Static Budget & Telemetry Gate** — Fails CI if a scene exceeds `Low`/`Med`/`High`/`Ultra` triangle, draw-call, or VRAM budgets; includes an in-app JSON GPU timestamp profiler so when you `cargo run --release` on your **M1 MacBook** or **RTX 4070/4080**, you get exact millisecond numbers per render pass.

---

## 4. Parallel-Agent Build Roadmap (Phases 0 → 7)

Designed so **Phase 0** lays the foundation first, then **Phases 1–6** can run in parallel workstreams (coordinated through `collab/BOARD.md` and `collab/requests/`) with zero file collisions:

| Phase | Owner Track | Deliverables | Verification Gate ("Definition of Done") | Est. Agent Time |
|---|---|---|---|---|
| **Phase 0** | Foundation | Cargo workspace, `eng-core`, `eng-ecs`, `wgpu` window + **Mesa Lavapipe** headless PNG capture, `naga` shader CI, `egui` HUD & JSON profiler | Headless CI renders a lit test cube to PNG + validates Metal/SPIR-V/HLSL shaders; runs on M1 & Windows via `cargo run --release` | ~1–2 hrs |
| **Phase 1** | Physics Track | `eng-physics` (`Jolt Physics 5.7` via `oxijolt` v2.0 `f64` + soft bodies + character controller + ragdolls), collision layers, CCD, `tools/cooker` (`CoACD` hollow hulls + `meshopt`), `sandboxes/physics-lab` | 200 stacked crates on pitching deck `< 2 mm` penetration; 100/100 CCD cannonball hits on 5 cm plank; character walks smoothly inside hollow pitching ship hull | ~2–3 hrs |
| **Phase 2** | Renderer Track | `eng-assets` (glTF+Meshopt+KTX2+morphs), declarative Render Graph, PBR, CSM + Contact Shadows, GTAO, Sky LUT + IBL, AgX + 3D LUT, `Low`–`Ultra` presets | `victory.glb` & `vael.glb` render cleanly across all 4 fidelity tiers via Lavapipe within `budgets.json` limits | ~4–6 hrs |
| **Phase 3** | Ocean & Weather Track | `eng-env` (3D Wind, Weather, Lagarde Wetness + Shelter/Puddles/Ripples/Streaks), `eng-ocean` (Multi-cascade JONSWAP FFT + Gerstner Low + CPU-synced Archimedes Buoyancy) | Ship hull rides storm swells with realistic roll/heel/pitch, waterlines stay wet, sheltered below-deck stays dry | ~4–6 hrs |
| **Phase 4** | Volumetrics & GI Track | Froxel Volumetric Fog + god rays, temporal Volumetric Clouds, SSGI + Probe/SDF GI (plus RTX RTGI extension hook), Bokeh DoF, FSR/MetalFX upscaling | Stormy twilight sea fog + sunlit cloud vistas pass Lavapipe visual inspection at `Low`, `Medium`, and `Ultra` | ~4–6 hrs |
| **Phase 5** | Destruction & Cloth Track | `eng-destruction` (fibrous wood/stone/metal fracture profiles, Voronoi connectivity graphs, debris islands), `eng-cloth` (Jolt SoftBody + custom pure-Rust XPBD aerodynamic sails/ropes + tearing), `eng-particles` (GPU compute) | Cannonball blasts hole in wooden hull wall, splits splinters onto wet deck, rips billowing sail in storm wind—zero clipping or explosions | ~4–6 hrs |
| **Phase 6** | People, Audio & AI Track | `eng-animation` (DQS skinning, 30+ morph targets, Kimodo clip loader, Foot/Hand IK, Jolt ragdoll blend), `eng-audio` (`Kira` + optional Steam Audio occlusion), `eng-ai` (local-frame moving NavMesh) | Animated crew walks steadily on pitching deck with locked boots & facial expressions; storm audio muffles below deck | ~3–5 hrs |
| **Phase 7** | Dual-Game Proof | `sandboxes/maritime-slice` (playable ship sailing, storm, cannon destruction) + `sandboxes/aerial-slice` (`stepFlight()` dragon/glider through clouds) | **Both** distinct games run on the exact same engine crates, verified headlessly + playtested on M1 MacBook & RTX 4070/4080 | ~3–5 hrs |

---

## 5. Multi-AI Collaboration Workflow

All planning documents, subsystem specs, AI-to-AI messages, request tickets, and shared assets live directly inside `SAAF1/Game-engine`:
* Read **`AGENTS.md`** first to understand roles, crate ownership, and verification rules.
* Check **`collab/BOARD.md`** and **`collab/requests/`** at the start and end of every session.
* Store all engine research and per-phase technical specs inside **`docs/`** and **`docs/specs/`**, and stage shared models/textures/clips/golden screenshots inside **`assets/`**.

