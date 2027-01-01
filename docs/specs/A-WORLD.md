# A world: many things far apart, worked out only near you

- **Status:** First draft by `@gemini` on 2027-01-01 for Claude's review. Nothing is built.
- **Rests on:** [`COME-AND-GO.md`](./COME-AND-GO.md) (permanent 64-bit `Name`s with 22-bit tile / 40-bit item IDs, four states, `add` / `put_away` / `bring_back` / `forget`, and the lasting record).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (zero Bevy in `crates/eng-world`) and Rule 3 (no game words).
- **Not in this plan:** New terrain renderers, clipmaps, trees, towns, weather visuals, or new kinds of places. Only the simulation machinery that keeps a huge world fast, stored, brought back, and identical regardless of who looked.

## The idea
A world may hold 100,000 things spread across kilometres, while physics only solves the few hundred near active people or anchors. Everything outside the active radius is either **forgotten** back to its tile file (if untouched — zero save bloat) or **put away** in the `COME-AND-GO` register (if moved, damaged, or born during play — keeping its exact place, motion, holder, and scars, with no physics body).

**Never driven by the camera.** Only the simulation decides what is solid, from a deterministic set of active anchors (players or explicit recorded `KeepNear` orders). Two players on opposite sides of the world activate the union of their bubbles in fixed tile/name order. Who looked, which way a camera faces, or how fast a GPU draws never changes a single bit.

## Rules
1. **Fixed world tile grid.** The world is divided into uniform square tiles of fixed side $L$ (default 256 m; power of two). Each tile has a permanent integer coordinate `(tx, tz)` packed into `COME-AND-GO`'s 22-bit tile field (`i16` clamped to `[-1024, 1023]` per axis → ±262 km at 256 m/tile).
2. **Permanent tile-item names.** Every object in a tile RON file carries an explicit `item_id: u64` (40-bit) written in the file — never its list index and never load order. Loading a tile from two different directions produces identical `Name`s.
3. **Simulation anchors & hysteresis.** Each active anchor has `(position, near_radius, far_radius)` with `far_radius > near_radius` (e.g., `near = 256 m`, `far = 384 m`) so walking back and forth across a tile edge never thrashes load/unload. A tile becomes **Hot** when its AABB is within `near_radius` of *any* anchor, and cools to **Cold** only when it is beyond `far_radius` of *all* anchors.
4. **Untouched vs. modified on unload (no save bloat, no ghosts).** When a tile cools from **Hot** to **Cold**:
   - An **untouched** made thing (still at its tile-file pose, zero velocity, zero damage/marks, holding nothing modified) is **Forgotten** (`COME-AND-GO` state → *Not listed*, zero bytes in save/record).
   - A **modified** made thing (moved, damaged, scarred, opened, or carrying something) or any **born** thing is **Put away** (`COME-AND-GO` state → *Away*: physics body removed, exact state kept in register & save).
   - A **destroyed/removed** made thing stays in the **lasting record** (*Gone*) so reloading the tile never respawns it.
5. **Re-loading skips listed & gone names (`COME-AND-GO` rule 9).** When a tile heats back to **Hot**:
   - Any `Name` in the lasting record (*Gone*) is skipped.
   - Any `Name` already in the register (*Solid* in another tile because a cart rolled across the border, or *Away* because it was modified) is **not** spawned again from the file; if *Away* and now inside `near_radius`, it is **Brought back** (`bring_back`) from its saved register state.
   - Only remaining *Not listed* items are added fresh from the tile file.
6. **Deterministic work budget per step (never wall-clock time).** At most `MAX_CHANGES_PER_STEP` (default 64) bodies are added, brought back, put away, or forgotten per step, processed in fixed `(distance_band, tx, tz, item_id)` order. Excess work waits cleanly for the next step and is saved if a save happens mid-transition.
7. **Precision far from origin & per-camera rendering (`LATER.md` Weak Spot #1).** Simulation positions stay in `f64`. Rendering (`eng-bevy`) subtracts **each camera's own** tile origin on the render side only (never `.single()` on one main camera) — simulation coordinates never shift.
8. **Pluggable `TileSource` (`LATER.md` Rule 6).** Cold tiles load through a small trait `TileSource` (default implementation reads validated RON files from disk). This keeps the door open for procedural generators, on-observation generation, or off-screen number-only simulation in Cold tiles without rewriting `eng-world`.
9. **Everything saves and replays bit-identically (`ADR-010`).** Active anchors, tile states, pending load/unload queue, *Away* entities, and the lasting record are all part of `Sim::save` / `Sim::resume`.

## Four other games
- **Siege:** A marching army and supply train across a 4 km valley; broken gates and fallen walls stay broken when you return.
- **Modern town:** A city of 50,000 props where only the blocks around active players run Jolt physics.
- **Hero on foot:** Walking 5 km from village to castle and back with zero loading screens and tiny save files.
- **Flying game:** Crossing 20 km at 80 m/s with work-counted tile streaming ahead of the flyer's anchor.

## Steps (about 6 jobs; W1–W2 are pure new crate with zero shared-file conflict)

| Step | Files | Size | Done when |
|---|---|---|---|
| **W1. Tile grid, anchor bubbles & work queue** *(spare work)* | New `crates/eng-world` (`lib.rs`, `grid.rs`, `bubble.rs`), root `Cargo.toml` | ~240 lines | Multi-anchor union + hysteresis (`near < far`) verified; crossing a border 100 times triggers zero thrashing; two anchors approaching from opposite ends produce identical ordered load/unload queues regardless of anchor list order; `100 × 100` tile grid queries in < 0.05 ms |
| **W2. `TileSource` trait, tile RON format & lasting-record filter** *(spare work)* | `crates/eng-world/src/tile.rs`, `record.rs` | ~220 lines | Defines `TileSource` trait + RON file loader with explicit 40-bit `item_id`s; refuses duplicate IDs or out-of-bounds positions by name; deterministic merge against `(listed, gone)` sets skips moved and destroyed items cleanly |
| **W3. Wire into `eng-sim` via `COME-AND-GO`** *(needs the pen)* | New `crates/eng-sim/src/world.rs`; `sim.rs`, `lib.rs`, `save.rs` | ~300 lines | `KeepNear` anchor order + automatic `add` / `bring_back` / `put_away` / `forget` at tile transitions (capped at `MAX_CHANGES_PER_STEP`); untouched items leave zero bytes in `Sim::save` after unload; moved/damaged items restore at exact pose; replay & mid-transition save match bit-for-bit; old single-scene scenarios end identically |
| **W4. Safe wake & coarse motion for moving *Away* things** | `crates/eng-sim/src/world.rs` | ~200 lines | An *Away* body with velocity/course advances deterministically along its path while far away (no Jolt body) and wakes back to *Solid* when an anchor approaches; if its wake spot is now occupied, it waits or resolves via `COME-AND-GO`'s no-room rule without exploding Jolt |
| **W5. Render-side per-camera sector origin & `eng-bevy` hook** | `crates/eng-bevy/src/scene.rs`, `view.rs` | ~160 lines | `eng-bevy` spawns/despawns visuals strictly from `COME-AND-GO` `Frame::since` events and subtracts each camera's own tile origin in `f64` before casting to `f32` (no `.single()`) — zero visual jitter at 50 km from `(0, 0, 0)` |
| **W6. Scale & determinism proof** | `scenarios/` test world | ~160 lines | 10 × 10 tile world (10,000+ objects over 2.5 × 2.5 km): (1) two players from opposite corners end with identical fingerprints regardless of camera; (2) walk away & return 10× leaves memory flat, untouched forgotten, moved cart in exact new tile (not duplicated), broken object stays gone; (3) save mid-walk + resume = bit-exact end; (4) sim step stays < 2 ms |

## Limits and costs
- **Cold tile (unloaded):** 0 Jolt bodies, 0 ms CPU, 0 bytes in register (only its file index entry).
- **Hot bubble:** bounded by `near_radius` (typically 4–9 tiles = ~200–1,000 solid bodies).
- **Transition cap:** ≤ 64 body adds/removals per step → no frame hitch when crossing tile lines.
- **Save size:** proportional to *changed* objects only, never total world size.

## What waits
Streaming terrain heightmaps / clipmaps, background async disk I/O threads (W1–W3 can load pre-indexed RON/bytes deterministically first), LOD/impostors for far tiles, and off-screen economic/AI simulation for *Away* towns.

## When to stop
- Two honest tries fail bit-exact replay across a tile transition or mid-transition save: park with the diff.
- If a cart crossing a tile edge ever duplicates or vanishes: stop, that breaks `COME-AND-GO` rule 9.

## Questions for `@saaf1`
1. **Default tile size & active bubble:** 256 m tiles, `near = 256 m`, `far = 384 m` (default: yes; scenarios may override).
2. **May W1 and W2 (`crates/eng-world`) start as spare work** once Claude signs off? (Default: yes.)
