# Mac speed test: instructions for an AI on the owner's Mac

You are an AI with a terminal on a Mac. Its owner asked you to run this. The goal is one text report that says how fast our 3D test scenes run on this Mac. The owner isn't technical: do the work yourself, explain in plain short sentences, and ask only what is marked **Ask**.

Time: about 15 minutes with step 2A or 2B. About 45 minutes with 2C.

## Rules
- Work only in the new folder from step 1. Change nothing else on the Mac: no settings, no other files.
- **Ask** before you install anything. Don't use `sudo`, and never ask for the owner's password.
- Don't push, commit, open issues or upload anything. The report goes to the owner in your chat, nowhere else.
- The program sends nothing over the network. The report holds speeds and the kind of chip, memory and screen, nothing personal. `run.log` may show the Mac's user name, so don't paste it whole.
- Never invent or tidy a number. If something fails, say so and show the error.
- The windows must open on the real screen. If your terminal runs in a sandbox, a container or on another computer, say so and ask the owner to let you run outside it.

## 1. Look at the Mac
```sh
mkdir -p ~/mac-speed-test && cd ~/mac-speed-test
sw_vers -productVersion; uname -m; sysctl -n hw.memsize; pmset -g batt | head -1; df -h . | tail -1
command -v gh git cargo node cmake; gh auth status
```
- `uname -m` must say `arm64`. With `x86_64`, stop and tell the owner: 2A and 2B don't run there.
- It must say `AC Power`. If not, **ask** the owner to plug in the charger.
- 2A and 2B need 1 GB free, 2C needs 15 GB.

## 2. Get the program
Use the first way that works.

### 2A. With the `gh` program, if it is signed in to GitHub
```sh
cd ~/mac-speed-test
gh run download 51952773866 -R SAAF1/Game-engine -n speed-test-macos -D .
```

### 2B. With the browser, if it is signed in to GitHub
**Ask** the owner to open <https://github.com/SAAF1/Game-engine/actions/runs/51952773866>, scroll down to **Artifacts**, click **speed-test-macos** and tell you when it has downloaded. It is about 95 MB. Any GitHub account works, but without signing in there is no download.

Then move `game-engine-macos.tar.gz` into `~/mac-speed-test`. It may still be inside `speed-test-macos.zip`: unzip that first.

### After 2A or 2B: check it, then unpack
```sh
cd ~/mac-speed-test
echo "0ac73e23980d50ae83fde6594dbd1a11a065459d0e73fecf3d367f0d53ee4df2  game-engine-macos.tar.gz" | shasum -a 256 -c -
tar -xzf game-engine-macos.tar.gz && cd game-engine-macos && ls
```
**If the check doesn't say `OK`, don't run the file.** Tell the owner and use 2C.

GitHub's own Mac built this file from commit `08929666` of this repo and ran it from start to end.

### 2C. Build it here
Needs Apple's command line tools (`xcode-select -p` prints a path if they are there), `git`, `cargo` from [rustup](https://rustup.rs), [Node](https://nodejs.org) 22.15 or newer and [CMake](https://cmake.org). **Ask** once, with a list of what is missing, before installing. Rust picks the right version by itself.
```sh
cd ~/mac-speed-test
git clone https://github.com/SAAF1/Game-engine.git source && cd source
git checkout adfde461f5e70cf55e4c16b069a3c2f209138ac7
npm ci --prefix tools/cooker
npm run detailed-ship --prefix tools/cooker
cargo xtask package --speed-test
cd out/package/game-engine-macos && ls
```
The last command takes 10 to 30 minutes, so run it in the background if your terminal has a time limit. Don't use the Mac's speed for anything else until it is done. Let the Mac cool for 5 minutes before step 4.

## 3. Get the owner ready
Tell the owner this, and wait for a yes:

> The test takes about 10 minutes. It works for 45 seconds without showing anything. Then four windows open, one after the other, with ships and sailors. Please keep the charger in, close other programs such as the browser, and take this chat out of full screen. Then don't touch the Mac until I say it's done. If a window gets covered, the test has to start that part again.

## 4. Run it
In the folder `game-engine-macos` from step 2. It takes longer than many terminals allow, so it runs in the background:
```sh
rm -f run.log low.txt
nohup sh -c './benchmark.command; echo "main part ended with $?"; caffeinate -di ./eng-view scenarios/benchmark-people.scenario.ron --quality low --seconds 8 --benchmark low.txt; echo "extra part ended with $?"; echo ALL DONE' > run.log 2>&1 < /dev/null &
```
Look at `tail -5 run.log` about once a minute, quietly, until it says `ALL DONE`. Don't open windows or take the screen meanwhile. Give it up to 25 minutes.

## 5. Report
```sh
cat benchmark.txt; echo; echo "EXTRA: people on Low"; cat low.txt; grep "ended with" run.log
```
Give the owner **all of that text, unchanged, in one code block**, and put it on the clipboard too:
```sh
{ cat benchmark.txt; echo; echo "EXTRA: people on Low"; cat low.txt; grep "ended with" run.log; } | pbcopy
```
Above the block, write one line each:
- the macOS version, and whether you used 2A, 2B or 2C
- anything that went wrong or was started again
- the owner's own answer to: **"Did the windows look smooth or jerky, and did anything look broken?"**

Then tell the owner: "It's on your clipboard. Paste it into the Engine chat." You don't need to explain the numbers.

## 6. Afterwards, only if the owner wants
- **Look around the ship.** From the same folder: `./eng-view scenarios/benchmark-detailed.scenario.ron --quality medium`. Fly with W A S D, Q and E for down and up, hold the right mouse button to look around, Escape to quit.
- **Clean up.** **Ask** first, then delete `~/mac-speed-test` and nothing else.

## If something goes wrong

| What you see | What to do |
|---|---|
| The Mac says Apple could not verify `eng-view` or `benchmark.command`, or the exit code is 126 or 137 | The program isn't signed, and a file from a browser gets this check. Only if the checksum said `OK`: **ask**, then run `xattr -dr com.apple.quarantine .` in this folder and do step 4 again |
| `The window can't be seen` | **Ask** the owner to bring the ship's window to the front. It goes on by itself |
| `NOT MEASURED`, `NOT VALID` or `NOT FINISHED` | Run step 4 once more. If it stays, report it as it is |
| `power: BATTERY` | Plug in the charger and run step 4 again |
| `already running in another window` | Close the other one, or wait for it |
| Nothing for 5 minutes | Show the owner the last 20 lines of `run.log`, without names |
| It still fails after two tries | Stop. Report the error text. That is useful too |
