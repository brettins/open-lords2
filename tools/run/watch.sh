# Sourced by agent.sh: what ends a game or a display nobody stopped (#164).

# The session process: the Bash tool's shell ends with each call, `claude` with the session.
born() { ps -o lstart= -p "$1" 2>/dev/null || true; }
owner() {
  local p=$$
  while [ "${p:-1}" -gt 1 ]; do
    [ "$(cat "/proc/$p/comm" 2>/dev/null)" != claude ] || { echo "$p"; return; }
    p=$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' ' || true)
  done
}
# Detached, because SIGKILL and `timeout` skip an EXIT trap: 118 Xvfb outlived their
# launchers between 2026-12-05 and 12-10 (#164).
detach() { setsid bash "$root/tools/run/agent.sh" "$@" 9>&- </dev/null >/dev/null 2>&1 & }
tie() { [ -z "$2" ] || detach _watch "$1" "$2" "$(born "$2")" "${3:-}"; }
# Ends what `run` TAG started: its display, its command, its files. Optional STATE: the sandbox that ran it, for slot_reclaim (#412).
sweep() {
  local st=${2:-$state} f p
  end "$(cat "$st/run/$1.pid" 2>/dev/null || echo 0)" "$st"
  for f in $(grep -lzxF "L2_RUN=$1" /proc/[0-9]*/environ 2>/dev/null || true); do
    p=${f#/proc/}; p=${p%/environ}
    [ "$p" = $$ ] || end "$p" "$st"
  done
  rm -f "$st/run/$1".*
}
cmd_watch() {
  while mine "$1"; do
    [ "$(born "$2")" != "$3" ] || { sleep 2; continue; }
    if [ -n "$4" ]; then sweep "$4"; else end "$1"; fi
    return 0
  done
  [ -z "$4" ] || sweep "$4"
}
games() {
  local f n
  for f in "$run"/*.pid; do
    n=$(basename "$f" .pid)
    case "$n" in xvfb|run-*|'*') ;; *) ! alive "$n" || return 0 ;; esac
  done
  return 1
}
# The shared display ends ten seconds after the last game on it.
cmd_keep() {
  local pid idle=0
  pid=$(cat "$run/xvfb.pid")
  while mine "$pid"; do
    sleep 2
    lock
    if games; then idle=0; else idle=$((idle + 1)); fi
    if [ "$idle" -ge 5 ]; then end "$pid"; rm -f "$run"/xvfb.*; return; fi
    unlock
  done
}
