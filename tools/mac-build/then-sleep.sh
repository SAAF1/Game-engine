#!/bin/bash
# Puts this Mac to sleep once the builder (run.sh) has ended, or has had nothing in hand for ten minutes: then what is
# left of the credit fits no job. The builder itself keeps the Mac awake until then. Ctrl-C: the Mac stays awake.
main() {
  local work=${SHIP_FOLDER:-$HOME/ship-speed-hour}/build tick=${SHIP_TICK:-30} idle=0 busy name left
  runs() { [ -f "$work/pid" ] && kill -0 "$(cat "$work/pid")" 2> /dev/null; }
  runs || { echo "The builder isn't running, so nothing was done."; return 1; }
  echo "OK. This Mac goes to sleep when the builder is finished. Leave both windows open. Ctrl-C here to cancel."
  while runs && [ $idle -lt 20 ]; do
    busy=no
    for name in "$work"/claimed/*; do
      [ -e "$name" ] && [ ! -e "$work/done/${name##*/}" ] && busy=yes
    done
    if [ $busy = yes ]; then idle=0; else idle=$((idle + 1)); fi
    sleep "$tick"
  done
  echo "The builder is finished. Going to sleep in one minute. Ctrl-C here to stay awake."
  for left in 1 2 3 4 5 6; do sleep $((tick / 3)); done
  # One that only waits would go on keeping the Mac awake.
  runs && kill "$(cat "$work/pid")"
  sleep 2
  pmset sleepnow
}
main
