#!/bin/bash
# Builds and measures on the owner's Mac whatever job.txt asks for, and pushes the numbers. docs/MAC-LOOP.md explains it.
# `loop.sh FOLDER [MINUTES]`: everything stays in FOLDER. Stops after MINUTES, after "stop" in job.txt, or with Ctrl-C.
set -u
base=$(cd "$1" && pwd) || exit 1
end=$(( $(date +%s) + ${2:-120} * 60 ))
home=claude/relaxed-mccarthy-flg182
source=$base/source results=$base/results-repo
export RUSTUP_HOME=$base/rustup CARGO_HOME=$base/cargo CARGO_TARGET_DIR=$base/target
export PATH=$base/cargo/bin:$base/python/bin:$PATH
# The Mac must stay awake.
if command -v caffeinate > /dev/null; then caffeinate -di -w $$ & fi

say_it() { echo "$(date +%H:%M:%S) $*"; }

# Puts the folder of a job on the results branch. This repo is public, so without the owner's paths.
report() {
  local from=$1 name=$2 to=$results/docs/mac-speed-hour/$2 file try
  mkdir -p "$to"
  for file in "$from"/*.txt "$from"/*.log; do
    [ -f "$file" ] || continue
    sed 's#/Users/[^/ ]*#~#g' "$file" | tail -n 400 > "$to/$(basename "${file%.txt}").txt"
  done
  for try in 1 2 3; do
    ( cd "$results" && git add docs/mac-speed-hour \
        && { git diff --cached --quiet || git commit -qm "Speed results from a real M1 Pro: $name"; } \
        && git pull -q --no-edit origin mac/speed-results && git push -q origin HEAD:mac/speed-results ) && return
    sleep 5
  done
  say_it "could not push $name, it stays in $from"
}

run_job() {
  local job=$1 text=$2 commit folder count part
  commit=$(echo "$text" | awk '$1 == "commit" {print $2; exit}')
  folder=$base/jobs/$job
  rm -rf "$folder"; mkdir -p "$folder/results"
  # Only work of this project's own two branches is ever built.
  if ! [[ $commit =~ ^[0-9a-f]{40}$ ]] || ! { git -C "$source" merge-base --is-ancestor "$commit" origin/night/speed \
      || git -C "$source" merge-base --is-ancestor "$commit" "origin/$home"; } 2> /dev/null; then
    echo "refused: $commit is on neither branch" > "$folder/results/build.txt"
    report "$folder/results" "$job"; return
  fi
  say_it "$job: building ${commit:0:8}"
  local start; start=$(date +%s)
  if ! { git -C "$source" checkout -q --force --detach "$commit" \
      && (cd "$source" && cargo build --release -p eng-bevy --bin eng-view); } > "$folder/build.log" 2>&1; then
    { echo "THE BUILD FAILED"; tail -n 80 "$folder/build.log"; } > "$folder/results/build.txt"
    say_it "$job: the build failed"; report "$folder/results" "$job"; return
  fi
  echo "built $commit in $(( $(date +%s) - start )) s" | tee "$folder/results/build.txt"
  # A copy, not a link: scenarios name their models as ../out, and through a link that is another folder.
  cp -R "$source/scenarios" "$folder/scenarios"; ln -s "$source/assets" "$folder/assets"
  ln -s "$base/mac-speed-test/out" "$folder/out"
  cp "$base/target/release/eng-view" "$source/tools/mac-speed-test/test.sh" "$folder/"
  # So that job.txt can name the scenarios of the first package as scenarios/../../mac-speed-test/scenarios/…
  [ -e "$base/jobs/mac-speed-test" ] || ln -s "$base/mac-speed-test" "$base/jobs/mac-speed-test"
  echo "$commit" > "$folder/commit.txt"
  echo "$text" | grep '^scenarios/' > "$folder/parts.txt"
  count=$(grep -c . "$folder/parts.txt")
  for ((part = 1; part <= count; part++)); do
    say_it "$job: part $part of $count, please leave the Mac alone"
    (cd "$folder" && ./test.sh "$part") > "$folder/run-$part.log" 2>&1
    report "$folder/results" "$job"
  done
  say_it "$job: done"
}

[ -d "$source" ] || git clone -q --filter=blob:none --no-checkout https://github.com/SAAF1/Game-engine.git "$source" || exit 1
if [ ! -d "$results" ]; then echo "no $results"; exit 1; fi
git -C "$results" switch -q mac/speed-results || exit 1
touch "$base/done.txt"
say_it "waiting for jobs"
while [ "$(date +%s)" -lt $end ]; do
  if git -C "$source" fetch -q origin "+refs/heads/$home:refs/remotes/origin/$home" "+refs/heads/night/speed:refs/remotes/origin/night/speed"; then
    text=$(git -C "$source" show "origin/$home:tools/mac-speed-test/job.txt")
    job=$(echo "$text" | awk '$1 == "job" {print $2; exit}')
    if [ "$job" = stop ]; then say_it "told to stop"; exit 0; fi
    if [[ $job =~ ^[a-z0-9-]+$ ]] && ! grep -qx "$job" "$base/done.txt"; then
      echo "$job" >> "$base/done.txt"
      run_job "$job" "$text"
      say_it "waiting for the next job"
    fi
  fi
  sleep 30
done
say_it "time is up"
