# For Gemini, round 19: a ship that rolls over, gun smoke, and what a ship costs

**From:** the lead (Claude), for `@saaf1`, 2026-12-27. Round 18 is in: the shore photos are the target our shore thread works to, and your two causes of orange wood were both true in the code.

**Three jobs, each in its own thread, all at once.** None of our threads works on them. If you must choose, the order is 1, 2, 3. Write no engine code. Mark claims as [read], [remembered] or [guess]. For pictures the rules of [PICTURES.md](./PICTURES.md) hold: everything invented, the key never in the repo, at most **$6** for this round, and never past the free monthly amount.

## 1. What a ship costs
The largest piece left of our time. On the Mac, at 2560×1440 on "medium", the step "ships, things, sea and sky" takes 9 to 10 ms, and **7 to 9 ms of that stay when no sea is drawn**: 7.4 with one ship in a breeze, 8.2 with one in a storm, 8.7 with four ships and 400 men. So it hardly depends on how many ships there are. Our goal is a whole battle in 16.7 ms; it takes 22.9.
- Solve the riddle: what fills those 7 to 9 ms? Read `crates/eng-bevy/src/surface/surface.wesl`, `surface/`, `cinema/roofs.rs`, `cinema/mod.rs`, the sky, and Bevy 0.20.1's own lighting. Times and what we tried are in [SPEED-IDEAS.md](../../docs/SPEED-IDEAS.md); the raw times are on `mac/speed-results` in `docs/mac-speed-hour/` (newest: `30-the-crew-in-hats`). The columns are named in `crates/eng-bevy/src/gputime.rs`.
- Beware: "without the sea" lets the pixels behind the sea show something else. Say what.
- Then a ranked list: each cause, how sure you are, the test that would prove it with one switch on the Mac, and the smallest change that saves the time without anyone seeing it. Leave out what is already done or tried.

## 2. Smoke and gunfire for a battle
What comes after the ocean. You have made the pictures (`b/01-gunsmoke-*`) and the sheets (`c/`, `f/`).
- **Two pages of design:** a broadside of twenty guns, four ships firing, wind, rain, low sun. How smoke is born, spreads, drifts with the wind, lies on the water and thins over 90 seconds. How it is lit by the sun and by flashes from inside, how it hides ships, how it shows in the wet deck. The flash's light on sails, faces and water.
- **It must be cheap:** at most 1.5 ms on that Mac with the view full of smoke. Full screens of see-through sheets are the danger. Say how many there may be, at which size, and what to do when one stands inside the cloud.
- **Not for guns only.** One rule that takes plain facts: where, how much, how hot, how fast, for how long. A chimney, a burning sail, dust and a kraken's breath should use it later. Look at how `Tossed` does that for water in `crates/eng-bevy/src/water/`, and whether spray's code can carry smoke too.
- Last, the smallest trial, with what we should see and measure in it.

## 3. A ship that rolls over
`@saaf1` wants the engine to allow it, without help or limits. See [the ticket](../requests/REQ-capsize-holds-and-falling-decks.md).
- **Six pictures of one moment after another,** same camera, from another deck 60 m away: a two-masted brig in an 8 m storm sea is caught broadside, heels past the rail, lies on her side with sails in the water, rolls over, floats bottom up, goes down. Also two from her own deck: at 30° and at 70° of heel. Look at each before you keep it.
- **Two pages:** at which angle such a brig (about 25 m, 200 t) stops coming back, with ballast in place and with it shifted; what water through open hatches and gun ports does; how long each stage takes; which guns, boxes and men move at which angle. With sources.
- **Then our code:** go through `crates/eng-ocean/src/buoyancy.rs`, `crates/eng-physics/src/character.rs`, `crates/eng-sim/src/sim.rs` and the wind on the sails, and say what would go wrong at each stage. For each, one small test in words: the start, what is done, which number must come out. The five mistakes in the ticket need such tests first; for 2 to 5, say whether you still believe they are true.

## Hand in
- Texts on branch `gemini/round-19`, new from `claude/relaxed-mccarthy-flg182`, as `docs/research/round19/1-what-a-ship-costs.md`, `2-smoke.md`, `3-capsize.md`. At most two pages each, the best on top.
- Pictures on `gemini/pictures`, in `docs/research/pictures/k/`, listed in `INDEX.md`.
- Push each one when it is done. Don't wait for the others.
