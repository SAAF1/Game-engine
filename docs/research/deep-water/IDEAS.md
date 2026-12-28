# Ideas weighed

**USED** = in the recommended design. **LATER** = fits it, not needed first. **NO** = dropped. **(own)** = my own idea or my own combination; I did not find it published, which doesn't prove nobody has done it.

## Pushing the water
| # | Idea | Verdict | Why |
|---|---|---|---|
| 1 | MLS-MPM as built | NO | Springy pressure needs 240 steps/s, and each step touches every piece: 0.14 ms per 1,000 pieces |
| 2 | MLS-MPM with one softer step (Splash) | NO | About 4 times cheaper, but water squashes and bounces like jelly |
| 3 | PB-MPM | NO | Any step length, but every pass still costs a full trip through all pieces |
| 4 | Position Based Fluids | NO | Neighbour search is the dear part; squashy with few passes |
| 5 | SPH, DFSPH | NO | Same neighbour cost; about 30,000 pieces where MPM does 100,000 (WebGPU-Ocean) |
| 6 | FLIP: pressure in cells, pieces moved once | USED | On the Mac a cell pass is about 200 times cheaper than a piece step |
| 7 | APIC (pieces carry their swirl) | LATER | Calmer than FLIP, more numbers per piece. Swap in if the water looks noisy |
| 8 | Power PIC | NO | Even spacing, far too dear |
| 9 | Narrow-band FLIP | LATER | Deep water needs no pieces inside. Bigger pieces when deep (#22) is simpler |
| 10 | Push-only pressure | USED | Water tears without gluey strings, and never sucks |
| 11 | Implicit density projection | USED | Prototype: worst cell seen fell from 4.5 to 2.5 times full, usually about 1.5 |
| 12 | Pieces scattered in time (ST-FLIP) | USED | Long steps without bands. Bands are a cause of the curtain |
| 13 | Tall cells | NO | For deep pools; decks are shallow |
| 14 | Multigrid pressure | NO | Only pays with many more cells |
| 15 | Start from last step's pressure | USED | Free, in the prototype |
| 16 | Fluid on the card with results read back | NO | Late by pictures, and different on every machine |
| 17 | 30 steps/s | USED as dial | Prototype holds together; worst crowding is higher (4.8 against 2.5 times full) |
| 18 | Four pieces' numbers side by side in one cell record | USED | Bench: 85 ns a piece against 450 in the plain version |
| 19 | Learned water model | NO | No budget, no fit weights, can't be balanced exactly |
| 20 | Lattice Boltzmann | NO | Small steps, hard free surface |
| 21 | Vortex filaments and sheets | NO | Poor at tearing and at lying on decks |
| 22 | Bigger pieces where water is deep, by place and never by camera **(own)** | USED | Flooded hold: 60 m³ is 30,000 pieces at 2 l, 7,500 at 8 l. Must not depend on the eye or machines differ |
| 23 | Coarse truth pieces, fine passive beads **(own)** | USED | The main step: 7,000 pushed pieces look like water |
| 24 | Truth on the processor, drawing on the card **(own for this case)** | USED | No graphics time for pushing, no reading back, weight known at once |
| 25 | A weight for how firmly water rests on something **(own)** | USED | One number turns free water into lying water smoothly, with no switch |
| 26 | Fill of a cell as its depth, so one layer acts as shallow water | USED | Thin deck water runs downhill without fine cells |
| 27 | Sleep water that lies still | USED | Harbour and flooded holds cost little |

## Forms and handover
| # | Idea | Verdict | Why |
|---|---|---|---|
| 28 | ONE-WATER's six forms | NO | Four of them describe the same loose water |
| 29 | Column basin + pieces (D2) | fallback | Smooth thin water for sure, but two rule sets meet at every edge |
| 30 | Whole sea of pieces | NO | One cubic metre is 500 pieces; the view holds millions |
| 31 | Sea by formula as edge of the cells | USED | The sea keeps carrying ships |
| 32 | Dent in the sea where water was taken or fell (wave particles) | USED | The sea shows the exchange |
| 33 | Amounts as whole millilitres **(own)** | USED | The book balances exactly, with no rounding |
| 34 | One function moves water between forms, the only one allowed to **(own)** | USED | A check can forbid any other |
| 35 | Overlap band outside the rail **(own use of known collars)** | USED | Pieces are born already moving with the sea and under its skin |
| 36 | Pieces born where the sea's own speed exceeds the wave's (0.85) | LATER | Breaking crests from the same rule |
| 37 | Wet film as third store | USED | Residue is real water that stuck |
| 38 | Super-droplets: one stands for many (weather) | USED | That is what a 2-litre piece is |
| 39 | 2D+t slam solution (naval) | LATER | Good source for bow throw speed |
| 40 | Weir and dam-break formulas (green water, naval) | USED as check | Tests the flow over rail and hatch |
| 41 | Avalanche models (layer with drag) | USED | Floor drag on thin water |
| 42 | Crowd flow: only push when too dense | USED | Same rule as #10 |
| 43 | Camera-near extra simulation | NO | A second truth |
| 44 | Baked splashes | NO | Forbidden, and repeats |
| 45 | Stateless spray by closed path | NO | Can't be pushed or rejoin |

## The look
| # | Idea | Verdict | Why |
|---|---|---|---|
| 46 | Beads drawn as balls, smoothed on screen | NO alone | My first pictures: a deck of pebbles |
| 47 | Lying beads set on the water level from the cells **(own)** | USED | The biggest jump in my pictures: pebbles became water |
| 48 | Level from the cells, torn edge from the beads **(own)** | USED | Smooth inside, ragged outside, no mesh |
| 49 | Each bead has a home place in its parent's shape **(own)** | USED | Without it beads bunch up and holes open |
| 50 | Parent's shape follows its state: wide and flat lying, long when falling **(own)** | USED | Sheet, thread and puddle from one rule |
| 51 | Grains drawn as soft blobs joined above a threshold | USED | Necks and joined edges |
| 52 | Narrow-range filter | USED | Keeps real edges |
| 53 | Marching cubes mesh | NO | Fine cells everywhere, popping |
| 54 | 3D density grid, ray marched | fallback | Best shape in falling water; about 0.46 ms per pass at 5 cm cells |
| 55 | Smear along the path for one picture's exposure | USED | True to how eyes and cameras see falling water |
| 56 | Air carried by pieces; foam where air is high | USED | White at impact, dark after, with no foam system |
| 57 | Foam pattern from each bead's own small bias **(own)** | USED | Foam patches move with the water |
| 58 | Texture foam sliding on top | NO | A textured sheet |
| 59 | Number of beads by distance to the eye **(own)** | USED | 10 a piece already looks near 32 at 3 m; drawing only, so safe |
| 60 | Beads under the surface are not drawn (narrow band) | USED | Published gain 2.4 times |
| 61 | Splats at half size, edge at full size | USED | Quarter of the pixels |
| 62 | Water colour by the same shader as the sea | USED | One look |
| 63 | Eyes judge speed, spread and rejoining before shape (perception) | USED | Money goes to motion first |
| 64 | Miniature filming: droplet size betrays scale | USED | Bead size must be fine near the eye |
| 65 | Sound from the same impacts | LATER | Pieces know place, amount, speed |
| 66 | Stretch and tear into threads by surface tension formulas | LATER | Bead shapes do it; formulas if they fail |
| 67 | Fourier or noise ripples on lying water | NO at first | Would be put on, not come out |

## Work and machine
| # | Idea | Verdict | Why |
|---|---|---|---|
| 68 | One task per ship, fixed order inside | USED | Same answer everywhere, four ships side by side |
| 69 | Push on the ship used one step later | USED | Never waits, always equal |
| 70 | Float atomics and subgroups on the card | LATER | Only if beads ever need to write |
| 71 | Raster hardware as the adder of splats | USED | It is how the beads are summed |
| 72 | Half-rate beads with guessed pictures between | NO | Saves about 0.2 ms, risks shimmer |

72 ideas, 13 marked own.
