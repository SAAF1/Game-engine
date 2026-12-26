# g.sh <scene past|pan> <look> <name> [w h]: draws a film
S=/tmp/claude-0/s/385266907715/scratchpad; cd $S
d=film; [ $1 = pan ] && d=film/pan
./${SHOT:-shot-j} $1.scenario.ron --film past --fps 30 --seconds 1.5 --look $2.look.ron --width ${4:-960} --height ${5:-600} --out $d/$3 2>&1 | grep -i "error\|can't\|seconds:"
