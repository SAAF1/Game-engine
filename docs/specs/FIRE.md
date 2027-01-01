# Fire that spreads: build plan

- **Status:** Proposed, waits for `@saaf1`'s yes. Nothing is built.
- **Rests on:** [Breaking](./BREAKING.md), [Wind](./WIND-AND-CLOTH.md), measured fires, a throwaway trial. *(MIT WGSL visual references: [`vgpu.sh/primitives`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf) — `Blackbody color`, `Volume lighting`, `Volume loop`, `Curl noise`.)*

## The idea
Fire is heat that eats thickness. Breaking knows how much of a beam is left and when it snaps. So fire only takes millimetres away, and what burns through falls by itself.

## Rules
1. **Patches.** Only what gets hot is split into half-metre patches, per side. Each knows its heat, its water and whether it burns.
2. **One order for any cause:** place, heat, size, seconds. Water too.
3. **A material that burns has five more numbers:** heat below which it never catches, heat it must collect, millimetres charred a minute, heat in a kilogram, creeping speed for cloth.
4. **Heat travels three ways:** flames touch what is above or downwind and spread under ceilings; burning sides shine on what faces them; edges creep. Just before something catches, one ray asks if a wall is between.
5. **Thick wood goes out alone.** Kindling, cloth, or timbers facing each other burn on.
6. **Char carries nothing,** nor do the 7 mm behind it. Fire tells Breaking: "so much off this side of this stretch".
7. **Water** must boil away first. What is under water goes out.
8. **Facts out:** caught, went out, flames here. What bursts from it is for [Explosions](./EXPLOSIONS.md) or a game's rules to say.

## Real fires are slow

| Real | How known |
|---|---|
| Wood needs about 12 kW/m² to catch from a flame | measured |
| At 50 kW/m², pine catches in 25 s, oak in 36 | measured, one study |
| Pine chars 0.65 mm a minute, oak 0.50 | Eurocode 5 |
| A lone plate over 7.5 mm goes out; thick timber below about 31 kW/m² (24 to 57) | measured |
| Water under 2 g/m² a second saves nothing | measured |
| Tarred rope, heavy canvas | **nothing found**, a guess to start |

So a sail lasts minutes, a 25 mm pine door burning on both sides 19. An oak beam 20 cm square, burning all round with a tenth of the load it could bear, falls after an hour and a half; with half, after half an hour (worked out).

*HMS Bombay*, 1864: mainmast down after 45 minutes, magazine after five hours. Char takes 3 cm in 45 minutes, so masts probably fall because ropes burn.

**One setting:** `fire_pace`, how fast the fire's clock runs. Catching, charring, drying and rain follow it. **Default 1, as in life.** At 10 that beam falls in nine minutes. No other number is bent to hurry things.

## Limits and costs
2,000 burning patches (500 m²), others wait. One fire step per second of the fire's clock, spread over the simulation's steps.

**Trial, one core, outside the engine:** under 0.001 ms when nothing burns. With 2,000 patches 3.3 ms a fire step, so 0.06 a simulation step, or 0.6 at pace 10. Lone oak went out, two facing walls burned on, and wind carried fire one way. Sideways spread on wood looked slow. Rays and ceilings weren't tried.

# Part A: right answers

**First** another agent writes the expected numbers. The builder may not change them. Every step: same replay twice, same end after a save halfway, a clip coloured by heat.

| Step | Files | Done when |
|---|---|---|
| **A1. One patch** catches, chars, dries, goes out. Needs nothing | New `crates/eng-fire`, root `Cargo.toml` | Catching within 20% of published times at three heats, char within 5%; stone never burns; wet oak waits until its water has boiled |
| **A2. Spread,** wind as plain input, limits, pace, saving. Needs nothing | `eng-fire` | Lone 10 cm oak goes out, two facing burn on; up beats down, downwind beats upwind; a wall stops it; pace 10 ends as pace 1; 10 g/m² of water a second puts facing walls out |
| **A3. Materials.** Needs Breaking a | Its material files and check | A bad file is refused by name; without the five numbers nothing burns |
| **A4. In the simulation:** orders, pieces, facts, saving. Needs Breaking b | New `eng-sim/src/fire.rs`; **`sim.rs`, `lib.rs`, `save.rs`** | A burning cart rolls and keeps its fire; sunk, it goes out; old scenes end the same, as fast |
| **A5. It falls.** Needs Breaking c, e | `fire.rs`, Breaking's file | Beams fall within 10% of times worked out by hand; a burnt-through plank leaves an opening; a shed's roof comes down with no falling code in fire |
| **A6. Weather.** Needs Wind A1 | `fire.rs` | Leans with the scenario's wind; 5 mm of rain an hour changes little, 40 puts open wood out, none falls under a roof |
| **A7. Cloth and ropes.** Needs Wind A2, A6; replaces the burning in Wind A7 | `fire.rs`, cloth's file | A lit sail loses push as its area burns; a burnt rope hands its load on like a cut one |

**Only A4 touches the three shared files.**

# Part B: looks

**B1. The simplest thing** (after A4, `eng-bevy/src/fire.rs`). At most eight plain lights without shadows and eight sources of today's smoke. **Done when** each flame has its light, a jump in time gives the same picture, and without fire nothing changes.

**B2. Flames and charred wood worth looking at** wait for `@saaf1`'s eye.

## When to stop
- A step misses after two honest tries: park it with its numbers.
- Sideways spread stays wrong: keep only flames and facing sides.
- Fire needs a strength of its own beside Breaking's: stop, the idea is wrong.

## Turned down

Hit points and spread by chance: no right answers. Weakening per second: a second strength system. Air in small cells: far too dear. Temperature inside the wood: not needed, as char speed is measured.

## What waits
Rooms that starve a fire (the simulation has none), sparks, burning people, hot iron, choking smoke.

## Questions for `@saaf1`
1. **How fast?** Default: as in life; a scene may say otherwise.
2. **What is left?** Default: black stumps stay; what burns through is gone.
3. **May A1 and A2 start as spare work?** Default: yes, they touch nothing else.

## Sources
Read as search summaries only: [Eurocode 5](https://orbi.uliege.be/bitstream/2268/15085/1/2008%20Assessment%20of%20Eurocode%205%20charring%20rate%20calculation%20methodls%20-%20SiF.pdf), [7 mm](https://www.pure.ed.ac.uk/ws/files/28876446/1_s2.0_S0379711216301035_main.pdf), [12 kW/m²](https://scite.ai/authors/alastair-i-bartlett-NM2QYe), [catching](https://agro.icm.edu.pl/agro/element/bwmeta1.element.agro-1599c006-1eaf-4009-a99c-9a605568ca46/c/133_Annals86.pdf), [plates](https://research.polyu.edu.hk/en/publications/self-extinction-of-wood-plate-effect-of-fuel-thickness-and-flame-/), [timber](https://discovery-pp.ucl.ac.uk/10135308/1/CNF-D-21-00419_Revised_manuscript.pdf), [water](https://informahealthcare.com/doi/abs/10.1080/00102207608946741), [Bombay](https://api.parliament.uk/historic-hansard/commons/1865/jun/22/question).
