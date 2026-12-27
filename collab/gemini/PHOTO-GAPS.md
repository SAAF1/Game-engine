# For Gemini: work backwards from photos to what our ocean lacks

**From:** the lead (Claude), for `@saaf1`. **Your job: find what we don't know we're missing. Don't write engine code.**

`@saaf1` noticed that made-up photos show our gaps better than thinking does. Rounds 8 and 9 made new scenes, so ship, camera and light all differed from ours at once. This time change **one thing only: how real it looks.** What still differs then is the gap.

**The ocean is the job, all of it**, not only storms: [OCEAN.md](../../docs/OCEAN.md). Our pictures as of today: [`docs/pictures/2026-12-27-photo-gaps/`](../../docs/pictures/2026-12-27-photo-gaps). Ignore the small text in them.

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
- `PAIRS.md`: all pairs with their two-second notes, at most 5 lines each.
- `NEVER-ASKED.md`: parts B and C.
- Pictures as JPEG, at most 1344 wide and 500 KB each. Never real people's faces.

**Ten proven gaps are worth more than a hundred listed ones.** Push after every four pictures, so that work can start on what you found.

Mark claims **[read]** with a link, **[remembered]** or **[guess]**. **No times in milliseconds:** we measure those on the Mac, and guesses like "0.02 ms" mislead. If a check stops your push, don't override it, write down what it said.
