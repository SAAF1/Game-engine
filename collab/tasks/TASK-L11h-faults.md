# L11h: Faults that show, and the triangle budgets

- **Status:** IN REVIEW, on branch `m2/l11h-faults`
- **Next:** the rest of the two geometry audits (below), gear and coils on deck, dark ladder steps, the look of the hill
- **Owner:** Assets lane
- **Owns:** `tools/cooker/`, `assets/surfaces/`, `crates/eng-bevy/src/surface/`
- **Depends on:** nothing open

## Done
- Sails: far weaker stains and streaks. Hull: warmer oak with less difference from plank to plank. Masts lighter.
- A surface can have `variants`: other `look` settings with the same pictures.
- Chain plates: none hangs in front of a gun port any more, and each ends on the planks. A test holds that.
- Thin ropes are lit as one even strip: no stripes.
- Slip, winch, boat, logs and barrel rest on the ground; the mooring rope reaches the boat.
- The shore is cut into four pieces, so that shadow maps leave out what they don't cover.

## Open, from the audits of 2026-12-26
- Ship, on branch `m2/l11i-audit`: the ladder's top step, ropes on deck that end in the air, bowsprit without bitts, mast coats, coplanar rail. After that: lines through masts, cross-trees inside the topmasts, catheads through the open rail, guns level on a cambered deck.
- Shore: the seam where pebbles and turf cross; no collisions for the boathouse doors and the winch's cranks.
- Budgets of 650,000 triangles and 200 draws: over on the deck, at the ship's side and at the boathouse. The wet film's second copy is the largest part and belongs to the Ocean lane.
