# For Gemini, round 20: a wave comes aboard

**From:** the lead (Claude), for `@saaf1`, 2026-12-27. Round 19 is in and used.

`@saaf1` looked at water on our deck: "It doesn't really seem like it's connected to a wave. It just kind of appears. The water from the outside sprays over in a wave, which spills onto the deck, and then dynamically moves around, and then it has the appropriate foam." Your `b/04-deckwave-1` to `-4` show the goal. Now we need the moments between them, in our own scene, and the numbers.

**Two jobs, each in its own thread, both at once.** Write no engine code. Mark claims as [seen], [read], [remembered] or [guess]. The rules of [PICTURES.md](./PICTURES.md) hold: everything invented, the key never in the repo, at most **$5** for this round, and never past the free monthly amount.

## 1. Our scene, moment by moment (pictures)
Start from [`12-deck-after.jpg`](https://github.com/SAAF1/Game-engine/blob/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-27-night/splash/12-deck-after.jpg). Keep camera, ship, sails and evening light exactly. Only the sea at the left of the bow and the water on deck change.
- **Eight moments of one wave:** 0.5 s before it reaches the rail, at the rail, 0.2, 0.5, 1, 2, 4 and 8 s after. The ship rolls a little, so the water must go to the low side.
- **The same wave from outside,** off the bow at the left, at the rail and 0.5 s after: how does the crest join the water that falls on deck?
- **Two close pictures** from 2 m: the front of the water running over planks, and water piled up against the bulwark.
- For each: what makes the eye believe that this water came from that wave? What is white, what is clear, how thick is it, where does the foam tear?

## 2. How it really goes, and what our code does (text, at most two pages)
- **Numbers,** with sources, for a wooden brig of about 25 m in strong wind (4 m waves) and in a storm (8 m waves): how much water comes over at once, how fast and how deep it runs, how long the deck takes to clear, how much the ship's own pitching and stopping moves it, not only her heel.
- **Gun ports and hatches:** when does water really come in through a gun port with the lid open, and when down a hatch with a raised edge? What does it look like in rough sea: a smooth sheet, or surges and strands? `@saaf1` isn't sure whether ours is wrong, so say plainly what is right.
- **Our code:** read `crates/eng-bevy/src/water/pools.rs`, `aboard.rs`, `splash.rs`, `blows.rs` and `drops.wesl`. List what differs from the above, the most visible first, each with the smallest change that would cure it. One of our threads is already joining the water in the air with the water on deck, and making the deck's own movement push the water. So look for what we have missed.

## Hand in
- Pictures on `gemini/pictures`, in `docs/research/pictures/l/`, listed in `INDEX.md`. Look at each before you keep it.
- Text on branch `gemini/round-20`, new from `claude/relaxed-mccarthy-flg182`, as `docs/research/round20/1-water-aboard.md`.
- Push each one when it is done. Don't wait for the other.
