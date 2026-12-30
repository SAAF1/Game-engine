# L11f: The ship and the hill against the photos, for fewer triangles

- **Status:** DONE, #115
- **Next:** the ground's collisions as one height map (#76), with the rocks in a body of their own
- **Owner:** Assets lane
- **Owns:** `tools/cooker/`, `assets/surfaces/`, `crates/eng-bevy/src/surface/`
- **Depends on:** nothing open

## Done
- Ladder with two sides, planked edges round the hatch, a framed grating leaning on the coaming.
- Seams and reef bands show on the sunlit side, at the middle level too.
- Ropes are never drawn thinner than 1.4 pixels, so they don't break into dots. The shader finds a rope by the second number of its second texture coordinates: 1 plus the radius.
- The middle level leaves out what is smaller than a hand and takes over at 1.8 pictures high. The finest level is cut into fore, waist, aft and aloft.
- Hill in olive, green and straw with clumps; pale boulders on the grass; a grey beach.
- Surface noise as in #81 (`vec_hash_skip`), with the same picture.

## Open
- From the deck: 731,000 triangles, and at the boathouse 814,000, for ship, coast and sea, budget 650,000. The crew comes on top.
- A thin rope is drawn at full strength, where it should fade with its true width. Where small pictures are joined, only the width added for them fades (`surface/thin.wesl`).
- The gully behind the boathouse: collisions up to 1.9 m off. Keep people off the hills until the height map is in.
- Speed is unmeasured.
