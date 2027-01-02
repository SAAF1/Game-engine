# TASK: Builder 2, models made of pieces, and what lies on them

- **Status:** OPEN
- **Owner:** one builder thread
- **Reviewer:** a fresh agent for each part. Pictures are judged by an agent that didn't build them
- **Files that are yours:** `tools/cooker`, model files, the loader and picture of models, `crates/eng-bevy/src/surface`
- **Ask the lead before touching:** `crates/eng-sim`, `crates/eng-physics`
- **Depends on:** nothing for the first two rows

## Goal
A wall, a cart, a shed and a boat are made of single pieces that know what holds them, out of text and not by hand. Then a coat of paint or rust lies on any of them. The plans: [Models](../../docs/specs/MODELS.md), [Coats](../../docs/specs/COATS.md), [From a finished model](../../docs/specs/FROM-A-MODEL.md).

## In this order
- [x] **0. The seam, on the first day of work:** the types of a piece and of a fastening, and one small example file, agreed with builder 1. Merged alone, because Breaking b builds against it. *Built 2026-12-31: [`PieceList`](../../crates/eng-assets/README.md#pieces-and-what-holds-them). Builder 1 hasn't looked at it yet; what Breaking b misses is added there. Left for Models 1: the cooker writes the list, and the manifest names it*
- [x] **Models 1 to 3:** a wall, fastenings and checks, the picture
  - [x] **1. The list, and a wall:** [a `.build.json`](../../tools/cooker/README.md#models-made-of-pieces) gives the list, and [the wall](../../tools/cooker/wall.build.json) has 199 stones, a corner, a door and two windows. *Sticks that bend come with step 7. Walls that close in a ring are refused until something needs one*
  - [x] **2. Fastenings and checks:** [what holds them](../../tools/cooker/README.md#what-holds-them) is found, `held` overrules it, and [eight faults](../../tools/cooker/README.md#what-is-refused) are refused, with a small broken model for each in `tools/cooker/test/broken`. The wall has 526 fastenings. *Pull request #195. For step 7: too weak*
  - [x] **3. The picture:** [melted together by surface and region](../../tools/cooker/README.md#how-it-is-drawn), each corner knows its piece, `trim`, detail levels by one rule (two dots), the last three checks, [holes in the engine](../../crates/eng-bevy/README.md#pieces-that-are-gone) and the picture sheet. *Branch `build/models-3`, with the four findings from the review of #195. Put off: the shade of each piece from a table (with Coats), and joined strips for far levels (step 8, or the first model that needs them)*
- [ ] **Models 4 to 6**
  - [x] **4. A cart and a gate:** [`moves`](../../tools/cooker/README.md#what-moves) makes a piece an object of its own on real hinges. Wheels roll, the gate swings 100 degrees, and a board that comes off takes none of them along (`sandboxes/land/tests/moving.rs`). *Branch `build/models-4`, on step 3*
  - [ ] **5. A shed** (only text, no new cooker code). *Begun on `build/models-5`: it stands, and falls where it lost its hold. Left: the picture of what fell, which waits for builder 1's list of parts in the frame*
  - [x] **6. A post held by ropes, and the mast on land.** [Ropes](../../tools/cooker/README.md#ropes), and things that are loose by themselves. The post and the mast stand when shoved and fall without their ropes. *Pull request #203, which stands on #201 (steps 4 and the text of 5). For Breaking: a rope with both ends on one object*
- [ ] **Coats 1 and 2,** on the wall, on planks and on a steel plate
  - [ ] **Coats 1, craft and age.** *Branch `build/coats-1`, on step 6. Left for the pictures to gain most: rust from dark brown to orange with darker rims and stains below it, and oak stains that follow the grain. The same scratches come back on iron plates*
  - [ ] **Coats 2.** *Begun on `build/coats-2`, on that: [five of them as text](../../assets/coats/README.md), cooked into the material and drawn by the surface shader. They can be told apart in the pictures. Left: a battle measured on a real graphics card*
- [ ] **The rough cut:** *on `build/rough-cut`, on coats 2: [lumps cut into chunks](../../tools/cooker/README.md#lumps), their own hold, [a rock](../../tools/cooker/rock.build.json) that shows no cuts while it is whole. Left: its new picture, and the rock breaking in the engine, which needs the fallen pieces of step 5*
- [x] **What touches a floating hull moves her water too,** which the boat of Models 7 needs: [how](../../crates/eng-sim/README.md). *Branch `build/load-on-hulls`, on `main`. Left: things that float without a hull still rock themselves ([`LATER.md`](../../docs/LATER.md))*
- [ ] **Models 7:** *on `build/models-7`, on the rough cut: a rowing boat as text, [`floats`](../../tools/cooker/README.md) works out how deep she lies, and no sea is drawn inside. Left: her tests in the engine, which failed on a hull column without area (mended, not run again yet), her picture on the sea, the check "too weak" with the sum from Breaking e*
- [ ] **From a finished model:** *on `build/from-a-model`, on models 7. The open boat is melted into a skin and [read back](../../tools/cooker/README.md#read-from-a-finished-model): all of it within 2 cm, worst 0.8 cm. Begun: the house, as [boards on a flat side](../../tools/cooker/README.md#boards-on-a-flat-side), read from the melted shed. Left: its tests and its picture*
- [ ] **Coats 3,** after Breaking part g: thick plaster [from a photo](../../docs/specs/COATS.md#how-a-thick-coat-is-drawn), not cut as real shape
- [ ] Spare time: the mould on another thing, then the big test

## Known facts
- **These are test pieces.** The wall, cart, shed and boat prove that one way of building works for very different things. Plain is right. If a piece takes longer than the part it proves, take a simpler piece.
- `tools/cooker/make-detailed-ship.mjs` lays each plank by itself and then melts them together. Keeping them apart is the way in.
- The trial that made ships, houses, a crane and a plane from one program: [report](../../docs/research/making-things/trial/REPORT.md). It is a throwaway: read it, don't build on it.
- Thirteen shared surfaces are in `assets/surfaces/`. `uv2.x` is a random number for each piece, `uv2.y` how dirty or worn.
- **Before you compute a look, look for a free photo scan and the usual trick.** Plaster went wrong there.
- A new asset needs its source and rights in [CREDITS.md](../../assets/CREDITS.md) first.
- Avoid `break` in new shader loops that read textures: the software renderer here draws them wrong. `from` is a reserved word in WGSL.
- Cooked twice must give the same bytes.

## For all three builders
- Read first: [how we build](../../docs/specs/HOW-WE-BUILD.md), [the order and the rules for a round alone](../../docs/specs/NEXT-ROUND.md), then only the plan of the row you are on, to the end, and the README of each crate you touch.
- **Read two short lists in LATER.md:** [what must stay possible](../../docs/LATER.md#rules-that-keep-likely-later-games-possible) and [what nothing new may rely on](../../docs/LATER.md#known-weak-spots-build-nothing-new-on-these). `cargo xtask check` prints which of them your files touch.
- Branches from `main`, named `build/models-<part>`. One pull request a part. At most two open, the second standing on the first.
- **Test here before you push, and push once.** Every push throws away a round that is running. All fixes after a review go in one push. The first check says what your change will run; `Check everything` on its own line in the pull request's text runs it all.
- Tell the lead in one message when a pull request is ready, with its number, what it does, its measured cost, and its clip or picture. The lead sends a reviewer and merges. Go on at once with the next part.
- **The expected answers come first,** from an agent that isn't you. You may not change them. If you think one is wrong, say why and let the lead decide.
- Two honest tries, then park it with a clip and what went wrong, and take the next row.
- What we make to test with is a plain test piece: quick, small, never dressed up. No stock of assets.
- Never loosen a test, a limit or a check, and never change one of these to pass. What needs `@saaf1`'s yes goes to the lead as one plain question, and you go on with something else.
- Helpers work and clean up only in folders of their own.
- Below, tick each part with its pull request number, and push at least every hour. If your thread is lost, the next one starts from this file.
