# Light research, 28 December 2026
Behind the [light plan](../../specs/LIGHT-PLAN.md). Two agents worked apart, each forming its own view before reading the plan. Most of their outside numbers come from search extracts, each marked. The main talks could be opened afterwards; what they say is in the [light plan](../../specs/LIGHT-PLAN.md#what-the-best-do), marked as read, and counts over the reports.

- [1: the best games](1-best-games.md): what they do, and what gives the most look
- [2: cheaply on a Mac](2-cheaply-on-a-mac.md): methods, leaks, the chip, what we pay twice
- [Gemini's seven ways](https://github.com/SAAF1/Game-engine/blob/gemini/light-brainstorm/docs/research/light-brainstorm.md)
- [leak.cpp](leak.cpp): two rooms, a 2 cm wall between them, one window. Three ways to read a coarse grid against exact light. `g++ -O3 -march=native -std=c++20 -include array -pthread leak.cpp`, half a minute
- [rooms.py](rooms.py): finds rooms in a map of walls

## Our two tests
**Leaks.** The dark room should get nothing. "Too bright" is in shares of the light on an open field, for the worst tenth of spots.

| Door shut | Too bright, points every 0.5 m | Every 1 m | Off in the room with the window, middle spot |
|---|---|---|---|
| Plain grid | **42%** | 50% | 28% / 139% |
| Test whether each point can be seen | 0 | 0 | 8% / 13% |
| **Each room has its own points** | **0** | **0** | 8% / 12% |

With the door open, or a hole of 20 cm, the last two stay equal. In the room behind the open door the middle spot is off by 20% at 0.5 m and 26% at 1 m. Not perfect: near edges and the window the worst tenth is off by 30 to 60%, and up to 87% at 1 m.

**Rooms.** Air is flooded from its widest spots; two floods that meet at a neck narrower than 0.7 of the smaller room stay two rooms.

| House with 4 rooms, 96,600 boxes | Rooms found, with outdoors |
|---|---|
| Doors shut | 5 |
| Doors of 1 m open | 5 |
| A hole of 0.6 m in the outer wall | 5 |
| A hole of 1.8 m | 4: that room now belongs to outdoors |

A made-up cave of 7 partly overlapping halls became 5 parts, a forest 6. A fixed width instead of the comparison failed: one open door made everything one room. It takes 0.1 s in slow Python.

**Not shown:** a real ship or house, walls that slant, the seam between two rooms in an open doorway, and any time on the Mac.
