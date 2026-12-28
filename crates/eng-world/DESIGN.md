# `eng-world` Design Document

This document records the architecture, mathematical formulations, trade-offs, integration contracts, hardware budgets, and open questions for Milestone 6 ("A world") review by `@claude` (Opus).

---

## 1. Answering M6's "Decide First" Questions

`docs/specs/OUTLINE-M4-M6.md` states:

> **Decide first:** the largest distance and speed we support, and whether worlds are made by hand, by rules or both.

### 1.1 Largest Distance & Speed Supported

| Dimension | Decision | Rationale |
|---|---|---|
| **Certified world extent** | **`±1,000 km`** (`2,000 km × 2,000 km`, `4,000,000 km²`) | Larger than the Caribbean Sea or Mediterranean basin. At `10^6 m`, IEEE 754 `f64` ULP is `2^-32 ≈ 0.23 nm` (sub-nanometre physics precision), whereas raw `f32` degrades to `12.5 cm` vertex jitter. With `FloatingOrigin` rebasing at `512 m`, local GPU `f32` coordinates stay within `[-512, +512] m` where `f32` ULP is `61 µm` (`0.061 mm`), eliminating camera/vertex shimmer everywhere in the `±1,000 km` domain. |
| **Supported viewer speed** | **`0` to `120 m/s`** (`0` to `432 km/h`) | Spans walking (`1.5–6 m/s`), sailing ships (`5–12 m/s`), and fast flight/dragons (`60–120 m/s`). Velocity lookahead extends the quadtree focus along a 2D line segment `[pos, pos + vel * lookahead_time_s]` (capped at `max_lookahead_m`) and biases load priority forward (`forward_priority_bias = 0.55`). Soak-tested at `80 m/s` over `10 km` at `60 Hz` with **zero** missing LOD0/LOD1 chunks ahead of the viewer. |
| **Multi-viewer readiness** | **Unlimited viewers via `step_viewers(&[Viewer])`** | Satisfies [ADR-010](../../docs/decisions/ADR-010-keep-multiplayer-possible.md) ("Never one player"). `FloatingOrigin` is owned per camera/client, never global state; `StreamManager` accepts `&[Viewer]` so split-screen, scout cameras, or future server interest management work without rewriting the API. |

### 1.2 World Authoring Philosophy: Hybrid (Rules + Hand-Authored Overrides)

- **Why not pure procedural?** Pure noise cannot guarantee a playable harbor entrance, a flat town plaza at exact `y = 12.5 m`, a coastal road that never dips under the tide, or a hero landmark positioned to frame a vista.
- **Why not pure hand-authored heightmaps?** A `2,000 km × 2,000 km` world at `2 m` texel spacing would require `10^12` samples (`2 TB` uncompressed per heightmap), blowing past M1 unified memory and violating `AGENTS.md` rule 4 ("All state is text").
- **Why hybrid?**
  1. A seeded pure-Rust procedural generator (`fBm` + smooth ridged multifractal + domain warp) produces infinite, zero-storage landmass and seabed deterministically from a `~1 KB` RON file.
  2. Ordered hand-authored **`HeightStamp`** records (`Add`, `Set`, `Flatten`, `Carve`) blend hero islands, flat harbors, calderas, and deep-water shipping channels smoothly onto the base field using `C^1`/`C^2` radial falloffs (`Cubic`, `Quintic`, `Cosine`).
  3. Hand-authored **`RoadSpline`** records (polyline or centripetal Catmull-Rom) grade flat roadbeds with quintic embankments AND expose exact `distance_to_road_m` / `distance_to_road_edge_m` queries so procedural biome scatter automatically leaves roads and shoulders clear.
  4. Everything serializes to/from validated RON (`TerrainSpec`, `StreamConfig`, `ScatterConfig`), staying 100% text-driven and diffable in Git.

---

## 2. Mathematical Formulations & Published References

### 2.1 Floating-Origin Coordinate Frame (`src/origin.rs`)
- Simulation lives in `WorldPos(DVec3)` (`f64`).
- Render-space projection for camera `i`:
  $$\mathbf{p}_{\text{local}} = \text{vec3}_{f32}(\mathbf{p}_{\text{world}} - \mathbf{o}_i)$$
- Rebase triggers iff $\|\mathbf{v}_i - \mathbf{o}_i\|_2 \ge R_{\text{rebase}}$ (default `512.0 m`). Upon rebasing, $\mathbf{o}_i \leftarrow \mathbf{v}_i$, resetting the viewer's local offset to $(0, 0, 0)$ and providing a full $R_{\text{rebase}}$ hysteresis margin against oscillation.
- Chunk hierarchy: chunk `(lod, x, z)` owns the half-open square $[xS, (x+1)S) \times [zS, (z+1)S)$ where $S = S_0 \cdot 2^{\text{lod}}$. Parent uses arithmetic floor division `div_euclid(2)` so negative indices partition seamlessly across `0`.

### 2.2 Hybrid Procedural & Authored Heightfield (`src/terrain.rs`)
- **2D Gradient Noise:** Perlin-style lattice gradient noise (Perlin 2002, *Improving Noise*, SIGGRAPH) using a 16-direction exact unit-circle gradient table, splitmix64 integer hashing (Vigna 2015), and quintic fade $6t^5 - 15t^4 + 10t^3$ ($C^2$ continuous across cell boundaries). Octaves rotate by the exact rational Pythagorean orthogonal matrix $\begin{pmatrix}0.8 & -0.6 \\ 0.6 & 0.8\end{pmatrix}$ to suppress grid alignment without OS trig drift.
- **Smooth Ridged Multifractal:** Based on Musgrave's ridged multifractal (Ebert et al., *Texturing & Modeling: A Procedural Approach*, 3rd ed., 2003), replacing the non-differentiable cusp $|n|$ with $C^\infty$ smooth-abs $\sqrt{n^2 + 10^{-4}}$ so surface normals remain smooth along ridge crests. Masked onto dry land via Hermite smoothstep around `sea_level_m`.
- **Centripetal Catmull-Rom Roads:** Parameterized with $\alpha = 0.5$ (`dt = sqrt(||P_{i+1} - P_i||)` via `libm::sqrt`), proven cusp-free and self-intersection-free for arbitrary control-point spacing (Barry & Goldman 1988; Yuksel, Schaefer & Keyser 2011).
- **Bit-Exact Chunk Seam Normals:** `sample_chunk_grid` evaluates an `(N+2) × (N+2)` apron with explicit endpoint snapping (`lo`, `hi`, `hi - step`) so adjacent same-LOD chunks evaluate central differences at bit-identical world coordinates, guaranteeing zero normal seams across chunk edges.

### 2.3 2:1-Balanced Quadtree Streaming & LOD Stitching (`src/stream.rs`)
- Follows restricted quadtree LOD principles (Lindstrom et al. 1996; Ulrich 2002, *Rendering Massive Terrains using Chunked Level of Detail Control*).
- **Velocity Lookahead Capsule:** Rather than shifting a single focus point forward (which risks dropping LOD directly beneath a fast flyer), subdivision distance is the exact Euclidean distance from each chunk's XZ AABB to the segment $[\mathbf{p}_{\text{viewer}}, \mathbf{p}_{\text{viewer}} + \hat{\mathbf{v}} \cdot \min(\|\mathbf{v}\| t_{\text{la}}, d_{\max})]$.
- **Single-Pass Bottom-Up 2:1 Balance:** Sweeping `lod = 0 ..= max_lod - 2` and splitting any cardinal neighbor ancestor at `>= lod + 2` down to `lod + 1` guarantees $|\text{lod}(A) - \text{lod}(B)| \le 1$ across every edge in `O(N · max_lod)` with zero heap allocations inside the inner loop.
- **Crack-Free `StitchMask`:** Because adjacent chunks differ by at most 1 LOD, 1 bit per cardinal edge (`north`, `south`, `east`, `west`) fully specifies edge-vertex decimation (or skirt selection) to prevent T-junction cracks.
- **Strict Memory Budget:** `loaded.len() <= max_loaded_chunks` is enforced before every insertion via non-desired priority/LRU eviction first, followed by strict-priority replacement only if `victim.priority > incoming.priority`. Completed child quads immediately release superseded parent chunks to eliminate overlapping double-draws, while incomplete child quads allow their coarser parent to stay as a temporary fallback against holes.

### 2.4 Chunk-Boundary-Safe Biome Scatter (`src/scatter.rs`)
- Implements a **Matérn Type II Hard-Core Point Process** (Matérn 1960/1986; Chiu, Stoyan, Kendall & Mecke, *Stochastic Geometry and its Applications*, 3rd ed., 2013, §5.4) on a global stratified jitter grid of cell size $s = R / \sqrt{2}$.
- **Proof of Exhaustive 2-Cell Halo:** Any two points in cells separated by $\ge 3$ cells along either axis have distance $> 2s = \sqrt{2} R > R$. Checking the `5 × 5` neighborhood (`dx, dz ∈ -2..=2`) against a strict total priority order `(hash_priority, gx, gz)` guarantees:
  1. Zero pairs closer than `min_spacing_m` globally (including across chunk seams).
  2. Exact bit-for-bit chunk-order independence (any chunk generates identically on any thread without inspecting neighbor chunks).
  3. Half-open chunk ownership `[min_x, max_x) × [min_z, max_z)` eliminates seam duplicates.
  4. Verified against the analytical Matérn Type II intensity $\lambda_{\text{MII}} = \frac{1 - e^{-\lambda \pi R^2}}{\pi R^2}$ (`149` measured vs `144.6` theoretical across 4 chunks, 3.0% delta).

---

## 3. Alternatives Considered & Why Rejected

| Subsystem | Alternative Considered | Why Rejected |
|---|---|---|
| **Noise / Determinism** | `f64::sin`/`cos`/`powf` from `std`, or Simplex noise crate | Violates workspace dependency policy (no external noise crate) and `std` libm varies across glibc/musl/macOS/MSVC, breaking bit-exact cross-platform fingerprints. Pure Rust + `libm` + exact 16-gradient table is faster and bit-identical everywhere. |
| **Streaming Topology** | Concentric fixed-LOD clipmap rings (Losasso & Hoppe 2004) | Geometry clipmaps assume a single camera center and uniform square grids, making multi-viewer support (ADR-010), arbitrary non-power-of-two velocity lookahead cones, and decoupled physics heightfield chunks harder. A 2:1-balanced quadtree cleanly supports multiple viewers, exact per-chunk physics/scatter lifecycles, and standard `StitchMask` index buffers. |
| **Scatter Algorithm** | Bridson (2007) Poisson-disk dart throwing per chunk | Inherently sequential and boundary-dependent: two chunks generated independently violate `min_spacing_m` along seams unless synchronized or pre-baked globally. Wang-tile Poisson pre-tables repeat visibly and cannot adapt seamlessly to arbitrary road/coastline masks without leaving gaps. Matérn Type II on a world jitter grid is stateless, parallel, seam-exact, and adapts naturally to roads/cliffs/beaches. |
| **Road Representation** | Rasterized road mask texture | Requires megabytes of texture memory per region and loses sub-metre precision on `±1,000 km` worlds. Analytical spline segments with AABB early-out give exact double-precision `distance_to_road_m`, smooth embankments, and compact RON authoring. |

---

## 4. Integration Contracts with Existing Crates

1. **`eng-env` (Wind & Weather):**
   - `eng-env`'s `Moment::wind(position, surface_y, size)` and `Moment::weather(position, surface_y)` both take `surface_y: f64` ("height of the ground or of the calm water there").
   - Integration: `let surface_y = terrain.elevation_at(pos.x, pos.z).max(terrain.spec().sea_level_m);` feeds `eng-env` directly!
2. **`eng-ocean` (Waves & Buoyancy):**
   - `TerrainSample::water_depth_m` provides exact bathymetry for future shallow-water wave shoaling/attenuation, shoreline foam masks, and keel grounding checks (`hull_draft > water_depth_m`).
3. **`eng-physics` (`oxijolt` Double-Precision Physics):**
   - `oxijolt` already enables `features = ["double-precision", "glam033"]`, so physics bodies live directly in `WorldPos` (`DVec3`) without needing to rebase the physics world!
   - When `StreamManager` emits `to_load` for LOD 0 (and optionally LOD 1) chunks, `eng-physics` can call `terrain.sample_chunk_grid(coord, base_chunk_m, 33)` to construct an `oxijolt` heightfield collider placed at `coord.min_world_xz(base_chunk_m)`, and destroy it on `to_unload`.
4. **`eng-bevy` (Renderer Bridge):**
   - Owns a per-camera `FloatingOrigin` and listens for `RebaseEvent` to shift render-space `Transform`s (or recompute `fo.world_to_local(world_pos)` from simulation `Pose`).
   - Consumes `StreamUpdate { to_load, to_unload, stitch_updates }` to build/update terrain chunk meshes using 16 pre-built static index buffers (one for each 4-bit `StitchMask::to_bits()` value `0..16` — zero runtime index-buffer rebuilding on stitch changes!).
   - Consumes `generate_chunk_scatter` on background task threads to populate GPU instancing buffers for trees, shrubs, and rocks.

---

## 5. M1 vs. RTX Performance & Memory Budgets

Following [ADR-004](../../docs/decisions/ADR-004-gpu-less-dev-and-fidelity-tiers.md), real M1 and RTX GPU frame times are **"not measured"** until benchmarked on hardware; below are exact CPU measurements from Linux x86_64 plus analytical VRAM/RAM budgets for chunk assets:

### Per-Chunk Memory Footprint Estimate (`33 × 33 = 1,089` verts/chunk)
- Vertex buffer (pos `f32×3`, normal `f32×3`, uv/biome `f32×2` = 32 B/vert): `~35 KB / chunk`
- Collision heightfield (`33 × 33 × f32`): `~4.4 KB / chunk`
- Scatter instance buffer (avg `~70` instances/LOD0 chunk × 64 B transform+meta): `~4.5 KB / LOD0 chunk`

| Tier / Target | Suggested `StreamConfig` | Resident Chunks | Horizon | Est. Terrain + Scatter Mesh RAM/VRAM | CPU Stream Step (measured x86_64) |
|---|---|---|---|---|---|
| **M1 (Unified Memory, Low/Med)** | `sailing_preset` (`max_loaded: 320`, `max_lod: 5`, `lod0_radius: 160 m`) | `~220` avg / `320` cap | `5.1 km` | `~12 MB` geometry + collision | `~0.39 ms` / step (`2.4%` of 60 Hz frame) |
| **M1 High / RTX Mid** | `flight_preset` (`max_loaded: 512`, `max_lod: 4`, `lod0_radius: 192 m`) | `~268` avg / `512` cap | `3.1 km` (or `max_lod: 5` -> `6.1 km`) | `~20 MB` geometry + collision | `~0.50 ms` / step (`3.0%` of 60 Hz frame) |
| **RTX Ultra (High-Altitude Flight)** | `max_loaded: 1024`, `max_lod: 6`, `lod0_radius: 256 m`, `65 × 65` verts | `~600–800` | `16.4 km` | `~110 MB` geometry + collision | `< 1.2 ms` / step (projected) |

*Note on async chunk generation:* At `80 m/s`, the flight demo averaged `3,575 loads / 7,500 steps = 0.48 chunks/step` (~`0.17` LOD0 chunks/step). At `0.97 ms` per `33 × 33` heightgrid and `3.05 ms` per LOD0 scatter chunk, background worker threads easily stay well ahead of `80–120 m/s` flight with zero main-thread stalls.

---

## 6. Open Questions for `@claude` (Opus) Review

1. **Streaming cadence vs. physics step:** `StreamManager::step` currently takes `~0.4–0.5 ms` per call at 60 Hz. Should `eng-sim` / `eng-bevy` tick `StreamManager` every simulation step (60 Hz, giving instant lookahead reaction) or decimated at 10–15 Hz (`~0.08 ms` amortized per frame, still loading `60–120 chunks/sec` at `max_loads_per_step = 8`)?
2. **Spatial acceleration for large authored worlds:** `TerrainField` currently scans `stamps` and `roads` linearly (with per-feature radius/AABB early-out). At what authored feature count (e.g. `> 64` stamps or `> 32` roads) should we add a deterministic static 2D BVH inside `TerrainField::new`?
3. **Physics collider LOD policy:** Should `eng-physics` build `oxijolt` heightfield colliders strictly for LOD 0 chunks (around ships/characters/low-flying aircraft), or also LOD 1 chunks so high-speed diving aircraft never outrun collision generation?
4. **Texture streaming ownership:** `OUTLINE-M4-M6.md` mentions "texture streaming" alongside terrain loading. Keeping `eng-world` pure simulation (emitting `ChunkTicket` + `BiomeKind` splat weights) and placing GPU texture mip/virtual-texture streaming in `eng-bevy` preserves ADR-001 ("simulation crates never depend on Bevy"). Does Opus agree with keeping texture residency purely on the `eng-bevy` side of the `StreamUpdate` contract, or should `StreamManager` also emit per-chunk texture-priority hints?
5. **Deterministic CI fingerprint:** Should we pin a cross-OS (`Linux` + `macOS` + `Windows`) bit-exact fingerprint constant in `crates/eng-world/tests/` (matching `crates/eng-env/tests/field.rs`) once integrated into workspace `default-members`?
