# The ocean, all of it

`@saaf1`, 2026-12-27: "We're generally trying to solve ocean. That's our job now, ocean writ large." The storm battle is the hardest test, not the goal. Speed ideas are in [SPEED-IDEAS.md](SPEED-IDEAS.md), the jobs in [TASK-night-water](../collab/tasks/TASK-night-water.md), and our critique of current water complaints + outside WebGPU blueprint ([three-waterworks](RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint)) is in [water-revisit-and-three-waterworks.md](references/water-revisit-and-three-waterworks.md).

**Rule:** a change to the sea is shown in every sea it touches, not only in the storm, and is never better in one by being worse in another. AI-made target pictures, for look and not for sizes: `docs/research/speed-brainstorm/photos` on the branch `gemini/speed-brainstorm` (P1 to P16 below).

| Sea | How it looks today | What is missing most | Target | Speed on the M1 Pro |
|---|---|---|---|---|
| Calm, hardly any wind | Not looked at in this round | Patches of wind and smooth streaks, soft mirror of the sky | P1, P15 | **14.4 ms**, one ship, with drizzle (21.9 in the morning). The first scene past 60 FPS ([job 17](SPEED-IDEAS.md)) |
| Breeze, a normal sailing day | Fair at sunset | Sun glitter in points, not a smear, and the small sharp waves | P2 | **14.3 ms** (23.0 in the morning) from the deck, one ship: 60 a second. Sunset near land: 18.4 ms, about 5 of them the sea. From above, water in most of the picture: **20.8 ms, 6 to 8 of them the sea** (27 to 31 before, ship trails first; [piece by piece](SPEED-IDEAS.md#what-each-piece-of-the-sea-costs)) |
| Strong wind, whitecaps | Even foam | Three ages of foam, green bubbles below it | P3 | Not measured |
| Storm | Better, not there | Dark troughs, lit crests, waves that break in open water | P4, P5 | Open water, one ship: 129 ms by rays, 24.8 as a mesh, 2.3 of them the sea, **19.2** since. With one sky and the cheaper rain, battle 23.3 (**19.5** since), four ships and 400 men 30.8, then 26.4 with cheaper exact water around far ships, 24.1 with simpler men far away, 21.2 without shadow maps in overcast and **19.4** with everything joined. One ship in open water: **16.9** |
| Along a hull, bow and wake | Better, spray like petals | Fine mist, smooth dark strip behind, light thrown on the hull | P6, P14 | In the numbers above |
| Water on deck | **Bad**, says the owner: looks projected, vanishes, doesn't roll around | Real water, held in by the ship: [WATER-ABOARD](specs/WATER-ABOARD.md) | P1 | Not measured |
| Shore | From F- to fair | A curl without a needle, a thin mirror running back | P7 | At sunset 18.1 ms, 6 of them the sea. **In a storm 31.1 ms, about 10 of them the sea: now the slowest view there is** ([job 24](SPEED-IDEAS.md)) |
| Rain on the sea | Rings and drops | Flattens the small ripples | P8 | Not measured |
| Night | Second round: a moon path, a dark slate sky, hanging lanterns with a path of their own. Before it `@saaf1` said "the night version of this looked terrible" | Storm at night, light that shines through waves and spray | P11 | Not measured |
| Shallow and clear | Not there | The bottom, moving light on it | P10 | Not measured |
| From under water | Not there | Everything | P16 | Not measured |

Our pictures of today, with which Gemini looks for gaps: [`docs/pictures/2026-12-27-photo-gaps`](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps), [task](../collab/gemini/PHOTO-GAPS.md).

## What the photos showed

Found by Gemini on `gemini/photo-gaps` ([notes](https://github.com/SAAF1/Game-engine/tree/gemini/photo-gaps/docs/research/photo-gaps)): it had our pictures remade as photos, kept what differed every time, then changed one thing at a time to see what mattered. Painted pictures show what matters, not what our code can do.

1. **Small sharp waves**, 1 cm to 1 m, near and far. We average them away: not the smoothing over frames, checked with a picture without it.
2. **A bright, dense splash** at the bow with a frothy collar along the hull, and a dark wet hull below.
3. **Sun glitter in points** over dark water instead of one sheet.
4. **Dark hollows.** We light the far sea more than the sky can.
5. **Whitecaps rare, ragged and crisp**, not soft ovals.
6. At the shore: a torn, foaming lip and lace with holes, not a smooth ribbon and grey haze.

The tint of the water made no difference.

**Never asked for so far**, in the order of what it would give for its cost: shadows of clouds drifting over the sea, a rain squall or a fog bank one can see coming, moonlight and lanterns, a sky that changes, gulls.

Later, if a game needs them: seas that cross (P9), river mouths (P12), ice (P13).
