# Build and measure on the owner's Mac: instructions for an AI there

You are an AI with a terminal on `@saaf1`'s Mac. GitHub's Macs keep us waiting, so this Mac now builds the test program too. You set up one script. It then looks every half minute whether [`job.txt`](../tools/mac-speed-test/job.txt) names a new job, builds that version, measures it and pushes the numbers. The rules of [MAC-SPEED-HOUR.md](./MAC-SPEED-HOUR.md) still hold, except that you may build and may put the tools for it into `~/ship-speed-hour`.

**Nothing leaves that folder:** Rust, CMake and everything that is built go into it. No `sudo`, no Homebrew, no changes to the shell's settings. Deleting the folder later removes all of it.

## 1. Stop what is running
Repeating parts 1 and 2 no longer matters. Stop only the `test.sh` that you started, and its `eng-view`. Push what is done.

## 2. Look
```sh
cd ~/ship-speed-hour && df -h . | tail -1 && xcode-select -p && python3 --version && ls mac-speed-test/out results-repo/docs
```
It needs 12 GB free. If `xcode-select -p` finds nothing, Apple's command line tools are missing: tell the owner, because only they can agree to that download (`xcode-select --install`).

## 3. Tools, all inside the folder
```sh
cd ~/ship-speed-hour
export RUSTUP_HOME=$PWD/rustup CARGO_HOME=$PWD/cargo
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o rustup-init.sh
sh rustup-init.sh -y --no-modify-path --profile minimal --default-toolchain 1.97.1
command -v cmake || { python3 -m venv python && python/bin/pip -q install cmake; }
```

## 4. Start the script
```sh
cd ~/ship-speed-hour/results-repo && git status --short && git fetch origin claude/relaxed-mccarthy-flg182
git show FETCH_HEAD:tools/mac-speed-test/loop.sh > ../loop.sh
cd .. && nohup bash loop.sh ~/ship-speed-hour 120 > loop.log 2>&1 < /dev/null &
```
`git status` must show nothing; commit and push what it shows first. Read `loop.sh` before you start it. The last number is how many minutes it runs: for a whole night write 600. It builds only commits of this project's own working branches (named at its top), stops when the minutes are over, and stops at once when the owner wants the Mac back (kill the `loop.sh` and `eng-view` that you started).

## 5. While it runs
- Look at `loop.log` every minute or two. The first build takes the longest.
- If a build fails, the end of its log is pushed by itself. If a tool is missing, put it into the folder and remove the job from `done.txt`, so that it runs again.
- Once per job, look at the ship window: is the sea there, does it move, are there black squares? Write that into `results-repo/docs/mac-speed-hour/notes.txt`; the script pushes it with the next result.
- After each job tell the owner in one or two plain sentences what came out. Tell them when the window is about to open, because the Mac should be left alone while it measures.

## 6. When it already runs and should run longer
Wait until `loop.log` says that it waits for a job. Then stop the `loop.sh` that you started and start it again as in part 4 with the new number. Never run two at once: they would measure each other. The lid stays open and the charger in.

## 7. Pictures
The cloud machines have no graphics card: a film that takes this Mac seconds takes them twenty minutes. So a working branch can ask for pictures of its own newest commit in `tools/mac-speed-test/pictures.txt`:
```
pictures wet-1
shot scenarios/storm_loose.scenario.ron --loose --film port --fps 1 --start 66 --seconds 8 --quality medium --mirror --width 1280 --height 720
```
The name must be new each time. No window opens, so the owner can go on working, only a little slower. At most 130 pictures a job, as `docs/mac-speed-hour/<name>/<shot>-….jpg` on `mac/speed-results`; `shots.txt` beside them holds the time each took and what went wrong. Ask for several variants at once. Measurements and pictures take turns.
