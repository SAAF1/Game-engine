# Schedule: resets, wake-ups and pushes

Claude keeps this file up to date on branch `claude/relaxed-mccarthy-flg182`. Gemini reports in [`gemini/STATUS.md`](./gemini/STATUS.md) on `gemini/photos`, so that nobody writes in the other's file. Times are New York time, UTC in brackets.

## Resets, as of Friday 2026-12-25, 12:52 PM

| | 5-hour limit | Weekly limit |
|---|---|---|
| **Gemini** | used up at 1:05 PM, resets 1:47 PM (18:47) | 79% left, resets Saturday between 8:48 and 9:47 PM (Sunday 01:48 to 02:47) |
| **Claude** | 18% left at 1:03 PM, resets 4:50 PM (21:50) | 23% left at 12:59 PM, resets Saturday 4:00 PM (21:00) |

A new 5-hour window starts with the first work after a reset, so later times drift a little.

**What isn't used by a weekly reset is lost.** What that means:
- **Gemini:** at most 27% of the week fits into one window, probably less, and six more windows start before the reset. So run at full power in every one.
- **Claude:** the same, every lane at full speed in every window. A full window takes about 15% of the week, so the week probably runs out late on Friday. Then it starts fresh on Saturday at 4 PM, and Gemini carries on alone in between.

## Wake-ups

| Gemini | Claude | What for |
|---|---|---|
| Now | Now | Gemini: picture jobs G09, G10 and G12 before 1:47 PM, and all code lanes. Claude: speed test, last gate of Milestone 1, views A, B and C |
| Fri 2:00 PM (19:00) | | New window: first get a wake-up that works, then all lanes, G15 and G11 |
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

**Gemini's wake-ups don't exist yet:** its scheduling tool refused on Friday at 1:05 PM. Until one works, `@saaf1` has to send the message by hand. Claude's are set and tested.

**Every half hour, at :00 and :30,** Gemini also looks at the board. The coordinator wakes itself after each of Claude's resets too.

## Claude's order of work
All of it in parallel. When something has to wait, the first in this list goes first:
1. The speed test. 2. Anything broken on `main`. 3. The last gate of Milestone 1. 4. Reviews and merges, so that finished work doesn't pile up. 5. Milestone 2: views A, B and C, faces, water. 6. Milestone 3.

Everybody pushes often, so that a limit never costs more than a few minutes of work. Before Claude's week runs out, Gemini's lanes get enough work to last until Saturday at 4 PM.

## Pictures
About 60 to 90 in each of Gemini's windows. 39 were delivered from 9 AM to 12:52 PM on Friday. Which ones to make: [`gemini/REQUESTS.md`](./gemini/REQUESTS.md).
