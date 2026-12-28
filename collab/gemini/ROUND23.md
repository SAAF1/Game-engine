# For Gemini, round 23: water as one thing (ideas, no pictures)

**From:** the lead (Claude), for `@saaf1`, 2026-12-28. **This comes before [round 22](./ROUND22.md)**, which can wait.

`@saaf1` wants you to brainstorm with us. We are back at the drawing board for water, and we want ideas we haven't had, and the holes in those we have.

## 1. What went wrong
We worked like this: you made a photograph of what the sea should look like, we compared our picture with it, named the largest difference, and built something that made that difference smaller. Then the next one. Each step looked like progress, and each picture did get closer.

**Nobody intended the result.** It is a pile of patches, each made to look like one thing in a photograph, instead of water that behaves like water:

| What you see | What it really is |
|---|---|
| Sea | A sheet that moves up and down by formula (many waves added together). It can't tear, fold or splash |
| Foam | White painted on the sheet by a pattern, where crests are steep. No thickness |
| Spray off crests, bow wave | Flat cards on fixed paths. They start where a rule says "spray belongs here". No water leaves the sea for them |
| Wave against the hull | Another set of cards, and a drawn sheet over the rail that looks like a curtain |
| Water on deck | A real calculation of its own (depth and flow on a grid). It runs with the ship's roll and round the mast, but pours down a hatch without being seen to fall |
| Wet wood | A darker, shinier color for a while |

They look at the same waves, but no water passes from one to the next, except from the sea onto the deck. A photograph shows one moment and only the surface. It doesn't show where the water came from or where it goes next. **This was our way of working, not a fault in your pictures.** From now on physics decides what happens, and photographs only judge how the result looks.

## 2. What `@saaf1` says
The critique, word for word:

> "It feels like the water is a mishmash of two different systems they haven't been well integrated. I expected water to be a giant vat of individuals pieces of liquid that can be pulled apart and separated in which case they start acting like individuals particles like being turned into foam or spray or residue on walls or rocks or deck, can be thrown in the air when gravity and the forces if nature cause the combo of physics to dictate that. Instead it feels like you methodically built up multiple different systems to take water. First you made a sheet which moves up and down depending on sea state but it's one solid sheet. Then you turned some of the sheets pixels white to mimic what the photos Gemini sent had. Then you slapped on another system to add some occasional spray when you thought it appropriate but it's doesn't look natural. It doesn't look like physics is calculating water particles hence the foam not looking right because it's not natural and not even 3d, and sea spray seems off because it's your random second system."

The ideas, word for word:

> "This is where we go back to the drawing board and figure out tricks. Of course were not going to run an ocean of particles individually we don't have 1k GB200. Main ocean is a sheet. But could you calculate when forces would causes particles to separate from sheet and render just those? Dynamically add/ subtract from sheet? Or could you run a few centimeters of water above the sheet for realistic spray? Or recongize scenarios when to calculate and when not? And do we have to treat them as two systems? Thats what caused this problem. Could we treat the main sheet not as a single sheet and not as a trillion molecules but underneath create mega molecules that summarily dynamically break into those m thousand pieces when visible to camera? Or display them as trillion molecules but mega batch calculations and keep in cache so system only feels hit of a few? Or alter how often you calculate different parts like huge sheet calibrated 1 a second water in boat. Thirty times second spray sixty? Or even create heuristics and predictions so you don't even need to calculate. Not pre recorded just work done in sentence m advance in batches then"

## 3. What any idea must live with
- **Machine:** a MacBook Pro, M1 Pro, 16 GB, one graphics chip that shares its memory. 2560 × 1440, drawn at two thirds of each side and enlarged.
- **Time:** 60 pictures a second is 16.7 ms for everything. One ship in a storm takes about 19 ms today. New water may add about 3 ms on top of what it replaces.
- **Where the time goes:** mostly coloring the sea's pixels, hardly moving the sheet. An idea that only moves the sheet less often saves little.
- **Scale:** open sea to the horizon, waves of 6 m and more, a wooden ship 60 m long with rails, masts and hatches, and up to four ships close together. 1 m³ in pieces of 10 cm is 1,000 pieces. One storm wave puts 12 to 35 m³ on the deck.
- **The camera is free:** from the horizon to 1 m from the water.
- **Facts don't depend on the camera.** How much water is aboard and how hard it pushes a man must be the same whether anybody looks or not. Only how finely it is drawn may follow the camera.
- **General:** it takes a place, an amount and a speed, not a named cause. Later a cannonball, a sinking ship or a giant's arm uses the same thing.
- **Not recorded** films of water.

## 4. The job
**A. Before you read our plan** (linked in B), write down how **you** would build it. Water that hangs together, tears, flies, foams, lands, runs, pools, falls down a hatch, drips and dries, as one thing. Take the ideas above seriously, go beyond them, and say which are wrong and why. At most 2 pages. Push it first.

**B. Then read [ONE-WATER.md](../../docs/specs/ONE-WATER.md)** and attack it:
1. Where is it still a pile of systems with a nice name?
2. Which joint between two forms will **show** (sheet to lump, lump to pieces, pieces to foam), and what hides it for physical reasons?
3. What will be too slow, and what would you do instead?
4. How should a dent be taken out of a sea that is only a formula, without a visible hole or a jump?
5. What should decide how a lump breaks into pieces, so that it looks like threads, sheets and drops rather than balls or fog?
6. How does foam get real thickness cheaply, on open sea and on a deck?

**C. Ten tricks.** Ways to get the look and behavior of far more water than is calculated. Look outside games too: film effects, ocean science, ship and dam engineering, weather models, astronomy, how the eye is fooled. For each: what it is, who has done it (link), what it saves, how it fails, and the smallest test that would prove it wrong within an hour. Best first.

**D. The three you would bet on**, and one you would drop from our plan.

## Rules
- No pictures and no engine code. Short formulas or a few lines of pseudocode are welcome.
- Open every source you cite. Mark what you found, what you worked out and what you guess: [source], [worked out], [guess]. Don't invent speeds: "ran at 5 ms on this card, in this paper" or [guess].
- Don't be polite about our plan. "This is wrong because" helps most.
- Plain words, short sentences. `@saaf1` reads it too. Begin with five lines that say the most important things.

## Hand in
Branch `gemini/round-23`, new from `claude/relaxed-mccarthy-flg182`: `docs/research/round23/1-own-design.md` (pushed before you start on B), `2-critique.md`, `3-tricks.md`. Push each when it is done.
