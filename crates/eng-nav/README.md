# eng-nav

Standalone, Bevy-free, bit-exact deterministic navigation mesh, funnel pathfinding, and ORCA crowd simulation crate for both moving/pitching/rolling ship decks and static land streets.

## Units & Coordinate Conventions
- **SI units throughout:** `m`, `s`, `m/s`, `m/s²`, `rad`, `rad/s`, `f64` (`eng_core::DVec3`, `eng_core::DQuat`, `glam::DVec2`).
- **Right-handed Y-up:** `+Y` up, `-Z` forward/north (bow), `+X` right/east (starboard).
- **Polygon winding:** convex polygons are ordered counter-clockwise when viewed from `+Y` looking down (`(v1 - v0) × (v2 - v0)` points `+Y`).
- **Bit-exact determinism:** uses `libm` for transcendental functions (`sin`, `cos`, `acos`, `tan`, `exp`, `sqrt`, `floor`) and `BTreeMap` / sorted flat arrays everywhere iteration order affects results.

## Public API

| Need | Use |
|---|---|
| Local-frame convex-polygon navmesh | `NavMesh`, `NavPoly`, `OffMeshLink`, `LinkKind`, `NavMesh::from_ron`, `NavMesh::validate` |
| Multi-frame world & moving poses | `NavWorld`, `FrameId`, `FramePose`, `DynamicBridge`, `SurfaceCondition`, `SurfaceKind` |
| Multi-frame A\* + SSFA funnel pathfinding | `find_path`, `AgentCapabilities`, `NavPath`, `Waypoint`, `WaypointKind`, `PathMetrics` |
| Deterministic ORCA crowd simulation | `CrowdSim`, `AgentSpec`, `AgentState`, `AgentLocomotion`, `CrowdStepConfig`, `CrowdDiagnostics` |
| Slope / wetness / deck-sway speed coupling | `compute_surface_locomotion`, `SurfaceLocomotion` |
| Procedural 3-deck vessel & harbor builders | `build_multi_deck_vessel`, `MultiDeckAnchors`, `build_harbor_street`, `HarborAnchors`, `connect_gangplank`, `build_l_corridor_mesh`, `build_hallway_mesh` |

## Demo & Release Benchmark

```bash
cargo run --release -p eng-nav --example demo
```

## Textbook Checks

| Check | Reference / Criterion | Measured |
|---|---|---|
| L-corridor funnel optimality | Mononen / Recast SSFA analytical Euclidean optimum (`18.439088915 m`) | `0.00e0 m` error (3 waypoints, exact corner-hug) |
| S-corridor 2-corner funnel optimality | Analytical two-corner Euclidean optimum | `< 1e-12 m` error (4 waypoints) |
| 3D tilted ramp projection & slope | Exact orthogonal plane projection at 30° | `< 1e-12 m` projection & `< 1e-12 rad` slope error |
| Multi-deck ship vertical routing | Lower gun deck -> `Ladder` -> main deck -> `Stairs` -> quarterdeck | Exact 3-deck ordering & vertical disambiguation |
| Moving & rolling ship invariance | Ship at `(1000, 2.5, -500) m`, `±15°` pitch & roll | Bit-exact local path invariance; `0.00e0 m` deck escapes over 600 steps |
| Dynamic ship-to-dock gangplank | Inactive at `20 m` or `5 m/s` relative speed; active when moored `<= 4 m` | Transfers agent `FrameId` ship -> harbor cleanly |
| Surface slope + wetness + sway coupling | Tobler-adapted exponential grade + Coulomb friction margin + sway | Exact analytical match (`< 1e-12`); dry > wet > icy & level > 15° tilted |
| 50-agent opposing-stream deadlock test | 25 vs 25 head-on hallway crossing (RVO2 / ORCA) | `50/50` arrived, `0.00e0 m` boundary escape, `< 15%` radius overlap |
| Narrow ladder bidirectional queue | 8 up + 8 down sharing one `0.8 m` ladder | `16/16` arrived with fair alternation, zero deadlock |
| 100-agent rolling ship + harbor soak | 50 ship crew + 50 townsfolk across 3 decks + gangplank | `>= 95/100` arrived in 50 s, `0.00e0 m` boundary escape, `< 15%` overlap |
| Bit-exact cross-run determinism | 50 agents × 300 steps on rolling wet ship + harbor | Exact `f64::to_bits()` match on all positions, velocities & states |

## Cost (`--release`, single core)

Measured with `cargo run --release -p eng-nav --example demo` (rolling 3-deck ship + harbor street, 600 steps = 10.0 s at 60 Hz):

| Workload | Mean / step | p99 / step | Share of 16.67 ms (60 Hz) | Max boundary error | Max overlap |
|---|---:|---:|---:|---:|---:|
| **50 agents** | **62.9 µs** | 124.7 µs | **0.38%** | `0.00e0 m` | `0.0%` radius |
| **100 agents** | **180.9 µs** | 331.2 µs | **1.09%** | `0.00e0 m` | `0.0%` radius |

Milestone 5 target ("50 people move at the target frame rate on an M1") uses under **0.4%** of a single 60 Hz frame on one core, leaving >99.5% of the budget for physics, cloth, ocean, animation, and rendering.

## Honest Limits
- **No runtime navmesh baking / voxelization:** `eng-nav` consumes pre-built or procedurally constructed convex-polygon meshes (RON or API). Generating navmeshes from arbitrary triangle soups (Recast-style heightfield voxelization) or dynamically cutting holes when hull planks fracture is not yet implemented.
- **2D local-frame ORCA with vertical band filtering:** collision avoidance operates in each frame's local XZ plane with a vertical separation band (`1.8 m`) to decouple stacked ship decks. Agents actively climbing an `OffMeshLink` or `DynamicBridge` are managed by the link queue state machine rather than 3D ORCA.
- **No dynamic obstacle avoidance for moving rigid crates/barrels:** static walls/railings come from polygon boundary edges; moving non-agent rigid obstacles (e.g., rolling cannon carriages on deck) are not yet injected as velocity obstacles.
- **No crowd formation / group flocking layer:** each agent navigates independently to its assigned `NavTarget`; squads or follow-the-leader formations belong in a higher-level AI layer.
- **Goal crowding on identical points:** if multiple agents are assigned the exact same `(x, z)` coordinate within `goal_reach_radius`, the first arrival physically occupies that disk; callers should assign spaced stations (or a wider `goal_reach_radius`).
