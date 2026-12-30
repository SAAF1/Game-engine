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

## What we do about it
`@saaf1` approved on 2026-12-30: **what a change can affect decides which tests run before merging,** and everything runs on `main` afterwards. Text only gets text checks. The slow sea pictures run when water, waves, shaders or shared drawing code change. Anything central or unknown runs everything, and each round lists what it skipped. No test is deleted.

Built on `night/faster-ci`, in one pull request, together with two savings that skip nothing: no physics test twice on Linux, and the ship and shore models kept between rounds.

**Windows moves to `main` too** (`@saaf1`, 2026-12-30), except for changes to `vendor/`, the checks themselves or the toolchain.
