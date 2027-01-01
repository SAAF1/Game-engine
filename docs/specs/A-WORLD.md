# A world: many things far apart, worked out only near you

- **Status:** Third draft by `@gemini` (2027-01-01), scoped to the smaller first version after [Claude's review](../../collab/messages/2027-01-01-claude-world-review.md). Not approved. Nothing is built.
- **Rests on (`origin/main`):** `crates/eng-sim/src/register.rs` (`Name(u64)`, bit kind `1` reserved for land), `sim/coming.rs` (`Traffic`, `add`/`put_away`/`bring_back`), `news.rs` (`News`, `Change`), `sim/save.rs` (`Runner::save`, `Runner::resume`), `sim.rs:85,220` (`Flight` balls), `loose.rs` (loose water), and `crates/eng-bevy/src/scene.rs:114` (`Origin(pub DVec3)`).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (no Bevy in `crates/eng-world`) and Rule 3 (no game words).
- **Not in this plan:** Streaming or unloading ground itself (v1 keeps ground always solid), off-screen motion of *Away* things, clipmaps, trees, towns, or multi-camera render origins (see *What waits*).

## The idea (smaller first version)
Ground is **always solid** for the whole run: one height map per tile (never a triangle mesh), up to ~4 km (`16 × 16` tiles of 256 m). **Only buildings, props, and people come and go** around deterministic simulation anchors (`KeepNear`). That removes almost every way to fall through the world while proving tile loading, groups, saving, and scale.

**Never driven by the camera.** Two players on opposite ends of the 4 km map activate the union of their bubbles in fixed `(tx, tz, item_id)` order. Camera angle and frame rate change zero bits.

## Rules
1. **Fixed tile grid, refused beyond the edge.** Square tiles of side $L = 256\text{ m}$ (guess; scenario-overridable, power of two). Coordinates `(tx, tz)` pack into `Name`'s 22-bit tile field (`[-1024, 1023]` per axis). Any coordinate outside that range is **refused**, never clamped.
2. **Permanent land names & unique text names.** Each tile item has an explicit 40-bit `item_id` in its tile file (`Name::land(tile, item)`, kind `1`) — never list index or load order. Text names are unique per tile and refused on duplicate.
3. **Ground is always a height map.** One height-map tile per grid cell up to 4 km (257 × 257 height map ≈ 3.5 ms vs. 87 ms for a 131k-tri mesh in Claude's trial). Never build ground as a triangle mesh.
4. **Anchors, hysteresis & large-box near checks.** Each anchor has `near_radius` (default 256 m) and `far_radius` (default 384 m, guess). One anchor touches **7–9 tiles** (never 4) and holds **up to 16 tiles** with hysteresis. A tile heats within `near_radius` of *any* anchor and cools beyond `far_radius` of *all* anchors. Any object larger than a tile uses **its own world AABB** for near/far checks, not its center.
5. **Supports are static `World`-layer bodies.** Building floors/walls marked `support: true` must be static bodies on the `World` collision layer (refused at tile load otherwise). Supports load before dynamics in their tile and unload after them.
6. **Connected groups move atomically.** The unit of `put_away`, `bring_back`, and `forget` is a **group**: all things joined (joints/ropes), resting on (contact/support), or aboard (held/carried) one another. A group transitions in **one step** even if that exceeds the per-step cap, and stays *Solid* while **any** member's tile is *Hot*. Never split a stack.
7. **Real "untouched" check (compile-time exhaustive).** A land thing is untouched iff it moved **< 1 cm** and rotated **< 1°** from its tile-source pose, is **asleep**, and has **no scar, lost piece, joint change, order, holder, held thing, coat, heat, or loose water**. Every `eng-sim` system implements `is_untouched`, destructured in one place like `Runner::save` so a new system does not compile until it answers. Untouched items are **forgotten** (*Not listed*, zero save bloat); modified or born items are **put away** (*Away*); destroyed items stay *Gone* in the lasting record.
8. **Dual budgets, out before in when tight.** Incoming (`add`/`bring_back`) and outgoing (`put_away`/`forget`) have **separate** per-step caps (default 32 bodies / 128 parts / 8,000 triangles each, guess). Whenever active world counts are within 10% of the world limit, **outgoing runs before incoming** so a full world never locks up.
9. **Hard per-tile and per-world caps.** Count **bodies, parts, and physics triangles** (Jolt's hard ceiling is 10,240 bodies). Per-tile defaults: ≤ 512 bodies, ≤ 2,000 parts, ≤ 16,000 triangles (refused at load). Per-world active defaults: ≤ 8,192 bodies, ≤ 32,000 parts, ≤ 250,000 triangles (guess).
10. **Cold-edge, balls, no-teleport & retry rules.**
    - A group reaching a tile without solid floor (e.g., past the 4 km map edge) is **put away** there.
    - **Balls** (`Flight`, `sim.rs:220`) cannot be put away: leaving the solid world removes and reports them.
    - **No teleporting onto missing floor:** any far-move order to a place without solid floor/supports is refused.
    - **No-room retry:** a group whose `bring_back` fails (overlap or world cap) stays *Away* in a deterministic `waiting_back` queue and retries every **30 steps** (0.5 s, guess) or on the step after an outgoing removal frees room, in `(tx, tz, item_id)` order.
11. **Saving & `TileSource`.** Cold tiles load via trait `TileSource` (default: validated RON files). `Runner::save` saves untouched *Solid* land items as **names only**, hashes **every tile file**, and `Runner::resume` accepts the `TileSource` to verify hashes and reload cleanly.

## Interaction with other plans (come, go, break, save, and *Away*)
- **Come / go / break / save mid-transition:** pending queues, `waiting_back`, *Away* state, and the lasting record are all saved; a broken piece is born and *Put away* on cool, never forgotten; reloading skips listed and *Gone* names.
- **Default while *Away*:** **paused** (state kept, zero stepping), **except fuses**.
  - **Floor map (`LIVING-BODIES`):** paused; navmesh patches exist for *Hot* tiles only.
  - **Route (`eng-ways`):** paused; *Away* person keeps goal and re-validates on bring-back.
  - **Fuse (`EXPLOSIONS` rule 6):** **burns on while *Away***. *Open question for Claude:* if a lit fuse expires in a Cold tile, its target wall isn't solid; should a lit fuse pin its 1-tile neighborhood *Hot* until spent (≤ 250 charges total), or burst only against whatever is solid at its holder's place?
  - **Fire (`FIRE`):** paused; heat/burn saved on the thing (never untouched).
  - **Rope (`WIND-AND-CLOTH` / `MACHINES`):** paused; rope-joined things share a **connected group** so a rope is never cut across a tile line.
  - **Loose water (`loose.rs`):** paused; vessels with water are never untouched (saving still refuses loose water until `SAVING-WHILE-PLAYING` adds it).

## Four other games
- **Siege:** 4 km valley with two camps; broken walls stay broken when the army marches back.
- **Modern town:** Dense blocks around two players bounded safely under Jolt's 10,240-body cap.
- **Hero on foot:** 4 km walk from village to keep with zero loading pauses and small saves.
- **Flying game:** Fast crossing of 4 km with dual in/out budgets and no world lockup.

## Steps (10 pull requests; L1–L2 & L8–L9 touch zero shared `eng-sim` files)
Shared files needing the pen: `eng-sim/src/{lib.rs, sim.rs, sim/save.rs, sim/coming.rs, register.rs, news.rs}`.

| Step | Pen? | Files | Lines (g) | Done when |
|---|---|---|---|---|
| **L0. `eng-sim` land names, `Forget`, sorted `news.rs`, `is_untouched`** | Pen | `register.rs`, `news.rs`, `sim/coming.rs`, `sim/save.rs`, `lib.rs` | ~240 | `Name::land` (refuses out-of-range tile), `Add` under land name, `Forget` (untouched → *Not listed*, not *Gone*), `news.rs` stays sorted with mixed kind 1 + 2, unique text names per tile, exhaustive `is_untouched` compiles & fails if a system is omitted |
| **L1. `eng-world` grid, bubbles, hysteresis, large-box & dual budgets** | Spare | New `crates/eng-world/src/{lib.rs, grid.rs, bubble.rs, budget.rs}`, root `Cargo.toml`, `Cargo.lock` | ~260 | Refuses coords outside `[-1024, 1023]`; 1 anchor heats 7–9 tiles & holds ≤ 16 with hysteresis; large box (> 256 m) activates by AABB; out runs before in at ≥ 90% world cap; bodies/parts/triangles all counted; border oscillation 100× has zero thrashing |
| **L2. `TileSource`, RON tiles, `World` supports & per-tile caps** | Spare | `crates/eng-world/src/{tile.rs, record.rs}` | ~230 | Trait `TileSource` + RON loader; refuses duplicate `item_id`/text name, non-static or non-`World` `support: true`, or tile exceeding body/part/tri caps; merge skips listed & *Gone* |
| **L3. Connected groups & atomic transitions** | Pen | `crates/eng-world/src/group.rs`, `crates/eng-sim/src/world/group.rs` | ~220 | 8-crate stack (10 kg, 1 m cubes) at tile edge cools as 1 atomic group (wrong build taking 4 drops top 4 by > 2 m); rope-joined & held items stay together; group stays *Hot* while any member's tile is *Hot* |
| **L4. Always-solid height-map ground (v1, ≤ 4 km)** | Pen | `crates/eng-sim/src/world/ground.rs`, `sim/load.rs` | ~200 | Loads 1 height map per tile up to 16 × 16 (refuses mesh ground); ball/crate/person crosses tile seams at 0–20 m/s with < 1 mm height step |
| **L5. Wire come-and-go, cold-edge, balls, no-teleport & retry** | Pen | `crates/eng-sim/src/world/mod.rs`, `sim.rs`, `sim/coming.rs`, `lib.rs` | ~280 | `KeepNear` drives buildings/props/people; crate resting 10 s (drifts 0.1 mm) still counts untouched & is forgotten; crate pushed 2 cm is put away & restored; group reaching map edge is put away; ball leaving edge is removed & reported; teleport to missing floor refused; blocked `bring_back` retries every 30 steps and succeeds once cleared |
| **L6. Saving & `Runner::resume` with `TileSource`** | Pen | `crates/eng-sim/src/sim/save.rs`, `world/save.rs` | ~220 | Untouched *Solid* land items saved as names only; tile-file edit breaks hash check; mid-transition save + `Runner::resume(path, save, tiles)` matches uninterrupted run bit-for-bit |
| **L7. Other-plan *Away* rules** | Pen | `crates/eng-sim/src/world/away.rs` + hooks in `people`/`explosions`/`fire`/`ropes`/`loose` | ~200 | One test per system: navmesh/routes/fire/ropes/loose water pause cleanly while *Away*; fuse timer advances while *Away* per `EXPLOSIONS` rule 6 |
| **L8. `eng-bevy` far-origin verification** | Spare | `crates/eng-bevy/tests/origin_far.rs` | ~90 | Renders identical scene at `(0, 0, 0)` and `(50_000, 0, 0)` using existing `scene.rs:114` `Origin`; pixel diff matches within tolerance (zero jitter) |
| **L9. Scale & determinism proof** | Spare | `scenarios/` 4 km test world + proof test | ~220 | **Second agent writes expected numbers first.** Separate **"standing still"** and **"crossing a line"** runs (10,000+ objects, 2 players from opposite corners, 10× round-trip flat memory, broken wall stays gone, moved cart not duplicated). Step timings reported in PR, never asserted in tests |

## Limits and costs
- **Cold tile:** 0 Jolt bodies, 0 ms sim CPU, 0 bytes in register.
- **Hot bubble:** 7–9 tiles (≤ 16 with hysteresis), capped below Jolt's 10,240-body ceiling by per-world body/part/triangle limits.
- **Save size:** untouched *Solid* items = name only; untouched *Cold* items = 0 bytes; scales with *changed* items only.

## What waits
- Streaming/unloading ground height maps beyond 4 km.
- Advancing *Away* ships/convoys/battles as coarse numbers.
- Split-screen cameras tens of kilometres apart (Bevy entities have one `Transform`, so that needs a separate render-side camera-relative path later).

## When to stop
- Two tries fail bit-exact replay across a tile line or mid-transition save: park with the diff.
- Any stack splits on unload, or a moved cart duplicates/vanishes: stop.

## Questions for `@saaf1`
1. **Default grid & bubble:** 256 m tiles, `near = 256 m`, `far = 384 m`, always-solid ground up to 4 km? (Default: yes.)
2. **Per-world active ceiling:** cap at 8,192 bodies / 32,000 parts / 250,000 triangles to leave headroom under Jolt's 10,240 limit? (Default: yes.)
