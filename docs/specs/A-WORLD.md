# A world: many things far apart, worked out only near you

- **Status:** Second draft by `@gemini` on 2027-01-01 after Claude's pre-review check (steps renamed `L1`–`L5`, floor-ordering & far-person rules settled, off-screen motion removed to stay faithful to `COME-AND-GO.md`). Ready for Claude's hard review. Nothing is built.
- **Rests on:** [`COME-AND-GO.md`](./COME-AND-GO.md) (permanent 64-bit `Name`s with 22-bit tile / 40-bit item IDs, four states, `add` / `put_away` / `bring_back` / `forget`, and the lasting record) and [`LIVING-BODIES.md`](./LIVING-BODIES.md) (for people inside active tiles).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (zero Bevy in `crates/eng-world`) and Rule 3 (no game words).
- **Not in this plan:** New terrain renderers, clipmaps, trees, towns, weather visuals, or simulating motion of *Away* things while unloaded (see *What waits*).

## The idea
A world may hold 100,000 things spread across kilometres, while physics only solves the few hundred near active people or anchors. Everything outside the active radius is either **forgotten** back to its tile source (if untouched — zero save bloat) or **put away** in the `COME-AND-GO` register (if moved, damaged, or born during play — keeping its exact place, motion, holder, and scars, with no physics body).

**Never driven by the camera.** Only the simulation decides what is solid, from a deterministic set of active anchors (players or explicit recorded `KeepNear` orders). Two players on opposite sides of the world activate the union of their bubbles in fixed tile/name order. Who looked, which way a camera faces, or how fast a GPU draws never changes a single bit.

## Rules
1. **Fixed world tile grid.** The world is divided into uniform square tiles of fixed side $L$ (default 256 m; power of two). Each tile has a permanent integer coordinate `(tx, tz)` packed into `COME-AND-GO`'s 22-bit tile field (`i16` clamped to `[-1024, 1023]` per axis → ±262 km at 256 m/tile).
2. **Permanent tile-item names.** Every object in a tile source carries an explicit 40-bit `item_id` written in the source — never its list index and never load order. Loading a tile from two different directions produces identical `Name`s.
3. **Simulation anchors & hysteresis.** Each active anchor has `(position, near_radius, far_radius)` with `far_radius > near_radius` (e.g., `near = 256 m`, `far = 384 m`) so walking back and forth across a tile edge never thrashes load/unload. A tile becomes **Hot** when its AABB is within `near_radius` of *any* anchor, and cools to **Cold** only when it is beyond `far_radius` of *all* anchors.
4. **Floor-first loading & floor-last unloading (nobody ever falls through missing ground).**
   - Ground tiles, floors, and static buildings are tile things tagged as **supports** (`support: true`, static bodies).
   - **Heating (`Cold → Hot`):** all `support` things in a tile become **Solid** *before* any dynamic objects or people in that tile are added or brought back.
   - **Cooling (`Hot → Cold`):** all dynamic objects and people in a tile are put away or forgotten *before* its `support` floors are forgotten. A tile's `support` floors **cannot** cool while any active anchor or non-put-away dynamic body/person still rests above that tile's footprint (extending support to the 1-tile ring around any anchor guarantees nobody steps onto an unloaded floor at a border).
5. **How far-away people are treated (`LIVING-BODIES` boundary).**
   - Inside **Hot** tiles, people are **Solid** and [`LIVING-BODIES.md`](./LIVING-BODIES.md) owns who is awake, walking, or sleeping.
   - When a person's tile cools to **Cold** (and that person is not an active anchor), the person is **Put away** (`COME-AND-GO` *Away* state: physics body removed, exact place, holder, and mind state kept in register & save). While *Away*, `LIVING-BODIES` does not step their ways or body — zero CPU/physics cost, exact state preserved when an anchor returns.
6. **Untouched vs. modified on unload (no save bloat, no ghosts).** When a tile cools from **Hot** to **Cold**:
   - An **untouched** made thing (still at its tile-source pose, zero velocity, zero damage/marks, holding nothing modified) is **Forgotten** (`COME-AND-GO` state → *Not listed*, zero bytes in save/record).
   - A **modified** made thing (moved, damaged, scarred, opened, or carrying something) or any **born** thing is **Put away** (`COME-AND-GO` state → *Away*, exact state kept in register & save, untouched while away per `COME-AND-GO.md`).
   - A **destroyed/removed** made thing stays in the **lasting record** (*Gone*) so reloading the tile never respawns it.
7. **Re-loading skips listed & gone names (`COME-AND-GO` rule 9).** When a tile heats back to **Hot**:
   - Any `Name` in the lasting record (*Gone*) is skipped.
   - Any `Name` already in the register (*Solid* in another tile because a cart rolled across the border, or *Away* because it was modified) is **not** spawned again from the source; if *Away* and now inside `near_radius`, it is **Brought back** (`bring_back`) after its tile's `support` floors are solid.
   - Only remaining *Not listed* items are added fresh from the tile source.
8. **Deterministic work budget per step (never wall-clock time).** At most `MAX_CHANGES_PER_STEP` (default 64) bodies are added, brought back, put away, or forgotten per step, processed in fixed `(phase [supports_in → dynamics_in → dynamics_out → supports_out], distance_band, tx, tz, item_id)` order. Excess work waits cleanly for the next step and is saved if a save happens mid-transition.
9. **Precision far from origin & per-camera rendering (`LATER.md` Weak Spot #1).** Simulation positions stay in `f64`. Rendering (`eng-bevy`) subtracts **each camera's own** tile origin on the render side only (never `.single()` on one main camera) — simulation coordinates never shift.
10. **Pluggable `TileSource` (`LATER.md` Rule 6).** Cold tiles load through a small trait `TileSource` (default implementation reads validated RON files from disk), keeping the door open for procedural or on-observation tile sources without rewriting `eng-world`.
11. **Everything saves and replays bit-identically (`ADR-010`).** Active anchors, tile states, pending load/unload queue, *Away* entities, and the lasting record are all part of `Sim::save` / `Sim::resume`.

## Four other games
- **Siege:** A marching army and supply train across a 4 km valley; broken gates and fallen walls stay broken when you return.
- **Modern town:** A city of 50,000 props where only the blocks around active players run Jolt physics.
- **Hero on foot:** Walking 5 km from village to castle and back with zero loading screens and tiny save files.
- **Flying game:** Crossing 20 km at 80 m/s with work-counted tile streaming ahead of the flyer's anchor.

## Steps (about 5 pull requests; L1–L2 are pure new crate with zero shared-file conflict)

| Step | Files | Size | Done when |
|---|---|---|---|
| **L1. Tile grid, anchor bubbles, support ring & work queue** *(spare work)* | New `crates/eng-world` (`lib.rs`, `grid.rs`, `bubble.rs`), root `Cargo.toml` (incl. `default-members`), `Cargo.lock` | ~250 lines | Multi-anchor union + hysteresis (`near < far`) verified; crossing a border 100 times triggers zero thrashing; two anchors approaching from opposite ends produce identical ordered load/unload queues regardless of anchor list order; support-first / support-last phase ordering verified; `100 × 100` tile grid queries in < 0.05 ms |
| **L2. `TileSource` trait, tile RON format & lasting-record filter** *(spare work)* | `crates/eng-world/src/tile.rs`, `record.rs` | ~220 lines | Defines `TileSource` trait + RON file loader with explicit 40-bit `item_id`s and `support: bool` flag; refuses duplicate IDs or out-of-bounds positions by name; deterministic merge against `(listed, gone)` sets skips moved and destroyed items cleanly |
| **L3. Wire into `eng-sim` via `COME-AND-GO`** *(needs the pen)* | New `crates/eng-sim/src/world.rs`; `sim.rs`, `lib.rs`, `sim/save.rs`, `sim/coming.rs` | ~300 lines | `KeepNear` anchor order + automatic `add` / `bring_back` / `put_away` / `forget` at tile transitions (capped at `MAX_CHANGES_PER_STEP`); supports load before dynamics and unload after; far people are put away cleanly without falling or ticking `LIVING-BODIES`; untouched items leave zero bytes in `Sim::save` after unload; moved/damaged items restore at exact pose; replay & mid-transition save match bit-for-bit; old single-scene scenarios end identically |
| **L4. Render-side per-camera sector origin & `eng-bevy` hook** | `crates/eng-bevy/src/scene.rs`, `view.rs` | ~160 lines | `eng-bevy` spawns/despawns visuals strictly from `COME-AND-GO` `Frame::since` events and subtracts each camera's own tile origin in `f64` before casting to `f32` (no `.single()`) — zero visual jitter at 50 km from `(0, 0, 0)` |
| **L5. Scale & determinism proof** | `scenarios/` test world | ~160 lines | 10 × 10 tile world (10,000+ objects + people + floor tiles over 2.5 × 2.5 km): (1) two players from opposite corners end with identical fingerprints regardless of camera; (2) walk away & return 10× leaves memory flat, untouched forgotten, moved cart in exact new tile (not duplicated), broken object stays gone, nobody ever falls through a tile border; (3) save mid-walk + resume = bit-exact end; (4) sim step stays < 2 ms |

## Limits and costs
- **Cold tile (unloaded):** 0 Jolt bodies, 0 ms CPU, 0 bytes in register (only its `TileSource` index entry).
- **Hot bubble:** bounded by `near_radius` (typically 4–9 tiles = ~200–1,000 solid bodies).
- **Transition cap:** ≤ 64 body adds/removals per step → no frame hitch when crossing tile lines.
- **Save size:** proportional to *changed* objects only, never total world size.

## What waits
- **Off-screen motion & far battles as numbers:** `COME-AND-GO` defines *Away* as static stored state. Advancing *Away* ships, convoys, or battles as coarse numbers belongs in its own separate plan after L1–L5 prove storage, loading, and determinism.
- Streaming terrain heightmaps / clipmaps, background async disk I/O threads, and LOD/impostors for far tiles.

## When to stop
- Two honest tries fail bit-exact replay across a tile transition or mid-transition save: park with the diff.
- If a cart crossing a tile edge ever duplicates or vanishes, or a person falls through a tile border: stop, that breaks `COME-AND-GO` rule 9 or rule 4 above.

## Questions for `@saaf1`
1. **Default tile size & active bubble:** 256 m tiles, `near = 256 m`, `far = 384 m` (default: yes; scenarios may override).
2. **May L1 and L2 (`crates/eng-world`) start as spare work** once Claude signs off? (Default: yes.)
