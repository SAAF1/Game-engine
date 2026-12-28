# Round 26: the plan that comes out of it

2026-12-28, by the lead. **Not started: waits for `@saaf1`.** From [our ideas](./1-own-ideas.md) and Gemini's [ideas, recipes and trial](https://github.com/SAAF1/Game-engine/blob/gemini/round-26/docs/research/round26/2-gemini.md) ([sheet](https://github.com/SAAF1/Game-engine/blob/gemini/round-26/docs/research/round26/proof-sheet.jpg)). Its trial ran on a processor, not on a graphics card. Its speeds for the Mac are guesses.

## What the sheet shows
- **The cause is enough.** One calculation with three recipes gave a jet that rolls up, a fireball on a stem and dust that runs along the floor. Nobody drew those shapes.
- **Whirls without a box are out.** Wrong in all three cases.
- **The air isn't the hard part.** Half a million coarse cells in a box that grows with the cloud (B) came out close to the finest one, and nearer to its place than Gemini's own favourite in all three cases (0.60, 0.38, 0.02 m off against 1.72, 0.58, 0.24 m). B smooths its curls away. The favourite keeps more of them, even too many.
- **The look is the hard part.** All rows, the finest too, look like clay or wool: one closed skin, no wisps, no thin places. Better air won't cure that. Gemini's cure, a cauliflower pattern that the air carries, isn't in the sheet and so isn't proven.

## Plan
1. **One recipe file** for each explosion with Gemini's list of numbers, cut to what two of our recipes really need.
2. **One box of air** that starts tight around the source, moves and grows with its cloud. At most 500,000 cells. Hot gas swells and pushes. Ship and sea are solid. Curls are kept by the usual second-order step (MacCormack), before anything rarer is tried.
3. **Pieces of smoke** carried by it, many and small. They make the edges.
4. **Light that bounces** inside the smoke, so that white smoke stays milky in its own shade and fire shines through cracks. One calculation for sun, sky and fire.
5. Out: whirls, stored pictures, a second box, shimmer, a pattern laid over everything.

## First step: clay or smoke?
One gun and one barrel of oil, close up, beside `b/01-gunsmoke-*.jpg`. Same air for both. Two ways to get fine edges, side by side: (a) four to ten times as many, smaller pieces, thinner towards the rim; (b) detail that the air carries and tears, only near the eye. Judged by Gemini's eight questions and by `@saaf1`. Then the time on the Mac, at most 3 ms. If neither looks like smoke, stop.

## Fits into one air
Asked by `@saaf1`: one system for all gases, or several? **Proposal: one air, one kind of thing carried by it, one light. But not one box of cells for all sizes:** a hurricane is some twenty million times as wide as a curl of smoke (1,000 km against 5 cm). Weather research nests sizes too.

| Layer | What it is | Today |
|---|---|---|
| **The great air:** wind, gusts, storms, a hurricane | A formula of place and time, `eng-env`. A hurricane or tornado would be one more shape of wind in it | Wind and gusts are there. Rain and clouds only as amounts |
| **The near air:** where something stirs it (blast, fire, a hull, a wing) | Boxes of cells. They take their edges from the great air and vanish when it is calm again | This plan |
| **What it carries:** smoke, dust, steam, embers, spray, rain, snow, leaves | Many small things with weight, size and color. Same rules for all, other numbers | Rain and spray have rules of their own |
| **Light through it:** smoke, fog, haze, clouds | One way to light and draw what is thick or thin | Haze is a formula, clouds are a picture |

What that asks of the first step, and costs nothing now:
1. One question for everybody: "how does the air move here?" Great air plus near air. Sails, rain and smoke ask the same one.
2. No word such as smoke in the part that computes air. Pieces carry plain numbers.
3. Light and drawing take any box of thick and thin, so a cloud or a fog bank can use them later.

Built only when needed: rain, spray, fog and clouds stay as they are until one of them is due. Water isn't part of it: it only trades push, spray and steam with the air.
