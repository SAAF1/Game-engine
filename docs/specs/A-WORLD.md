# A world: many things far apart, worked out only near you

- **Status:** Drafted by `@gemini`, mended after two hard reviews (2027-01-01). **Approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). Nothing is built.
- **Rests on (`main`):** names and the register (`eng-sim/src/register.rs`), [come and go](./COME-AND-GO.md) (`sim/coming.rs`, `news.rs`), saving (`sim/save.rs`), and the drawn `Origin` (`eng-bevy/src/scene.rs`).
- **Labels:** (m) measured, (g) guess.

## The idea
The ground is **always solid**: one height map per tile, never a mesh of triangles, up to about 4 km across. **Only things and people come and go**, around anchors. So nobody can fall through a world that isn't there yet.

An anchor is an order, never the camera. Two players far apart keep both their places. Camera and frame rate change no bit.

## Rules
1. **Tiles of 256 m** (g; a power of two, set by the scenario). A tile number outside -1024 to 1023 is refused, never squeezed in.
2. **Land names.** Each thing in a tile file has its own number there, which gives `Name::land(tile, item)`. Never its place in a list. The registered text is `tx,tz/name`, so the same word may be used in two tiles.
3. **Ground:** one height map per tile (257 × 257: 3.5 ms to add; as triangles 87 ms, m). It counts as one body and no triangles. All of it is built at the start. Neighbours must give identical edge heights or are refused.
4. **Anchors:** `Event::KeepNear { at, id, around: place or Whom, near, far }`, and one to end it. Defaults 256 and 384 m (g). Anchors are saved. A tile gets hot when its box is at most `near` from any anchor, and cold when it is more than `far` from all. A thing bigger than a tile goes by its own box. All hot tiles at the start come in before step 0, without a cap. Every model and pieces file named in a tile is announced at the start.
5. **What holds others up** (`support: true`) is a static body on the `World` layer, or the tile is refused. It comes before the things in its tile and goes after them, and never while a solid group touches it.
6. **Groups move as one.** A group is all that is joined, held, aboard or **touching**. It goes, comes and is forgotten in one step, even over the cap, and stays while any member's tile is hot. Static bodies never join a group and never pass it on.
   - Contacts can't tell: sleeping bodies report none. New in `eng-physics`: `touching(body) -> Vec<BodyId>`, sorted, from `Contacts::touching`, which keeps sleeping pairs and is saved. Pairs in `renewed` count as touching. People join through `CharacterState::ground`, the rest through joints and holders.
   - If one member finds no room, those already added are taken out again and the whole group waits.
7. **Untouched things are forgotten.** Untouched: moved less than 1 cm, turned less than 1 degree, asleep, and no scar, lost piece, changed joint, order, holder, held thing, coat, heat or water. Each system answers for itself, taken apart in one place like `Runner::save`, so a new one doesn't compile until it answers. A forgotten thing is *not listed*: 0 bytes. An order about it is answered `NotNow`, never `Gone`. Changed or born things are *put away*. Destroyed ones stay *gone*.
8. **Two budgets,** in and out, each 32 bodies, 128 parts or 8,000 triangles a step (g). In comes nearest anchor first, then by `(tx, tz, item)`. When the world is within 10% of a limit, out goes before in.
9. **Limits:** a tile 512 bodies, 2,000 parts, 16,000 triangles; the solid world 8,192 bodies, 32,000 parts, 250,000 triangles (g; our setting for bodies is 10,240). The ground doesn't count.
10. **Edges.** A group that reaches a place without ground is put away. A ball that enters a cold tile is removed and reported in `Frame::lost`: who shoots far sets an anchor there. An order to move somewhere without ground is refused. A group without room tries again every 30 steps, in fixed order.
11. **Saving.** Solid things keep their register row, list rows and physics body in the save. Only their `Object` is left out and read from the tile file, unless it changed. Every tile file is hashed. `Runner::resume` is given the same `TileSource`.
12. **Away means paused.** One exception: **a lit fuse is an anchor** where it or its holder is, near 64 m and far 128 m (g), until it bursts. [Explosions](./EXPLOSIONS.md) rule 6 stays as it is, for charges put in a hand or chest by order.

## Who depends on whom
`eng-world` is a new crate that knows **only numbers**: grid, bubble, budget. Tiles, their source, the record and the groups live in `crates/eng-sim/src/world/`, because they hold `Object`. `eng-sim` uses `eng-world`, never the other way round.

## Steps: 14 pull requests
"Pen" is the pen for that crate. Files without a folder are in `crates/eng-sim/src/`.

| Step | Pen | Files | Done when |
|---|---|---|---|
| **L0a. Land names** | eng-sim | `register.rs`, `news.rs`, `sim/coming.rs`, `lib.rs` (`mod world;`), `eng-bevy/src/scene.rs`, `eng-audio/src/hearing.rs` | New `Name::is_made()` (kind 0). Today `is_born()` stands for "not from the scenario" in all these files; each is mended. A land thing comes and goes and leaves no row in `News::gone` (kind 0 only), none in the picture, none in the sound. Out-of-range tiles refused. Joints in tiles get land names too |
| **L0b. Untouched, forget** | eng-sim | `sim.rs`, `sim/coming.rs`, `sim/joints.rs`, `sim/breaking.rs`, `sim/save.rs`, `loose.rs` | Rule 7, one test for each reason. `Forget` tells `Change::Went`. A crate at rest for 10 s is untouched, one pushed 2 cm isn't |
| **L1. Grid, bubbles, budgets** | none | New `crates/eng-world/`, root `Cargo.toml` and `Cargo.lock` | One anchor in the middle of a tile, (128, 128), heats 9 tiles; at (10, 128) 7; exactly on a corner, (0, 0), 12 (w). It never holds more than 16. A border crossed 100 times to and fro with 50 m swings changes nothing after the first. Out before in at 90%. A box over 256 m goes by its edges |
| **L2. Tiles** | none, after L0a | `world/tile.rs`, `world/record.rs` | RON tiles through the trait `TileSource`. Refused: double numbers or names, a support that isn't static, a tile over its limits. What is listed or gone isn't added again |
| **L3a. Who touches whom** | eng-physics | `contacts.rs`, `world.rs`, `lib.rs` | `touching` gives the whole stack of 8 awake, asleep, and after save and load |
| **L3b. Groups** | eng-sim | `world/group.rs`, `sim/coming.rs` | **Cap 4 in this test:** a stack of 8 crates goes and comes whole. A 6 m, 20 kg plank on two 1 m crates, 2.5 m either side of a tile line, one side cooled: nothing moves over 1 cm. Roped and held things stay together. One member without room: none comes |
| **L4. Ground** | eng-sim | `world/ground.rs`, `load.rs` | 16 × 16 tiles. Steps at seams under 1 mm with at most 50 m between lowest and highest (Jolt rounds to 1/65,000 of that). On flat ground a ball crosses ten seams at 20 m/s and never leaves the ground by over 1 cm (g) |
| **L5a. Anchors** | eng-sim | `world/mod.rs`, `sim.rs`, `lib.rs`, `load.rs` | Rule 4. Same bits with the anchors given in another order |
| **L5b. Coming and going** | eng-sim | `world/mod.rs`, `sim/coming.rs` | Things and people follow the anchors. An untouched crate is forgotten and comes back; a pushed one comes back where it was pushed |
| **L5c. Edges, balls, no room** | eng-sim | `world/mod.rs`, `sim.rs` | Rule 10, one test for each sentence |
| **L6. Saving** | eng-sim | `sim/save.rs`, `world/save.rs` | Saved in the middle of coming and going, it runs on bit for bit. A changed tile file is refused |
| **L7. Other plans** | eng-sim | `world/away.rs` | Covers what is in `main` then. Fuses wait for Explosions X4, fire for Fire A4, ropes for Wind A6, routes for Living bodies W4. **Whichever comes later adds its own line and test** |
| **L8. Far-off picture** | none | two scenarios without sea | The same scene at 0 and at 50 km, with `cargo xtask shot`: pictures the same within tolerance |
| **L9. Proof** | none, last | `scenarios/`, a test | Another agent writes the numbers first. 4 km, over 10,000 things made by code, ground 65 × 65 per tile, two players from opposite corners, ten trips: memory flat, a broken wall stays broken, no cart doubled or lost. Standing still and crossing a line are timed apart and reported, never asserted |

**L0a and L0b come first of the eight new plans,** the rest last ([order](./NEXT-ROUND.md)). **May start early:** L1, L8 and the written numbers for L9; L2 after L0a.

## Four games
Siege: two camps in one valley, and broken walls stay broken. Modern town: dense blocks around two players. Hero on foot: 4 km on foot without a loading pause. Flying game: fast crossing, balanced by the two budgets.

## Not now
Ground that comes and goes; worlds over 4 km; what is away moving on as rough numbers; two cameras tens of kilometres apart; trees and towns.

## When to stop
Two tries without the same bits across a tile line or a save: park with the difference. A stack that splits, or a cart doubled or lost: stop.
