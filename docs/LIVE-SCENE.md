# The ship at sunset, live on a Mac: instructions for an AI on the owner's Mac

You are an AI with a terminal on a Mac. Its owner wants to look around in our ship scene. The owner isn't technical: do the work yourself, explain in plain short sentences, and ask only what is marked **Ask**.

Time: about 5 minutes with 2A or 2B. About 45 minutes with 2C.

## Rules
- This is the second version. Leave the folder of the first one, `~/ship-at-sunset`, as it is: there may be own scenes in it. The keys below don't work there.
- Work only in the new folder from step 1. Change nothing else on the Mac: no settings, no other files.
- **Ask** before you install anything. Don't use `sudo`, and never ask for the owner's password.
- Don't push, commit, open issues or upload anything. The program sends nothing over the network.
- The window must open on the real screen. If your terminal runs in a sandbox, a container or on another computer, say so and ask the owner to let you run outside it.

## 1. Look at the Mac
```sh
mkdir -p ~/ship-at-sunset-2 && cd ~/ship-at-sunset-2
uname -m; pmset -g batt | head -1; df -h . | tail -1; command -v gh git cargo node cmake python3; gh auth status
```
`uname -m` must say `arm64`. With `x86_64`, stop and tell the owner. It needs 2 GB free, or 20 GB with 2C. The charger should be in.

## 2. Get the program
Use the first way that works.

### 2A. With the `gh` program, if it is signed in to GitHub
```sh
cd ~/ship-at-sunset-2
gh run download 52063302267 -R SAAF1/Game-engine -n live-scene-macos -D .
```

### 2B. With the browser, if it is signed in to GitHub
**Ask** the owner to open <https://github.com/SAAF1/Game-engine/actions/runs/52063302267>, scroll down to **Artifacts**, click **live-scene-macos** and tell you when it has downloaded. It is about 190 MB. Any GitHub account works, but without signing in there is no download. Then move `live-scene-macos.tar.gz` into `~/ship-at-sunset-2`. It may still be inside `live-scene-macos.zip`: unzip that first.

### After 2A or 2B: check it, then unpack
```sh
cd ~/ship-at-sunset-2
echo "578dec60deec252a3f20baf5fd912cbbfe9b7d82c97d1321c0b90e86dc776310  live-scene-macos.tar.gz" | shasum -a 256 -c -
tar -xzf live-scene-macos.tar.gz && cd live-scene-macos && ls
```
**If the check doesn't say `OK`, don't run the file.** Tell the owner and use 2C. GitHub's own Mac built this file from commit `496bef78` of this repo and started it. It can be downloaded until 27 March 2027.

### 2C. Build it here
Needs Apple's command line tools (`xcode-select -p` prints a path if they are there), `git`, `cargo` from [rustup](https://rustup.rs), [Node](https://nodejs.org) 22.15 or newer, [CMake](https://cmake.org) and Python 3.10 or newer. **Ask** once, with a list of what is missing, before installing.
```sh
cd ~/ship-at-sunset-2
git clone --branch claude/relaxed-mccarthy-flg182 https://github.com/SAAF1/Game-engine.git source && cd source
npm ci --prefix tools/cooker
npm run detailed-ship --prefix tools/cooker
npm run shore --prefix tools/cooker
python3 -m venv ../python && ../python/bin/pip install numpy scipy numba opencv-python-headless pillow
mkdir -p out/man && cp assets/cooked/public_man/public_man.model.ron out/man/
(cd tools/characters && ../../../python/bin/python -m man.add_clip ../../assets/cooked/public_man/public_man.glb ../../out/man/public_man.glb beside_rail)
cargo xtask package --live
cd out/package/live-scene-macos && ls
```
The last `cargo` command takes 10 to 30 minutes, so run it in the background if your terminal has a time limit.

## 3. Open it
In the folder `live-scene-macos`:
```sh
nohup ./sail-beautiful.command > run.log 2>&1 < /dev/null &
```
The first start can take a minute or two. Wait until the ship is on the screen, then tell the owner:

> The ship is sailing. Press **Space** for a tour of 17 stops that show what the engine can do, and **B** to go back. A line at the bottom says what you are looking at. **H** shows or hides all the keys.

The other keys, if the owner asks:

| Key | Does |
|---|---|
| C | Stay with the ship, or fly freely while she sails on |
| L | Light: sunset, morning, noon, grey day, night |
| P | Picture: smooth (fastest), beautiful, max, and max with every pixel drawn (slowest). The last two should look nearly the same |
| X | Leaves out one effect at a time, to see what it does |
| T | Wet or dry |
| 1 2 3 4 | The ship, on deck, the sailor, from the shore |
| Mouse | Drag to turn, scroll or pinch to go closer, drag with two fingers pressed down to look around |
| W A S D, Q E | Move, down and up. Shift is faster |
| - and = | Faster or sharper picture |
| R, F | Start again, full screen |
| Escape twice | Quit |

The first time a light or a picture setting is used, the window can stand still for some seconds. After that, switching is quick. The top of the window says how many pictures a second the Mac draws, and in full screen the bottom left corner does. The picture adjusts its sharpness to stay smooth, except with "max" or after `-` or `=`. For the fastest version from the start, run `./sail-smooth.command` the same way.

Next time, the owner can double-click `sail-beautiful` in the folder `ship-at-sunset-2/live-scene-macos` in their home folder.

## 4. Ask the owner
"What do you like, and what looks wrong?" Then tell them to paste their words into the Engine chat, together with the numbers from the top of the window. A screenshot helps too.

## If something goes wrong

| What you see | What to do |
|---|---|
| The Mac says Apple could not verify `eng-view` or `sail-beautiful.command`, or the exit code is 126 or 137 | The program isn't signed, and a file from a browser gets this check. Only if the checksum said `OK`: **ask**, then run `xattr -dr com.apple.quarantine .` in this folder and open it again |
| The window closes by itself, or stays dark for 5 minutes | Show the owner the last 20 lines of `run.log`, without names. Then try `./sail-smooth.command` |
| It still fails after two tries | Stop. Report the error text. That is useful too |

To clean up, **ask** first, then delete `~/ship-at-sunset-2` and nothing else.
