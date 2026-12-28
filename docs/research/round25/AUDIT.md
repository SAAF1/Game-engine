# How the effects work today
2026-12-28, at 336c9ddf. `@saaf1` asked which effects are old, doubled or badly set. Read in the code. Times are from the Mac at 2560 x 1440 and are of the **whole picture**, not of the card alone. "Loose water" is the new water, `--loose`.

## The new water runs inside the old system, not instead of it
| Part | Today | Verdict |
|---|---|---|
| Water on deck and in the hold | New. The old one is off (`held::carry`) | Good |
| Water over the rail | New pieces, but drawn as almost nothing until they lie: under a quarter full, a bead leaves the skin and becomes a drop of 3 to 6 mm (`move.wgsl`, `joins`) | **Main fault** |
| Spray at the rail | Old cards (`splash.rs`, `drops.wesl`). When and how much comes from the new water (`blows.rs`), the look doesn't | **Old. The curtain** |
| How wet the ship is | Old: at most 32 round marks on deck, from splashes. The new water keeps count of what sticks to each wall (`Tank::wet`), and nothing reads it | **Not connected.** In work |
| The sea beside the rail | Doesn't rise. The simulation lifts it by a number (`loose.rs`, `piles_up`) that nobody sees | **Missing**, so water seems to come from nowhere |
| Hull | Pushed by the new water | Good |
| Men, ropes, sails, sound | Don't know of it | Missing |

## Bad settings, sure
| Where | What | Do |
|---|---|---|
| `level.rs`, `LIES = 0.2` | Water that has hardly come to rest is already drawn as a smooth level of 20 cm squares. The jelly ridge along the bulwark | Higher, and only when it has stopped falling |
| `level.rs`, `shores` | A single splash gets a skirt of 60 x 60 cm. The gray smudges | None around fewer than three wet cells |
| `move.wgsl`, `FARTHEST = 0.45` | A drop that flies 45 cm from its piece jumps back into it. No spray can cross the deck | Free drops, with a fixed most |
| `surface.wesl`, `wet *= outside` | Corners and seams stay dry, though water runs there first. Meant for rain | For rain only |
| `take.rs`, `TOUCH`, `DRIES` | At most 1 ml sticks in a step, it never runs down, and the wettest wall is dry in a minute | More at once, runs down, dries slower |
| `skin.wgsl`, `even` | Evening out is the dearest step of the loose water: 2 to 2.6 ms. It works widest where water lies, which is smooth already | Skip it there |
| `golden-left.look.ron` | The four `seas_` scenes and both `target` ones still shaded corners in three directions. The others changed to one yesterday, with no difference to be seen | **Changed.** About 0.5 ms, measured in another scene |

## Speed: what is not to blame
- **Dots.** A battle of 400 men on a tiny picture still takes 14.8 ms, of 19.5. Three quarters don't depend on dots or on Gemini's drawing tricks: men, ropes, passes over everything.
- **Haze, rain, shadows, mirror, surface noise, corner shading:** 1 ms or less each in that battle, too small to tell from noise.
- **The sea** is the dearest effect: 5.6 ms there, 4.7 in the storm.
- **The huge battle:** 25.5 ms without a single man. So it is not only men; 17 ms go into preparing the ships' own pieces. Being looked for.
- **3.5 ms for the last steps** (building up, glow, sharpness) in every scene, whatever is in it. In work.

## Gemini's claims
| Claim | |
|---|---|
| Water appears on deck without a path from the sea | **True**, the best find of the round |
| Jelly ridge, 45 cm leash, gray smudges, dry corners, no runs | **True** |
| Flat foam, projected at a slant | **True** |
| Old spray costs 1.5 to 2.2 ms | **Was true.** 1.2 since the cheaper spray |
| Beads at a third of the size save 0.6 to 1.2 ms | **No.** 0.3, measured |
| All its fixes together make it 1 to 2 ms faster | **Not shown.** Expect about even: the additions are guesses, the savings are about 1.2 for spray and perhaps 1 for evening out |
| Ribbons instead of beads for falling water | Only if fuller beads and murkier water fail. It would be one more system |

## Order
1. Wetness from the new water, contact line, murkier water (in work).
2. Falling water keeps its body: beads stay together, hide what is behind them, and start outside at the rail. With it the level only for water that has come to rest, and no skirts.
3. Free drops, then **the old spray off**. If the picture isn't better without it, 2 isn't done.
4. Film to `@saaf1`. After a yes, delete the old: about 7,000 lines.
5. Then sound, a shudder of the ship, men who brace.
