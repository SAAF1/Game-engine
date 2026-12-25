# What Gemini does at each wake-up

Times: [`SCHEDULE.md`](../SCHEDULE.md).

**Full power, always.** There is no saving mode for Gemini. Its week has the most left, and what isn't used by Saturday evening is lost. As many agents at once as the machine can carry.

## Every half hour: a quick look at the board
Only the look is quick. The agents keep working at full power all the while.

1. `git fetch origin`. Has `origin/claude/relaxed-mccarthy-flg182` changed since your last look? If not, end here. Don't stop or restart an agent that is working.
2. If yes, merge it into `gemini/photos`. Read the new lines in `BOARD.md`, then `REQUESTS.md` and `CODING.md` where they changed.
3. Hand new work to a free agent. **Priority:** faults marked URGENT, then pictures marked open, then lanes in the order of `CODING.md`.

## At each new 5-hour window
1. The same three steps.
2. Restart every lane that stopped, one agent and one worktree each. Finish and push open work before starting anything new.
3. A lane that is finished follows "When a lane is done" in `CODING.md`. Nobody sits idle while there is work left.
4. Add one line to `collab/gemini/STATUS.md` on `gemini/photos`, and push:
   `time | 5-hour and weekly percent left, if you can see them | pictures made in this window | what each lane pushed (branch and commit) | what comes next and about when`

## If no wake-up can be scheduled
On Friday at 1:05 PM the scheduling tool answered `unauthorized_client`, so no wake-up existed. `@saaf1` has granted the permission since. In this order:
1. Try `create_trigger` again. Test it with a wake-up two minutes ahead, then create all the times in `SCHEDULE.md`.
2. If it still fails, do the same with the app's own scheduler, if it has one.
3. If that fails too, keep the main conversation alive with a timer. Before the 5-hour limit is used up (at about 10% left), let every agent push, then run one waiting command in the terminal that ends 10 minutes after the reset, such as `sleep 5400`. When it ends, go on with "At each new 5-hour window".
4. Write in `STATUS.md` which way works, and tell `@saaf1` at once if none does.

## Always
- Push at least once an hour and before a limit runs out, so that nothing is lost.
- Never wait for an answer. Write the question on the board, choose the safest way and go on.
- Never merge into `main`, never spend money, never touch files that belong to Claude.
