# Round 26: one system for every explosion, own ideas

2026-12-28. Wish of `@saaf1`: simpler, better, more realistic, beautiful and natural, and able to make other explosions than those of old ship guns. Written before Gemini answered [its round](../../../collab/gemini/ROUND26.md). Nothing here is built or measured. Sums are worked out here, *guess* means guess.

## The thought behind it: describe the cause, never the look
Nobody writes "a mushroom" or "a white cone". A **recipe** says what is let loose, and the surroundings do the rest:

| In the recipe | Unit | What follows from it |
|---|---|---|
| Energy let loose | MJ | How much air swells: about 2.8 m³ for each MJ that stays as heat (energy ÷ 3.5 × air pressure). Size of the fire, strength of the blast, loudness |
| How long it takes | s | Bang, whoosh or burning |
| How far it is held in, and which way it can go | 0 to 1, direction | Ball or jet |
| Fuel left over | kg | Burns only where it meets air: orange rolling fire instead of a short white flash |
| What floats in it: smoke, soot, dust, steam, drops | kg, color, how fast it settles | White, black, brown; hangs for minutes or falls |
| What flies out | pieces, speed | Splinters, stones, sparks. Each may be a small source of its own and draws a trail |

Examples of the scale: a gun with 3 kg of powder holds about 9 MJ. If two thirds stay as heat, that is 17 m³ of hot gas, a ball 3.2 m across. Ten tonnes of powder, reckoned the same way: 48 m across. The same rule, no new effect.

| Recipe | Should come out by itself |
|---|---|
| Black powder in a barrel | Jet, short orange tongue, thick white smoke, because more than half of the powder stays solid (*remembered*) |
| Black powder in the open or in a hold | Ball, white and grey, planks fly, smoke bursts out of hatches and ports |
| Modern explosive on earth | Very short flash, sharp blast, brown skirt of dust, dark column |
| Barrel of oil or spirits | Slow rolling orange fireball that rises on a stem, black soot |
| Under water | Blast ring on the sea, then a white spout. The spout belongs to the water, the recipe only gives it its push |
| Dust, flour, a falling wall | No heat: rolls along the floor and settles |
| Steam, a whale's breath, a chimney, a burning sail | Weak and long instead of strong and short |
| Things that don't exist | Any color, falls upward, cold fire |

One text file for each recipe, checked like materials and scenarios. One event starts it: recipe, place, direction, size.

**One event, everything hears it.** Smoke, flash, blast, sound, flying pieces, scorched wood, ripples on water and men who flinch read the same few numbers. The blast wave needs no grid: one ring that grows at about the speed of sound and weakens with distance. It lifts dust, shakes sails and rings the water, and the bang arrives late when you are far off.

## Four ways to move the smoke
The small pieces of smoke, the light and the drawing are the same for all four. They ask one question only: **"how does the air move here?"** So the air can be swapped without touching the rest.

| | Way | For | Against |
|---|---|---|---|
| A | **Box of cells** (in trial now) | Known to work. Ship, sails and floor are easy. Hot, cold and squeezed air come out right | Cells have one size: too coarse for a pistol, too small for a magazine. Blurs. Costs the same for a small puff |
| B | **A box that fits its cloud:** starts as large as the hot gas, then moves and grows with it | One count of cells from a squib to a volcano, always as fine as the cloud needs. Moving along means less blur | Many clouds at once: which share a box? Growing must not blur |
| C | **Whirls instead of cells:** a few hundred small whirls, each turns the air around it | Rolling smoke *is* whirls. No box, no edges, any size, no blur. 60,000 pieces × 300 whirls is 18 million short sums a step, which should be well under 1 ms (*guess*). Very little code | Walls are hard: air must be bent along the hull. Heat has to make new whirls. Swelling needs its own term. Can become wild |
| D | **Recorded in three dimensions,** then carried and bent by coarse live air | Best detail | Memory, each kind recorded anew, close things don't really push it |

**My bet:** B, with C as a serious rival, because both fit any size. A is B with a box that stands still, so the trial isn't wasted. C is quick to try beside it, with the same pieces and the same light.

## What makes it beautiful
1. **Pieces that stretch.** Each is a soft egg that the air pulls long and turns. Wisps then come from the motion, not from a noise pattern.
2. **Shade first.** One picture from the sun through all pieces gives three things at once: the dark side of the cloud, shade on other smoke, and shade on deck, sails and sea.
3. **Light from inside.** Hot pieces glow by their heat and light their neighbours through a coarse grid of light. Orange belly, grey rim.
4. **Fuel that burns where it meets air.** Fire then licks at the edges and folds inwards. It is one number for each piece.
5. **Shimmer** behind hot clear air, and a faint ring where the blast passes.
6. **Small faults of nature:** no two alike, because wind, roll of the ship and last shot's leftover air differ. Not because of a dice roll.

## What keeps it simple and cheap
- Air 20 to 30 times a second, pieces glide between.
- Pieces share one limit for the whole scene. They are given out by how large they look, as with the men.
- Old smoke: ten thin pieces become one. The same rule at every distance, no second system.
- Far off: same pieces, fewer, and air from the wind and a few large whirls alone.
- Rule for adding anything: it must serve three recipes, or it stays out.

## How we would know
The same system, only other recipes, must make five things that someone recognizes without being told: a gun, a powder barrel, a fuel fire, dust from a fallen wall, a chimney. If one needs code of its own, the idea has failed.
