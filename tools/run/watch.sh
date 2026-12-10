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
cmd_watch() {
  local f p
  while mine "$1"; do
    [ "$(born "$2")" != "$3" ] || { sleep 2; continue; }
    end "$1"
    [ -n "$4" ] || return 0
    for f in $(grep -lzxF "L2_RUN=$4" /proc/[0-9]*/environ 2>/dev/null || true); do
      p=${f#/proc/}; end "${p%/environ}"
    done
    rm -f "$run/$4".*
  done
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
