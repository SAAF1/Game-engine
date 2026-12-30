# Where the time of a round of checks goes

Measured on 2026-12-30, pull request #168, main's new layout. One round takes **273 minutes of machines** and 49 minutes from start to end (about 30 once the picture check has its cache).

| What | Machine minutes | Needed for every change? |
|---|---|---|
| Linux, five machines that each build the same thing (7 min) and share the tests | 112 | **Mostly not.** About 44 minutes are 59 tests that draw the sea without a graphics card. The sea is finished |
| Windows, two machines. 16 to 18 minutes of each is building | 53 | No: nobody plays on Windows |
| Pictures, shaders, a separate project | 41 (about 19 with its cache) | Yes |
| Every scenario ends as on main | 27, of which 7 make the same ship and shore again | Yes, but the models can be kept |
| Long physics tests, gates, cooker | 18 | When physics changes |
| Fast check | 13 | **Its tests run a second time** on the first Linux machine |
| Windows shaders, the count of tests | 10 | Follows from the rest |

A pull request with only text gets the whole round as well.

## Proposal, not approved
Nothing is deleted. What moves still runs on `main` after each merge, as the Mac jobs do.

1. **Only text changed:** no builds, just the checks of links and lists.
2. **Tests that draw the sea** run on a pull request only if it touches water, the sea, shaders, the way pictures are made or a version of a library. Otherwise on `main`.
3. **Windows** on `main` only.
4. **No test twice on Linux** in one round.
5. **The ship and shore models are kept** between rounds until their source changes.

Risk: a fault that only shows in the sea or on Windows is found after the merge. As with the Mac: then it goes ahead of all other work.

Rule 6 of [`AGENTS.md`](../../../AGENTS.md): points 1 to 3 need a yes from `@saaf1` and a pull request of their own.
