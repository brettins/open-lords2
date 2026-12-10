#!/usr/bin/env bash
# One sandbox per worktree for builds, tests and headless game runs (#164, #166):
# its own target dir, X display, home and data folders, and a list of what it started.
# docs/environment.md "On Linux: agent.sh".
#
#   agent.sh cargo <args>       cargo, in the sandbox
#   agent.sh test <args>        cargo test --no-fail-fast; prints the install-gated skip count
#   agent.sh start [--as NAME] [--release] [--no-build] [--size WxH] [l2-game flags]
#   agent.sh x <command>        a command on the display the started games share
#   agent.sh run <command>      a command with a display of its own for as long as it runs
#   agent.sh stop [NAME]        kill what this worktree's sandbox started, and nothing else
#   agent.sh reap [--stop]      leftovers no session owns, any worktree's (reap.sh)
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
default_size=1706x960
silent=
fresh=

# Reads only: loading a module here would change the audio graph under a person's game.
has_sink() { command -v pactl >/dev/null && pactl list short sinks 2>/dev/null | grep -w l2null >/dev/null; }

sandbox() {
  mkdir -p "$state/target" "$state/home" "$state/tmp" "$run" "$state/remote"
  [ -s "$state/worktree" ] || printf '%s\n' "$root" > "$state/worktree"
  if has_sink; then
    export PULSE_SINK=l2null PIPEWIRE_NODE=l2null
  else
    silent=1
    export PULSE_SERVER="unix:$state/no-audio" PIPEWIRE_REMOTE="$state/no-audio"
  fi
  export L2_SANDBOX=$state
  export CARGO_TARGET_DIR=$state/target
  export CARGO_HOME=${CARGO_HOME:-$real_home/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$real_home/.rustup}
  export PATH="$CARGO_HOME/bin:$PATH"
  if [ -z "${GIT_CONFIG_GLOBAL:-}" ] && [ -f "$real_home/.gitconfig" ]; then
    export GIT_CONFIG_GLOBAL=$real_home/.gitconfig
  fi
  export HOME=$state/home TMPDIR=$state/tmp
  export XDG_DATA_HOME=$HOME/.local/share XDG_CONFIG_HOME=$HOME/.config XDG_CACHE_HOME=$HOME/.cache
  export LORDS2_SAVES=$XDG_DATA_HOME/open-lords2/saves
  # os.rs:163 spawns kdialog/zenity; Qt and GTK would find the desktop's Wayland socket
  # through XDG_RUNTIME_DIR without these.
  unset WAYLAND_DISPLAY DISPLAY XAUTHORITY XDG_SESSION_TYPE LORDS2_REMOTE
  export QT_QPA_PLATFORM=xcb GDK_BACKEND=x11 SDL_VIDEODRIVER=x11
  local k v
  for k in LORDS2_DIR LORDS2_DOS_DIR LORDS2_FIXTURES; do
    v=$(path_of "$k")
    if [ -n "$v" ]; then export "$k=$v"; else unset "$k"; fi
  done
}

inside() {
  case "$(pwd -P)/" in "$root"/*) ;; *) die "run from inside $root; this script belongs to that worktree" ;; esac
}
named() { case "$1" in *[!A-Za-z0-9_-]*|xvfb|run-*|"") die "a name is letters, digits, - and _" ;; esac; }

# The marker is in the environment of everything a sandbox starts, so a pid that was
# reused by another program is never taken for ours.
marked() { [ -r "/proc/$1/environ" ] && grep -qzxF "L2_SANDBOX=$2" "/proc/$1/environ" 2>/dev/null; }
mine() { marked "$1" "$state"; }
alive() { [ -s "$run/$1.pid" ] && mine "$(cat "$run/$1.pid")"; }
all_marked() {
  local f pid p=$$ up=" "
  while [ "${p:-1}" -gt 1 ]; do up="$up$p "; p=$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' ' || true); done
  for f in $(grep -lzxF "L2_SANDBOX=$1" /proc/[0-9]*/environ 2>/dev/null || true); do
    pid=${f#/proc/}; pid=${pid%/environ}
    case "$up" in *" $pid "*) ;; *) echo "$pid" ;; esac
  done
}
end() {
  local pid=$1 st=${2:-$state} i
  marked "$pid" "$st" || return 0
  kill -TERM "$pid" 2>/dev/null || return 0
  for i in 1 2 3 4 5 6; do marked "$pid" "$st" || return 0; sleep 0.5; done
  kill -KILL "$pid" 2>/dev/null || true
}
lock() { exec 9>"$run/lock"; flock 9; }
unlock() { exec 9>&-; }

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

# display_up TAG [SIZE]. Xvfb picks the number itself (-displayfd), so two sandboxes are
# never handed the same one; the cookie keeps another session's client off it.
display_up() {
  local tag=$1 size=${2:-} cookie n i
  if alive "$tag"; then
    [ -z "$size" ] || [ "$size" = "$(cat "$run/$tag.size")" ] ||
      die "the display here is $(cat "$run/$tag.size"), not $size; 'stop' first to change it"
    return 0
  fi
  size=${size:-$default_size}
  command -v Xvfb >/dev/null || die "Xvfb is not installed"
  : > "$run/$tag.Xauthority"; : > "$run/$tag.display"
  cookie=$(mcookie)
  xauth -q -f "$run/$tag.Xauthority" add :0 . "$cookie"
  setsid Xvfb -displayfd 3 -screen 0 "${size}x24" -nolisten tcp -auth "$run/$tag.Xauthority" \
    3>"$run/$tag.display" 9>&- >"$run/$tag.log" 2>&1 &
  echo $! > "$run/$tag.pid"; echo "$size" > "$run/$tag.size"
  for i in $(seq 50); do [ -s "$run/$tag.display" ] && break; sleep 0.2; done
  n=$(cat "$run/$tag.display")
  [ -n "$n" ] || die "Xvfb did not start: $(cat "$run/$tag.log")"
  xauth -q -f "$run/$tag.Xauthority" add ":$n" . "$cookie"
  fresh=1
}
on_display() { export DISPLAY=":$(cat "$run/$1.display")" XAUTHORITY="$run/$1.Xauthority"; }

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
  local name=game profile=debug flag= build=1 size=
  while [ $# -gt 0 ]; do
    case "$1" in
      --as) name=$2; shift 2 ;;
      --release) profile=release; flag=--release; shift ;;
      --no-build) build=; shift ;;
      --size) size=$2; shift 2 ;;
      *) break ;;
    esac
  done
  named "$name"
  [ -n "${LORDS2_DIR:-}" ] || die "LORDS2_DIR is not set"
  if [ -n "$build" ]; then
    (cd "$root" && cargo build -p l2-game $flag) || die "build failed - not launching."
  fi
  [ -z "$silent" ] || { echo "agent.sh: no l2null sink; adding --no-sound" >&2; set -- "$@" --no-sound; }
  lock
  ! alive "$name" || die "'$name' is already running (pid $(cat "$run/$name.pid")); stop it or pick --as <other>"
  display_up xvfb "$size"; on_display xvfb
  export LORDS2_REMOTE=$state/remote/$name
  mkdir -p "$LORDS2_REMOTE"
  setsid "$CARGO_TARGET_DIR/$profile/l2-game" "$LORDS2_DIR" "$@" 9>&- >"$run/$name.log" 2>&1 &
  echo $! > "$run/$name.pid"
  tie "$(cat "$run/$name.pid")" "$(owner)"
  [ -z "$fresh" ] || detach _keep
  unlock
  sleep 1
  alive "$name" || die "'$name' exited at once: $(tail -5 "$run/$name.log")"
  echo "started '$name': pid $(cat "$run/$name.pid"), display $DISPLAY ($(cat "$run/xvfb.size"))"
  echo "  LORDS2_REMOTE=$LORDS2_REMOTE"
  echo "  log=$run/$name.log   saves=$LORDS2_SAVES"
}

cmd_run() {
  [ $# -gt 0 ] || die "run <command>"
  local tag="run-$$"
  trap 'end "$(cat "$run/'"$tag"'.pid" 2>/dev/null || echo 0)"; rm -f "$run/'"$tag"'".*' EXIT
  display_up "$tag"; on_display "$tag"
  tie "$(cat "$run/$tag.pid")" $$ "$tag"
  export L2_RUN=$tag
  "$@"
}

cmd_stop() {
  local f pid
  if [ $# -gt 0 ]; then
    named "$1"
    [ -s "$run/$1.pid" ] || die "nothing named '$1' was started here"
    end "$(cat "$run/$1.pid")"; rm -f "$run/$1.pid"
    return
  fi
  lock
  for f in "$run"/*.pid; do
    [ -e "$f" ] || continue
    [ "$f" = "$run/xvfb.pid" ] || { end "$(cat "$f")"; rm -f "$f"; }
  done
  for pid in $(all_marked "$state"); do end "$pid"; done
  rm -f "$run"/xvfb.* "$run"/run-*.*
  rm -rf -- "$state/tmp"; rm -f "$run"/test-*.log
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
    case "$n" in xvfb|run-*) continue ;; esac
    if alive "$n"; then echo "running:  $n pid $(cat "$f")"; fi
  done
  if alive xvfb; then echo "display:  :$(cat "$run/xvfb.display") ($(cat "$run/xvfb.size"))"; fi
}

# A sandbox whose worktree is gone. Lists; --delete ends what it left running, then removes it.
cmd_prune() {
  local d wt pid
  for d in "$base"/*/; do
    d=${d%/}
    [ -s "$d/worktree" ] || continue
    wt=$(cat "$d/worktree")
    [ -n "$wt" ] && [ ! -d "$wt" ] || continue
    if [ "${1:-}" = --delete ]; then
      for pid in $(all_marked "$d"); do end "$pid" "$d"; done
      rm -rf -- "$d"; echo "deleted $d"
    else
      echo "$(du -sh "$d" | cut -f1)  $d  (was $wt)"
    fi
  done
}

cmd=${1:-}; [ $# -eq 0 ] || shift
case "$cmd" in
  target) echo "$state/target" ;;
  prune) cmd_prune "$@" ;;
  reap) exec bash "$root/tools/run/reap.sh" "$@" ;;
  _watch) sandbox; cmd_watch "$@" ;;
  _keep) sandbox; cmd_keep ;;
  cargo) sandbox; inside; exec cargo "$@" ;;
  test) sandbox; cmd_test "$@" ;;
  start) sandbox; cmd_start "$@" ;;
  run) sandbox; cmd_run "$@" ;;
  x) sandbox; alive xvfb || die "no display here; 'start' a game first, or use 'run'"; on_display xvfb; exec "$@" ;;
  stop) sandbox; cmd_stop "$@" ;;
  status) sandbox; cmd_status ;;
  *) sed -n '2,/^set -/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 2 ;;
esac
