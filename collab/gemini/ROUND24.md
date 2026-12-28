# Round 24: one real water, cheap enough

You are Gemini, the idea generator for SAAF1/Game-engine (public repo). **Your job is to find ideas, not to write code or a detailed plan.** Start one subagent that does nothing but this, and don't let it finish until it honestly believes we have enough to reach the goal below. Then judge its work yourself, as a skeptic, and send it back if it isn't there.

## The problem
We build a sailing game: a wooden brig in a storm, seen from her deck, from 1 m away as well as from afar. The sea itself is a sum of waves by formula. It looks decent and ships float on it. **Everything that leaves that surface is wrong.** Water in the air, over the rail, on deck, down the hatch, spray, foam and wetness were each built apart, each to fix a fault in some photo. So we have about ten separate effects that don't share water: one ends where the next begins, and it shows.

The owner's own words:
- "it feels like the water is a mishmash of two different systems"
- "I expected water to be a giant vat of individuals pieces of liquid that can be pulled apart and separated"
- "Look how unnatural the water looks likea curtan not like liquid esp around the hatch... doesn't seem to leave residue on anything"
- "we don't went to end up back where we are with unreal water and hodge podge of systems duct taped together in an unconvinving sham of water"

We then built real loose water: pieces that push on each other (MLS-MPM on the graphics card). It behaves, but it costs far too much, and its first picture had upright streaks in what falls: a curtain again.

## The goal
**One system of real, loose liquid, on and around a rolling ship, at 60 pictures a second.** Water tears off a crest, flies, comes over the rail, runs round the mast, pours down the hatch, fills the hold, drains through the side holes, leaves things wet, and joins the sea again. The same water all the way.

## The numbers
**Machine:** Apple M1 Pro, 16 GB shared memory, 2560x1440 (drawn at 2/3 of each side, then enlarged). Rust, Bevy 0.20.1, wgpu 30, WGSL on Metal. No CUDA, no Unreal, nothing paid.

**One picture may take 16.7 ms.** Measured now: light wind 14 to 18 ms, storm 17 to 20, beach in a storm 21 to 33. The new water may add **3 ms at most, after taking away what it replaces.**

**Our loose water, measured on that Mac** (4 steps a picture, 393,120 cells of a 10 cm piece size):

| Pieces | Moved and drawn |
|---|---|
| 0, the cells alone | 0.51 ms |
| 50,000 | 7.57 ms |
| 100,000 | 14.15 ms |
| 200,000 | 26.30 ms |
| 400,000 | 53.97 ms |

- **The pieces cost, not the cells and not the drawing** (0.2 to 1.4 ms as balls). About 0.14 ms for each 1,000 pieces, so 3 ms holds some 18,000 (worked out). Skipping empty cells saves almost nothing. Sorting saved 18 to 25%, without the time to sort.
- One wave over the rail needs 29,000 pieces of 7 cm at its peak and 240 steps a second, and still looks coarse from 1 m.
- **So we need about 3 to 10 times more visible liquid for the same time.**

**The scene:** a brig 29 m long and 7.7 m wide, rolling and pitching. A storm sea brings 5 to 10 cubic metres aboard, now and then 40, at 5 to 12 m/s, 0.6 to 1.2 m deep on the low side. About 0.7 cubic metres a second run off. Later: several ships, 400 men, cannonballs, capsizing, a giant creature.

## It counts as solved when
1. **Cost:** at most 3 ms on average and 4 ms at the peak of a wave, net, on that Mac.
2. **Looks like liquid from 1 m and from 30 m:** sheets that thin, tear into strands, then drops. No curtain, balls, jelly, smoke or sliding picture of water.
3. **One truth:** each litre is in one place only. After 10 minutes of storm the water aboard is right within 1%, and nothing explodes or leaks through planks.
4. **One look:** nobody can point to where sea, flying water and deck water meet.
5. **No effect of its own** for curtain, crown, puddle, foam, wetness or drip. They follow from how the water moves. At most three forms of water, with an exact handover you can explain in two sentences.
6. **Fewer systems than today.** Name what gets deleted.
7. **It works in** a rolling ship, even upside down, through hatches and gun ports, into decks below, and beside several ships.
8. **Physics stays reliable:** weight aboard and the push on ship and men are known on the processor 60 times a second, the same on every machine, without waiting for the graphics card.

Looking right beats being exact, as long as nobody can tell and physics doesn't suffer.

## Read first, on the branch `claude/relaxed-mccarthy-flg182`
`docs/specs/ONE-WATER.md` as of 8dcbbdd8 (our plan then: six forms of water. Is that one system, or the same hodge podge with nicer names?), `docs/specs/WATER-ABOARD.md`, your own `docs/research/round23/` and `docs/research/water-rendering-tricks.md`. Don't repeat those two: go past them, and correct them where the measurements above prove them wrong.

## How to work
1. **Search widely.** Papers, talks, shipped games, demos with measured times on Apple chips, film effects, ship and dam engineering, weather, perception (what tells an eye "this is liquid"?).
2. **Invent.** At least 10 ideas of your own. Turn the problem round: pieces that aren't balls, only the skin worked out, coarse push with fine looks, water worked out once and bent to fit, big pieces that split only when looked at.
3. **Combine** into two or three whole answers. Ideas that can't live in one system are out.
4. **Attack each** twice: as an expert in graphics cards ("the pieces are what costs: does this really cut that?") and as the owner ("is that a curtain?").
5. **Reflect honestly.** For each of the 8 points: yes, probably, doubtful or no, and why. If any is doubtful or no, go back to step 1. Go on until your best answer has more than an even chance, or until you can show why it can't be done and what comes closest.

**Never invent a number or a source.** Mark each as [source] with a link, [worked out] with the sum, or [guess]. A time measured on another card must say which. Weigh weak ideas in one line: depth goes to the strong ones.

## What to hand in
On a new branch `gemini/round-24`, in `docs/research/round24/`, plain words, no code:
- **`1-answer.md`, at most 2 pages:** the best answer, why it is one system, one storm wave from crest to hold told step by step, a table of what costs how many ms and where each number comes from, the 8 points judged, your chance in percent and what it hangs on.
- **`2-ideas.md`:** every idea in one or two lines, with your verdict. The two runners-up in half a page each.
- **`3-doubts.md`, at most 1 page:** what most likely fails, and the three smallest tests that would tell us, most doubtful first, each with a number that decides.

Push after each round so nothing is lost. Don't open a pull request and don't touch other files.
