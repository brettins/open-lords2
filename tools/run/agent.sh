#!/usr/bin/env bash
# One sandbox per worktree for builds, tests and headless game runs (#164, #166):
# its own target dir, X display, home and data folders, and a list of what it started.
# docs/environment.md "On Linux: agent.sh".
#
#   agent.sh cargo <args>       cargo, in the sandbox
#   agent.sh test <args>        cargo test --no-fail-fast; prints the install-gated skip count
#   agent.sh start [--as NAME] [--release] [--no-build] [--size WxH] [l2-game flags]
#   agent.sh x <command>        a command on this worktree's display (xdotool, magick import)
#   agent.sh run <command>      a command with a display of its own for as long as it runs
#   agent.sh stop [NAME]        kill what this worktree's sandbox started, and nothing else
#   agent.sh status | target | prune [--delete]
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)
die() { echo "agent.sh: $*" >&2; exit 2; }
path_of() { node "$root/tools/paths.js" "$1" 2>/dev/null || true; }

base=$(path_of LORDS2_AGENT_DIR)
[ -n "$base" ] || die "LORDS2_AGENT_DIR names no existing folder. Create one on a large disk and
  add LORDS2_AGENT_DIR=<folder> to paths.local in the main checkout (paths.local.example)."
state=$base/$(basename "$root")-$(printf %s "$root" | sha1sum | cut -c1-8)
run=$state/run
real_home=$HOME

sandbox() {
  mkdir -p "$state/target" "$state/home" "$run" "$state/remote"
  printf '%s\n' "$root" > "$state/worktree"
  export L2_SANDBOX=$state
  export CARGO_TARGET_DIR=$state/target
  export CARGO_HOME=${CARGO_HOME:-$real_home/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$real_home/.rustup}
  export PATH="$CARGO_HOME/bin:$PATH"
  if [ -z "${GIT_CONFIG_GLOBAL:-}" ] && [ -f "$real_home/.gitconfig" ]; then
    export GIT_CONFIG_GLOBAL=$real_home/.gitconfig
  fi
  export HOME=$state/home
  export XDG_DATA_HOME=$HOME/.local/share XDG_CONFIG_HOME=$HOME/.config XDG_CACHE_HOME=$HOME/.cache
  export LORDS2_SAVES=$XDG_DATA_HOME/open-lords2/saves
  export PULSE_SINK=l2null PIPEWIRE_NODE=l2null
  unset WAYLAND_DISPLAY DISPLAY XAUTHORITY LORDS2_REMOTE
  local k v
  for k in LORDS2_DIR LORDS2_DOS_DIR LORDS2_FIXTURES; do
    v=$(path_of "$k")
    if [ -n "$v" ]; then export "$k=$v"; else unset "$k"; echo "agent.sh: $k is not set; tests gated on it will skip" >&2; fi
  done
}

inside() {
  case "$(pwd -P)/" in "$root"/*) ;; *) die "run from inside $root; this script belongs to that worktree" ;; esac
}

# The marker is in the environment of everything the sandbox starts, so a pid that was
# reused by another program is never ours.
mine() { [ -r "/proc/$1/environ" ] && grep -qzxF "L2_SANDBOX=$state" "/proc/$1/environ" 2>/dev/null; }
alive() { [ -s "$run/$1.pid" ] && mine "$(cat "$run/$1.pid")"; }
all_mine() {
  local f pid
  for f in $(grep -lzxF "L2_SANDBOX=$state" /proc/[0-9]*/environ 2>/dev/null || true); do
    pid=${f#/proc/}; pid=${pid%/environ}
    [ "$pid" = "$$" ] || echo "$pid"
  done
}
end() {
  local pid=$1 i
  mine "$pid" || return 0
  kill -TERM "$pid" 2>/dev/null || return 0
  for i in 1 2 3 4 5 6; do mine "$pid" || return 0; sleep 0.5; done
  kill -KILL "$pid" 2>/dev/null || true
}

# Xvfb picks the number itself (-displayfd), so two sandboxes cannot be handed the same
# one; the cookie keeps another session's client off it even if it guesses the number.
display_up() {
  if alive xvfb; then return 0; fi
  local size=${1:-1706x960} cookie n i
  command -v Xvfb >/dev/null || die "Xvfb is not installed"
  : > "$run/Xauthority"; : > "$run/display"
  cookie=$(mcookie)
  xauth -q -f "$run/Xauthority" add :0 . "$cookie"
  setsid Xvfb -displayfd 3 -screen 0 "${size}x24" -nolisten tcp -auth "$run/Xauthority" \
    3>"$run/display" >"$run/xvfb.log" 2>&1 &
  echo $! > "$run/xvfb.pid"
  for i in $(seq 50); do [ -s "$run/display" ] && break; sleep 0.2; done
  n=$(cat "$run/display")
  [ -n "$n" ] || die "Xvfb did not start: $(cat "$run/xvfb.log")"
  xauth -q -f "$run/Xauthority" add ":$n" . "$cookie"
}
on_display() { export DISPLAY=":$(cat "$run/display")" XAUTHORITY="$run/Xauthority"; }

quiet() {
  command -v pactl >/dev/null || return 1
  pactl list short sinks 2>/dev/null | grep -qw l2null && return 0
  pactl load-module module-null-sink sink_name=l2null >/dev/null 2>&1
}

cmd_test() {
  inside
  local log="$run/test-$(date +%H%M%S)-$$.log" a rc skips nff=--no-fail-fast split=
  for a in "$@"; do
    [ "$a" = --no-fail-fast ] && nff=
    [ "$a" = -- ] && split=1
  done
  [ -n "$split" ] || set -- "$@" --
  # --show-output is what lets a passing test's SKIP line out of libtest's capture.
  set +e
  cargo test $nff "$@" --show-output 2>&1 | tee "$log" |
    awk '/^successes:$/{hide=1} /^(failures:|test result:)/{hide=0} !hide'
  rc=${PIPESTATUS[0]}
  set -e
  skips=$(grep -c '^SKIP ' "$log" || true)
  echo
  echo "install-gated tests skipped: $skips   (LORDS2_DIR=${LORDS2_DIR:-unset}, LORDS2_FIXTURES=${LORDS2_FIXTURES:-unset})"
  [ "$skips" = 0 ] || grep '^SKIP ' "$log" | sed -E 's/^SKIP [^ ]+: //' | sort | uniq -c | sed 's/^/  /'
  echo "target: $CARGO_TARGET_DIR   log: $log"
  exit "$rc"
}

cmd_start() {
  local name=game profile=debug flag= build=1 size=1706x960
  while [ $# -gt 0 ]; do
    case "$1" in
      --as) name=$2; shift 2 ;;
      --release) profile=release; flag=--release; shift ;;
      --no-build) build=; shift ;;
      --size) size=$2; shift 2 ;;
      *) break ;;
    esac
  done
  case "$name" in *[!A-Za-z0-9_-]*|xvfb|"") die "--as takes letters, digits, - and _" ;; esac
  ! alive "$name" || die "'$name' is already running (pid $(cat "$run/$name.pid")); stop it or pick --as <other>"
  [ -n "${LORDS2_DIR:-}" ] || die "LORDS2_DIR is not set"
  if [ -n "$build" ]; then
    (cd "$root" && cargo build -p l2-game $flag) || die "build failed - not launching."
  fi
  quiet || { echo "agent.sh: no l2null sink; adding --no-sound" >&2; set -- "$@" --no-sound; }
  display_up "$size"; on_display
  export LORDS2_REMOTE=$state/remote/$name
  mkdir -p "$LORDS2_REMOTE"
  setsid "$CARGO_TARGET_DIR/$profile/l2-game" "$LORDS2_DIR" "$@" >"$run/$name.log" 2>&1 &
  echo $! > "$run/$name.pid"
  sleep 1
  alive "$name" || die "'$name' exited at once: $(tail -5 "$run/$name.log")"
  echo "started '$name': pid $(cat "$run/$name.pid"), display $DISPLAY"
  echo "  LORDS2_REMOTE=$LORDS2_REMOTE"
  echo "  log=$run/$name.log   saves=$LORDS2_SAVES"
}

cmd_run() {
  [ $# -gt 0 ] || die "run <command>"
  local started= rc
  alive xvfb || started=1
  display_up; on_display
  set +e; "$@"; rc=$?; set -e
  [ -z "$started" ] || end "$(cat "$run/xvfb.pid")"
  exit "$rc"
}

cmd_stop() {
  local f pid
  if [ $# -gt 0 ]; then
    [ -s "$run/$1.pid" ] || die "nothing named '$1' was started here"
    end "$(cat "$run/$1.pid")"; rm -f "$run/$1.pid"
    return
  fi
  for f in "$run"/*.pid; do
    [ -e "$f" ] || continue
    [ "$f" = "$run/xvfb.pid" ] || { end "$(cat "$f")"; rm -f "$f"; }
  done
  for pid in $(all_mine); do end "$pid"; done
  rm -f "$run/xvfb.pid" "$run/display"
  echo "stopped everything started from $root"
}

cmd_status() {
  local f n
  echo "worktree: $root"
  echo "sandbox:  $state"
  echo "target:   $CARGO_TARGET_DIR"
  for f in "$run"/*.pid; do
    [ -e "$f" ] || continue
    n=$(basename "$f" .pid)
    if [ "$n" != xvfb ] && alive "$n"; then echo "running:  $n pid $(cat "$f")"; fi
  done
  if alive xvfb; then echo "display:  :$(cat "$run/display")"; fi
}

# A sandbox whose worktree is gone. Lists; --delete removes.
cmd_prune() {
  local d wt
  for d in "$base"/*/; do
    d=${d%/}
    [ -f "$d/worktree" ] || continue
    wt=$(cat "$d/worktree")
    [ ! -d "$wt" ] || continue
    if grep -qlzxF "L2_SANDBOX=$d" /proc/[0-9]*/environ 2>/dev/null; then echo "in use, kept: $d"; continue; fi
    if [ "${1:-}" = --delete ]; then rm -rf -- "$d"; echo "deleted $d"; else echo "$(du -sh "$d" | cut -f1)  $d  (was $wt)"; fi
  done
}

cmd=${1:-}; [ $# -eq 0 ] || shift
case "$cmd" in
  target) echo "$state/target" ;;
  prune) cmd_prune "$@" ;;
  cargo) sandbox; inside; exec cargo "$@" ;;
  test) sandbox; cmd_test "$@" ;;
  start) sandbox; cmd_start "$@" ;;
  run) sandbox; cmd_run "$@" ;;
  x) sandbox; alive xvfb || die "no display here; 'start' a game or use 'run'"; on_display; exec "$@" ;;
  stop) sandbox; cmd_stop "$@" ;;
  status) sandbox; cmd_status ;;
  *) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
