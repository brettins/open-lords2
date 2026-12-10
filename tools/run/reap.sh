#!/usr/bin/env bash
# Headless leftovers no session owns (#164): an Xvfb whose launcher is gone and which has no
# client; a game, ffmpeg, xdotool or xvfb-run whose display has no server; an X lock whose
# server is dead.
#
#   agent.sh reap           list, with the reason each one is left
#   agent.sh reap --stop    SIGTERM the orphans, remove the dead locks
#
# Left alone: a sandbox's processes (agent.sh stop, prune), a display with a client, a
# server that is not Xvfb, a systemd service, a game or tool with WAYLAND_DISPLAY, anything
# under ten minutes old.
set -uo pipefail

stop=; [ "${1:-}" = --stop ] && stop=1
me=$(id -u)
min_age=600
command -v ss >/dev/null || { echo "reap: ss (iproute2) is how a display's clients are seen" >&2; exit 2; }

env_of() { tr '\0' '\n' < "/proc/$1/environ" 2>/dev/null | sed -n "s/^$2=//p" | head -1; }
has_env() { grep -qzE "^$2=" "/proc/$1/environ" 2>/dev/null; }
field() { ps -o "$2=" -p "$1" 2>/dev/null | sed 's/^ *//; s/ *$//'; }
reparented() {
  local pp; pp=$(field "$1" ppid)
  [ "$pp" = 1 ] || [ "$(cat "/proc/$pp/comm" 2>/dev/null)" = systemd ]
}
server_up() { local p; p=$(tr -d ' \n\0' < "/tmp/.X$1-lock" 2>/dev/null); [ -n "$p" ] && [ -d "/proc/$p" ]; }

# A blind ss (a network namespace) would read as "no clients" for every display.
# Read whole, then matched: under pipefail a grep -q that exits early fails the pipe (141).
[ -n "$(ss -xlH 2>/dev/null)" ] || { echo "reap: ss lists no unix sockets here; nothing is judged" >&2; exit 2; }
clients() { local o; o=$(ss -xH 2>/dev/null | grep -v LISTEN || true); grep -qE "X11-unix/X$1( |\$)" <<< "$o"; }
listening() { local o; o=$(ss -xlH 2>/dev/null || true); grep -qE "X11-unix/X$1( |\$)" <<< "$o"; }
holders=$(grep -zoHE '^DISPLAY=:[0-9]+(\.[0-9]+)?$' /proc/[0-9]*/environ 2>/dev/null | tr '\0' '\n' |
  sed -E 's|^/proc/([0-9]+)/environ:DISPLAY=:([0-9]+)(\.[0-9]+)?$|\2 \1|' || true)

orphans=() left=0
verdict() {
  local pid=$1 what=$2 why=$3
  if [ -z "$why" ]; then
    orphans+=("$pid ${what%% *} ${what##*:}")
    printf 'orphan  %-8s %-18s %s\n' "$pid" "$what" "$(field "$pid" lstart)"
  else
    left=$((left + 1))
    printf 'left    %-8s %-18s %s  (%s)\n' "$pid" "$what" "$(field "$pid" lstart)" "$why"
  fi
}

for pid in $(pgrep -u "$me" -x Xvfb || true); do
  n=$(field "$pid" args | grep -oE ' :[0-9]+' | head -1 | tr -d ' :')
  other=$(printf '%s\n' "$holders" | awk -v n="$n" -v p="$pid" '$1 == n && $2 != p { print $2; exit }')
  why=
  if has_env "$pid" L2_SANDBOX; then why="a sandbox's: agent.sh stop or prune"
  elif [ -z "$n" ]; then why="no display number on its command line"
  elif ! reparented "$pid"; then why="its launcher $(field "$pid" ppid) is alive"
  elif grep -q '\.service$' "/proc/$pid/cgroup" 2>/dev/null; then why="a systemd service"
  elif [ "$(field "$pid" etimes)" -lt "$min_age" ]; then why="under ten minutes old"
  elif clients "$n"; then why="a client is connected"
  elif [ -n "$other" ]; then why="pid $other ($(field "$other" comm)) has DISPLAY=:$n"
  fi
  verdict "$pid" "Xvfb :$n" "$why"
done

for name in l2-game ffmpeg xdotool xvfb-run; do
  for pid in $(pgrep -u "$me" -x "$name" || true); do
    d=$(env_of "$pid" DISPLAY); n=${d#:}
    why=
    if has_env "$pid" L2_SANDBOX; then why="a sandbox's: agent.sh stop or prune"
    elif has_env "$pid" WAYLAND_DISPLAY; then why="on the desktop"
    elif ! reparented "$pid"; then why="its launcher $(field "$pid" ppid) is alive"
    elif [ "$(field "$pid" etimes)" -lt "$min_age" ]; then why="under ten minutes old"
    elif [ "$name" = xvfb-run ]; then
      [ -z "$(pgrep -P "$pid" || true)" ] || why="it has children"
    elif [ -z "$n" ] || [ "$n" != "${n#*[!0-9]}" ]; then why="no X display in its environment"
    elif server_up "$n"; then why="its display $d has a server"
    fi
    verdict "$pid" "$name ${d:-}" "$why"
  done
done

stopped=0
if [ -n "$stop" ] && [ "${#orphans[@]}" -gt 0 ]; then
  pids=()
  for o in "${orphans[@]}"; do
    read -r pid name n <<< "$o"
    # Judged seconds ago: the pid must still be that program, its display still clientless.
    [ "$(field "$pid" comm)" = "$name" ] || continue
    if [ "$name" = Xvfb ] && clients "$n"; then echo "left    $pid  a client connected since"; continue; fi
    kill -TERM "$pid" 2>/dev/null && pids+=("$pid")
  done
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    alive=0
    for pid in "${pids[@]}"; do [ -d "/proc/$pid" ] && alive=$((alive + 1)); done
    [ "$alive" = 0 ] && break
    sleep 0.5
  done
  stopped=$((${#pids[@]} - alive))
fi

locks=0
for f in /tmp/.X*-lock; do
  [ -O "$f" ] || continue
  n=${f#/tmp/.X}; n=${n%-lock}
  server_up "$n" && continue
  listening "$n" && continue
  locks=$((locks + 1))
  if [ -n "$stop" ]; then
    rm -f -- "$f"
    [ -O "/tmp/.X11-unix/X$n" ] && rm -f -- "/tmp/.X11-unix/X$n"
    echo "removed $f"
  else
    echo "stale   $f"
  fi
done

if [ -n "$stop" ]; then
  echo "reap: stopped $stopped of ${#orphans[@]} orphans (SIGTERM), left $left, removed $locks dead locks"
  [ "$stopped" = "${#orphans[@]}" ] || echo "reap: $((${#orphans[@]} - stopped)) ignored SIGTERM; reap never sends SIGKILL"
else
  echo "reap: ${#orphans[@]} orphans, $left left, $locks dead locks; --stop to end them"
fi
