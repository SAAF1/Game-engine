# Round 26: the plan that came out of it

2026-12-28, by the lead. `@saaf1` approved the picture test and its result ("Does this look like real smoke to you?" "Yes"). Earlier versions of this file, with air computed in boxes, are in its history. From [our ideas](./1-own-ideas.md), Gemini's [ideas and trial](https://github.com/SAAF1/Game-engine/blob/gemini/round-26/docs/research/round26/2-gemini.md) and Gemini's reality check.

## Decided
- **Smoke exists in one form only: soft puffs.** Each is a card in the scene with a recording of a really simulated puff, stored as how much light it holds up and how it is lit from six sides. No second haze, no pattern laid over it, no loose particles beside it.
- **Air is not computed live.** The boxes of cells are dropped: too dear for a battle, and nothing showed that they would look better. The hook stays: motion only asks "how does the air move here?", and today wind and the source's own push answer.
- **What the puffs do live:** take the light of sun, sky, lamps, fires and flashes, keep light off each other, dim each other by lying one behind the other, go with the wind, rise with their heat, grow, thin out, hide behind solid things. Clouds of different guns mix because all puffs are in one list.
- **An explosion is a recipe:** where, which way, how much, how fast, how hot, how long, what color, how wide. A gun, a barrel or dust are other numbers in the scenario's `Smoke` event. Only guns have been looked at.

## What is lost, and we say so
- Two clouds pass through each other. They don't swirl around each other, and a sail or a hull doesn't push them aside.
- Curls are recorded. They move on, but no wind tears at them.
- No shadow on ship or sea yet.

## Limits
- **1.5 ms a picture** in a full battle at 2560×1440 on the Mac (`eng-view --mac-test smoke` with `battle_guns.scenario.ron`). Above that, puffs are cut, not the limit raised. Measured: 1.53 ms (job 93), after 4.08.
- Far away and later on fewer, larger puffs stand for the same smoke. The number must never jump.
- One evening of polish at most before breaking wood and masts come next. Named faults: the shaded side is a bit too bright in daylight, a real gun's streak is longer and narrower.

## What it shares with weather, and what not
Rain, spray, sails and smoke share the wind of `eng-env`, nothing else. Haze and the clouds in the sky are formulas of their own, and an explosion doesn't change them.
