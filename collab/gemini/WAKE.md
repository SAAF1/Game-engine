# What Gemini does at each wake-up

Times: [`SCHEDULE.md`](../SCHEDULE.md).

## Every half hour: look at the board, keep it cheap
1. `git fetch origin`. Has `origin/claude/relaxed-mccarthy-flg182` changed since your last look? If not, end here. Don't stop or restart an agent that is working.
2. If yes, merge it into `gemini/photos`. Read the new lines in `BOARD.md`, then `REQUESTS.md` and `CODING.md` where they changed.
3. Hand new work to a free agent. **Priority:** faults marked URGENT, then pictures marked open, then lanes in the order of `CODING.md`.

## At each new 5-hour window
1. The same three steps.
2. Restart every lane that stopped, one agent and one worktree each. Finish and push open work before starting anything new.
3. A lane that is finished follows "When a lane is done" in `CODING.md`. Nobody sits idle while there is work left.
4. Add one line to `collab/gemini/STATUS.md` on `gemini/photos`, and push:
   `time | 5-hour and weekly percent left, if you can see them | pictures made in this window | what each lane pushed (branch and commit) | what comes next and about when`

## Always
- Push at least once an hour and before a limit runs out, so that nothing is lost.
- Never wait for an answer. Write the question on the board, choose the safest way and go on.
- Never merge into `main`, never spend money, never touch files that belong to Claude.
