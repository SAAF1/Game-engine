# Review of PR 174, head 868103ab: what one blow does to one piece

**Verdict: merge after fixes.** The core is sound: no NaN, no panic, no made energy at any sane size, smooth in speed, no per-platform maths, and no weapon or material in code. Findings 1 to 5 are small and should go in before the merge, because step c builds on them. The rest can be written down as limits.

## Findings, by importance

**1. Shallow dents are far too shallow: the first step of the sum is too coarse.** `blows.rs:232`. For a ball the first step is 1/16 of its radius, and the area is taken in the middle of that step, also when it stops at 1% of it (`:250`). I ran the same sum with 200 times finer steps (`fine.py`):

| | The code | Fine steps |
|---|---|---|
| 5 kg ball on oak, 1 / 3 / 10 m/s | 0.19 / 1.71 / 8.40 mm | 0.68 / 2.39 / 8.57 |
| 5 kg ball on steel, 3 / 10 / 30 m/s | 0.023 / 0.26 / 2.34 mm | 0.25 / 0.92 / 2.86 |
| 5 kg ball on stone, 1 / 3 m/s | 0.06 / 0.58 mm | 0.44 / 1.38 |
| Hammer 0.5 kg, 25 mm, on steel, 3 m/s | 0.043 mm | 0.156 |

Ten times wrong on steel at 3 m/s, and within 2% from about 1/7 of the radius on. It also breaks the expected rules: "wider never deeper" (up to 1.29 times deeper on sand, 0.8 kg at 1 m/s) and "denser never deeper" (1.16 times, 10 g and 30 cm wide). With fine steps both faults vanish (`t.py`). *Fix:* start with a much smaller step and let it grow, and test one slow ball against sqrt(E / (pi r H)).

**2. A blow can reach the far side, "bounce", and leave a piece of thickness 0, which the next blow refuses.** `:250` caps the depth at the thickness, `:229` asks for one radius more, `:294` calls it a bounce. A 5 kg ball on 10 mm steel gives `Bounced, depth 0.01 of 0.01` over the whole range 81 to 164 m/s, and on 10 mm oak from 7.3 to 14.3 m/s. At 120 m/s it springs back at 18 m/s. The next blow on `thick - depth = 0` is `Err("a struck piece needs a face, ...")`. BREAKING rule 2 says the next blow starts at the bottom of the last one, so step c meets this at once. The helper `chop` in the tests would panic on it. *Fix:* say what the marks may subtract, or let what has nothing left be `Through` for the next blow. Test: hit until it is through, with a round thing.

**3. `strength.along` says it is for bending, but holds crushing, and for stone there is no place for the right number.** `:16-18`, material files. Only bending reads it, in c, c2 and e. See the table of values. Oak's own source in the repo (`round18/2-breaking.md:49`) has 113 MPa in bending, and 60 in crushing along the grain. The file took the 60. Stone has 80, where rule 10's own table of things has 8 for a lintel. With this file rule 10 makes a lintel spring back nearly 8 times as fast and store about 60 times the energy. "What has no grain has the same twice" (`:28`) forbids the fix in the file. *Fix:* call `along` what holds in bending or pull, give the woods and stone those values and drop that sentence. No blow reads it, so nothing else moves.

**4. A blade without a clear edge silently cuts as if along the grain.** `:280`, `map_or(0.0, ..)`. Edge (0,0,0), or an edge along the flight: axe 25.3 mm deep and split by 35 cm, against 11.2 mm and 0 across the grain. Turning the edge 1e-12 off the flight flips between the two, so that is a jump. A bodkin with a zero edge goes through 10 cm of oak and splits it over 2 m; with an edge it sticks at 7.6 cm. *Fix:* refuse a zero edge unless it is a ball, and pick one answer, across the grain, when it lies along the flight.

**5. The test on sharpness.** See the open question below.

**6. Grazing jumps between "stops dead" and "keeps nearly all".** `:292-304`. In 1 m of oak a ball at 320 m/s sticks at 80.1 degrees (127 mm, 0 m/s left) and flies on with 299 m/s at 80.2 (56 mm). For edges it is worse: the hand axe at 81 degrees stops dead in 1.7 mm of oak and loses all 50 J. At 82 it keeps 10.6 of 11.2 m/s. A sword at 20 m/s stops dead at 86 degrees in 1 mm. The expected answers say "never stops dead because it only grazed" (rule 8). The test only tries a ball. The cause is that `held` is one bluntness, so next to nothing for an edge. *Fix or write down:* fade the speed along the face with depth. Not needed for c, but before anything swings a blade.

**7. The piece has no width.** `Struck` (`:102`). A car front of 1.7 m on one brick meets 1.7 m of brick: it bounces back at 2.8 m/s and all 127 kJ are gone. With `wide` cut to the brick (21.5 cm) it goes through and takes 22 kJ. That is a factor of 5.6 that depends on the caller. A mast across a plank has the same trouble. *Fix:* either `Struck` gets a width across, or the doc of `wide` says "never more than the piece".

**8. Only local crushing exists. Nothing bends or cracks through.** Fine for this step and mostly said in the spec, but `Shatters` suggests more ("all at once, into crumbs"). Its toughness hardly counts, and a pane or a tile is only dented (see the table). c needs the push of the blow to judge bending. It can use `taken / depth`; say so in the README. For d: stone never reports a crack.

**9. Thin points fly out of a board.** `:229`: a blade counts as through one *bluntness* past the back, long before its thick part. An arrow (50 g, 50 m/s) leaves a 10 mm pine shield with 49.1 m/s and loses 2 of 62 J. Real arrows mostly stay in the board or lose a large part. My estimate is 10 to 30 J, so 5 to 10 times too easy. The comment "Something round is through when its widest part is" isn't true for a blade.

**10. Bad files.** Missing, unknown and doubled fields, wrong kinds, NaN and negative numbers are all refused with a clear message. But there is no upper limit: density 7,200,000, stiffness 1.13e10 or strength 18,000,000 (somebody wrote Pa) are accepted. **The files carry no units**; they stand only in the Rust. *Fix:* one comment line with units per file or in `assets/README.md`, and an upper bound for each number (30,000 kg/m3, 2,000 GPa, 1e5 MPa).

**11. "Per kind, never per material" is weaker than it sounds.** `Shatters` and `Dents` were each set on one material. `Dents` does carry over: I get 5.5 mm for a 9 mm bullet, and the BRL formula 5.6. A rifle bullet gives 37.7 mm against 22.5, 1.7 times too much. `Shatters` doesn't quite: brick of 20 to 30 MPa lets the 5 kg ball at 320 m/s 72 to 88 cm in, Didion's brick 51.

**12. Style.** `0.8 * r` (`:187`), `/ 16`, `/ 64`, `wide * 1e-3` (`:232-235`) and `0.9` (`:295`) have no reason given. `spring` has a hidden unit, as speed to the 3/4. The comment in `elm.material.ron`, "1.3 times oak", is about depth, but reads as strength, which is lower than oak. `held` for `Splits` and `Tears` is 0 when `blunt` is 0, so a perfect edge can never bounce. No dead code; `stiffness` and `strength.along` are unread, and the first says so.

## Safe and the same everywhere
- 760,500 odd blows: masses and speeds from 0 to 1e300, widths up to 1e160, thickness 1e-300 to 1e300, square, slanted and grazing, five edges, four materials. No panic and no NaN. `taken` is infinite only when the energy itself overflows (for example 1e150 m/s), and above about 1e154 m/s it answers "bounced, nothing taken". Not worth more than an upper bound.
- Zero mass or speed: nothing happens. Zero thickness, zero face or grain: refused. Zero edge: see 4.
- Energy: taken + left = came within 1e-6 everywhere it is finite, never more out than in.
- Speed swept in steps of 0.1% from 0.5 to 1,000 m/s, 8 materials, 3 blows, 4 thicknesses: depth never goes down and changes by at most 0.6% a step. There is one jump at the moment of getting through: from springing back at up to 0.28 of its speed to going on slowly. That is allowed.
- Platform: only `+ - * /`, `sqrt`, min, max and `powi(2)`, and glam's plain f64 vectors. All exact by IEEE, no `powf`, `exp`, `sin`. The standard library doesn't promise the bits of `powi`; for 2 it is one product. The crate uses it elsewhere, so no objection. By reading only: I ran on Linux.

## My unlike blows (materials not in the repo written as text)

| Blow | The model | Real life | Off by |
|---|---|---|---|
| Arrow on a pine shield, 10 mm | Through, 50 to 49.1 m/s, 2 J | Stays in it, about 10 to 30 J (estimate) | 5 to 10 times too easy |
| Bodkin 75 J on 1.5 mm steel | Through, 37 J | About 55 to 80 J (memory) | up to 2 times |
| Sword 20 m/s on held canvas | Cuts, 3.5 J | Cuts | fine |
| Car 50 km/h on a 10 cm brick wall | Bounces back at 2.8 m/s | Goes through | **absurd**, finding 7 |
| Pickaxe 121 J on hard limestone | Stuck at 29 mm | About 5 to 15 mm (estimate) | 2 to 5 times too deep |
| Fist 3 kg, 8 m/s, on a 4 mm pane (50 MPa) | Bounces, "4 of 4 mm". Through only above 10 m/s and 177 J | Breaks at 3 to 5 m/s | **absurd**, at least 5 times the energy |
| Pebble 5 g, 30 m/s, on that pane | A dent of 1.6 mm | Cracks | **absurd**, finding 8 |
| Hailstone 2 cm, 20 m/s, on 0.5 mm steel | Dent of 0.09 mm (fine steps 0.13) | A faint dent | fine |
| Mast 2 t at 10 m/s on a 75 mm oak deck, end on | Through, 6.7 m/s left | Plausible | fine |
| The same mast lying, 4 m wide | A 16 mm dent, bounces at 1.5 m/s | Breaks planks by bending | needs rule 5.3 |
| Rifle bullet 840 m/s on 40 cm of sand | Through, 138 m/s left. Stops at 61 cm | Stops in about 15 to 40 cm, as it tumbles and bends | 1.5 to 4 times too deep |
| 9 mm bullet on pine | 32 cm | About 20 to 30 cm | fine |
| Fist or football (25 m/s) on 0.5 mm canvas | Through, 6 and 28 J | Mostly caught: canvas gives way | absurd for soft and slow things, as nothing bulges |
| Sledge 250 J on a 10 cm brick | A 16 mm dent | Breaks | finding 8 |

No number hides a weapon. The faults come from what the model leaves out: bending, cracking, a striker that is soft, and the width of the piece.

## The open question: is a ball deeper than a slightly sharper edge?
**The author is right, and it is no fault of the model. But the stop at a fifth is a rule of thumb, and the test should say something else.**

- The blow is a rounded bar of fixed total length `wide`. Making it rounder does two things: the radius grows, and the straight part, `wide - 2 blunt`, shrinks to nothing. For a shallow dent the area is about (W - 2r) x 2 sqrt(2 r d). That is greatest at **r = W/6**. Beyond it there is less edge to carry the blow, so it goes deeper.
- A sum by hand from hardness gives 4.5 mm for the ball (code 4.3) and 3.2 for the edge of 1.5 cm (code 3.2). It isn't the coarse step either: fine steps change these by under 1%.
- **Shallow only.** With fine steps the least depth lies exactly at a sixth for the shallowest dents, on stone, steel, oak and cloth alike. It moves to 0.2 to 0.3 as the blow goes deeper, and is gone once the blow buries it. Ball against the least of any roundness, oak: 1.9 times at 3 m/s, 1.4 at 11.2, 1.14 at 30, **1.00 at 100**. On steel up to 3.3.
- The ball always stayed shallower than the sharp edge: 0.28 to 0.82 of it, 5 materials, 5 speeds.
- "Sharper is never shallower" compared two things at once. With the straight part kept the same, it holds without exception. I tried 5 cm straight with twelve roundnesses, and plain balls that grow, on 5 materials at 6 speeds in the engine: 60 families, none turns back.

**The test should say:**
1. Same straight part, rounder: never deeper, for all roundnesses, materials and several speeds. Also: a bigger ball of the same mass, never deeper.
2. Same whole width, fast enough to bury it (oak at 100 and 300 m/s): never deeper all the way to the ball.
3. Same whole width, any speed: never deeper up to a sixth, and the full ball is shallower than the sharp edge. No fixed limit for ball against least: that ratio grows as the dent gets shallower.

The comment in the test and the third point in the PR text should give the reason (less edge left, turn near a sixth), and BREAKING.md one line that the expected rule 5 means "at the same length of edge". Leave the expected answers themselves unchanged.

## For steps b, c and c2
Brings stiffness, toughness both ways, the grain and an inside. Nothing over-built: one file, two public calls. b needs nothing more. c needs finding 2 and a word on the push (8). c2 needs finding 3. `split` is a length without a place; enough for c.

## Material values
I compared from my own knowledge, without opening sources. **Off by more than a third, for what the field says it is:**

| | File | Clear wood or stone | |
|---|---|---|---|
| Oak, along (bending) | 60 | 100 to 113 | 40 to 47% low. Fits big knotty timber |
| Elm, along (bending) | 38 | 70 to 80 | about half |
| Pine, along (bending) | 45 | 80 to 90 | about half |
| Stone, along (bending or pull) | 80 | 6 to 15 | 5 to 10 times too high |
| Across the grain: oak 18, elm 14, pine 10 | | first yield about 7, 5, 5 | 2 to 3 times, on purpose: deep crushing, set from balls. The files say so |

Densities, stiffness, both steel values, stone's 80 in crushing and 60 J/m2, and wood's toughness along are fine. Sackcloth, sand's 4.3, grain's 2 and the toughness of elm and pine across are fits or guesses, and mostly say so.

## What I ran
The 16 tests of the PR (pass, 0.5 s). Own trial tests in the checkout: unlike blows, odd input, angle and speed sweeps, 12,800 cases for heavier, wider, denser, stronger, tougher and thinner, sharpness families, damaged files, cost (5.7 us ball, 7.1 us axe: the claim of about 5 holds). `fine.py` in this folder: the same sum with fine steps, BRL and Didion. `s.py`: sharpness with fine steps. Output of the engine runs in `out2.txt`. Not run: `cargo xtask check`, Windows, macOS. Trial tests and binaries are deleted.
