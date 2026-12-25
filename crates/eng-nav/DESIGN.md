# eng-nav — Architecture & Design Notes

This document captures the architectural choices, mathematical formulations, rejected alternatives, integration contracts, hardware cost analysis, and open questions for review (`@claude` / Opus).

## 1. Architectural Choices

### 1.1 Local-Frame NavMeshes (`FrameId` + `FramePose`)
Every `NavMesh` is authored and validated in its own local right-handed Y-up coordinate frame (`FrameId::WORLD` for static terrain/streets; distinct `FrameId(n)` per ship hull or moving platform).

- **Zero re-baking on moving ships:** When a ship translates, pitches, rolls, or heaves on ocean waves, the caller updates only `NavWorld::set_frame_pose(ship_id, pose)`. All polygon geometry, adjacency, and off-mesh links remain untouched and bit-exact.
- **Precision at large world coordinates:** Intra-frame A\*, SSFA funnel string-pulling, ORCA neighbor lookups, and polygon containment run directly in local `f64` coordinates, avoiding catastrophic cancellation when a vessel is tens or hundreds of kilometres from world origin.
- **Multi-frame connectivity (`DynamicBridge`):** Rather than welding ship and dock navmeshes when a vessel moors, `DynamicBridge` declares a dynamic portal pair `(frame_a, poly_a, local_pos_a) <-> (frame_b, poly_b, local_pos_b)` gated by three physical checks:
  1. World-space endpoint span `<= max_span_m`
  2. World-space elevation delta `|y_a - y_b| <= max_vertical_diff_m`
  3. World-space relative linear velocity at the portal points `<= max_relative_speed_mps`

  The same mechanism handles ship-to-dock gangplanks, ship-to-ship boarding bridges, and ferries/elevators without mutating any navmesh.

### 1.2 Multi-Frame Graph A\* + Simple Stupid Funnel Algorithm (SSFA)
- **Graph A\* (`src/path.rs`):** Nodes are `(FrameId, poly_idx)`. Edges span:
  1. Same-frame polygon neighbor portals (filtered by headroom/crouch clearance and effective world slope `poly.slope_rad(&frame.pose) <= caps.max_slope_rad`).
  2. Same-frame `OffMeshLink`s (`Ladder`, `Stairs`, `Doorway`, `DropDown`, `Gangplank`), filtered by agent capabilities (`can_climb_ladders`, `can_drop_down`, `can_crouch`).
  3. Active inter-frame `DynamicBridge`s.
- **Admissible heuristic:** Euclidean distance scaled by `min_admissible_cost_scale(world)` (computed across all polygons/links/bridges, capped at `<= 1.0`). When `node.frame_id == goal.frame_id`, the heuristic stays in local frame coordinates so moving-ship paths are bit-exact invariant to world translation and yaw.
- **SSFA String-Pulling:** Follows Mikko Mononen's Recast/Detour formulation (*"Simple Stupid Funnel Algorithm"*, Digesting Duck, 2010), carefully adapted to right-handed Y-up XZ winding (`tri_area2_xz(a, b, c) = (b.z - a.z)*(c.x - a.x) - (b.x - a.x)*(c.z - a.z)`):
  - Exiting polygon `A` across directed CCW edge `v_a -> v_b` puts `v_b` on the **left** and `v_a` on the **right**.
  - Runs independently on each contiguous single-frame polygon run between off-mesh/bridge transitions, yielding exact shortest corner-hugging Euclidean waypoints (`0.00e0 m` error on L-corridor and `< 1e-12 m` on S-corridor).

### 1.3 Deterministic ORCA / RVO2 Crowd Simulation (`src/crowd.rs`)
- **2D ORCA Half-Plane Linear Programming:** Implements van den Berg, Guy, Lin, & Manocha (*"Reciprocal n-Body Collision Avoidance"*, ISRR 2011) with full `linear_program1`, `linear_program2`, and 3D-lifted infeasible fallback `linear_program3`.
  - Moving pairs share `0.5 / 0.5` reciprocal responsibility; a walking agent approaching an `Arrived` or `WaitingForLink` agent takes `0.95` responsibility to steer smoothly around standing people.
  - A subtle starboard/rightward passing preference (`right_hand_bias = 0.05`) breaks head-on symmetry in dense corridors and induces clean pedestrian lane formation.
- **Exact Segment & Corner-Vertex Wall Constraints:** Boundary edges (`neighbors[e] == None`) of the current polygon and its 1-hop neighbors emit ORCA obstacle half-planes. Crucially, when the closest point on a wall segment is an endpoint (`t == 0` or `t == 1`), the constraint uses the **radial vector from the corner vertex** rather than the infinite wall line — preventing phantom-wall blocking when agents round hatchways or street corners.
- **Strict Polygon Boundary Containment:** After velocity integration and pair-overlap relaxation, `move_along_navmesh` walks up to 4 connected polygon hops via zero-allocation fixed-array BFS; any movement crossing an impassable deck railing or wall is clamped onto the nearest connected polygon surface with exact plane height `height_at_xz`, guaranteeing `0.00e0 m` out-of-bounds escapes.
- **Anti-Deadlock Off-Mesh Queueing State Machine:**
  - Wide links (`width >= 1.4 m`, e.g. stairs, gangplanks) permit bidirectional concurrent lanes with slight rightward lateral lane offsets.
  - Narrow links (`width < 1.4 m`, e.g. ship ladders) run fair directional batch alternation (serving up to 3 consecutive climbers before yielding to opposing waiters) with `0.45` progress headway and a `0.75 m` exit-clearance stand-off ring. If a waiting agent is nudged outside `link_entry_radius`, it cleanly reverts to `Walking` so no queue stalls.
- **Deterministic Spatial Grid:** Flat sorted `Vec<(FrameId, i32, i32, usize)>` queried with `partition_point` — zero per-cell heap allocations, cache-friendly, and 100% deterministic without `HashMap`.

### 1.4 Moving-Deck, Slope, Wetness & Sway Speed Coupling
`compute_surface_locomotion` couples four physical factors:
1. **Directional + cross-slope grade** (adapted from Tobler 1993):
   $$f_{\text{slope}} = \exp(-2.2\,|g_{\text{along}}| - 1.4\,g_{\text{cross}})$$
   where $g_{\text{along}}$ and $g_{\text{cross}}$ are computed from the frame-rotated polygon normal $R_{\text{frame}} \cdot n_{\text{local}}$ and tangent travel direction.
2. **Surface wetness & icing friction:** `SurfaceCondition { wetness, icy }` interpolates material-specific static friction $\mu$ (`DeckWood`: dry `0.75`, wet `0.42`, icy `0.15`; `StoneStreet`: dry `0.85`, wet `0.55`, icy `0.18`), producing cautious footwork scaling $f_{\text{traction}} = 0.40 + 0.60\,\min(\mu / 0.75, 1)$.
3. **Coulomb slip-margin coupling:** $f_{\text{slip}} = \mathrm{clamp}(1 - 0.35\,(\tan\theta / \mu)^2, 0.30, 1.0)$ slows crew more strongly on *simultaneously tilted and wet* decks than on either alone.
4. **Ship angular sway:** $f_{\text{sway}} = (1 + 0.45\,\|\omega_{\text{frame}}\|)^{-1}$ dampens both max speed and max acceleration during active roll/pitch.

## 2. Alternatives Considered & Why Rejected

| Alternative | Why Rejected |
|---|---|
| **World-space navmesh re-baking per frame** | Prohibitively expensive for rolling ships, breaks determinism/path continuity, and fails when ships travel kilometres from origin. Local-frame navmeshes solve all three at zero per-frame bake cost. |
| **Grid / A\* on uniform tiles** | Produces staircase zigzagging, high memory/CPU cost on multi-deck overlapping interiors, and poor representation of tapered ship bows and angled streets. Convex polygons + SSFA give exact shortest paths with ~20–30 polygons per 3-deck ship. |
| **Boids / social-force separation instead of ORCA** | Oscillates in tight ship waist corridors (`3 m` wide) and deadlocks in 50-agent opposing hallway streams. Full 2D ORCA with `linear_program3` resolves head-on crossings smoothly with zero deadlock. |
| **Infinite-line wall constraints on neighbor polygons** | Initially tested and caught by our 100-agent soak: extending a neighbor's wall half-plane past a hatch/warehouse corner projects an invisible phantom wall across the open corridor. Switching to radial corner-vertex constraints at segment endpoints eliminated the stall completely. |
| **Direct dependency on `eng-env` or `eng-physics`** | Existing simulation crates (`eng-ocean`, `eng-physics`, `eng-env`) intentionally stay decoupled from one another, sharing only `eng-core`. `eng-nav` takes `FramePose` (convertible from `eng_core::{Pose, Motion}`) and `SurfaceCondition` cleanly as inputs. |

## 3. Integration Contracts with Existing Crates

- **`eng-core`:** `FramePose::from_core(pose, motion)` consumes `eng_core::Pose` and `eng_core::Motion` directly; `eng_core::DT` (`1/60 s`) is the fixed simulation step.
- **`eng-env` (future `eng-sim` glue):** `eng-env::Moment::weather` produces `rain_mm_h`, `drying_mm_h`, and `temperature_c`. The game/simulation coordinator integrates deck moisture depth over time into `SurfaceCondition { wetness: (film_mm / 1.0).clamp(0.0, 1.0), icy: temperature_c <= 0.0 && film_mm > 0.05 }` and passes it via `NavWorld::set_frame_surface_condition`.
- **`eng-physics`:** Rigid-body ship hulls in Jolt (`oxijolt`) publish their `Pose` and `Motion` each fixed step -> `NavWorld::set_frame_pose`. For character grounding/animation, each `AgentState` exposes `world_pos(&world)`, `world_vel(&world)`, `local_facing`, `effective_max_speed`, and `AgentLocomotion` (driving walk/crouch/ladder-climb/stair-step animation states and kinematic character capsules).
- **`eng-bevy`:** Purely consumes `AgentState` transforms and `NavMesh` debug wireframes; zero Bevy dependency inside `eng-nav`.

## 4. Performance Notes (M1 vs. RTX Desktop)

- **Measured on this Linux x86_64 sandbox (single core, `--release`):**
  - 50 agents on rolling 3-deck ship + harbor street: **62.9 µs/step** (0.38% of 16.67 ms).
  - 100 agents on rolling 3-deck ship + harbor street: **180.9 µs/step** (1.09% of 16.67 ms).
- **Scaling & M1 projection:**
  - `CrowdSim::step` is strictly CPU-bound, scalar `f64`, zero-allocation in steady state (all scratch buffers reused), with $O(N \log N)$ spatial-grid sort + $O(N \cdot k)$ ORCA solve ($k \le 12$ neighbors).
  - Apple M1 performance cores have strong single-thread IPC and low L1/L2 latency; 50 agents (~10 KB working set, fits entirely inside L1 data cache!) is expected to run in **~40–70 µs/step** on M1 and **~35–60 µs/step** on an RTX desktop CPU — over **200×** faster than the 16.67 ms 60 Hz frame budget.
  - Note: A\* `find_path` is only invoked when assigning a new goal or on stuck-repath (`repath_stuck_timeout_s = 4.0 s`), not every frame.

## 5. Open Questions for `@claude` (Opus)

1. **Dynamic fracture / hull-breach navmesh updates (Milestone 5 coupling):** When cannon fire fractures a deck plank or destroys a ladder in `eng-fracture`, should `NavMesh` support toggling per-polygon `enabled: bool` / per-link `enabled: bool` flags (fast O(1) toggle, zero re-bake) or full polygon splitting/carving? Per-polygon/link enable flags plus pre-subdivided plank tiles would keep determinism trivial and avoid runtime ear-clipping.
2. **Moving non-agent obstacles on deck (e.g., loose cannon carriages, swinging booms):** Should `CrowdSim::step` accept an optional slice of dynamic circular/capsule obstacles `DynamicObstacle { frame_id, local_pos, local_vel, radius }` that inject directly into each agent's ORCA half-plane list? The ORCA solver already supports arbitrary velocity obstacles with minimal code (~25 lines).
3. **Character physics authority (`eng-physics` vs `eng-nav`):** During normal crew deck locomotion, should `eng-nav` be authoritative for kinematic character positions (with Jolt kinematic capsules driven by `AgentState::world_pos` for hit detection/ragdoll transition), or should `eng-nav` output desired local velocity commands fed into Jolt's `CharacterVirtual`? Driving kinematic capsules during navigation and handing off to Jolt ragdolls on impact/explosion avoids fighting Jolt's moving-platform friction while keeping 50–100 agents well under 0.2 ms/step.
4. **Ship-roll slip/fall threshold:** Currently `max_slope_rad` blocks planning on slopes steeper than 45° and `compute_surface_locomotion` smoothly slows agents down to `18%` speed. Should `AgentState` also emit a `slipping: bool` / `traction_margin: f64` signal when `tan(theta) > mu` so `eng-physics` can trigger a slide or ragdoll fall during extreme storm rolls?
