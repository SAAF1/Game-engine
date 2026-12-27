# One hour of speed tests on the owner's Mac: instructions for an AI there

You are an AI with a terminal on `@saaf1`'s Mac. The owner lends the Mac for about an hour. Everything is built already: you only download, start and report. The owner isn't technical, so do the work yourself and explain in plain short sentences.

## Rules
- Work only in `~/ship-speed-hour`. Leave `~/ship-at-sunset` and `~/ship-at-sunset-2` as they are.
- Install nothing, change no settings, don't use `sudo`.
- The test window must open on the real screen and stay in front. If your terminal runs in a sandbox, a container or on another computer, say so and ask to run outside it.
- Report what the files say, also when it is bad or strange. Never fill in or guess a number.
- Leave out the user's name, the computer's name and paths under `/Users`: this repo is public.

## 1. Look at the Mac
```sh
mkdir -p ~/ship-speed-hour && cd ~/ship-speed-hour
uname -m; pmset -g batt | head -1; pmset -g | grep -i lowpowermode; df -h . | tail -1; gh auth status
```
It needs `arm64`, the charger, Low Power Mode off (`0`) and 2 GB free. Ask the owner to close games, video calls and browsers with many tabs, and not to use the Mac during a part.

## 2. Get the program
`RUN`, `NAME` and `SUM` are at the end of this file, under "Which package".
```sh
gh run download RUN -R SAAF1/Game-engine -n NAME -D .
echo "SUM  mac-speed-test.tar.gz" | shasum -a 256 -c -
tar -xzf mac-speed-test.tar.gz && cd mac-speed-test && cat commit.txt parts.txt
```
**If the check doesn't say `OK`, don't run it.** Tell the owner.

## 3. Run it
It has six parts and takes about 35 minutes, one window after the other. If the owner has less time, the first parts matter most. Start it in the background, because your terminal may have a time limit:
```sh
nohup ./test.sh > all.log 2>&1 < /dev/null &
```
Each part writes `results/part-N.txt` as soon as it is done. `./test.sh 2` runs only part 2 again. If a part fails, look at `results/part-N.log`, run it once more, then go on.

## 4. Report after every part, not only at the end
The one who reads the results can then prepare the next package while the rest still runs. If the owner's message allows you to push, put the files on the branch `mac/speed-results` and on no other:
```sh
cd ~/ship-speed-hour
[ -d results-repo ] || git clone --depth 1 --branch claude/relaxed-mccarthy-flg182 https://github.com/SAAF1/Game-engine.git results-repo
cd results-repo && git switch mac/speed-results 2> /dev/null || git switch -c mac/speed-results
mkdir -p docs/mac-speed-hour && cp ../mac-speed-test/results/*.txt docs/mac-speed-hour/
grep -rl "/Users/" docs/mac-speed-hour && echo "take those paths out first"
git add docs/mac-speed-hour && git commit -m "Speed results from a real M1 Pro" && git push -u origin mac/speed-results
```
Otherwise show the owner the text of the files to paste into the other chat.

**Black squares in the picture:** if you see any, note the part, the seconds since its start and the line it was measuring. If you can, also save a picture of the ship window alone, never of the rest of the screen, as `docs/mac-speed-hour/squares-N.png`.

**If the owner asks you to look at section 5 now, do its step 1 and the readings of step 2 at once, while the parts go on, and push.**

## Next: part 7, the most important one
Do this as soon as the part that is running now has ended, before any other part. It needs no new package.

The sea takes nearly all of the time because in open sea each pixel follows its own ray to the water. Where a scene has land, the sea is drawn as a mesh instead. So one small rock four kilometres away switches the cheaper way on. In the folder `mac-speed-test`:
```bash
awk '{print} /^    objects: \[$/ {print "        (name: \"far rock\", body: (kind: Static, layer: World, shape: Box(half: (3.0, 5.0, 3.0)), pose: (position: (3000.0, 0.0, 3000.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: None),"}' scenarios/battle.scenario.ron > scenarios/battle_rock.scenario.ron
diff scenarios/battle.scenario.ron scenarios/battle_rock.scenario.ron | grep -c 'far rock'   # must say 1
echo 'scenarios/battle_rock.scenario.ron --quality medium --wet 1 --mirror --mac-test b --size 2560x1440 --minutes 6' >> parts.txt
grep -c . parts.txt   # must say 7
./test.sh 7
```
Look at the window while it runs: is the sea there, are there black squares, does it move smoothly? Add that to `notes.txt`. Push `part-7.txt` like the others and tell the owner the frame time of "everything" next to that of part 4 (141 ms). Then do part 8.

### Part 8: the same rock with four ships and 400 men
Part 6 ran in the same slow sea, which hid what men and ships cost. So once more with the cheaper sea, before parts 1 and 2 are repeated:
```bash
awk '{print} /^    objects: \[$/ {print "        (name: \"far rock\", body: (kind: Static, layer: World, shape: Box(half: (3.0, 5.0, 3.0)), pose: (position: (3000.0, 0.0, 3000.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: None),"}' scenarios/battle_four_ships.scenario.ron > scenarios/four_rock.scenario.ron
diff scenarios/battle_four_ships.scenario.ron scenarios/four_rock.scenario.ron | grep -c 'far rock'   # must say 1
echo 'scenarios/four_rock.scenario.ron --quality medium --wet 1 --mirror --mac-test d --size 2560x1440 --minutes 7' >> parts.txt
grep -c . parts.txt   # must say 8
./test.sh 8
```
Push `part-8.txt` and tell the owner the frame times of "everything", "1 ship" and "1 man". Then go on with the parts that are left.

## 5. Before a second package: parts 2 and 3 don't fit together
Part 2 says 17 ms a frame for "everything" and has no graphics card times. Part 3 says 149 ms for the same picture, with the card at 137 ms. At least one is wrong. After the last part, please:
1. Copy what each run printed next to its results, without paths under `/Users`: `for n in 1 2 3 4 5 6; do sed 's#/Users/[^/ ]*#~#g' ../mac-speed-test/results/part-$n.log | tail -n 150 > docs/mac-speed-hour/part-$n.log.txt; done`
   Then look for refused work: `grep -nE "command buffer|Insufficient Memory|abort|Timeout|Ignored|ERROR|lost" ../mac-speed-test/results/part-*.log | sed 's#/Users/[^/ ]*#~#g' | cut -c1-300 | head -60 > docs/mac-speed-hour/refused.txt`. An empty file is an answer too.
2. Add to `notes.txt`: how many copies of `eng-view` are running (`pgrep -x eng-view | wc -l`, it should be 0 between parts), the last line of `memory_pressure`, the line `sysctl vm.swapusage`, and whether the picture moved, stood still or was black during part 2.
3. Run part 2 again as `part-2-again.txt`, with nothing else busy, and push it all. Keep the first one.

## 6. Look for a second package
After that, `git fetch origin claude/relaxed-mccarthy-flg182` and read "Which package" there again. If it names a newer run and the owner still has time, do steps 2 to 4 with it in a new folder. Otherwise tell the owner that the Mac is free again, and give the three most important numbers in plain words.

## Which package
- `RUN`: `52114272470`
- `NAME`: `mac-speed-test-macos-15`
- `SUM`: `e3d78af43712002d1c3425a85f092e5d10c20702bb256478a1576f0c9651e626`

`commit.txt` in it starts with `c01bfa01`. Part 1 ran to its end on one of GitHub's Macs.
