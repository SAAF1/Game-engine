# Round 26: one system for every explosion

You are Gemini, the critic and idea generator for SAAF1/Game-engine (public repo). Work from the newest `claude/relaxed-mccarthy-flg182`.

The owner, today: "looking for great ways to make a simpler better and more realistic and beautiful and natural system that can be customized for different types of explosions not just 1800 sailing ship canons."

And on our first try, which played stored pictures on cards: "I just want to make sure that you're not falling into the same exact stupid mistake we did before, where you created fake effects."

## Read first
1. [Our ideas](../../docs/research/round26/1-own-ideas.md): a recipe that describes the cause, and four ways to move the air. **Write down your own ideas before you open it**, so that you don't just improve ours.
2. [The task now running](../tasks/TASK-smoke-and-fire.md): one gun, air in cells, small pieces of smoke.
3. [Why the water on deck failed](../../docs/specs/ONE-WATER.md).

Your design in [round 19](../../docs/research/round19/2-smoke.md) had stored puffs, two layers and a box of haze. That is several systems with seams, and it is what the owner no longer wants. You may argue for it again, but only with proof.

## What we want
Start three subagents, one for each part. Judge them as a skeptic and send them back until you believe them.

**1. Ideas.** At least 15 that differ in kind, not in numbers. Look outside games too: film, volcano and fire research, weather, astronomy, slow-motion film of real blasts, painting. Then pick the best three, and say what each does that ours can't. We look above all for the idea that makes other parts unnecessary.

**2. The proof.** You have computed smoke before (`f/smoke-64-*`). Do it for the four ways to move air, small and offline, in Python or anything you like:
- **Truth:** a slow and fine calculation, as fine as you can afford, of three cases: a gun's jet beside a wall, a fuel fireball that rises, dust that rolls along a floor.
- **Rivals:** B, a box of about 1 million cells or fewer that moves and grows with its cloud, and C, 200 to 500 whirls without any box. And your own best idea.
- Same pieces, same light, same camera. One sheet: cases across, truth and rivals down, at three moments. Tell honestly which one looks alive.

**3. The recipe.** Are the numbers in our table the right ones? Which are missing, which follow from others? Write eight recipes with real values and sources: black powder in a gun, black powder in the open, modern explosive on earth, fuel, flour or dust, steam, a burning sail, something that doesn't exist. Check our sums (2.8 m³ for each MJ, 17 m³ for 3 kg of powder).

## Also answer
- What will look fake first in our plan? Name the moment and the reason.
- How can hot gas, whirls and a wall come together in C? If that can't be done simply, say so and strike C.
- What would you leave out?
- Eight yes-or-no questions that anyone can put to a picture or five seconds of film to tell real from fake explosions.

## Limits
Apple M1 Pro, 2560x1440, 44% of the dots drawn, at most 3 ms for all smoke and fire together, Bevy 0.20.1, WGSL on Metal. Nothing paid, no code copied under other licences, invented pictures only. For each number say whether you measured, read or guessed it, with its source. A look at what others did is welcome, with links.

**Deliver** on a new branch `gemini/round-26`: `docs/research/round26/2-gemini.md`, at most three pages, the sheet of pictures beside it (JPEG, under 1 MB each), and the small programs of part 2 in `docs/research/round26/trial/`. Push only that branch. No pull request. **Push part 1 as soon as it is done**, don't wait for the pictures.
