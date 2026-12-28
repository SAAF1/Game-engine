# Round 26: the plan that comes out of it

2026-12-28, by the lead. **Not started: waits for `@saaf1`.** From [our ideas](./1-own-ideas.md) and Gemini's [ideas, recipes and trial](https://github.com/SAAF1/Game-engine/blob/gemini/round-26/docs/research/round26/2-gemini.md) ([sheet](https://github.com/SAAF1/Game-engine/blob/gemini/round-26/docs/research/round26/proof-sheet.jpg)). Its trial ran on a processor, not on a graphics card. Its speeds for the Mac are guesses.

## What the sheet shows
- **The cause is enough.** One calculation with three recipes gave a jet that rolls up, a fireball on a stem and dust that runs along the floor. Nobody drew those shapes.
- **Whirls without a box are out.** Wrong in all three cases.
- **The air isn't the hard part.** Half a million coarse cells in a box that grows with the cloud (B) came out close to the finest one, and nearer to its place than Gemini's own favourite in all three cases (0.60, 0.38, 0.02 m off against 1.72, 0.58, 0.24 m). B smooths its curls away. The favourite keeps more of them, even too many.
- **The look is the hard part.** All rows, the finest too, look like clay or wool: one closed skin, no wisps, no thin places. Better air won't cure that. Gemini's cure, a cauliflower pattern that the air carries, isn't in the sheet and so isn't proven.

## Is it the water again under new names?
Asked by `@saaf1`, rightly. The water failed because **the same water existed three times** (body, spray, foam): each had its own rules and its own look, and nothing was handed over cleanly. So the test is: does each thing exist once, is it drawn once, and where does one thing hand over to another? The first version of this plan failed in four places:

| Where | What was wrong | Now |
|---|---|---|
| **Two clouds meet** | Each had its own box, so there would be two airs in one place. Nobody had looked at it, Gemini's trial neither | A box holds only **how far its cloud disturbs the wind**. Air = wind + all disturbances. Tried, see below |
| **A box ends** | Its swirls would stop at once | It may only end when its swirls are weaker than the gusts. That takes longer than hoped, see below |
| **Fine edges from a pattern** | A second look laid over the first: foam once more | Struck. Edges come from the pieces or not at all |
| **"One air for all weather"** | Mostly a common name. Rain, spray, fog and clouds would share the wind with smoke, nothing else | Said as it is, see the end |

Seams that stay, and must be shown on film: the first instant at a muzzle is fed in by a rule, because the gas is too fast. Swirls smaller than a cell have a computed strength but an invented shape. Many thin pieces become fewer.

**Tried** ([program](./seam/seam.py), flat, two hot clouds in wind, no graphics card): two boxes that share the air this way against one large box. After 8 s the clouds' middles are 0.1 and 0.2 m off, and 84% of the smoke lies in the same half-metre squares. Boxes that don't know of each other: 1 and 2.3 m off, 18%. [Picture](./seam/seam.jpg). Ended too early, at 3 s with swirls of 1.4 m/s, the cloud ends up about 1 m off, and even at 6 s 0.5 m. So a box must live well beyond 8 s, and a battle has many at once. **That is the open question of speed.** Not tried: three dimensions, a hull between the clouds, more than two.

## Plan
1. **One recipe file** for each explosion with Gemini's list of numbers, cut to what two of our recipes really need.
2. **Air = wind + disturbances.** A box starts tight around its source, moves and grows with its cloud, and is zero at its edges. Each piece pushes in one box only and is moved by the sum of all. Hot gas swells and pushes. Ship and sea are solid. Curls are kept by the usual second-order step (MacCormack). Guns that fire close together share one box.
3. **Smoke exists only as pieces.** Cells of smoke are summed from them anew for each picture, for light, and hold nothing.
4. **Light that bounces** inside the smoke, so that white smoke stays milky in its own shade and fire shines through cracks. The flash on ship and sea is read from the same hot pieces.
5. Out: whirls, stored pictures, shimmer, any pattern laid over smoke.

## First step: the weak places, not the pretty ones
Two guns side by side, wind, the ship's hull. One film without a cut, from the shot until the smoke is gone.
1. **Clay or smoke?** Two ways to draw the same pieces: (a) summed into cells, as on Gemini's sheet, where cells of a hundredth of the cloud make it look like clay; (b) each piece drawn itself, small and soft, with its light taken from the cells. Beside `b/01-gunsmoke-*.jpg`.
2. **Can you see a seam?** Where the clouds meet, where they touch the hull, when the box ends.
3. **Speed on the Mac** with as many boxes as a battle of four ships needs, before anything is added. At most 3 ms.

**Stop if one of the three fails** and can't be cured inside the one system. Curing it with a second one counts as failing. The barrel of oil comes after that, as the proof that a recipe is enough.

## What it shares with weather, and what not
- **The same system:** smoke, fire, dust, steam, embers. Things that are carried by disturbed air.
- **Shares the wind only:** rain, spray, snow, sails. They ask the same question, "how does the air move here?", which `eng-env` answers today. Later the answer includes the disturbances.
- **Something else:** clouds in the sky, storms, a hurricane. They are formulas of place and time and stay so. An explosion doesn't change them. Perhaps the light through smoke serves fog and clouds one day. Nobody has shown it.
- **Water** only trades push, spray and steam with the air.
