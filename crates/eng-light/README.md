# eng-light
Light that isn't straight from the sun or a lamp, inside things that shut it out: houses, holds, caves. It knows nothing of Bevy, and works on the processor, never on the graphics card. [LIGHT-PLAN](../../docs/specs/LIGHT-PLAN.md) says why it is built this way.

`light(&Asked { .. })` takes triangles with colors, a box around them, the sky, the sun and lamps, and gives back `Lit`:

| Step | File | Does |
|---|---|---|
| 1 | `rooms.rs` | Boxes of 20 cm. Air far from walls is the heart of a room; two hearts stay apart if the neck between them is narrow |
| 2 | `lit.rs` | Every room gets points of its own on one lattice, at places inside it. No spot reads a point of another room, so nothing shines through a wall, however thin |
| 3 | `lit.rs` | Rays from each point find sky, or a surface |
| 4 | `patches.rs` | Where they end is put together in patches as wide as half the way between two points, and in pieces of sky. Each glows with sunlight, with lamplight and with its own room's light. A few rounds of that are the bounces |

`Lit::at` reads the light at a spot, the same way the shader in `eng-bevy` does. `exact` is the slow answer to compare with.

For things that change, keep a `Solver`: it remembers the rays, and after a door, a wall or a lamp only what the change reaches is done again. Tell it with a box around what moved, and keep the triangles in the same order. The house as a whole may turn and travel: work in its own space, and turn the sky the other way.

Sails, awnings and curtains are sheets: a triangle whose `through` isn't black. They part no rooms, and give light on both sides.

While nothing but the sky turns, as on a ship that rolls, every ray still ends where it did, and only the patches are asked again: some ten thousand instead of millions of rays. Then `Lit::packed_light` is all that the graphics card needs: about a twentieth of the whole.

Others that have to stop at walls ask here too, instead of finding out for themselves: `Lit::room_of` tells the room of a place, and `Lit::out` which share of what each point sees is outdoors. Smoke, fog and the flashes of guns do so.

`Solver::cracks` checks a model: it looks around from everywhere indoors and names the gaps narrower than 8 cm that lead out. `eng-shot` does that with everything that has rooms, and warns. Direct sun never gets in through such a gap: it is so bright that a strip of it would colour the whole room.

**Before you change how light is kept inside walls:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.
