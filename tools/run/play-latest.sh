#!/usr/bin/env bash
# The desktop launcher: play the release build, asking first when it is behind origin/main (#280).
# Usage: tools/run/play-latest.sh <game dir> [l2-game flags]
# $LORDS2_PLAY_SRC names the build worktree. docs/environment.md "On Linux".

main() {
  export PATH="$HOME/.cargo/bin:$PATH"
  local root bin stamp log src latest built="" text title="open-lords2"
  root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)
  . "$root/tools/run/target.sh"
  mkdir -p "$CARGO_TARGET_DIR"
  bin=$CARGO_TARGET_DIR/release/l2-game
  stamp=$(stamp_of release)
  log=$CARGO_TARGET_DIR/play-latest.log
  src=${LORDS2_PLAY_SRC:-$(dirname "$(realpath -m "$CARGO_TARGET_DIR")")/lords2-play-src}

  can_ask() { command -v kdialog >/dev/null && [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; }
  play() {
    if [ ! -x "$bin" ]; then
      echo "play-latest.sh: no build at $bin" >&2
      ! can_ask || kdialog --title "$title" --error "There is no build to play.
Expected: $bin"
      exit 1
    fi
    exec "$bin" "$@"
  }
  day() { git -C "$src" log -1 --format=%cd --date=format:'%-d %B' "$1"; }

  if ! git -C "$src" rev-parse --git-dir >/dev/null 2>&1; then
    git -C "$root" worktree add -q --detach "$src" origin/main >/dev/null 2>&1 || play "$@"
    # Windows git on the shared .git cannot see $src and would prune it.
    git -C "$src" worktree lock --reason play-latest.sh "$src" >/dev/null 2>&1
  fi
  GIT_TERMINAL_PROMPT=0 timeout 5 git -C "$src" fetch -q origin main >/dev/null 2>&1
  latest=$(git -C "$src" rev-parse -q --verify 'origin/main^{commit}') || play "$@"
  # [V] 2026-12-11: a stamp older than the binary is another build's. A bare
  # `cargo build --release`, or a local git hook that runs one, writes no stamp.
  [ ! "$stamp" -nt "$bin" ] || built=$(cat "$stamp" 2>/dev/null)
  if [ -x "$bin" ] && [ "$built" = "$latest" ]; then play "$@"; fi
  if ! can_ask; then
    echo "play-latest.sh: this build is not the latest; no kdialog or no display to ask with" >&2
    play "$@"
  fi

  if [ -x "$bin" ]; then
    local n was now
    now=$(day "$latest")
    if [ -n "$built" ] && git -C "$src" merge-base --is-ancestor "$built" "$latest" 2>/dev/null; then
      n=$(git -C "$src" rev-list --count "$built..$latest")
      [ "$n" = 1 ] && n="1 change" || n="$n changes"
      text="This build is $n behind the latest version."
      was="from $(day "$built")"
    else
      text="This build was not made from the latest version."
      was="on $(date -r "$bin" '+%-d %B')"
    fi
    [ "${was#* }" = "$now" ] || text="$text
Built $was; the latest is from $now."
    kdialog --title "$title" --yesno "$text" \
      --yes-label "Build latest, then play" --no-label "Play this build" || play "$@"
  fi

  if build || [ "$cancelled" = 1 ]; then play "$@"; fi
  local why
  why=$(grep -m1 -E '^(error|fatal)' "$log")
  text="The build failed, so the latest version is not ready.

${why:-See the log for the reason.}
Log: $log"
  [ -x "$bin" ] || { kdialog --title "$title" --error "$text"; exit 1; }
  kdialog --title "$title" --warningyesno "$text" \
    --yes-label "Play the old build" --no-label "Quit" || exit 1
  play "$@"
}

build() {
  local pid bar="" qdbus rc step c note="Cancel stops the build."
  [ ! -x "$bin" ] || note="Cancel plays the old build."
  cancelled=0
  git -C "$src" checkout -q -f --detach "$latest" >"$log" 2>&1 || return 1
  (cd "$src" && exec setsid cargo build --release -p l2-game) >>"$log" 2>&1 &
  pid=$!
  qdbus=$(command -v qdbus6 || command -v qdbus-qt6 || command -v qdbus)
  if [ -n "$qdbus" ]; then
    bar=$(kdialog --title "$title" --progressbar "Building the latest version..." 0 2>/dev/null)
    [ -z "$bar" ] || "$qdbus" $bar showCancelButton true >/dev/null 2>&1
  fi
  while kill -0 "$pid" 2>/dev/null; do
    sleep 0.5
    [ -n "$bar" ] || continue
    step=$(grep -E '^ *(Compiling|Linking|Finished)' "$log" | tail -1 | awk '{print $1, $2}')
    "$qdbus" $bar setLabelText "Building the latest version: ${step:-starting}
$note" >/dev/null 2>&1
    # [V] kdialog 26.08.3: Cancel ends kdialog, so `wasCancelled` fails instead of returning true.
    c=$("$qdbus" $bar wasCancelled 2>/dev/null) || c=true
    if [ "$c" = true ]; then
      cancelled=1; bar=
      kill -- "-$pid" 2>/dev/null || kill "$pid" 2>/dev/null
    fi
  done
  wait "$pid"; rc=$?
  [ -z "$bar" ] || "$qdbus" $bar close >/dev/null 2>&1
  [ "$cancelled" = 0 ] && [ "$rc" = 0 ] || return 1
  printf '%s\n' "$latest" > "$stamp"
}

main "$@"; exit
