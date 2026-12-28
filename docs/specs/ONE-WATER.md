# One water: a trial

**State:** trial, begun 2026-12-28. Nothing here replaces [WATER-ABOARD](./WATER-ABOARD.md) until the trial has been measured on the Mac, seen in motion and accepted by `@saaf1`.

`@saaf1`, 2026-12-28: "It feels like the water is a mishmash of different systems that haven't been well integrated. I expected a giant vat of individual pieces of liquid that can be pulled apart, in which case they start acting like individual particles: turned into foam or spray, or residue on walls or rocks or deck, thrown in the air when the forces of nature dictate that. Instead: a sheet that moves up and down, some of its pixels turned white, then another system slapped on for occasional spray. The foam is not even 3D."

That is what the code does. Sea, foam's pattern, spray, sheet over the rail, water on deck and wet film each decide alone what to show. They only look at the same waves.

## The idea
**Water is one stuff with an amount and a speed. It changes its form, it is never made up.** Every liter that leaves one form enters another with its speed.

| Form | When | How |
|---|---|---|
| **Sheet** | Unbroken sea, far and near | The waves of today. An ocean of pieces can't be paid for: one cubic metre at 10 cm is 1,000 pieces |
| **Liquid** | Where water is torn, falls or hits: round a hull, over a rail, on deck, in a hatch, at a breaking crest or a rock | Real pieces that press and push on each other, in a box that goes along with what it is for |
| **Drops** | A piece with too few neighbours | The same pieces, now falling freely with drag and wind. Finer mist is born from them, by count and speed |
| **Foam** | Where drops land, or air is beaten in | Air carried by the pieces and left on the surface, with thickness. It isn't a picture laid on top |
| **Film** | Thinner than a piece | The amount left on planks, sides and rocks. Runs, drips, soaks and dries |

Films work the same way: a cheap ocean, a real calculation only where something happens, and foam, spray and bubbles that come out of it.
- [Ships, Splashes, and Waves on a Vast Ocean](https://arxiv.org/abs/2108.05481) (2021): pieces near the ship, a cheap ocean beyond.
- [WebGPU-Ocean](https://tympanus.net/codrops/2025/02/26/webgpu-fluid-simulations-high-performance-real-time-rendering/) (code under MIT): about 100,000 pieces in real time on the graphics built into a laptop's processor, in a browser.

## Why it might fit
- A storm wave puts 12 to 35 m³ on a 25 m brig. At 10 cm that is 12,000 to 35,000 pieces, and with the crest outside the rail perhaps 100,000. [guess, to be measured]
- It takes the place of the drawn sheet over the rail, the spray's guesses and most of the deck's water. It doesn't come on top.
- Only the nearest ship or two get it. Others keep something cheaper.

## The trial: one wave
One storm wave comes over the rail of our brig, crosses the deck round the mast and hatch, pours down the hatch and out at the scuppers. 10 s.

1. **Liquid in a box**, on the graphics card, in fixed steps, with the ship's own shape as its walls, in her moving frame. MLS-MPM is the first candidate. First proofs: a burst dam runs at the known pace, water at rest is level, no piece passes a wall, none is lost.
2. **It meets the sea** at the box's edges: the waves' height and speed go in, and what falls outside goes back. No seam.
3. **One skin** over sheet and liquid, with the sea's own light. Smooth where it is thick, drops where it is torn.
4. **Foam and mist** from the pieces only. No pattern, no "sprays when it seems right".
5. **What is thinner than a piece** goes into the film that stays.
6. **On the Mac:** 50,000, 100,000, 200,000 and 400,000 pieces, with the times for moving and for drawing.

**Accepted if:** it costs at most 3 ms at 2560 × 1440 on the M1 Pro after taking away what it replaces, holds for 10 minutes without growing or losing water, and `@saaf1` sees the film and finds it liquid. **Given up, or cut down to splashes only, if** 100,000 pieces cost over 5 ms after one round of speeding up.

## Rules
- Plain inputs: walls, sea level and speed at the border, pull and turning, water poured in. It knows neither ship nor weather. A waterfall, a bucket or a giant's splash uses the same thing.
- What physics and the game need to know (weight aboard, push on a man) may not wait for the graphics card. The trial says where it comes from: `Basin` as now, or numbers read back a few pictures late.
- Off by default. Nothing that works today is removed before the decision.
