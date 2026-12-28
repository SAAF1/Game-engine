#!/bin/sh
# Looks for the mistakes that have cost whole Mac runs, before job.txt is pushed. Usage: check-job.sh [branch the job must contain]...
cd "$(dirname "$0")/../.." || exit 1
job=tools/mac-speed-test/job.txt
bad=0
wrong() { echo "WRONG: $*"; bad=1; }

commit=$(sed -n 's/^commit //p' "$job")
git cat-file -e "$commit^{commit}" 2>/dev/null && [ ${#commit} = 40 ] || { echo "WRONG: no such commit: $commit"; exit 1; }
[ -n "$(git branch -r --contains "$commit")" ] || wrong "the commit is not pushed"
for branch in "$@"; do
    git merge-base --is-ancestor "$branch" "$commit" || wrong "the commit does not contain $branch"
done
name=$(sed -n 's/^job //p' "$job")
git log --format=%H -- "$job" | while read -r old; do git show "$old:$job" | sed -n 's/^job //p'; done | grep -v "^$name$" | grep -q "^${name%%-*}-" &&
    wrong "another job has number ${name%%-*}"
grep "^scenarios/" "$job" > /dev/null || wrong "no scenario lines"
while read -r scenario options; do
    case $scenario in scenarios/*) ;; *) continue ;; esac
    git cat-file -e "$commit:$scenario" 2>/dev/null || wrong "$scenario is not in the commit"
    case "$scenario $options" in *loose*) case $options in *--loose*) ;; *) wrong "$scenario without --loose" ;; esac ;; esac
    minutes=$(echo "$options" | sed -n 's/.*--minutes \([0-9]*\).*/\1/p')
    [ "${minutes:-0}" -le 9 ] || wrong "--minutes $minutes is cut off at 10 minutes"
    camera=$(echo "$options" | sed -n 's/.*--camera \([a-z_]*\).*/\1/p')
    [ -z "$camera" ] || git show "$commit:$scenario" | grep -q "name: \"$camera\"" || wrong "$scenario has no camera $camera"
done < "$job"
[ $bad = 0 ] && echo "The job looks right."
exit $bad
