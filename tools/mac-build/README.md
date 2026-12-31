# Building on the owner's Mac

`run.sh` lets Claude build approved steps on the owner's Mac, with a key the owner types in there. The lead of the work writes the jobs, opens the pull requests and merges.

- **[`queue.txt`](./queue.txt)** on the lead's branch says what comes next: name, the branch it starts from, model, effort, limit. The script looks again before each job. [`jobs/`](./jobs) holds the order for each. A job on `build/x` waits until `x` is done. A line with only `stop` ends the run after the jobs that are running.
- **Each job:** one Claude builds, a fresh one reviews, the first mends, the second looks again. Two jobs at a time, each in a folder of its own.
- **What comes out:** branches `build/<name>`, and `mac/build-status` with how it goes and what each Claude said at the end.
- **Everything stays in `~/ship-speed-hour/build`,** except Claude Code itself, which the script installs only after a yes. A Mac that can't push yet signs in to GitHub once in the browser, for this copy of the project only. Deleting the folder removes the rest.
- **The key** is kept in memory while the script runs. Commands that Claude starts don't get it. Never put it into this repo or a chat.
- **What Claude may do there:** change files in its folder, and run the build tools, git and plain file commands without asking. Not: push, `sudo`, downloads by `curl`. These are rules, not a wall, because a build runs programs.
- **In the desktop app instead:** [`IN-THE-APP.md`](./IN-THE-APP.md). Never both at once.
- **To watch:** [`watch.py`](./watch.py) in a second window shows each step in plain lines. It only reads.
- **Stop:** Ctrl-C. Start it again to go on.
