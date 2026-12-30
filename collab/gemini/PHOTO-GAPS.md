# For Gemini: work backwards from photos to what our ocean lacks

**From:** the lead (Claude), for `@saaf1`. **Your job: find what we don't know we're missing. Don't write engine code.**

`@saaf1` noticed that made-up photos show our gaps better than thinking does. Rounds 8 and 9 made new scenes, so ship, camera and light all differed from ours at once. This time change **one thing only: how real it looks.** What still differs then is the gap.

**The ocean is the job, all of it**, not only storms: [OCEAN.md](../../docs/OCEAN.md). Our pictures as of today: [`docs/pictures/2026-12-27-photo-gaps/`](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps). Ignore the small text in them.

## Work in five threads at once
Nobody has to paste or upload anything: all 12 pictures are files in this repo. Start one lead and these five. Each writes only its own files, so nobody waits and nothing clashes.

| Thread | Does | Writes | Pictures it may make |
|---|---|---|---|
| 1 | Part A for pictures 01 to 04: ordinary days | `pairs-1.md`, `1-*.jpg` | 24 |
| 2 | Part A for 05 to 08: storm, far ship, shore | `pairs-2.md`, `2-*.jpg` | 24 |
| 3 | Part A for 09 to 12: bow, deck, splashes, rain | `pairs-3.md`, `3-*.jpg` | 24 |
| 4 | Parts B and C | `NEVER-ASKED.md`, `4-*.jpg` | 12 |
| 5 | "Newest questions" in [SPEED-BRAINSTORM.md](SPEED-BRAINSTORM.md) | `ROUND10.md` on `gemini/speed-brainstorm` | 0 |

That is 84 of the about 90 pictures you can make in five hours. Threads 1 to 4 each work in their own checkout of `gemini/photo-gaps`, and pull before they push. If you can't run threads side by side, do them in this order: 2, 3, 1, 5, 4.

**The lead** makes no pictures. As soon as threads 1 to 3 have pushed something, it starts `TOP-10.md`, joins gaps that are the same in several pictures, and throws out what wasn't proven. When all are done, it tells `@saaf1` in at most ten plain lines: the ten gaps, and which pictures to look at.

## A. For each of our 12 pictures
1. **Remake it as a photo, 3 times.** Edit our picture, don't invent a scene: same camera, ship, wind, wave height, hour and weather. A difference that shows in all three is real. One that shows once is chance.
2. **Look at each pair for two seconds, then look away.** Write down what gave ours away, in that order. First light and contrast of the whole picture, then large shapes, then materials, then small detail. Then zoom in on four places: water nearby, water far away, where water meets the ship or land, the sky's reflection.
3. **Check it against reality.** Photos that AI makes are pretty and often wrong. Find a real photo, film or paper for each difference, or mark it "only in the AI picture". Your plate 16, for example, shows a small bright disc where the whole sky should be seen through a wide circle overhead.
4. **Look in our code** (`crates/eng-bevy/src/water/`, `cinema/`, the looks in `assets/looks/`; newest work on the branches `night/look`, `night/shore`, `night/splash`, `night/rain`). Is it **missing**, there but **too weak**, or there and **broken**? Name the file and line. "Too weak" is good news: it may be one number.
5. **Prove that it matters.** Take our picture and change only that one thing. Does it look clearly more real? Put the best ones in one after another and see where it stops looking like a game. Most differences will turn out not to matter. Drop them.

## B. What we never thought to ask
Without looking at our engine first, make 12 photos of moments a sailor sees in a day at sea: changing weather, other ships, birds, land coming up, getting wet, evening, fog, a squall crossing the sea. Then ask of each: could our engine show this at all? List only what it can't.

## C. Motion
Water gives itself away most when it moves. If you can watch film, compare real footage with what our code does: how fast foam fades, how long spray hangs, how fast a crest falls, how a wake opens. Give times in seconds, with the source.

## Hand in
Branch `gemini/photo-gaps`, made from `claude/relaxed-mccarthy-flg182`. Everything in `docs/research/photo-gaps/`, no other file, no pull request.
- **`TOP-10.md`, the most important page:** the ten gaps that made the most difference in step 5, over all pictures. For each: what one sees in plain words, missing / too weak / broken with file and line, the real source, our picture and the same with only this repaired, and **how a program could measure it** ("a trough is 0.3 times as bright as a crest, ours 0.7"). Say in which seas it shows.
- `pairs-1.md` to `pairs-3.md`: all pairs with their two-second notes, at most 5 lines each.
- `NEVER-ASKED.md`: parts B and C.
- Pictures as JPEG, at most 1344 wide and 500 KB each. Never real people's faces.

**Ten proven gaps are worth more than a hundred listed ones.** Push after every four pictures, so that work can start on what you found.

Mark claims **[read]** with a link, **[remembered]** or **[guess]**. **No times in milliseconds:** we measure those on the Mac, and guesses like "0.02 ms" mislead. If a check stops your push, don't override it, write down what it said.
