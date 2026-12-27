# Schedule: resets, wake-ups and pushes

> **Since 2026-12-27 only the jobs in [`TASK-night-water.md`](tasks/TASK-night-water.md) run,** at the request of `@saaf1`. Every other lane, and Gemini, stays paused until `@saaf1` says otherwise. The times below are from before the pause.

Claude keeps this file up to date on branch `claude/relaxed-mccarthy-flg182`. Gemini reports in [`gemini/STATUS.md`](./gemini/STATUS.md) on `gemini/photos`, so that nobody writes in the other's file. Times are New York time, UTC in brackets.

## Resets, as of Saturday 2026-12-26, 4:10 PM

| | 5-hour limit | Weekly limit |
|---|---|---|
| **Gemini** | no push since 5:50 AM (10:50), not known | not reported, resets Saturday between 8:48 and 9:47 PM (Sunday 01:48 to 02:47) |
| **Claude** | new since 4:00 PM, resets 9:00 PM (02:00) | **new week, all of it left**, resets Saturday 2027-01-02, 4:00 PM (21:00) |

A new 5-hour window starts with the first work after a reset, so later times drift a little.

**What isn't used by a weekly reset is lost.** What that means:
- **Gemini:** at most 27% of the week fits into one window, probably less, and six more windows start before the reset. So run at full power in every one.
- **Claude:** the same, every lane at full speed in every window. A full window takes about 15% of the week, so about seven full windows use it up.

## Wake-ups

| Gemini | Claude | What for |
|---|---|---|
| | Fri 5:05 PM (22:05) | Finish Milestone 1. Merge what is reviewed |
| Fri 7:15 PM (00:15) | | New window: all lanes, picture jobs marked open |
| | Fri 10:05 PM (03:05) | Read Gemini's work, refill its lanes |
| Sat 12:30 AM (05:30) | | New window. Long runs of the breaker, more props |
| | Sat 3:05 AM (08:05) | Whatever the week still allows |
| Sat 5:45 AM (10:45) | | New window |
| | Sat 8:05 AM (13:05) | The same, and refill Gemini's lanes |
| Sat 11:00 AM (16:00) | | New window |
| | Sat 1:05 PM (18:05) | Use up what is left of the week |
| | Sat 4:10 PM (21:10) | **Claude's new week: every lane at full speed** |
| Sat 4:15 PM (21:15) | | New window. Use up what is left of the week |
| Sat 10:00 PM (03:00) | Sat 10:05 PM (03:05) | **Gemini's new week.** New plan for both |

**Both sides' wake-ups are set and tested.**

**Every half hour, at :00 and :30,** Gemini also looks at the board. The coordinator wakes itself after each of Claude's resets too.

## Claude's order of work
All of it in parallel. When something has to wait, the first in this list goes first:
1. A new result of the speed test. 2. Anything broken on `main`. 3. After Saturday 4 PM: what is finished (#120 skies, #121 to #123), then Gemini's pull requests, then Milestone 2: views A, B and C, water, clouds. 4. Milestone 3. The big merge, the faces, land with sound, the calmer ship and the bow wave are all in `main`.

Everybody pushes often, so that a limit never costs more than a few minutes of work. Before Claude's week runs out, Gemini's lanes get enough work to last until Saturday at 4 PM.

## Pictures
About 60 to 90 in each of Gemini's windows. 39 were delivered from 9 AM to 12:52 PM on Friday. Which ones to make: [`gemini/REQUESTS.md`](./gemini/REQUESTS.md).
