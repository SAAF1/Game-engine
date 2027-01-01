#!/bin/bash
# Lets Claude build the jobs of queue.txt on the owner's Mac, with the owner's own key. README.md explains it.
# `run.sh [DOLLARS]`: stops before that much more is spent, counted from this start, after "stop" in queue.txt, or with
# Ctrl-C. Without a number it asks. Start it again to go on.
# Everything stays in ~/ship-speed-hour. Written for the old bash 3.2 of macOS.
set -u
most=${1:-}
base=${SHIP_FOLDER:-$HOME/ship-speed-hour}
home=claude/relaxed-mccarthy-flg182
url=${SHIP_URL:-https://github.com/SAAF1/Game-engine.git}
wait_s=${SHIP_WAIT:-60}
if [ -z "$most" ]; then
  printf 'How many dollars of credit are left? Only the whole number, like 35, then Enter: '
  read -r most < /dev/tty
fi
[[ $most =~ ^[0-9]+$ ]] || { echo "STOPPED: that should be a whole number, like 35. Paste the same line again."; exit 1; }
mkdir -p "$base" && base=$(cd "$base" && pwd) && cd "$base" || exit 1
work=$base/build
mkdir -p "$work"/{claimed,done,spent,report,logs}
source=$work/repo

say_it() { echo "$(date +%H:%M) $*"; }
stop() { echo; echo "STOPPED: $*"; exit 1; }

# One at a time. A lock left by a run that is gone doesn't count.
if [ -f "$work/pid" ] && kill -0 "$(cat "$work/pid")" 2> /dev/null; then stop "it already runs in another window."; fi
echo $$ > "$work/pid"
trap 'trap - EXIT INT TERM; rm -f "$work/pid"; kill 0' EXIT INT TERM

# Tools. Rust, CMake and Node live inside the folder.
export PATH="$base/cargo/bin:$base/python/bin:$base/node/bin:$HOME/.local/bin:$PATH:$work/tools/gh_2.89.0_macOS_arm64/bin"
# Git must never ask for a password in the middle of the work.
export GIT_TERMINAL_PROMPT=0
[ -d "$base/rustup" ] && export RUSTUP_HOME=$base/rustup CARGO_HOME=$base/cargo
for tool in git cargo python3 cmake; do command -v $tool > /dev/null || stop "$tool is missing. Tell Claude in the chat."; done
if ! command -v claude > /dev/null; then
  printf 'Claude Code is not on this Mac yet. Install it from claude.ai now? [y/N] '
  read -r yes < /dev/tty
  [ "$yes" = y ] || [ "$yes" = Y ] || stop "nothing was installed."
  curl -fsSL https://claude.ai/install.sh | bash || stop "the install failed."
  command -v claude > /dev/null || stop "claude still isn't found. Tell Claude in the chat."
fi
claude --help 2> /dev/null | grep -q -e --permission-prompts || stop "Claude Code on this Mac is too old. Type: claude update    Then paste the same line again."
if ! node -e 'const [a, b] = process.versions.node.split(".").map(Number); process.exit(a > 22 || (a === 22 && b >= 15) ? 0 : 1)' 2> /dev/null; then
  say_it "getting Node, into the folder only"
  name=node-v22.24.0-darwin-arm64
  curl -fsSL "https://nodejs.org/dist/v22.24.0/$name.tar.gz" -o "$work/node.tar.gz" || stop "Node could not be downloaded."
  echo "3c50870c74752340f1413be9b5005f1b1d71dbbe8e1a890a9425568614a75b5b  $work/node.tar.gz" | shasum -a 256 -c - > /dev/null || stop "the Node download is damaged."
  mkdir -p "$base/node" && tar -xzf "$work/node.tar.gz" -C "$base/node" --strip-components 1 && rm "$work/node.tar.gz"
fi
free_gb() { df -Pk "$base" | awk 'NR == 2 {print int($4 / 1048576)}'; }
free=$(free_gb)
# What the speed tests built. Cargo marks such folders, and the next speed test builds it again.
if [ "$free" -lt 50 ] && [ -f "$base/target/CACHEDIR.TAG" ]; then
  echo "$free GB are free on this Mac. The last speed test left $(du -sh "$base/target" | awk '{print $1}') of build leftovers that nobody needs any more."
  printf 'Delete them? Nothing of yours is in there. [y/N] '
  read -r yes < /dev/tty
  if [ "$yes" = y ] || [ "$yes" = Y ]; then rm -rf "$base/target"; free=$(free_gb); echo "Now $free GB are free."; fi
fi
lanes="a b"
[ "$free" -ge 45 ] || lanes=a
# What the builders built here before can go: it is built again.
[ "$free" -ge 20 ] || { rm -rf "$work"/target-[ab]; free=$(free_gb); }
[ "$free" -ge 20 ] || stop "only $free GB are free on this Mac, and it needs 20."

# The project. Pushed with the sign-in that already pushes the speed results.
[ -d "$base/results-repo" ] && url=$(git -C "$base/results-repo" remote get-url origin)
[ -d "$source" ] || say_it "downloading the project, 2 GB, this shows nothing for a while"
[ -d "$source" ] || git clone -q "$url" "$source" || stop "the project could not be downloaded."
for what in name email; do
  value=$(git -C "$base/results-repo" config "user.$what" 2> /dev/null || git config "user.$what")
  [ -n "$value" ] || stop "git doesn't know who commits here. Tell Claude in the chat."
  git -C "$source" config "user.$what" "$value"
done
fetch() { git -C "$source" fetch -q origin '+refs/heads/main:refs/remotes/origin/main' "+refs/heads/$home:refs/remotes/origin/$home"; }
fetch || stop "GitHub can't be reached."
can_push() { git -C "$source" push -q --dry-run origin origin/main:refs/heads/build/try > /dev/null 2>&1; }
use_gh() { # Only for this copy of the project: the Mac's own git settings stay as they are.
  git -C "$source" config --unset-all credential.https://github.com.helper
  git -C "$source" config --add credential.https://github.com.helper ""
  git -C "$source" config --add credential.https://github.com.helper "!'$(command -v gh)' auth git-credential"
}
[ -d "$work/gh" ] && export GH_CONFIG_DIR=$work/gh
if ! can_push && command -v gh > /dev/null && gh auth token > /dev/null 2>&1; then use_gh; fi
if ! can_push; then
  export GH_CONFIG_DIR=$work/gh
  if ! command -v gh > /dev/null; then
    say_it "getting GitHub's sign-in tool, into the folder only"
    name=gh_2.89.0_macOS_arm64
    curl -fsSL "https://github.com/cli/cli/releases/download/v2.89.0/$name.zip" -o "$work/gh.zip" || stop "GitHub's sign-in tool could not be downloaded."
    echo "2423d02ec0a2094898c378703a1b28a5846c08700f87461363857cb8cb3fda94  $work/gh.zip" | shasum -a 256 -c - > /dev/null || stop "the download of GitHub's sign-in tool is damaged."
    mkdir -p "$work/tools" && unzip -qo "$work/gh.zip" -d "$work/tools" && export PATH="$work/tools/$name/bin:$PATH" && rm "$work/gh.zip"
  fi
  if ! gh auth token > /dev/null 2>&1; then
    echo
    echo "This Mac has to sign in to GitHub once, so that it can save the work there."
    echo "Press Enter at each question. Your browser opens. The code below is already copied: paste it there, then click Authorize."
    echo
    GIT_CONFIG_GLOBAL=$work/gh-git-settings gh auth login --hostname github.com --git-protocol https --web --clipboard < /dev/tty || stop "the sign-in to GitHub didn't work."
  fi
  use_gh
  can_push || stop "that GitHub account may not save to this project. Sign in as the project's owner, or tell Claude in the chat."
fi
say_it "GitHub works"

# The key: typed here, kept in memory only, never in a file, a log or a command line.
unset ANTHROPIC_AUTH_TOKEN ANTHROPIC_BASE_URL CLAUDE_CODE_OAUTH_TOKEN CLAUDE_CODE_USE_BEDROCK CLAUDE_CODE_USE_VERTEX CLAUDE_CODE_USE_FOUNDRY
for try in 1 2 3 4 5; do
  case ${ANTHROPIC_API_KEY:-} in sk-ant-*) break ;; esac
  [ $try = 1 ] || echo "That wasn't a Claude key. Those start with sk-ant-"
  [ $try = 5 ] && stop "no key."
  echo
  printf 'Now the Claude key, the one that starts with sk-ant-. Paste it and press Enter. Nothing will show while you paste: '
  read -rs ANTHROPIC_API_KEY < /dev/tty; echo
  ANTHROPIC_API_KEY=$(printf %s "$ANTHROPIC_API_KEY" | tr -d '[:space:]')
done
export ANTHROPIC_API_KEY
# Its own settings folder: no sign-in of a subscription, no mail or other connections of the owner.
export CLAUDE_CONFIG_DIR=$work/claude
# Programs that Claude starts don't get to see the key.
export CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1
export BASH_DEFAULT_TIMEOUT_MS=1800000 BASH_MAX_TIMEOUT_MS=3600000 CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=3600000
export CARGO_INCREMENTAL=1 CARGO_BUILD_JOBS=4
# Quicker second builds take many GB more.
[ "$free" -ge 45 ] || export CARGO_INCREMENTAL=0

allowed="Read,Edit,Write,Glob,Grep,Agent"
for word in cargo node npm python3 cd ls cat head tail sed awk grep find sort uniq wc cut tr diff echo printf test mkdir touch cp mv sleep date which time xargs \
  "git add" "git commit" "git status" "git diff" "git log" "git show" "git grep" "git rev-parse" "git merge-base" "git ls-files" "git restore" "git checkout" "git stash" "git branch" "git blame" "git mv" "git rm" "git merge"; do
  allowed="$allowed,Bash($word *),Bash($word)"
done
refused="Bash(git push *),Bash(sudo *),Bash(curl *),Bash(wget *),Bash(ssh *),Bash(security *),Bash(osascript *),Bash(open *),Bash(claude *),WebFetch"

field() { python3 -I -c 'import json, sys
try: print(json.load(open(sys.argv[1])).get(sys.argv[2], ""))
except Exception: print("")' "$1" "$2"; }
sum() { cat "$work"/spent/* 2> /dev/null | awk '{s += $1} END {printf "%.2f", s}'; }
less() { awk "BEGIN {exit !($1 < $2)}"; }

# ask LABEL FOLDER DOLLARS MODEL EFFORT EXTRA-REFUSED [options]: one run of Claude. The prompt comes on stdin.
# Its price counts as spent in full until the true one is known.
ask() {
  local label=$1 folder=$2 dollars=$3 model=$4 effort=$5 more=$6 try cost
  shift 6
  cat > "$work/logs/$label.prompt"
  for try in 1 2 3; do
    echo "$dollars" > "$work/spent/$label-$try"
    (cd "$folder" && claude -p --model "$model" --effort "$effort" --max-budget-usd "$dollars" --output-format json \
      --permission-mode acceptEdits --permission-prompts none --strict-mcp-config --setting-sources project \
      --allowedTools "$allowed" --disallowedTools "$refused$more" "$@" < "$work/logs/$label.prompt") \
      > "$work/logs/$label.json" 2> "$work/logs/$label.err"
    cost=$(field "$work/logs/$label.json" total_cost_usd)
    # A run that goes on from an earlier one may name the price of both together, but never costs much above its limit.
    [ -n "$cost" ] && awk "BEGIN {c = $cost; m = $dollars * 1.25; print (c < m ? c : m)}" > "$work/spent/$label-$try"
    [ "$(field "$work/logs/$label.json" is_error)" = False ] && return 0
    [ "$(field "$work/logs/$label.json" subtype)" = error_max_budget_usd ] && return 2
    # It did real work before it failed: starting over would pay twice.
    if [ -n "$cost" ] && less 0.5 "$cost"; then return 1; fi
    say_it "$label didn't work: $( { field "$work/logs/$label.json" result; cat "$work/logs/$label.err"; } | tr '\n' ' ' | cut -c1-200)"
    [ -z "$cost" ] && echo 0 > "$work/spent/$label-$try"
    [ "$label" = first-try ] && return 1
    sleep $((wait_s * try * 2))
  done
  return 1
}

# Puts how it goes on a branch of its own. This repo is public: no paths, no key, no prices.
report() {
  local tree commit try
  for try in 1 2 3 4 5 6 7 8 9 10; do mkdir "$work/reporting" 2> /dev/null && break; sleep 2; done
  { echo "$(date -u +%Y-%m-%dT%H:%MZ) $1"; } >> "$work/report/status.txt"
  rm -f "$work/index"
  tree=$(export GIT_INDEX_FILE=$work/index; git -C "$source" --work-tree="$work/report" add -A . && git -C "$source" write-tree) \
    && commit=$(git -C "$source" commit-tree -m "How the building goes" "$tree") \
    && git -C "$source" push -q --force origin "$commit:refs/heads/mac/build-status" 2> /dev/null || say_it "could not report"
  rmdir "$work/reporting" 2> /dev/null
}
keep_text() { field "$work/logs/$1.json" result | sed -e 's#/Users/[^/ ]*#~#g' -e 's#sk-ant-[A-Za-z0-9_-]*#(key)#g' > "$work/report/$1.txt"; }

# Commits what was left lying and pushes the branch.
save() {
  local folder=$1 name=$2
  if [ -n "$(git -C "$folder" status --porcelain)" ]; then
    git -C "$folder" add -A && git -C "$folder" commit -qm "Save unfinished work"
  fi
  git -C "$folder" push -q origin "HEAD:refs/heads/build/$name" 2> /dev/null || { say_it "$name: could not push, it stays on this Mac"; return 1; }
}

run_job() {
  local lane=$1 name=$2 from=$3 model=$4 effort=$5 dollars=$6 folder=$work/lane-$1 start code session reviewer
  part() { awk "BEGIN {printf \"%.2f\", $dollars * $1}"; }
  start=$(date +%s)
  [ -d "$folder" ] || git -C "$source" worktree add -q --detach "$folder" origin/main || return
  if git -C "$source" show-ref -q --verify "refs/heads/build/$name"; then git -C "$folder" checkout -q "build/$name"
  else git -C "$folder" checkout -q --no-track -b "build/$name" "$from"; fi || { say_it "$name: could not start"; return; }
  export CARGO_TARGET_DIR=$work/target-$lane
  # The Mac must not run full: this worker's own build output goes, and is built again.
  [ "$(free_gb)" -ge 10 ] || rm -rf "$CARGO_TARGET_DIR"
  say_it "$name: building"; report "$name: building"
  { cat <<TEXT
You are a builder of this project, alone on the owner's Mac. Nobody can answer questions. AGENTS.md holds, except for the end of a session: DON'T push and don't open a pull request. A script does that when you are done. Commit on the current branch, often, in small steps. If it already has commits beyond $from, an earlier run was cut off: look at them and go on from there.

Read first: docs/specs/HOW-WE-BUILD.md, "Rules for a round alone" in docs/specs/NEXT-ROUND.md, the two lists of docs/LATER.md that it names, then only your plan and the README of each crate you touch.

- Before you write the code, let a helper (Agent tool) that only gets the plan write the expected answers as tests. You may not weaken them. If one is wrong, say so in your last message.
- Build only what the job says. Two honest tries at anything stubborn, then leave it out and say so.
- Before you finish: cargo xtask check, and the tests of the crates you touched. Never loosen a test, a limit or a check.
- This Mac has a real graphics chip, so stored pictures can differ slightly here. Never change a stored picture. GitHub judges those.
- Another builder works on this Mac in another folder. Stay in yours. Run long commands in the foreground.
- The repo is public: no names, no paths of this Mac, no prices.
- Tick your part in the task file of collab/tasks.
- Your last message is the text of the pull request, in plain words, under 250 words: what it does, what was measured, which checks you ran and how they ended, what is missing.

YOUR JOB
TEXT
    git -C "$source" show "origin/$home:tools/mac-build/jobs/$name.md"; } \
    | ask "$name-1-build" "$folder" "$(part 0.65)" "$model" "$effort" ""
  code=$?
  save "$folder" "$name"; keep_text "$name-1-build"
  session=$(field "$work/logs/$name-1-build.json" session_id)
  if [ $code != 0 ]; then
    echo "not finished" > "$work/done/$name"
    say_it "$name: not finished, what there is was pushed"; report "$name: NOT FINISHED (code $code)"; return
  fi
  if [ "$(git -C "$folder" rev-parse HEAD)" = "$(git -C "$folder" rev-parse "$from")" ]; then
    echo "nothing" > "$work/done/$name"; say_it "$name: nothing was built"; report "$name: NOTHING BUILT"; return
  fi

  say_it "$name: a second Claude reviews it"; report "$name: review"
  { cat <<TEXT
You review work that another agent built. Change nothing. The work is git diff $from...HEAD on the current branch. AGENTS.md, docs/specs/NEXT-ROUND.md ("Rules for a round alone") and the two lists of docs/LATER.md named there hold. Look for real faults: wrong results, plan not met, saving or replay broken, weak or loosened tests, claims that aren't true, things nobody asked for. Run the tests that settle a doubt. Don't list matters of taste.
Your last message: each fault with file, line and how it goes wrong, worst first. The very last line is "VERDICT: merge" or "VERDICT: fix".

WHAT WAS ORDERED
TEXT
    git -C "$source" show "origin/$home:tools/mac-build/jobs/$name.md"; } \
    | ask "$name-2-review" "$folder" "$(part 0.15)" "$model" "$effort" ",Edit,Write,Bash(git commit *),Bash(git add *),Bash(git checkout *),Bash(git restore *),Bash(git stash *)"
  code=$?
  git -C "$folder" checkout -q -- . 2> /dev/null
  keep_text "$name-2-review"; reviewer=$(field "$work/logs/$name-2-review.json" session_id)
  if [ $code != 0 ]; then
    echo "not reviewed" > "$work/done/$name"; say_it "$name: built, but the review broke off"; report "$name: BUILT, NOT REVIEWED"; return
  fi

  if ! grep -q "VERDICT: merge" "$work/report/$name-2-review.txt"; then
    say_it "$name: mending what the review found"; report "$name: mending"
    { echo "A reviewer found this. Mend what is right, commit, run the checks it touches again. If a point is wrong, say why. Your last message is again the whole text of the pull request."; echo; cat "$work/report/$name-2-review.txt"; } \
      | ask "$name-3-mend" "$folder" "$(part 0.15)" "$model" "$effort" "" --resume "$session"
    save "$folder" "$name"; keep_text "$name-3-mend"
    { echo "The builder mended the work and says the following. Check the new commits against your list. Same rules, same last line."; echo; cat "$work/report/$name-3-mend.txt"; } \
      | ask "$name-4-look" "$folder" "$(part 0.05)" "$model" "$effort" ",Edit,Write,Bash(git commit *),Bash(git add *),Bash(git checkout *),Bash(git restore *),Bash(git stash *)" --resume "$reviewer"
    git -C "$folder" checkout -q -- . 2> /dev/null
    keep_text "$name-4-look"
    grep -q VERDICT "$work/report/$name-4-look.txt" || { say_it "$name: the second look broke off"; report "$name: SECOND LOOK BROKE OFF"; }
  fi
  echo ok > "$work/done/$name"
  say_it "$name: done after $(( ($(date +%s) - start) / 60 )) minutes. About \$$(sum) of \$$most used"
  report "$name: DONE"
}

# Takes the next job whose ground is ready. A job on `build/x` waits until x is done.
lane() {
  local lane=$1 queue name from model effort dollars rest took left idle=0
  while :; do
    fetch
    queue=$(git -C "$source" show "origin/$home:tools/mac-build/queue.txt")
    if echo "$queue" | grep -qx stop; then say_it "told to stop"; return; fi
    took=no
    while read -r name from model effort dollars rest <&5; do
      [[ $name =~ ^[a-z0-9-]+$ && $dollars =~ ^[0-9]+$ ]] || continue
      [ -e "$work/done/$name" ] && continue
      left=$(awk "BEGIN {printf \"%.2f\", $most - $(sum)}")
      less "$left" "$dollars" && continue
      case $from in
        main) from=origin/main ;;
        build/*) [ "$(cat "$work/done/${from#build/}" 2> /dev/null)" = ok ] || continue ;;
        *) continue ;;
      esac
      mkdir "$work/claimed/$name" 2> /dev/null || continue
      took=yes; idle=0
      run_job "$lane" "$name" "$from" "$model" "$effort" "$dollars" < /dev/null
      [ -e "$work/done/$name" ] || echo "could not start" > "$work/done/$name"
      break
    done 5<<< "$queue"
    if [ $took = no ]; then
      left=$(awk "BEGIN {printf \"%.2f\", $most - $(sum)}")
      if less "$left" 5 && [ -z "$(ls "$work/claimed" | while read -r n; do [ -e "$work/done/$n" ] || echo "$n"; done)" ]; then say_it "the money for this is used up"; return; fi
      [ $((idle % 30)) = 0 ] && say_it "worker $lane waits for work"
      idle=$((idle + 1)); sleep "$wait_s"
    fi
  done
}

# A run that was cut off gives its jobs back. The commits it made stay.
rm -rf "$work/claimed" "$work/reporting"; mkdir -p "$work/claimed"
# The dollars count from now: what earlier runs cost is already gone from the credit.
mv "$work/spent" "$work/spent-before-$(date +%s)" && mkdir "$work/spent" || stop "the count could not be started."
say_it "trying the key"
if ! echo "Answer with the word ok." | ask first-try "$work" 1 haiku low ",Bash,Edit,Write"; then
  stop "the key was refused, or the account has no credit. See the line above."
fi
if command -v caffeinate > /dev/null; then caffeinate -is -w $$ & fi
echo
say_it "IT WORKS. Leave this window open, the lid open and the charger in. You can go on using the Mac."
say_it "It stops by itself before \$$most. To stop it now: Ctrl-C."
report "started, $(echo $lanes | wc -w | tr -d ' ') workers, $free GB free"
# Never fill the owner's disk.
( while sleep 20; do
    if [ "$(free_gb)" -lt 5 ]; then say_it "STOPPED: this Mac is nearly full. What was built is kept. Tell Claude in the chat."; kill $$; fi
  done ) &
pids=
for one in $lanes; do lane "$one" & pids="$pids $!"; sleep 5; done
wait $pids
report "all workers ended"
say_it "Finished. You can close this window."
