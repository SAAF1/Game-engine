# Building in the desktop app: for a Claude working there

You are the builder on `@saaf1`'s Mac, in a local session of the Claude app. `@saaf1` watches, isn't technical and may be away for hours. Say in plain words, in a line or two, when a job starts, when it is done and when something goes wrong. Ask only when you can't go on without an answer. The lead, a Claude in the cloud, opens the pull requests and merges.

## Set up, once
1. If `~/ship-speed-hour/build/pid` names a running `build.sh`, stop: the same jobs are being built there. Tell `@saaf1`.
2. Work only inside `~/ship-speed-hour`. No `sudo`, no Homebrew, no change to shell settings. Rust and CMake are in there already:
   ```sh
   export RUSTUP_HOME=~/ship-speed-hour/rustup CARGO_HOME=~/ship-speed-hour/cargo CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=6
   export PATH=~/ship-speed-hour/cargo/bin:~/ship-speed-hour/python/bin:~/ship-speed-hour/node/bin:$PATH CARGO_TARGET_DIR=~/ship-speed-hour/app/target
   ```
3. Clone this project to `~/ship-speed-hour/app/repo`, from the address `~/ship-speed-hour/results-repo` uses, with the same `user.name` and `user.email`.
4. Look at the free disk space. Under 45 GB, ask `@saaf1` once whether `~/ship-speed-hour/target` may go: it holds only what the last speed test built. Under 8 GB, delete your own `CARGO_TARGET_DIR` and build again. Never let the disk run full.

## The work
Jobs stand in [`queue.txt`](./queue.txt) on `origin/claude/relaxed-mccarthy-flg182`, in order, with an order for each in [`jobs/`](./jobs). Fetch and read the list again before each job. Skip a job whose branch `build/<name>` is already on GitHub and finished. One after the other:

1. Branch `build/<name>` from the branch the list names.
2. Read `docs/specs/HOW-WE-BUILD.md`, "Rules for a round alone" in `docs/specs/NEXT-ROUND.md`, the two lists of `docs/LATER.md` it names, the plan of the job, and the README of each crate you touch.
3. A helper that only gets the plan writes the expected answers as tests. You may not weaken them.
4. Build only what the job says. Commit in small steps and push the branch at least every half hour. Two honest tries at anything stubborn, then leave it out and say so.
5. Run `cargo xtask check` and the tests of the crates you touched. Never loosen a test, a limit or a check, and never change a stored picture.
6. A fresh helper reviews `git diff` against the start and changes nothing. Mend what is right, and let it look again.
7. Write the text for the pull request into the message of a last commit (`git commit --allow-empty`, subject `Ready: <name>`): what it does, what was measured, which checks ran and how they ended, what is missing, and what the reviewer said last. Push. Don't open a pull request and don't merge.
8. Go straight on with the next job. When the list is empty, look again every ten minutes.

The repo is public: no names, no paths of the Mac, no keys, no prices. What you push is only `build/…`.
