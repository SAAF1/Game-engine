# Fire that spreads: build plan

- **Status:** Approved by `@saaf1`, 2027-01-01, Part A and B1. Two hard reviews that day by agents who didn't write it: eight faults, then four, all mended below. Nothing is built.
- **Rests on:** [Breaking](./BREAKING.md), [Wind](./WIND-AND-CLOTH.md), measured fires, a throwaway trial.

## The idea
Fire is heat that eats thickness. Breaking knows how much of a beam is left and when it snaps. So fire only takes millimetres away, and what burns through falls by itself.

## Rules
1. **Patches.** Only what gets hot is split into half-metre patches, per side. Each knows its heat, whether it burns, and **a list of what lies on it with amounts,** such as water in kg/m², by the words [Coats](./COATS.md) uses. Char isn't on that list: it is thickness lost, kept once, in Breaking. A patch belongs to the original piece, its face and the place along it, so it outlives a split and a save.
2. **One order for any cause:** `Heat { at, place, kw_per_m2, size, seconds, by }`. Its seconds run on the fire's clock, so pace never changes what catches. `by` is the lasting `Name` of who did it, as in `Strike`. What catches from a neighbour inherits it, and so do "caught" and the break. Water has an order of the same form.
3. **A material that burns has one more block of five numbers,** left out when it doesn't burn: heat below which it never catches, heat it must collect, millimetres charred a minute, heat in a kilogram, creeping speed for cloth.
4. **Heat travels three ways:** flames touch what is above or downwind and spread under ceilings; burning sides shine on what faces them; edges creep. Just before something catches, one ray asks if a wall is between.
5. **Thick wood goes out alone.** A burning side needs heat from elsewhere: none when 7.5 mm or less of the piece is left, then rising evenly to 31 kW/m² at 40 mm and more. Below its need it goes out within a minute. So kindling, cloth, and timbers facing each other burn on.
6. **Char carries nothing,** nor do the 7 mm behind it. Fire tells Breaking: "so much off this side of this stretch". **Breaking can't take that yet:** it keeps four scars a piece, and each counts only near its place. Step A4b adds it.
7. **Water** must boil away first. What is under water goes out.
8. **Facts out:** caught, went out, flames here. What bursts from it is for [Explosions](./EXPLOSIONS.md) or a game's rules to say.

## Real fires are slow

| Real | How known |
|---|---|
| Wood needs about 12 kW/m² to catch from a flame | measured. Background only, no test uses it |
| At 20, 30 and 50 kW/m², pine catches in 302, 50 and 25 s, oak in 451, 81 and 36 | measured, one study, read as a summary |
| Pine chars 0.65 mm a minute, oak 0.50 | Eurocode 5 |
| A lone plate over 7.5 mm goes out; thick timber below about 31 kW/m² (24 to 57) | measured |
| Water under 2 g/m² a second saves nothing | measured |
| Tarred rope, heavy canvas | **nothing found**, a guess to start |

So a sail lasts minutes, a 25 mm pine door burning on both sides 19 until there is a hole, though it carries nothing after 8 or 9. An oak beam 20 cm square, burning all round with a tenth of the load it could bear, falls after an hour and a half; with half, after half an hour (worked out).

*HMS Bombay*, 1864: mainmast down after 45 minutes, magazine after five hours. Char takes 3 cm in 45 minutes, so masts probably fall because ropes burn.

**One setting:** `fire_pace`, how fast the fire's clock runs. Catching, charring, drying and rain follow it. **Default 1, as in life.** At 10 that beam falls in nine minutes. No other number is bent to hurry things.

## Limits and costs
2,000 burning patches (500 m²). Others wait in order, and a fact says how many. Pace is 1 to 60, anything else is refused. One fire step per second of the fire's clock, spread over the simulation's steps.

**Trial, one core, outside the engine:** under 0.001 ms when nothing burns. With 2,000 patches 3.3 ms a fire step, so 0.06 a simulation step, or 0.6 at pace 10. Run again on 2027-01-01 with the fitted heats: a lone oak wall went out, two facing ones burned on, 8 g/m² of water a second put them out and 3 didn't, fire climbed 4.8 m in five minutes and crept down 0.2, and wind carried it one way. **Weak:** sideways it hardly spreads, so a fire on a wall is a stripe. Rays and ceilings weren't tried, so the cost is unproven until A2.

**The trial's numbers,** where A2 starts (the code isn't kept):

| What | Number |
|---|---|
| Heat a burning side gives off | millimetres charred a second × weight × heat in a kilogram: 12 MJ for wood, 16 for canvas |
| A flame's length, heat Q in kW of its patch and all below it | 0.235 × Q^0.4 − 0.3 m, at least 0.2 |
| How it leans | straight up at 1.9 × Q^0.2 m/s, plus the wind |
| What it touches, within 0.5 m | 25 kW/m² |
| What it shines farther off | 0.3 of its heat, evenly all around, at most 25 kW/m² |
| A burning side of wood shines | 60 kW/m² × the share received |
| Edges creep: a burning neighbour on the same side, within 0.55 m | 15 kW/m², once, however many burn |
| Water | takes 2.6 kW/m² for each g/m² a second |
| All together on one patch | at most 100 kW/m² |
| Test "two facing": oak walls 5 m × 5 m, 10 cm thick, **40 cm apart** | lit by 100 kW for ten minutes, still burning after an hour |

# Part A: right answers

**First** another agent writes the expected numbers. The builder may not change them. Every step: same replay twice, same end after a save halfway, a clip coloured by heat.

| Step | Files | Done when |
|---|---|---|
| **A1. One patch** catches, chars, dries, goes out. Needs nothing | New `crates/eng-fire`, root `Cargo.toml` | Least heat and heat to collect are fitted to the study's three heats, and its times come out within 20% at each. That checks the sum, it predicts nothing. Tried: pine 17.3 kW/m² and 715 kJ/m², oak 17.4 and 1,092. Char within 5%; stone never burns; wet oak waits until its water has boiled |
| **A2. Spread.** Three pull requests: shining, flames and ceilings, with "is something between?" as an input; going out, water, wind as plain input; limits, pace, saving. Needs A1 | `eng-fire` | Two sides of 1 m² that face each other: the share received is 0.20 at 1 m, 0.42 at 50 cm, 0.63 at 25 cm, within 10%, never above 1. Lone 10 cm oak goes out, two facing burn on; up beats down, downwind beats upwind; a wall stops it; pace 10 ends as pace 1; 10 g/m² of water a second puts facing walls out |
| **A3. Materials.** Needs A1, and builder 1's yes | Breaking's material files and check | Saves from before are refused if the scenario uses a changed material (`scenario_hash` does that already). Oak and pine get the fitted numbers, all others are guesses and say so. A bad file is refused by name; without the five numbers nothing burns |
| **A4. In the simulation:** orders, pieces, facts, saving. Two or three pull requests. Needs A2, A3. Only things made of pieces burn | New `eng-sim/src/fire.rs`; **`sim.rs`, `lib.rs`, `save.rs`** | A burning cart rolls and keeps its fire; sunk, it goes out; heat sets off a charge, if [Explosions](./EXPLOSIONS.md) X4 is in; old scenes end the same, as fast |
| **A4b. Thinning,** for any cause. Needs nothing unbuilt, but builder 1's files | `snapping.rs`, `sim/breaking.rs` | Beside its scars each original piece keeps two numbers for each face and half metre, saved: millimetres gone, and millimetres still there that bear nothing. `left` and `notch` read the first, `bears` both; on one face the deeper of scar and loss counts. Where nothing is left, the stretch is taken out and its fastenings let go. Pieces that aren't long go whole. Weight and solid stay. A beam of width b thinned by d on four sides keeps (1 − 2d/b)³ of its strength within 1%, also after a snap and a load |
| **A5. It falls.** Two pull requests. Needs A4, A4b, Breaking e | `fire.rs`, Breaking's file | Beams fall within 10% of times worked out by hand, with 50 kW/m² held on all four sides at pace 10, since a beam left alone goes out. The sum: 0.50 mm a minute, square corners, 7 mm; a burnt-through plank leaves an opening; a shed's roof comes down with no falling code in fire |
| **A6. Weather.** Needs Wind A1 | `fire.rs` | Leans with the scenario's wind; 5 mm of rain an hour changes little, 40 puts out sides that look up, none falls under a roof. The simulation asks with a ray of its own: the rain one sees asks on the graphics card, and physics never reads a picture |
| **A7. Cloth and ropes.** Needs Wind A2, A6; until then Wind A7 leaves burning out. Two pull requests | `fire.rs`, cloth's file | A lit sail loses push as its area burns; a burnt rope hands its load on like a cut one |

**About 14 pull requests.** Only A4 touches the three shared files, A4b those of Breaking. **A1 to A3 and A4b are spare work for a builder who waits,** A3 and A4b only if builder 1 says yes. **The rest comes last,** after Breaking e.

# Part B: looks

**B1. The simplest thing** (after A4 and Wind A1, `eng-bevy/src/fire.rs`). At most eight plain lights without shadows, for the largest flames, and eight sources of today's smoke. **Done when** each flame has its light, a jump in time gives the same picture, and without fire nothing changes.

**B2. Flames and charred wood worth looking at** wait for `@saaf1`'s eye.

## When to stop
- A step misses after two honest tries: park it with its numbers.
- Sideways spread has no measured number here, so only its direction is tested. If it stays wrong: keep only flames and facing sides.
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
