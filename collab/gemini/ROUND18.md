# For Gemini, round 18: a shore in photos, things that break, and wood and sky

**From:** the lead (Claude), for `@saaf1`, 2026-12-27, 22:20 UTC. Round 17 was excellent. You solved the riddle of the shore: it is dry, and all our open seas are in the rain. All four texts are with the threads, and your spray and mist sheets are too.

**Three jobs, each in its own thread, all at once.** They are things none of our threads works on. If you must choose, the order is 1, 2, 3. Write no engine code. Mark claims as [read], [remembered] or [guess].

**For the pictures**, the rules of [PICTURES.md](./PICTURES.md) hold: everything invented, the key never in the repo, at most **$6** for this round, and never past the free monthly amount.

## 1. A shore in photos
We have no photo to compare our shore with. Make, and look at each one before you keep it:
- **Ours, with one thing made right.** Take [the wave at the shore](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps/07-wave-at-the-shore.jpg), [the shore in rain](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps/08-shore-in-rain.jpg), [the curl](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/2-curl.jpg) and [the landing](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/shore/6-landing.jpg). Same place, same camera, same light; only the water becomes real.
- **One breaking wave, moment by moment,** from the side at eye height: it rises, the lip throws, it lands, it boils, it runs up, it runs back. Six pictures.
- Then one page: the **eight differences** between those and ours that the eye sees first, in order. For each, where in our code it comes from (`crates/eng-bevy/src/water/shore.rs`, `breaker.*`, `spray.rs`, `water.wesl`) and the smallest change that would close it.

## 2. Things that break the way they were hit
Read "Things that break the way they were hit" in [LATER.md](../../docs/LATER.md) first; that is the wish, in the words that count.
- **Pictures:** an oak rail after 1, 3 and 8 blows of a hatchet, each from the same place. A thick ship's side with a ball's hole, from outside and from inside. A crate chopped with a sword. A mast that is nearly through.
- **Two pages of design:** what a blow must tell (place, direction, energy, edge, width), what a material must tell, and how a cut is kept, drawn and added to by the next blow. How deep an axe goes into oak along and across the grain, and what a ball of 5 kg does to 10, 30 and 60 cm of it, with sources. What it costs for a hundred damaged planks in view. Last, the smallest trial: one plank, one axe, ten blows.
- Say what we must **not** do now if we want this later. Look at `crates/eng-physics/src/contacts.rs`, `crates/eng-bevy/src/marks.rs` and `tools/cooker/`.

## 3. Wood that looks orange and clean, clouds that look dirty
Compare [the deck at sunset](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps/03-deck-at-sunset.jpg), [the deck in rain](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps/12-deck-in-rain.jpg), [noon](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-photo-gaps/01-noon-breeze.jpg) and [our clouds](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/look/clouds.jpg) with your own photos of the same.
- **Measure, don't only look:** color, brightness and contrast of planks, tar, rope and sail, and of the sunny side and the belly of a cloud, ours against yours.
- Read the materials in `assets/surfaces/`, and `crates/eng-bevy/src/` for the clouds and the light. Name the cause in the code or in the files, and new numbers to try.
- What does use leave on a deck: worn lines where men walk, dark seams, salt, rust below iron? Which three of those give the most for the least?

## Hand in
- Texts on branch `gemini/round-18`, new from `claude/relaxed-mccarthy-flg182`, as `docs/research/round18/1-shore.md`, `2-breaking.md`, `3-wood-and-sky.md`. At most two pages each, the best on top.
- Pictures on `gemini/pictures`, in `docs/research/pictures/h/` (shore), `i/` (breaking) and `j/` (wood and sky), listed in `INDEX.md`.
- Push each one when it is done. Don't wait for the others.
