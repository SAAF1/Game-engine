# Expected: does a faster ball always send more behind the wall?
From physics only, no code read or run. Ball m = 5 kg, 11 cm. Wall 21.5 cm. "Hard" = a law. "Number" = my estimate, no source found.
P = momentum behind along the shot, E = kinetic energy behind, M = mass of brick behind, v = shot speed.

## The two balances everything follows from (hard)
- **P = m·v + (what flies back in front, counted positive) − (push of the wall's hold x its time).**
- **E = ½·m·v² − breaking − rubbing − heat of the uneven hit − motion of what flew back or stayed in the wall.**
- E is never below P² / (2 x all mass behind, ball included if it is there). Good free cross-check at every shot.

## 1. Must they never fall?
**Momentum: holds roughly, not a law.** The hold can take only force x time. Mortar bears about 8-15 kN round one brick, perhaps 60 kN round a wide plug. A faster ball is done sooner, so the hold takes a smaller share. Nearly all of m·v must come out behind, however it is shared out. Small falls are real where
- the ball stops bouncing and begins to stick or punch in (the extra from the bounce goes away);
- a wide plug gives way to a narrow punch, and bricks that flew now stay and lean on the wall;
- one brick more or less gets out: 3 kg at 2-5 m/s = 6-15 Ns.

**Energy: no law between neighbours, only a trend.** For the same momentum, energy depends on how much mass shares it. A ball and its plug leaving together keep only m/(m+M) of the shot: one brick 62%, two 45%, eight 17%. So *one more brick flying* lowers E although P hardly changes.
- Plug to punch: normally E goes **up**, as the ball keeps its speed and no longer shares with everything. A big fall just there is suspicious.
- Breaking itself is cheap (15-200 J a brick) and can't make a large dip above 60 m/s. Crushing a channel is dear (kJ), but grows smoothly.

**First breach:** from nothing to something is a jump up, and is allowed. Once well above it (from 60 m/s), P must not go back to zero.
**Don't mix up:** `expected-wall.md` 6.5 calls "harder is never less" hard for the energy taken, the depth and *the ball's own* speed left. It says nothing of these sums of ball and bricks.

## 2. Dips allowed
Against the **best value at any slower speed**, not only the last step, so that small dips can't add up:

| Speed | P may be lower by | Why | E may be lower by | Why |
|---|---|---|---|---|
| under 90 | 15% | bounce lost (up to 10-15%), one brick 2-5% | 30% | second brick joins the first: 62% to 45% is a fall of 27% |
| 90-180 | 8% | hold 50-100 Ns at most, hardly any bounce | 20% | one more on 3-6 bricks: 3/(m+M+3) = 11-18% |
| over 180 | 5% | hold and one brick are 1-5% of m·v | 10% | the ball itself carries most of E, or 8+ bricks share it |

These are outer limits for an exact centre shot repeated on the same wall. Two dips that size in a row, or a dip at most steps, is a fault even if each passes.
Wider spans, from 60 m/s on (number):

| Speed times | P at least times | ideal | E at least times | ideal |
|---|---|---|---|---|
| 1.5 | 1.25 | 1.5 | 1.3 | 2.25 |
| 2 | 1.7 | 2 | 2 | 4 |

## 3. Bounds at each speed
- **P ≤ m·v + what flies back (hard).** That is not the ball's bounce alone: **bricks and crumbs thrown out in front count too.** Measure both and check the sum. Absolute limit 2·m·v for a perfect bounce with no splash; real brick crushes, so at most (number) 1.2·m·v to 60 m/s, 1.15 to 120, 1.1 to 180, 1.07 above. If nothing flies back: P ≤ m·v, no tolerance beyond rounding.
- **E ≤ ½·m·v² (hard),** less the cost of breaking. Certain cost: torn mortar and brick, 1-20 J, so nearly nothing. Likely cost: pushing bricks out, with rubbing, 50-1,000 J; shattering 15-200 J each; crushing a channel right through 2.1 litres at 20-30 MPa = 40-60 kJ, half of that if the back bursts out early. By depth formulas the ball loses 95-215 kJ at 320 m/s, sharing with bricks included.
- **The larger loss is the uneven hit, not breaking.** Ball and bricks leaving as one: E ≤ m/(m+M) of the shot (hard). With a little bounce (0.3) and one brick: at most 66%.
- **Gravity adds:** a brick falling 1.5 m gains about 40 J. Measure at the moment of leaving or take the fall off; at 30 m/s it matters.

## 4. Table (number): low / middle / high
| v, m/s | m·v, Ns | P behind, Ns | Shot, kJ | E behind, kJ |
|---|---|---|---|---|
| 30 | 150 | 0 / 100 / 180 | 2.25 | 0 / 0.4 / 1.5 |
| 60 | 300 | 100 / 250 / 360 | 9 | 0.3 / 1.8 / 5.6 |
| 90 | 450 | 220 / 410 / 520 | 20 | 0.8 / 3.5 / 12 |
| 120 | 600 | 350 / 550 / 690 | 36 | 2 / 6 / 20 |
| 180 | 900 | 600 / 840 / 990 | 81 | 5 / 16 / 45 |
| 250 | 1,250 | 900 / 1,190 / 1,340 | 156 | 10 / 45 / 100 |
| 400 | 2,000 | 1,600 / 1,930 / 2,120 | 400 | 80 / 200 / 320 |

At 30 m/s either answer is right: bricks out, or the wall holds. The ball itself starts to come through somewhere at 100-200 m/s; below that mostly bricks fly.
**Weakest:** the low ends of E (they hang on how many bricks go along) and the 60 kN hold. A miss by a factor of 1.5 there is a question, not a proof of a fault. A breach of a hard line is a fault.
