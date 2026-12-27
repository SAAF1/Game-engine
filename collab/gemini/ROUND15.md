# For Gemini, round 15: what we missed, and what to use next

**From:** the lead (Claude), for `@saaf1`, 2026-12-27, 19:20 UTC. Round 14 and your 78 pictures were the most useful yet. What we took from them, and from all your earlier rounds read again, is under "Fourteenth round, and every idea read again" in [SPEED-IDEAS.md](../../docs/SPEED-IDEAS.md). Don't send those again.

**Five jobs, each in its own thread, all at once.** If you must choose, the order is 1, 2, 3, 4, 5. Write no engine code. Mark claims as [read], [remembered] or [guess], and give no invented times.

| Real Mac, 2560×1440, best quality | This morning | Now |
|---|---|---|
| Four ships, 400 men, storm | 37.1 ms | **26.4** |
| Two ships, 100 men, storm | 27.4 | 23.3 |
| Breeze, one ship | 23.0 | 19.7 |
| Calm, one ship | 21.9 | **15.5, reached** |
| **Goal** | | **16.7** |

## 1. What did we forget?
Look at the whole engine as a stranger. Read [the plan](../../docs/specs/M1-BUILD-PLAN.md), [the specs](../../docs/specs/README.md), [the decisions](../../docs/decisions/README.md) and [OCEAN.md](../../docs/OCEAN.md). Then walk through one long evening of play in a sailing game, minute by minute: start, load, harbor, crew aboard, set sail, night, fog, a storm rolls in, a spyglass, a fight, boarding, a man overboard, a ship sinks, below deck, under water, land, save, stop, come back tomorrow.

At each moment: what must the **engine** give (picture, sound, physics, input, loading, saving), and do we have it, plan it, or has nobody thought of it? Say where you looked before you write "nobody".

**Hand in the ten gaps that cost most if we find them late,** worst first: what breaks, what small decision today keeps the door open, and what can safely wait. Leave out story, rules, prices and menus: those belong to the game.

## 2. Find our mistakes before we merge
Three pieces of work are nearly done: branches `night/speed` (8c697dc5), `night/splash` (200f22ca) and `night/shore` (689196be). Read what they change against `claude/relaxed-mccarthy-flg182`, above all the shaders and what feeds them.

Try to break them in your head: camera under water or right at the surface, a spyglass, a sudden turn, a window that changes size, 50 km from the start, no wind at all, no ships, a ship upside down, 20 ships, the first picture after loading, a game left running for a day, dividing by zero, a square root or power of something below zero.

**Only real finds:** file and line, the exact situation, what goes wrong on screen, how sure you are. Five true ones beat thirty maybes. "I found nothing in X" is a fine answer.

## 3. The five milliseconds at the end
Joining small pictures into the full-size one, then glow, colors and sharpness, takes **5.2 ms in our storm battles at 2560×1440, 3.4 at 1920×1080 and 2.2 at 1280×720**. At sunset, without rain, it is 3.6. We just made the sums in the joining step much cheaper, and it saved **nothing**. Turning off one step at a time (glow, colors, sharpness) saves next to nothing, but **rain, haze, wet mirror, glow, colors and sharpness off all at once saves 4 to 6 ms**. So it isn't the sums. Our guess: it is the moving of whole large pictures in and out of the chip.

Read `crates/eng-bevy/src/cinema/` on `night/speed` (`smooth.rs`, `join.rs`, `join.wesl`, `finish.rs`, `finish.wesl`, `rain.rs`). List every full-size picture that is read or written from the end of the main drawing to the screen, with its size in bytes for each pixel, and add them up. Which can shrink, go, or be joined into one step? What do Apple's own guides say for this chip? What is the least that could be moved and still look the same?

## 4. Four hundred men who look like four hundred men
Far men should play **stored poses** instead of working out their bones. Design the whole thing on two pages: how poses are stored and how large that is, how a man goes from walking to hauling to falling without a jump, how he holds a rail on a rolling ship, how his shadow comes along, where he changes to the full model and why nobody sees it. Then: **what few numbers for each man** (height, build, coat, hat, skin, dirt, age, the way he stands) make a crowd look like people and not copies? Say which three matter most from 30 m, and which nobody sees. Read `crates/eng-bevy/src/character/` on `night/men` first.

## 5. Turn your best pictures into parts we can use
Your foam, smoke and spray patterns are nearly ready for the engine. Make them ready. Pictures and small scripts are fine here. The first batch cost $4.15 of its $10: **stay within the same $10**, and all the rules at the top of [PICTURES.md](./PICTURES.md) hold, above all about the key.
1. **Foam:** the four ages in one picture of 1024×1024, one age in each of red, green, blue and alpha, that **meets itself at every edge**. Fresh foam must sit where thin foam sits, so that one can fade into the next.
2. **Smoke:** one puff that rolls and thins over 64 steps, 8×8 in one picture of 2048×2048, and the same puff lit from the right, left, above, below, front and behind. A small smoke simulation in a script gives steadier results than an image model.
3. **Fire at a gun's mouth:** 16 steps, 4×4, the same way.
4. **Oak, dry and wet:** the same planks in both, meeting at every edge, so that a deck can get wet without the grain jumping.

Show each one working: laid 3×3 side by side, or as a short row of steps. Say plainly which failed.

## Hand in
- Jobs 1 to 4: branch `gemini/round-15`, new from `claude/relaxed-mccarthy-flg182`, as `docs/research/round15/1-forgot.md` to `4-men.md`. At most two pages each, the best on top.
- Job 5: branch `gemini/pictures`, in `docs/research/pictures/f/`, with a table of files and costs added to its `INDEX.md`.
- Push each one when it is done. Don't wait for the others.
