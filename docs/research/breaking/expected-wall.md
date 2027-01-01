# Expected answers for part d (the wall on land), written before any code

It goes on from [expected-blows.md](./expected-blows.md) and keeps what that fixed. The numbers for a test are in [expected-wall.ron](./expected-wall.ron). Where a table here is shorter, the file counts.

**What kind of line:** **hard** = a law, no tolerance beyond rounding (1e-6 of the whole, unless said). **number** = with its range. **look** = judged on film.
**Where from:** **S** = a source found by search, read **only as an excerpt**, as all pages were blocked here. **D** = Didion's formula for round shot, constants from memory. **M** = other things from memory. **E** = my own sum or estimate.
**Taken as given:** brick 21.5 x 10.25 x 6.5 cm, 2.6 kg, 1,800 kg/m³, crushed at 20 MPa, bent at 3, 75 J/m² (all M). Stone as in its file. 20 cm and 50 cm stones are cubes of 20 and 312 kg. Mortar 0.08 MPa pulled, 0.11 slid ([the plan](../../specs/BREAKING.md#what-to-hold-it-against)); [the bench](../../../scenarios/bench.pieces.ron) has 0.1 and 0.2, so say which one a scene uses.

## 1. How deep
Scene: one thick block, one square blow. All **number**. In cm, the middle in brackets.

| Ball | Speed | Brick | Stone wall |
|---|---|---|---|
| 2 kg, 8.1 cm | 100 | 3–10 (5) | 2–8 (4) |
| 2 kg | 320 | 21–45 (33) | 21–42 (28) |
| 5 kg, 11.2 cm | 50 | 0.7–5.6 (1.7) | 0.5–4 (1.4), fixed before |
| | 100 | 4–14 (6.5) | 3–10 (5.5), fixed before |
| | 320 | **28–58 (43)** | 28–55 (37), fixed before |
| | 395 | 36–76 (56) | 35–68 (47), fixed before |
| 10 kg, 13.7 cm | 100 | 5–18 (9) | 4–13 (7) |
| | 320 | 37–78 (58) | 37–73 (49) |

**How good is this?** D alone gives 51 cm for 5 kg at 320 in brick. Three things to hold it against:

| Shot into brick | Really | D for brick | Says |
|---|---|---|---|
| 24-pounder, very near (about 500 m/s, M) | about 3 ft; 3 to 3.5 ft for single first shots (S) | 107 cm | D is right, or 15% too deep |
| 10-inch smoothbore, 58 kg, 1,740 yards, 1862 | 33 cm (S) | 53 cm, at about 190 m/s (E) | D is 1.6 times too deep |
| 8-inch, 31 kg, about the same range | 28 cm (S) | 36 cm, at about 165 m/s (E) | D is 1.3 times too deep |

So I take 0.55 to 1.15 times D, middle 0.85. The speed on arrival in the last two rows is my sum from air drag, and the balls may not have struck square. Brick is not much softer than a rubble wall: at 320 m/s a ball goes at most twice as deep, in the middle 1.1 to 1.4 times.

**"Brick lets balls in 1.4 to 1.7 times too deep": likely right, if it was held against D.** I didn't look at how the code does it. But if the push back is a fixed share of the crushing strength, 0.54 as it is for stone (43 / 80), a brick of 20 MPa gives 1.65 to 1.8 times D at 320 to 395 m/s and one of 25 MPa 1.5 to 1.6. **If it was held against the rubble wall, it is wrong:** 1.4 to 1.7 times 37 cm is 51 to 62, mostly inside my range for brick.
**Likely cause:** the push back grows much slower than the strength. D has 31 MPa for brick and 43 to 54 for stone, while strength goes from 20 to 80, so a power of about 0.25 to 0.4. The known formulas for concrete use the square root (M). One power for all that shatters would be general; a number for brick alone would not.

**Doubt:** D's "stone" is a wall with joints. One solid block of hard limestone would let the same ball in only 13 to 20 cm by a concrete formula (M). Part a fixed 28 to 55, so a test should keep that, but don't call it a solid block.

| One blow, pickaxe of 2.5 kg at 10 m/s, 125 J | Depth | Why |
|---|---|---|
| Stone | **3–15 mm (7)**, bounces or sticks lightly | Two ways agree: cutting rock takes 20 to 30 J for each mm (S, machine picks), so 4 to 6. And a cone of 40° into a hardness of about 1 GPa (M) gives 10 |
| Brick | **8–35 mm (16)**, often splits it | The same with 0.2 GPa (E) |
| Lime joint | 3–10 cm, sticks | E, weak |

**"2 to 5 times too deep into stone": plausible.** With 44 MPa, what a *ball* meets, this pick would go 27 mm in, 4 times my middle. A narrow tip meets hardness, ten times as much and more, because the stone around it can't give way.

## 2. When it cracks through
**Number**, all weak: I found no measured energy for a brick. Scene: one brick or stone on a hard floor, and one in the middle of a wall; energy goes up until it parts in two.

| Least energy for one blow, J | On a hard floor | In the wall |
|---|---|---|
| Brick | 5–100 (25) | 15–200 (60) |
| Stone, 20 cm | 120–2,000 (500) | 200–2,500 (700) |
| Stone, 50 cm | 3,000–40,000 (12,000) | 4,000–50,000 (15,000) |

- **Floor of all sums, hard:** never less than toughness x torn face: 0.5 J for a brick across its short way, 2.4 J for 20 cm, 15 J for 50 cm. The real need is 50 to 1,000 times that, because the crack has to start first, and most of the blow goes into crumbs and bounce.
- **Where the middle comes from (E):** a push that splits is about 1.6 x pull strength x face: 21 kN for a brick, 380 kN for 20 cm. Reaching that under a hammer's round face costs 12 J and 700 J. Limestone blocks of 0.2 to 5 m³ dropped 8.5 to 23.6 m, so 80 to 230 J/kg, lost half their mass in pieces (S). 20 cm at 500 J is 25 J/kg, 50 cm at 12 kJ is 38.
- **A bigger stone of the same kind always needs more energy** (hard), from 20 to 50 cm 8 to 60 times as much (number).

| Striker | Brick | 20 cm | 50 cm |
|---|---|---|---|
| Sledge, 5 kg at 10 m/s, 250 J | **one blow, always**, in the wall 1–2 | 1–10 blows, rarely the first | never in 10. Men use wedges (M) |
| Ball, 5 kg | from 1.5–9 m/s | from 7–32 m/s | from 35–140 m/s |
| Falls on hard stone itself (on soil 2–10 times as high, or never) | from 0.4–4 m | 1–12 m | 1–13 m |

- **Free, with nothing behind it** (hanging, or on soft ground): part of the blow only moves it. What is left to break with is the blow x M / (m + M), M being the piece (hard, if nothing bounces). A sledge on a loose brick: 34%, so 85 J, still breaks it. On a 50 cm stone 98%.
- **Lying across two supports, struck in the middle:** a brick breaks at under 15 J (E: bending alone stores 0.1 J, the rest goes into moving it).
- **Before it cracks, a dent:** a sledge with a 5 cm face leaves 2–8 mm in a brick (E: 250 J at 20 to 40 MPa). The 16 mm of today is too much *and* leaves it whole.
- **Repeated blows** (number, E): below a tenth of the least energy it only makes dust, for ever. At half of what one blow needs: 2–8 blows. All together never less energy than half of the one blow, and up to 10 times. A crack never heals (hard).
- **Above the need:** two or three big pieces near it, 4 or more at 5 times as much, small bits at 50 (look). At most 2 to 4 are real, by rule 7.

## 3. Wider than one piece
**Must hold whatever the sharing. All hard:**
1. Energy: what all pieces took + what they fly with + what the striker keeps ≤ what it brought.
2. Momentum: what the striker lost = what the pieces and the ground got. What a piece holds on to can't get more than its fastenings bear for that time.
3. What flies ahead of the striker isn't slower than the striker behind it. So if all struck pieces go along, the striker keeps at most v x M / (M + struck mass).
4. **Narrower than the piece and wholly on it: the same as today, to the bit.**
5. A piece that isn't touched gets nothing. One touched by 1% of the width gets a small share, never a full one.
6. What weak pieces leave over goes to the strong ones. All of it can't go into one piece while others are struck too.

**Number:** one plank 1.2 m wide against eight of 15 cm, same thickness, same hold for each m: energy taken within 15%. Moving the striker 1 cm along: under 10% change. Cutting every piece in two halves with no fastening between them: within 15%. Bricks at the rim are held by joints, so there more joints may take more.

Car front: 1.8 m wide, **0.5 m high (my guess, the order gave none)**, 1,300 kg. Wall: one leaf of 10.25 cm, or 21.5 cm. Fence: pine planks 15 cm wide, 2.5 cm thick, 1.8 m high, on two rails. Speed left in m/s:

| Striker | Struck | One leaf | 21.5 cm | Fence |
|---|---|---|---|---|
| Car, 5 m/s | 48–80 stretchers, about 170 kg (a leaf) | 2–4.4, through | 0–3.9, either | 3.6–4.85 |
| Car, 10 | as above | 6.5–8.9 | 3–7.9 | 8.8–9.7 |
| Car, 20 | as above | 14.5–17.7 | 10–15.8 | 18.5–19.4 |
| Ram, 60 kg, 30 cm square, 5 m/s, 750 J | 8–15, 17 kg | 0–3.9, through in 1–3 blows | 0–0.5, through in 3–15 (E) | 2–3 planks, 0–4.5, either |
| Crate, 200 kg, 1 m wide, falls 3 m, 5.9 kJ | 4–5 bricks on the top of the wall; 7–8 planks of a floor | top 0–2 rows let go. The wall isn't crushed | | the floor breaks (E) |

- The upper ends are the momentum law with only the struck bricks; the lower ends count the wall around that goes along, 2 to 3 times as much, and rubbing. Mortar itself costs next to nothing: about 10 J/m² (M).
- **Check from outside (S):** a 73 kg stone ball broke through a wall 1 m square, one leaf thick, from 500 J on. Other trials in the same paper: cracks at 4 to 17 kJ, breach above about 4.4 kJ. So the car at 5 m/s (16 kJ) goes through one leaf, and **never bounces off one brick**.
- Share: by the struck area of each piece when all are alike. Bricks inside the front fly about as fast as the car, the rest of the hole is a ragged line along the joints, mostly wider than the car (look).
- **A blow needs a height as well as a width here.** One `wide` can't tell a car front from a plank edge.

## 4. A ball through a wall in lime mortar
Scene: a wall 4 m long and 2.5 m high, the 5 kg ball strikes square at 1.5 m. Half a stone counts as a stone. All **number**.

| Wall | Speed left | Pieces out | Hole in front / behind |
|---|---|---|---|
| Stones 40 x 20 x 20 cm, one thick, 320 m/s | 130–250 (187) | 1–7 (3) | 11–45 / 20–90 cm |
| One leaf of brick, 320 | 230–300 (262) | 1–8 (4) | 11–35 / 11–50 |
| Brick 21.5 cm, 320 | 126–254 (199) | 3–20 (8) | 11–40 / 20–80 |
| Brick 33 cm, 320 | 0–206 (128) | either | wider behind, if through |
| Stone 60 cm, 320 | 0–23, nearly always stuck | 0–3 in front, 0–2 behind | crater of 2–4 balls |
| One leaf of brick, **50 m/s** | 0–33 | 1–6 | the brick goes, though the ball is only 2 cm in |

- **The last row matters:** the depth alone says "stuck". But the ball brings 6 kJ and mortar holds a brick with about 6 kN (all four joints, slid), so the brick is knocked out whole. Its speed with the ball is at most 250 Ns / 7.6 kg = 33 m/s (hard, without bounce).
- **Behind is at least as wide as in front** (number, 0.9 or more). The pieces are counted by me from hole sizes, nobody counted them in a source.
- **Speed of what flies:** all their momentum ≤ what the ball lost, 5 kg x 133 m/s = 665 Ns (hard). A stone of 40 kg: 3–16 m/s.
- **Where it ends up:** it needs 0.55 s to fall 1.5 m, so at most 9 m behind the wall before it rolls, most within 5. At least 70% of the mass behind, little in front, nothing more than 3 m in front (crumbs don't count).
- **Above the hole:** 0–3 more stones fall, as the stones beside carry those above. A hole three stones wide drops a triangle at most as high as it is wide. Under rule 5.1 alone fewer fall, also none: right for part d.
- **What hung only on those falls** (hard): hang one stone or a shelf only on the struck stone. It comes loose in the same step or the next, with the motion it had, and falls 0.5 x g x t² (within 2%) until it lands.
- **Nothing floats** (hard): every piece of the wall reaches the ground by fastenings, and every loose thing touches something below it, within 2 cm. One exception is known, a stone that hangs under a plank that lies on it: part e.
- **After 10 s** (hard limits, my choice): no loose thing faster than 1 cm/s or 0.05 rad/s, none moves over 1 mm from second 10 to 20, none lies under the ground. All mass is there: wall + loose + crumbs = before, within 1e-6, less the bits that rule 7 takes away.
- **Second ball through the same hole:** loses nothing if it touches nothing (hard). **No blow:** the same wall for 10 s: no piece moves, no fastening lost (hard).
- **Look:** single stones and a burst of dust behind, a crater in front. The edge follows the joints. Not a neat round hole, not the whole wall.

## 5. The cart
Scene: 200 kg, four wheels on joints, rolls at 3 m/s on flat ground. A side board of oak, 1 x 0.2 x 0.03 m, 4.3 kg, is struck.

| What | Expected | Kind |
|---|---|---|
| Board taken off by an order, no blow | It keeps the cart's 3 m/s. The cart's speed changes by 0 in that step | hard |
| Any blow | Change of the cart's speed ≤ mass x change of speed of the striker / mass of the cart left. What the board flies off with comes off that | hard |
| Ball, 5 kg at 320, from the side | Leaves with 305–312. It loses about 57 Ns: the cart gets at most 0.3 m/s, sideways, where the wheels hold it. Ahead it still goes 2.9–3.05 m/s. From the front: it slows by 0–0.3, never turns back | number |
| Sledge, 5 kg at 10 m/s, from the front | At most 0.26 m/s, or 0.52 if the sledge bounced fully | hard |
| Board | Off, or broken with a stub left. It flies to the side the blow went, then lies still within 10 s | number |
| Wheels | All four joints there after 10 s, no gap over 1 cm, they turn as fast as the cart rolls (within 5%), and it still rolls straight, within 5° | number |
| Strike a wheel's own fastening | Only that wheel comes off, the cart tips to it. Shows that wheels aren't just left out | look |

**Hard:** the heaviest part stays the cart and keeps its name. In the step itself momentum of cart + board + striker is kept within 1e-6; afterwards the ground takes part too.

## 6. What holds always
All **hard**. Scenes: the ball and the car on the two walls.
1. Twice the same: the same to the bit, also after saving between blow and fall, and after loading.
2. The scene mirrored left to right: the mirrored answer. Breaks, pieces out and speeds within 1e-6 in the step of the blow. Who wins a tie by piece number may differ, and after the fall only counts and rough places (20%) can be asked, as tumbling is chaotic.
3. Turned by 90° or moved by 1 km: the same pieces, speeds within 1e-3, as big places round worse. Later as in 2.
4. Pieces or fastenings in another order in the file: the same pieces broken and out. The bits may differ, as sums round otherwise and numbers of pieces change.
5. **Harder is never less,** same striker, same place: energy taken by what it meets, depth and speed left after going through. **Not for the count of stones out:** a fast ball may take fewer than a slow one. Nor how far a wall falls.
6. Heavier at the same speed: never less deep, never less speed left. Stronger mortar: never more stones knocked loose *by the first blow*. Thicker wall: never more speed left.
7. Just enough to get through: speed left near 0. No jump over 80 m/s for 1 m/s more.
8. Zero energy, or passing 1 mm beside: nothing at all changes.
9. Two blows in one step on different places: the same pieces as both alone, at least. In either order the same. A second wall 50 m away changes no bit.
10. No name of a striker or material in the code. A made-up material between brick and stone lands between them.
11. The limits of rule 7 hold, and what waits for its turn is done later, never lost.

## What I don't know
- The energies of section 2 can be wrong by a factor of 3 either way. Cheapest real check: drop a brick on concrete from 1, 2 and 3 m.
- Pieces out and hole sizes come from no source. Films of demolition by hand would do for bricks. How deep a ball goes into one solid block: no source either, and real cast iron bursts on hard stone.
- Speeds of a pickaxe and a sledge, 10 m/s, are from memory. A light hammer at 10 m/s is in a source.

**Found by search, excerpts only:** [near shots, Fort Pulaski report](https://civilwar.com/official-record/574-fort-pulaski-new-orleans/155387-162-series-i-volume-vi-serial-6-fort-pulaski-new-orleans.html) (its table is garbled, 8 and 10 inch are read from it), [13 inches, also there](https://www.nps.gov/articles/000/rifled-cannon.htm), [3 feet very near](https://miniatures.de/parapet.html), [stone ball on brick walls, 2024](https://doi.org/10.3390/geosciences14090226), [dropped limestone blocks, 2021](https://doi.org/10.1007/s10346-021-01837-9), hammer of 1.1 kg at 10 m/s: US patent 8,534,643. The 20 to 30 J per mm come from a study of picks in rock whose page I couldn't tell for sure.
