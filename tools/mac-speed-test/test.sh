#!/bin/bash
# Runs the parts in parts.txt, one after the other, on a Mac. `./test.sh 2 3` runs only those.
# `--fresh` in a part runs it under a name of its own, because macOS may keep a program's finished shaders by its name.
# Each part leaves its own files in results/ as soon as it is done, so stopping early loses nothing before it.
cd "$(dirname "$0")" || exit 1
# The longest a part may take before it is stopped.
most=${MOST_SECONDS:-600}
mkdir -p results
# The screen must stay on, or the window counts as hidden.
if command -v caffeinate > /dev/null; then caffeinate -di -w $$ & fi

# Files that changed since the package was made (the pictures and shapes of the ship did not). The first ones stay as *.first.
newer=$(cd -P assets/.. 2> /dev/null && pwd)/tools/mac-speed-test/newer
(cd "$newer" 2> /dev/null && find . -type f) | while read -r file; do
  [ -d "out/$(dirname "$file")" ] || continue
  [ -e "out/$file.first" ] || cp "out/$file" "out/$file.first"
  cp "$newer/$file" "out/$file" && echo "newer: $file"
done

about() {
  echo "commit $(cat commit.txt)"
  sw_vers -productVersion
  sysctl -n machdep.cpu.brand_string hw.memsize
  # Only these lines: the rest can hold the number of a screen.
  system_profiler SPDisplaysDataType | grep -E "Chipset Model|Total Number of Cores|Resolution|UI Looks"
  pmset -g batt | head -1
  pmset -g | grep -i lowpowermode
} 2> /dev/null
about | tee results/mac.txt

number=0 failed=0
while read -r -a words <&3; do
  # The program doesn't know this one.
  options=() fresh=
  for word in ${words[@]+"${words[@]}"}; do
    if [ "$word" = --fresh ]; then fresh=yes; else options+=("$word"); fi
  done
  [ ${#options[@]} -gt 0 ] || continue
  number=$((number + 1))
  if [ $# -gt 0 ] && ! printf '%s\n' "$@" | grep -qx "$number"; then continue; fi
  report=results/part-$number.txt
  rm -f "$report"
  echo; echo "=== part $number, $(date +%H:%M:%S): ${options[*]}"
  view=./eng-view
  if [ -n "$fresh" ]; then
    view=./eng-view-$(date +%s)-$number
    cp ./eng-view "$view" || { failed=$((failed + 1)); continue; }
  fi
  "$view" "${options[@]}" --benchmark "$report" < /dev/null > "results/part-$number.log" 2>&1 &
  program=$!
  ( sleep "$most"; kill $program ) 2> /dev/null &
  guard=$!
  wait $program; code=$?
  # Its `sleep` too, or it lives on.
  pkill -P $guard 2> /dev/null; kill $guard 2> /dev/null; wait $guard 2> /dev/null
  if [ -n "$fresh" ]; then rm -f "$view"; fi
  { echo; echo "part $number, exit code $code, run as $view, ended $(date +%H:%M:%S)"; pmset -g therm 2> /dev/null; } >> "$report"
  # The system writes here when the card refused work. Nothing else tells.
  {
    echo; echo "What the log says about trouble, each kind once:"
    grep -E "command buffer|Insufficient Memory|abort|Timeout|Ignored|ERROR|WARN|panic|lost" "results/part-$number.log" \
      | sed -E 's/^[^ ]*Z //; s/0x[0-9a-f]+/0x/g' | cut -c1-300 | sort | uniq -c | sort -rn | head -n 20
    sysctl vm.swapusage 2> /dev/null; memory_pressure -Q 2> /dev/null | tail -1
  } >> "$report"
  cat "$report"
  if [ $code != 0 ]; then failed=$((failed + 1)); tail -n 15 "results/part-$number.log"; fi
done 3< parts.txt
echo; echo "done, $failed parts went wrong"
[ $failed = 0 ]
